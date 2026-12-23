//! The planet: ground, atmosphere, a distance scale on the ground, and stars.
//!
//! Ground and atmosphere are rebuilt every frame as bands that cover only the
//! visible arc, computed in `f64` relative to the focus. A fixed mesh of a
//! 6 000 km circle would be off by hundreds of metres once zoomed in.

use std::f64::consts::PI;

use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;
use edl_core::DVec2;
use edl_core::planet::Planet;

use super::shapes::{Band, empty_mesh};
use super::{depth, palette};
use crate::Step;
use crate::camera::{ScreenArea, View};
use crate::mission::Setup;
use crate::playback::Now;

pub struct PlanetPlugin;

impl Plugin for PlanetPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (rebuild_bands, draw_stars, draw_distance_scale).in_set(Step::Draw));
    }
}

/// Segments along the visible arc.
const ARC_SEGMENTS: u32 = 160;
/// Layers of the atmosphere gradient.
const ATMOSPHERE_LAYERS: u32 = 48;
/// The drawn atmosphere ends this many scale heights up.
const ATMOSPHERE_TOP: f64 = 7.0;
const STAR_COUNT: u32 = 160;

/// A mark on the ground
pub struct Tick {
    pub base: DVec2,
    pub distance: f64,
    pub major: bool,
}

#[derive(Component)]
enum Layer {
    Ground,
    Atmosphere,
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<ColorMaterial>>) {
    // Vertex colours carry the gradient; the material only enables blending.
    let material = materials.add(ColorMaterial { alpha_mode: bevy::sprite_render::AlphaMode2d::Blend, ..default() });
    for (layer, z) in [(Layer::Ground, depth::GROUND), (Layer::Atmosphere, depth::ATMOSPHERE)] {
        commands.spawn((
            layer,
            Mesh2d(meshes.add(empty_mesh())),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, z),
            // The mesh moves every frame; bounds computed once would cull it.
            NoFrustumCulling,
        ));
    }
}

/// Distance between ticks [m], None if view is too wide.
pub fn tick_spacing(planet: &Planet, view: &View, area: &ScreenArea) -> Option<f64> {
    let reach = view.half_diagonal(area);
    (reach > 0.0 && reach <= 0.2 * planet.radius).then(|| 10f64.powf((reach / 4.0).log10().floor()))
}

pub fn get_ground_ticks(planet: &Planet, view: &View, area: &ScreenArea, spacing: f64) -> Vec<Tick> {
    let reach = view.half_diagonal(area);
    let here = planet.radius * view.focus.x.atan2(view.focus.y);
    let first = ((here - reach) / spacing).floor() as i64;
    let last = ((here + reach) / spacing).ceil() as i64;
    (first..=last)
        .map(|k| {
            let distance = k as f64 * spacing;
            let angle = distance / planet.radius;
            Tick { base: planet.radius * DVec2::new(angle.sin(), angle.cos()), distance, major: k % 10 == 0 }
        })
        .collect()
}

/// Angular window of the planet worth drawing, as (centre, half width) [rad].
fn visible_arc(view: &View, area: &ScreenArea, planet: &Planet) -> (f64, f64) {
    let half_diagonal = view.half_diagonal(area);
    let half = if half_diagonal > 0.5 * planet.radius { PI } else { 1.5 * half_diagonal / planet.radius };
    (view.focus.y.atan2(view.focus.x), half)
}

/// Opacity of the sky at `altitude`, from black space (0) to the full sky colour (1).
pub fn sky_opacity(planet: &Planet, haze: f32, altitude: f64) -> f32 {
    haze * (-altitude.max(0.0) / (2.5 * planet.scale_height)).exp() as f32
}

fn rebuild_bands(
    setup: Res<Setup>,
    view: Res<View>,
    area: Res<ScreenArea>,
    layers: Query<(&Layer, &Mesh2d)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let planet = setup.planet();
    let colors = palette(setup.planet);
    let (centre, half) = visible_arc(&view, &area, planet);
    let columns = ARC_SEGMENTS + 1;
    let point = |radius: f64, j: u32| {
        let angle = centre - half + 2.0 * half * f64::from(j) / f64::from(ARC_SEGMENTS);
        view.to_world(radius * DVec2::from_angle(angle))
    };

    for (layer, mesh) in &layers {
        let Some(mesh) = meshes.get_mut(&mesh.0) else { continue };
        match layer {
            Layer::Ground => {
                let depth = (4.0 * view.half_diagonal(&area)).max(2_000.0);
                let rows = [(planet.radius, colors.ground), ((planet.radius - depth).max(0.0), colors.ground_deep)];
                let mut band = Band::with_capacity((2 * columns) as usize);
                for (radius, color) in rows {
                    for j in 0..columns {
                        band.push(point(radius, j), color.to_linear());
                    }
                }
                band.write_to(mesh.into_inner(), columns, 2);
            }
            Layer::Atmosphere => {
                let rows = ATMOSPHERE_LAYERS + 1;
                let mut band = Band::with_capacity((rows * columns) as usize);
                for i in 0..rows {
                    let altitude = ATMOSPHERE_TOP * planet.scale_height * f64::from(i) / f64::from(ATMOSPHERE_LAYERS);
                    let alpha = if i == ATMOSPHERE_LAYERS { 0.0 } else { sky_opacity(planet, colors.haze, altitude) };
                    let color = colors.sky.to_linear().with_alpha(alpha);
                    for j in 0..columns {
                        band.push(point(planet.radius + altitude, j), color);
                    }
                }
                band.write_to(mesh.into_inner(), columns, rows);
            }
        }
    }
}

// wizard
/// Stars fixed on screen, fading out as the sky brightens.
fn draw_stars(setup: Res<Setup>, now: Res<Now>, view: Res<View>, area: Res<ScreenArea>, mut gizmos: Gizmos) {
    // Even a faint sky drowns the stars.
    let planet = setup.planet();
    let visibility = 1.0 - 4.0 * sky_opacity(planet, palette(setup.planet).haze, now.altitude);
    if visibility < 0.02 {
        return;
    }
    let size = area.size * view.meters_per_pixel as f32;
    // Turned with the camera, so the stars stay put on screen.
    let roll = Rot2::radians(view.roll());
    let mut seed: u32 = 0x9e37_79b9;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    // Hidden behind the planet and its haze.
    let horizon = planet.radius + 4.0 * planet.scale_height;
    for _ in 0..STAR_COUNT {
        let pos = roll * ((Vec2::new(random(), random()) - 0.5) * size);
        let brightness = 0.3 + 0.7 * random();
        let radius = (0.6 + random()) * view.meters_per_pixel as f32;
        if (view.focus + pos.as_dvec2()).length() < horizon {
            continue;
        }
        gizmos
            .circle_2d(Isometry2d::from_translation(pos), radius, Color::srgba(1.0, 1.0, 1.0, brightness * visibility))
            .resolution(6);
    }
}

/// Tick marks along the ground, every power of ten metres, so speed and scale read at a glance.
fn draw_distance_scale(setup: Res<Setup>, view: Res<View>, area: Res<ScreenArea>, mut gizmos: Gizmos) {
    let planet = setup.planet();
    let Some(spacing) = tick_spacing(planet, &view, &area) else { return };
    for tick in get_ground_ticks(planet, &view, &area, spacing) {
        let (height, alpha) = if tick.major { (0.5, 0.7) } else { (0.15, 0.35) };
        let tip = tick.base * (1.0 + height * spacing / planet.radius);
        gizmos.line_2d(view.to_world(tick.base), view.to_world(tip), Color::srgba(1.0, 1.0, 1.0, alpha));
    }
}
