//! The clock: which instant of the flight is on screen.

use bevy::prelude::*;
use bevy_egui::input::egui_wants_any_keyboard_input;
use edl_core::flight::Sample;

use crate::mission::Results;
use crate::{AppState, Step};

pub struct PlaybackPlugin;

impl Plugin for PlaybackPlugin {
    fn build(&self, app: &mut App) {
        let first = app.world().resource::<Results>().flight.samples[0];
        app.insert_resource(Playback::default()).insert_resource(Now(first)).add_systems(
            Update,
            (
                toggle_with_space.run_if(not(egui_wants_any_keyboard_input)).run_if(in_state(AppState::Simulation)),
                advance,
                sample_now,
            )
                .chain()
                .in_set(Step::Playback),
        );
    }
}

/// Speeds offered in the UI, as multiples of real time.
pub const SPEEDS: [f64; 6] = [0.25, 1.0, 10.0, 50.0, 200.0, 1000.0];

#[derive(Resource)]
pub struct Playback {
    /// Seconds since the entry interface.
    pub time: f64,
    pub playing: bool,
    pub speed: f64,
}

impl Default for Playback {
    fn default() -> Self {
        Self { time: 0.0, playing: false, speed: 10.0 }
    }
}

/// The vehicle at the instant on screen.
#[derive(Resource, Deref)]
pub struct Now(pub Sample);

fn toggle_with_space(keys: Res<ButtonInput<KeyCode>>, mut playback: ResMut<Playback>) {
    if keys.just_pressed(KeyCode::Space) {
        playback.playing = !playback.playing;
    }
}

fn advance(time: Res<Time>, results: Res<Results>, mut playback: ResMut<Playback>) {
    let end = results.flight.duration();
    if playback.playing {
        playback.time += time.delta_secs_f64() * playback.speed;
    }
    if playback.time >= end {
        playback.time = end;
        playback.playing = false;
    }
}

fn sample_now(results: Res<Results>, playback: Res<Playback>, mut now: ResMut<Now>) {
    now.0 = results.flight.sample_at(playback.time);
}
