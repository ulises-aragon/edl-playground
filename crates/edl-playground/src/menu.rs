//! Main menu cinematic and interface.
use bevy::prelude::*;
use bevy_egui::egui::{Align2, Area, Button, Color32, Frame, LayerId, RichText, Ui, UiBuilder};
use bevy_egui::input::egui_wants_any_keyboard_input;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass};

use crate::camera::{ScreenArea, View, ViewMode};
use crate::mission::Results;
use crate::playback::Playback;
use crate::{AppState, Step};

pub struct MainMenuPlugin;

impl Plugin for MainMenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(EguiPrimaryContextPass, draw_menu.run_if(in_state(AppState::MainMenu)))
            .add_systems(OnEnter(AppState::MainMenu), menu_cinematic_enter)
            .add_systems(OnExit(AppState::MainMenu), menu_cinematic_leave)
            .add_systems(
                Update,
                (
                    menu_cinematic_loop.run_if(in_state(AppState::MainMenu)).after(Step::Playback),
                    back_to_menu.run_if(not(egui_wants_any_keyboard_input)).run_if(in_state(AppState::Simulation)),
                ),
            );
    }
}

fn back_to_menu(keys: Res<ButtonInput<KeyCode>>, mut nex_state: ResMut<NextState<AppState>>) {
    if keys.pressed(KeyCode::Escape) {
        nex_state.set(AppState::MainMenu);
    }
}

fn draw_menu(
    mut contexts: EguiContexts,
    mut next_state: ResMut<NextState<AppState>>,
    mut message_writer: MessageWriter<AppExit>,
    mut screen_area: ResMut<ScreenArea>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let viewport = ctx.viewport_rect();
    let root = Ui::new(ctx.clone(), "root".into(), UiBuilder::new().layer_id(LayerId::background()).max_rect(viewport));

    screen_area.set_if_neq(ScreenArea {
        min: Vec2::new(viewport.min.x, viewport.min.y),
        size: Vec2::new(viewport.width(), viewport.height()),
    });
    Area::new("main menu".into())
        .anchor(Align2::CENTER_BOTTOM, [0.0, -40.0])
        .show(&root, |ui| {
            Frame::new()
                .fill(Color32::from_black_alpha(220))
                .corner_radius(12)
                .inner_margin(28)
                .show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(50.0);
                        ui.heading(RichText::new("EDL Playground").size(44.0).strong());
                        ui.add_space(10.0);
                        ui.label("Where can you land?");
                        ui.add_space(20.0);
                        ui.vertical_centered(|ui| {
                            ui.add_space(10.0);
                            let start = ui.add_sized([ui.available_width(), 40.0], Button::new("Go to simulation").fill(Color32::from_rgb(94, 127, 166)));
                            if start.clicked() {
                                next_state.set(AppState::Simulation);
                            };
                            ui.add_space(5.0);
                            let exit = ui.add_sized([ui.available_width(), 40.0], Button::new("Exit to desktop"));

                            if exit.clicked() {
                                message_writer.write(AppExit::Success);
                            }
                            ui.add_space(10.0);
                        });
                        ui.add_space(20.0);
                        ui.weak("An interactive 2D simulation of planetary entry, descent and landing (EDL), built in Rust with Bevy and egui.");
                    });
                });
        });
    Ok(())
}

fn menu_cinematic_loop(results: Res<Results>, mut playback: ResMut<Playback>) {
    if playback.time >= results.flight.duration() {
        playback.time = 0.0;
        playback.playing = true;
    }
}

fn menu_cinematic_enter(mut view: ResMut<View>, mut playback: ResMut<Playback>) {
    view.reset_offset();
    view.mode = ViewMode::Overview;
    playback.time = 0.0;
    playback.playing = true;
}

fn menu_cinematic_leave(mut view: ResMut<View>, mut playback: ResMut<Playback>) {
    view.mode = ViewMode::Follow;
    *playback = Playback::default();
}
