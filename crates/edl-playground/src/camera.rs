//! The camera, and the mapping from simulation space to screen space.
//!
//! Positions in the simulation are metres from the planet's centre, far too
//! large for `f32`. Everything is drawn relative to a focus point computed in
//! `f64`, so the scene stays precise from orbit down to the last metre.
//! The camera turns with the focus so the local horizon is always level.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{CameraOutputMode, ScalingMode, Viewport};
use bevy::input::mouse::{AccumulatedMouseScroll};
use bevy::prelude::*;
use bevy::render::render_resource::BlendState;
use bevy::window::PrimaryWindow;
use bevy_egui::input::egui_wants_any_pointer_input;
use bevy_egui::{EguiGlobalSettings, PrimaryEguiContext};
use edl_core::DVec2;

use crate::mission::Results;
use crate::playback::Now;
use crate::{AppState, Step};

pub struct CameraPlugin;

const PANNING_SPEED: f64 = 1.0;
const ZOOM_SENSITIVITY: f64 = 0.85;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(View::default())
            .insert_resource(ClearColor(Color::BLACK))
            .init_resource::<ScreenArea>()
            .add_systems(Startup, spawn_cameras)
            .add_systems(
                Update,
                (
                    pan_camera.run_if(not(egui_wants_any_pointer_input)).run_if(in_state(AppState::Simulation)),
                    zoom_with_wheel.run_if(not(egui_wants_any_pointer_input)).run_if(in_state(AppState::Simulation)),
                    frame_view,
                    apply_to_camera,
                )
                    .chain()
                    .in_set(Step::Camera),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewMode {
    /// Track the vehicle, zooming with altitude.
    Follow,
    /// Show the whole trajectory.
    Overview,
}

#[derive(Resource)]
pub struct View {
    pub mode: ViewMode,
    last_mode: ViewMode,
    /// The user's zoom on top of the automatic framing (mouse wheel).
    pub zoom: f64,
    /// Simulation point at the centre of the screen.
    pub focus: DVec2,
    pub meters_per_pixel: f64,
    pub follow_offset: DVec2,
    pub overview_offset: DVec2,
}

impl Default for View {
    fn default() -> Self {
        Self {
            mode: ViewMode::Follow,
            last_mode: ViewMode::Follow,
            zoom: 1.0,
            focus: DVec2::ZERO,
            meters_per_pixel: 1_000.0,
            follow_offset: DVec2::ZERO,
            overview_offset: DVec2::ZERO,
        }
    }
}

impl View {
    /// Simulation position to world (screen-aligned, metre) coordinates.
    pub fn to_world(&self, pos: DVec2) -> Vec2 {
        (pos - self.focus).as_vec2()
    }

    /// Simulation position to window coordinates.
    pub fn to_screen(&self, pos: DVec2, area: &ScreenArea) -> Vec2 {
        let offset = self.to_world(pos);
        let rotated = (Rot2::radians(-self.roll()) * offset) / self.meters_per_pixel as f32;
        Vec2::new(rotated.x, -rotated.y) + (area.min + area.size / 2.0)
    }

    /// Camera roll that puts local up, at the focus, at the top of the screen [rad].
    pub fn roll(&self) -> f32 {
        (self.focus.to_angle() - std::f64::consts::FRAC_PI_2) as f32
    }

    /// Half the diagonal of the visible area [m].
    pub fn half_diagonal(&self, area: &ScreenArea) -> f64 {
        0.5 * self.meters_per_pixel * f64::from(area.size.length())
    }

    /// Sets current view zoom.
    pub fn set_zoom(&mut self, zoom: f64) {
        self.zoom = zoom.clamp(1e-3, 1e3);
    }

    /// Displaces zoom level by said delta.
    pub fn zoom_by(&mut self, delta: f64) {
        if delta != 0.0 {
            self.set_zoom(self.zoom * ZOOM_SENSITIVITY.powf(delta));
        }
    }

    // Resets camera offset.
    pub fn reset_offset(&mut self) {
        self.follow_offset = DVec2::ZERO;
        self.overview_offset = DVec2::ZERO;
    }

    /// Displaces camera offset by said delta.
    pub fn pan(&mut self, delta: Vec2) {
        let moved = DVec2::new(-f64::from(delta.x) * PANNING_SPEED, f64::from(delta.y) * PANNING_SPEED);
        self.follow_offset += moved;
        let roll = DVec2::from_angle(f64::from(self.roll()));
        self.overview_offset += roll.rotate(moved) * self.meters_per_pixel;
    }
}

/// The part of the window not covered by panels, in logical pixels. The UI fills it in.
#[derive(Resource, Default, PartialEq)]
pub struct ScreenArea {
    pub min: Vec2,
    pub size: Vec2,
}

#[derive(Component)]
struct WorldCamera;

fn spawn_cameras(mut commands: Commands, mut egui_settings: ResMut<EguiGlobalSettings>) {
    egui_settings.auto_create_primary_context = false;
    commands.spawn((
        WorldCamera,
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::WindowSize,
            ..OrthographicProjection::default_2d()
        }),
    ));
    commands.spawn((
        PrimaryEguiContext,
        Camera2d,
        RenderLayers::none(),
        Camera {
            order: 1,
            output_mode: CameraOutputMode::Write {
                blend_state: Some(BlendState::ALPHA_BLENDING),
                clear_color: ClearColorConfig::None,
            },
            clear_color: ClearColorConfig::Custom(Color::NONE),
            ..default()
        },
    ));
}

fn pan_camera(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: MessageReader<CursorMoved>,
    mut view: ResMut<View>,
) {
    if !mouse_buttons.pressed(MouseButton::Left) {
        mouse_motion.clear();
    } else {
        for event in mouse_motion.read() {
            if let Some(delta) = event.delta {
                view.pan(delta);
            }
        }
    }
}

fn zoom_with_wheel(scroll: Res<AccumulatedMouseScroll>, mut view: ResMut<View>) {
    view.zoom_by(f64::from(scroll.delta.y));
}

/// How much to show around the vehicle at a given altitude [m of screen height].
fn follow_span(altitude: f64) -> f64 {
    (2.5 * altitude).max(40.0)
}

fn frame_view(time: Res<Time>, now: Res<Now>, results: Res<Results>, area: Res<ScreenArea>, mut view: ResMut<View>) {
    if view.last_mode != view.mode {
        view.reset_offset();
    }

    let screen = area.size.as_dvec2().max(DVec2::splat(1.0));
    let (focus, meters_per_pixel) = match view.mode {
        ViewMode::Follow => {
            let roll = DVec2::from_angle(now.pos.to_angle() - std::f64::consts::FRAC_PI_2);
            let focus = now.pos + roll.rotate(view.follow_offset) * view.meters_per_pixel;
            (focus, follow_span(now.altitude) / screen.y)
        }
        ViewMode::Overview => {
            let (lo, hi) = results
                .flight
                .samples
                .iter()
                .fold((DVec2::INFINITY, DVec2::NEG_INFINITY), |(lo, hi), s| (lo.min(s.pos), hi.max(s.pos)));
            let size = (hi - lo) * 1.2;
            (((lo + hi) / 2.0) + view.overview_offset, (size / screen).max_element().max(0.05))
        }
    };
    let target = meters_per_pixel * view.zoom;

    // Ease the zoom in log space so altitude changes do not jolt the picture.
    let ease = 1.0 - (-6.0 * time.delta_secs_f64()).exp();
    view.meters_per_pixel = (view.meters_per_pixel.ln() + (target.ln() - view.meters_per_pixel.ln()) * ease).exp();
    view.focus = focus;
    view.last_mode = view.mode;
}

fn apply_to_camera(
    view: Res<View>,
    area: Res<ScreenArea>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<(&mut Camera, &mut Projection, &mut Transform), With<WorldCamera>>,
) {
    let (mut camera, mut projection, mut transform) = camera.into_inner();
    if let Projection::Orthographic(ortho) = projection.as_mut() {
        ortho.scale = view.meters_per_pixel as f32;
    }
    transform.rotation = Quat::from_rotation_z(view.roll());

    let scale = window.scale_factor();
    let window_size = UVec2::new(window.physical_width(), window.physical_height());
    let min = (area.min * scale).as_uvec2().min(window_size);
    let size = (area.size * scale).as_uvec2().min(window_size - min);
    camera.viewport =
        (size.x > 0 && size.y > 0).then(|| Viewport { physical_position: min, physical_size: size, ..default() });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_screen_keeps_local_up_at_the_top() {
        let up = DVec2::new(0.6, 0.8);
        let downrange = DVec2::new(up.y, -up.x);
        let view = View { focus: 6.0e6 * up, meters_per_pixel: 10.0, ..default() };
        let area = ScreenArea { min: Vec2::new(290.0, 0.0), size: Vec2::new(800.0, 600.0) };

        for (pos, expected) in [
            (view.focus, Vec2::new(690.0, 300.0)),
            (view.focus + 1_000.0 * up, Vec2::new(690.0, 200.0)),
            (view.focus + 1_000.0 * downrange, Vec2::new(790.0, 300.0)),
        ] {
            let got = view.to_screen(pos, &area);
            assert!(got.distance(expected) < 0.01, "expected {expected}, got {got}");
        }
    }
}
