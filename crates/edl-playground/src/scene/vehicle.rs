//! The vehicle: aeroshell, plasma, parachute, lander, rover and engine plumes.
//!
//! Parts are modelled in units of the shield diameter, with the vehicle's
//! "up" along +y. The root entity is placed, turned and scaled each frame from
//! the current sample; each part shows itself only in the phases it exists.
//! Once out of the aeroshell the simulated point is the rover's wheels: the
//! sky crane lowers it on bridles, so it is the rover that touches down.

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::AlphaMode2d;
use edl_core::flight::{DescentGuidance, Phase, Sample};

use super::depth;
use super::shapes::polygon;
use crate::Step;
use crate::camera::View;
use crate::mission::Setup;
use crate::playback::Now;

pub struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn)
            .add_systems(Update, (place_vehicle, update_parts, draw_lines).chain().in_set(Step::Draw));
    }
}

/// Never draw the vehicle smaller than this on screen [px].
const MIN_SIZE_PX: f64 = 36.0;
/// Top of the backshell, where the parachute risers attach.
const BACKSHELL_TOP: f32 = 0.55;
/// Length of the sky-crane bridle, in shield diameters (MSL: 7.5 m of 4.5 m).
const BRIDLE_LENGTH: f32 = 1.6;
/// Rover top, and the descent stage resting on it.
const ROVER_TOP: f32 = 0.16;
const STAGE_HEIGHT: f32 = 0.2;
/// An inflated canopy spreads to about this share of its nominal diameter.
const PROJECTED_DIAMETER: f64 = 0.7;
/// Heat flux where the plasma glow starts, and where it is at its brightest [W/m²].
const GLOW_FLUX: (f64, f64) = (2e4, 2e6);

#[derive(Component)]
struct VehicleRoot;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Part {
    Shield,
    Backshell,
    Plasma,
    Wake,
    Canopy,
    DescentStage,
    Rover,
    Plume,
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<ColorMaterial>>, asset_server: Res<AssetServer>) {
    let mut material =
        |color: Color| materials.add(ColorMaterial { color, alpha_mode: AlphaMode2d::Blend, ..default() });
    let v = |x: f32, y: f32| Vec2::new(x, y);

    let glows = [
        (
            Part::Wake,
            polygon(&[v(-0.5, -0.05), v(0.5, -0.05), v(0.0, 2.2)]),
            Color::srgba(1.0, 0.55, 0.2, 0.0),
            0.0,
            0.1,
        ),
        (
            Part::Plasma, 
            Circle::new(0.75).into(), 
            Color::srgba(1.0, 0.6, 0.25, 0.0), 
            -0.12, 
            0.2
        ),
    ];

    let sprites = [
        (Part::Canopy, "vehicle/canopy.png", v(1.0, 0.42), Anchor::BOTTOM_CENTER, 0.3),
        (Part::Backshell, "vehicle/backshell.png", v(0.96, BACKSHELL_TOP), Anchor::BOTTOM_CENTER, 0.5),
        (Part::Shield, "vehicle/shield.png", v(1.0, 0.14), Anchor::TOP_CENTER, 0.6),
        (Part::DescentStage, "vehicle/descent_stage.png", v(0.75, STAGE_HEIGHT), Anchor::CENTER, 0.5),
        (Part::Rover, "vehicle/rover.png", v(0.5, ROVER_TOP), Anchor::CENTER, 0.45),
    ];

    // Two plumes, from engines canted out to either side of the rover.
    let plume = || polygon(&[v(-0.06, 0.0), v(0.06, 0.0), v(0.0, -1.0)]);
    let plumes = [-0.3, 0.3].map(|x| (plume(), x));

    commands.spawn((VehicleRoot, Transform::default(), Visibility::default())).with_children(|root| {
        for (part, mesh, color, y, z) in glows {
            root.spawn((
                part,
                Mesh2d(meshes.add(mesh)),
                MeshMaterial2d(material(color)),
                Transform::from_xyz(0.0, y, z),
            ));
        }
        for (part, path, size, anchor, z) in sprites {
            root.spawn((
                    part,
                    Sprite { 
                        image: asset_server.load(path), 
                        custom_size: Some(size), 
                        ..default() 
                    },
                    anchor,
                    Transform::from_xyz(0.0, 0.0, z),
            ));
        }

        for (mesh, x) in plumes {
            root.spawn((
                Part::Plume,
                Mesh2d(meshes.add(mesh)),
                MeshMaterial2d(material(Color::srgba(1.0, 0.75, 0.35, 0.9))),
                Transform::from_xyz(x, 0.0, 0.35),
            ));
        }
    });
}

/// Body axis: into the flow while in the aeroshell, along the thrust once out.
fn body_up(s: &Sample) -> Vec2 {
    let axis = if s.phase.in_aeroshell() { -s.vel } else { s.thrust_dir };
    axis.try_normalize().unwrap_or(s.pos.normalize()).as_vec2()
}

/// Drawn size of one model unit [m]: the shield diameter, or bigger when zoomed out.
fn unit_size(setup: &Setup, view: &View) -> f32 {
    setup.vehicle().shield_diameter().max(MIN_SIZE_PX * view.meters_per_pixel) as f32
}

fn place_vehicle(
    now: Res<Now>,
    view: Res<View>,
    setup: Res<Setup>,
    mut root: Single<&mut Transform, With<VehicleRoot>>,
) {
    let up = body_up(&now);
    root.translation = view.to_world(now.pos).extend(depth::VEHICLE);
    root.rotation = Quat::from_rotation_z(up.to_angle() - std::f32::consts::FRAC_PI_2);
    // Scale in the plane only: scaling depth would push parts past the camera's far plane.
    let unit = unit_size(&setup, &view);
    root.scale = Vec3::new(unit, unit, 1.0);
}

/// Canopy width in model units (shield diameters), with inflation.
fn canopy_width(setup: &Setup, s: &Sample) -> f32 {
    let v = setup.vehicle();
    (PROJECTED_DIAMETER * v.canopy_diameter() / v.shield_diameter() * s.canopy_inflation.sqrt()) as f32
}

/// Height of the canopy's base above the backshell, in model units.
fn canopy_height(width: f32) -> f32 {
    BACKSHELL_TOP + 0.4 + 1.6 * width
}

/// How far the sky crane has lowered the rover, in model units.
fn rover_drop(s: &Sample) -> f32 {
    let hover = DescentGuidance::default().hover_altitude;
    if s.phase == Phase::Powered && s.altitude < hover {
        BRIDLE_LENGTH * ((hover - s.altitude) / (0.6 * hover)).clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

/// 0 below the glow threshold, 1 at full glow, logarithmic in between.
fn glow(heat_flux: f64) -> f32 {
    let (low, high) = GLOW_FLUX;
    ((heat_flux.max(1.0).ln() - low.ln()) / (high.ln() - low.ln())).clamp(0.0, 1.0) as f32
}

fn update_parts(
    time: Res<Time>,
    now: Res<Now>,
    setup: Res<Setup>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility, Option<&MeshMaterial2d<ColorMaterial>>)>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let s = &now.0;
    let shell = s.phase.in_aeroshell();
    let heat = glow(s.heat_flux);
    let flicker = 0.85 + 0.15 * (time.elapsed_secs() * 40.0).sin();

    for (part, mut transform, mut visibility, material) in &mut parts {
        let shown = match part {
            Part::Shield => shell && s.shield_attached,
            Part::Backshell => shell,
            Part::Plasma | Part::Wake => heat > 0.0,
            Part::Canopy => s.phase == Phase::Parachute && s.canopy_inflation > 0.02,
            Part::DescentStage | Part::Rover => !shell,
            Part::Plume => !shell && s.throttle > 0.01,
        };
        *visibility = if shown { Visibility::Inherited } else { Visibility::Hidden };
        if !shown {
            continue;
        }

        match part {
            Part::Plasma => {
                transform.scale = Vec3::splat(0.8 + 0.5 * heat);
                set_alpha(&mut materials, material, 0.75 * heat * flicker);
            }
            Part::Wake => {
                transform.scale = Vec3::new(1.0, 0.4 + 1.2 * heat, 1.0);
                set_alpha(&mut materials, material, 0.35 * heat * flicker);
            }
            Part::Canopy => {
                let width = canopy_width(&setup, s);
                transform.translation.y = canopy_height(width);
                transform.scale = Vec3::new(width, width, 1.0);
            }
            Part::Rover => transform.translation.y = 0.5 * ROVER_TOP,
            Part::DescentStage => transform.translation.y = ROVER_TOP + 0.5 * STAGE_HEIGHT + rover_drop(s),
            Part::Plume => {
                transform.translation.y = ROVER_TOP + rover_drop(s);
                transform.scale = Vec3::new(1.0 + s.throttle as f32, 0.3 + 1.4 * s.throttle as f32 * flicker, 1.0);
            }
            Part::Shield | Part::Backshell => {}
        }
    }
}

fn set_alpha(materials: &mut Assets<ColorMaterial>, handle: Option<&MeshMaterial2d<ColorMaterial>>, alpha: f32) {
    if let Some(handle) = handle && let Some(mut material) = materials.get_mut(&handle.0) {
        material.color.set_alpha(alpha);
    }
}

/// Parachute risers and sky-crane bridles: thin lines are easier as gizmos than meshes.
fn draw_lines(now: Res<Now>, setup: Res<Setup>, root: Single<&GlobalTransform, With<VehicleRoot>>, mut gizmos: Gizmos) {
    let s = &now.0;
    let to_world = |p: Vec2| root.transform_point(p.extend(0.0)).truncate();
    let line_color = Color::srgba(0.95, 0.95, 0.95, 0.7);

    if s.phase == Phase::Parachute && s.canopy_inflation > 0.02 {
        let width = canopy_width(&setup, s);
        let attach = to_world(Vec2::new(0.0, BACKSHELL_TOP));
        let rim = canopy_height(width);
        for side in [-0.5, 0.5] {
            gizmos.line_2d(attach, to_world(Vec2::new(side * width, rim)), line_color);
        }
    }

    let drop = rover_drop(s);
    if drop > 0.0 {
        for side in [-0.15, 0.15] {
            gizmos.line_2d(
                to_world(Vec2::new(side, ROVER_TOP)),
                to_world(Vec2::new(side, ROVER_TOP + drop)),
                line_color,
            );
        }
    }
}
