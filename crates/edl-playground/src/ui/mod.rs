//! The panels around the scene: setup (left), status (right), timeline and plots (bottom).

mod format;
mod indicators;
mod setup;
mod status;
mod timeline;

use bevy::prelude::*;
use bevy_egui::egui::{self, LayerId, Ui, UiBuilder};
use bevy_egui::{EguiContexts, EguiPrimaryContextPass};

use crate::AppState;
use crate::camera::{ScreenArea, View};
use crate::mission::{Results, Setup};
use crate::playback::{Now, Playback};

pub use timeline::PlotKind;

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(EguiPrimaryContextPass, draw.run_if(in_state(AppState::Simulation)));
    }
}

#[allow(clippy::too_many_arguments)] // one system owns the layout; each panel gets only what it needs
fn draw(
    mut contexts: EguiContexts,
    mut setup: ResMut<Setup>,
    results: Res<Results>,
    now: Res<Now>,
    mut playback: ResMut<Playback>,
    mut view: ResMut<View>,
    mut area: ResMut<ScreenArea>,
    mut plot: Local<PlotKind>,
    mut next_state: ResMut<NextState<AppState>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut root = Ui::new(
        ctx.clone(),
        "root".into(),
        UiBuilder::new().layer_id(LayerId::background()).max_rect(ctx.viewport_rect()),
    );

    // edit copy so simulation reruns when something changes.
    let mut edited = setup.clone();

    // timeline panel
    egui::Panel::bottom("timeline")
        .resizable(true)
        .default_size(280.0)
        .show(&mut root, |ui| timeline::show(ui, &results, &now, &mut playback, &mut view, &mut plot, &mut next_state));

    // left panel
    egui::Panel::left("setup").resizable(true).default_size(290.0).show(&mut root, |ui| setup::show(ui, &mut edited));

    // status panel
    egui::Panel::right("status")
        .resizable(true)
        .default_size(340.0)
        .show(&mut root, |ui| status::show(ui, &results, &now, &mut edited));

    let free = root.available_rect_before_wrap();

    // on-screen indicators
    let painter = root.painter_at(free);
    indicators::show_tick_labels(&painter, free, &view, &area, setup.planet());
    indicators::show(&painter, free, &view);

    area.set_if_neq(ScreenArea {
        min: Vec2::new(free.min.x, free.min.y),
        size: Vec2::new(free.width(), free.height()),
    });
    setup.set_if_neq(edited);
    Ok(())
}
