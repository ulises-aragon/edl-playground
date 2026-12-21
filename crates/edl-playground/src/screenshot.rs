//! F12 saves the window as a PNG in `screenshots/`

use std::time::{SystemTime, UNIX_EPOCH};

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

pub struct ScreenshotPlugin;

impl Plugin for ScreenshotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, capture_on_f12);
    }
}

const FOLDER: &str = "screenshots";

fn capture_on_f12(keys: Res<ButtonInput<KeyCode>>, mut commands: Commands) {
    if !keys.just_pressed(KeyCode::F12) {
        return;
    }
    if let Err(error) = std::fs::create_dir_all(FOLDER) {
        error!("cannot create {FOLDER}/: {error}");
        return;
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{FOLDER}/edl-{stamp}.png")));
}
