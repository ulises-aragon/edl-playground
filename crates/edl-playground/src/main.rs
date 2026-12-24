//! Interactive 2D playground for planetary entry, descent and landing.
//!
//! Made as a learning exercise for Bevy and Rust.

// Release builds on Windows open without a console window next to the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod menu;
mod mission;
mod playback;
mod scene;
#[cfg(not(target_arch = "wasm32"))]
mod screenshot;
mod ui;
mod util;

use bevy::prelude::*;
use bevy_egui::EguiPlugin;

/// Ordering of the per-frame work in `Update`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    Simulate,
    Playback,
    Camera,
    Draw,
}

/// Bevy states.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum AppState {
    #[default]
    MainMenu,
    Simulation,
}

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window { title: "EDL Playground".into(), resolution: (1600, 960).into(), ..default() }),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    .configure_sets(Update, (Step::Simulate, Step::Playback, Step::Camera, Step::Draw).chain())
    .add_plugins((
        menu::MainMenuPlugin,
        mission::MissionPlugin,
        playback::PlaybackPlugin,
        camera::CameraPlugin,
        scene::ScenePlugin,
        ui::UiPlugin,
    ))
    .init_state::<AppState>();

    #[cfg(not(target_arch = "wasm32"))]
    app.add_plugins(screenshot::ScreenshotPlugin);
    app.run();
}
