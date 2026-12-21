//! The trajectory: flown part coloured by phase, the rest faint, and markers at events.

use bevy::prelude::*;
use edl_core::flight::{EventKind, Phase};

use crate::Step;
use crate::camera::View;
use crate::mission::Results;
use crate::playback::Playback;

pub struct TrailPlugin;

impl Plugin for TrailPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, draw_trail.in_set(Step::Draw));
    }
}

/// Keep the line cheap on long flights.
const MAX_POINTS: usize = 3_000;

pub fn phase_color(phase: Phase) -> Color {
    match phase {
        Phase::Entry => Color::srgb(1.0, 0.55, 0.25),
        Phase::Parachute => Color::srgb(0.35, 0.75, 1.0),
        Phase::FreeFall => Color::srgb(0.8, 0.8, 0.8),
        Phase::Powered => Color::srgb(0.45, 0.95, 0.45),
    }
}

pub fn event_color(kind: EventKind) -> Color {
    match kind {
        EventKind::CanopyDeploy => Color::srgb(0.35, 0.75, 1.0),
        EventKind::ShieldJettison | EventKind::BackshellSeparation => Color::srgb(0.9, 0.9, 0.9),
        EventKind::Ignition => Color::srgb(0.45, 0.95, 0.45),
        EventKind::PropellantDepleted => Color::srgb(1.0, 0.3, 0.3),
        EventKind::Touchdown => Color::srgb(1.0, 0.85, 0.3),
    }
}

fn draw_trail(results: Res<Results>, playback: Res<Playback>, view: Res<View>, mut gizmos: Gizmos) {
    let samples = &results.flight.samples;
    let stride = samples.len().div_ceil(MAX_POINTS).max(1);
    let split = samples.partition_point(|s| s.time <= playback.time);

    // Flown: one strip per run of the same phase, each ending on the next run's
    // first sample so the line stays unbroken.
    let flown = &samples[..split];
    let mut start = 0;
    while start < flown.len() {
        let phase = flown[start].phase;
        let len = flown[start..].iter().take_while(|s| s.phase == phase).count();
        let end = (start + len).min(flown.len() - 1);
        let points = flown[start..end].iter().step_by(stride).chain([&flown[end]]);
        gizmos.linestrip_2d(points.map(|s| view.to_world(s.pos)), phase_color(phase));
        start += len;
    }

    let ahead = samples[split.saturating_sub(1)..].iter().step_by(stride).chain(samples.last());
    gizmos.linestrip_2d(ahead.map(|s| view.to_world(s.pos)), Color::srgba(1.0, 1.0, 1.0, 0.15));

    let radius = 5.0 * view.meters_per_pixel as f32;
    for event in results.flight.events.iter().filter(|e| e.time <= playback.time) {
        gizmos.circle_2d(Isometry2d::from_translation(view.to_world(event.pos)), radius, event_color(event.kind));
    }
}
