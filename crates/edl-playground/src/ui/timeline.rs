//! Bottom panel: playback controls, event shortcuts and telemetry plots.

use crate::util::bevy_color_to_egui;
use bevy::state::state::NextState;
use bevy_egui::egui::{self, Button, Color32, Rect, Response, Sense, Stroke, Ui, WidgetText, lerp, pos2, vec2};
use edl_core::flight::Sample;
use edl_core::limits::Limits;
use egui_plot::{HLine, Legend, Line, Plot, PlotPoints, Points, VLine};

use super::format::clock;
use crate::camera::{View, ViewMode};
use crate::mission::Results;
use crate::playback::{Now, Playback, SPEEDS};
use crate::{AppState, scene};

/// How much event jumps anticipate the actual event. (timeline points, event buttons)
const EVENT_ANTICIPATION: f64 = 3.0;

/// Plot at most this many points per series.
const MAX_POINTS: usize = 4_000;

/// Zoom delta applied by zoom buttons.
const ZOOM_BUTTONS_DELTA: f64 = 1.0;

/// Custom timeline slider for drawing events on it.
struct TimelineSlider<'a> {
    value: &'a mut f64,
    range: std::ops::RangeInclusive<f64>,
    events: Vec<(f32, &'a str, Color32)>,
}

impl<'a> egui::Widget for TimelineSlider<'a> {
    fn ui(self, ui: &mut Ui) -> Response {
        const CIRCLE_RADIUS: f32 = 8.0;

        let visuals = ui.style().visuals.widgets.inactive;
        let default_gray = visuals.bg_fill;

        let width = ui.available_width() - 20.0;
        let desired_size = vec2(width, CIRCLE_RADIUS * 2.0);
        let (slider_rect, slider_response) = ui.allocate_exact_size(desired_size, Sense::click_and_drag());
        let painter = ui.ctx().layer_painter(slider_response.layer_id);
        let slider_track = Rect::from_center_size(slider_rect.center(), vec2(width, CIRCLE_RADIUS));
        let shrunken_slider_track = slider_track.shrink(CIRCLE_RADIUS);
        painter.rect_filled(slider_track, 4.0, default_gray);

        let center = slider_rect.center();

        for (i, (t, label, color)) in self.events.iter().enumerate() {
            let x = lerp(shrunken_slider_track.left()..=shrunken_slider_track.right(), *t);
            let event_point_center = pos2(x, center.y);
            let event_point_rect = Rect::from_center_size(event_point_center, vec2(CIRCLE_RADIUS*2.0, CIRCLE_RADIUS*2.0));
            let click_response = ui.interact(event_point_rect, ui.id().with(("event_click_", i)), Sense::click());

            painter.circle(event_point_center, CIRCLE_RADIUS, *color, Stroke::new(1.0, Color32::GRAY));

            if click_response.on_hover_text(*label).clicked() {
                *self.value = lerp(*self.range.start()..=*self.range.end(), *t as f64);
            }
        }

        let t = ((*self.value - *self.range.start()) / (*self.range.end() - *self.range.start())) as f32;
        let handle_x = lerp(shrunken_slider_track.left()..=shrunken_slider_track.right(), t);
        let handle_pos = pos2(handle_x, center.y);
        let handle_stroke =
            if slider_response.hovered() { Stroke::new(1.5, Color32::WHITE) } else { Stroke::new(1.0, Color32::GRAY) };
        painter.circle(handle_pos, 8.0, default_gray, handle_stroke);

        if slider_response.dragged() || slider_response.clicked() {
            let mouse_pos = ui.input(|i| {
                if let Some(hover_pos) = i.pointer.hover_pos() {
                    return hover_pos;
                };
                handle_pos
            });

            let mouse_clamped = mouse_pos.x.clamp(shrunken_slider_track.left(), shrunken_slider_track.right());
            let t = ((mouse_clamped - shrunken_slider_track.left()) / shrunken_slider_track.width()).clamp(0.0, 1.0);
            *self.value = lerp(*self.range.start()..=*self.range.end(), t as f64);
        }

        slider_response
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum PlotKind {
    #[default]
    Trajectory,
    Altitude,
    Deceleration,
    DynamicPressure,
    HeatFlux,
    CanopyLoad,
    Engine,
}

impl PlotKind {
    const ALL: [PlotKind; 7] = [
        PlotKind::Trajectory,
        PlotKind::Altitude,
        PlotKind::Deceleration,
        PlotKind::DynamicPressure,
        PlotKind::HeatFlux,
        PlotKind::CanopyLoad,
        PlotKind::Engine,
    ];

    fn label(self) -> &'static str {
        match self {
            PlotKind::Trajectory => "Altitude vs speed",
            PlotKind::Altitude => "Altitude",
            PlotKind::Deceleration => "Deceleration",
            PlotKind::DynamicPressure => "Dynamic pressure",
            PlotKind::HeatFlux => "Heat flux",
            PlotKind::CanopyLoad => "Canopy load",
            PlotKind::Engine => "Engine",
        }
    }
}

/// A named line: how to read its value from a sample.
type Series = (&'static str, fn(&Sample) -> f64);

/// What to draw for one plot: the x axis, the y series and an optional limit line.
struct Spec {
    x_label: &'static str,
    x: fn(&Sample) -> f64,
    y_label: &'static str,
    series: Vec<Series>,
    limit: Option<f64>,
}

impl Spec {
    fn of(kind: PlotKind, limits: &Limits) -> Self {
        let over_time = |y_label, series, limit| Spec { x_label: "time [s]", x: |s| s.time, y_label, series, limit };
        match kind {
            PlotKind::Trajectory => Spec {
                x_label: "speed [km/s]",
                x: |s| s.speed / 1e3,
                y_label: "altitude [km]",
                series: vec![("altitude", |s| s.altitude / 1e3)],
                limit: None,
            },
            PlotKind::Altitude => over_time("altitude [km]", vec![("altitude", |s| s.altitude / 1e3)], None),
            PlotKind::Deceleration => over_time("load [g]", vec![("load", |s| s.g_load)], Some(limits.max_g_load)),
            PlotKind::DynamicPressure => over_time(
                "pressure [kPa]",
                vec![("dynamic pressure", |s| s.dynamic_pressure / 1e3)],
                Some(limits.max_dynamic_pressure / 1e3),
            ),
            PlotKind::HeatFlux => {
                over_time("heat flux [W/cm²]", vec![("stagnation point", |s| s.heat_flux / 1e4)], None)
            }
            PlotKind::CanopyLoad => {
                over_time("load [kN]", vec![("canopy", |s| s.canopy_load / 1e3)], Some(limits.max_canopy_load / 1e3))
            }
            PlotKind::Engine => over_time(
                "[%]",
                vec![("throttle", |s| 100.0 * s.throttle), ("propellant [kg]", |s| s.propellant)],
                None,
            ),
        }
    }
}

pub fn show(
    ui: &mut Ui,
    results: &Results,
    now: &Now,
    playback: &mut Playback,
    view: &mut View,
    plot: &mut PlotKind,
    next_state: &mut NextState<AppState>,
) {
    controls(ui, results, playback, view, next_state);
    events(ui, results, playback);
    ui.horizontal_wrapped(|ui| {
        for kind in PlotKind::ALL {
            ui.selectable_value(plot, kind, kind.label());
        }
    });
    chart(ui, results, now, *plot);
}

fn controls(
    ui: &mut Ui,
    results: &Results,
    playback: &mut Playback,
    view: &mut View,
    next_state: &mut NextState<AppState>,
) {
    let duration = results.flight.duration();
    ui.horizontal(|ui| {
        if ui.button("Exit simulation").on_hover_text("Back to menu").clicked() {
            next_state.set(AppState::MainMenu);
        }
        if ui.button("⏮").on_hover_text("Back to the entry interface").clicked() {
            playback.time = 0.0;
            playback.playing = true;
        }
        let toggle = if playback.playing { "⏸" } else { "▶" };
        if ui.button(toggle).on_hover_text("Play / pause (space)").clicked() {
            if playback.time >= duration {
                playback.time = 0.0;
            }
            playback.playing = !playback.playing;
        }
        for speed in SPEEDS {
            ui.selectable_value(&mut playback.speed, speed, format!("{speed}×"));
        }
        ui.separator();
        ui.selectable_value(&mut view.mode, ViewMode::Follow, "Follow");
        ui.selectable_value(&mut view.mode, ViewMode::Overview, "Overview");
        if ui.button("Reset camera").on_hover_text("Mouse wheel zooms").clicked() {
            view.reset_offset();
            view.set_zoom(1.0);
        }
        if ui.button("+").on_hover_text("Increase view zoom").clicked() {
            view.zoom_by(ZOOM_BUTTONS_DELTA);
        }
        if ui.button("-").on_hover_text("Decrease view zoom").clicked() {
            view.zoom_by(-ZOOM_BUTTONS_DELTA);
        }
        ui.separator();
        ui.label(format!("{} / {}", clock(playback.time), clock(duration)));
    });

    ui.spacing_mut().slider_width = ui.available_width() - 20.0;
    ui.add(TimelineSlider {
        value: &mut playback.time,
        range: 0.0..=duration,
        events: results
            .flight
            .events
            .iter()
            .map(|e| (((e.time - EVENT_ANTICIPATION).max(0.0) / duration) as f32, e.kind.label(), bevy_color_to_egui(scene::event_color(e.kind))))
            .collect(),
    });
}

fn events(ui: &mut Ui, results: &Results, playback: &mut Playback) {
    ui.horizontal_wrapped(|ui| {
        for event in &results.flight.events {
            let text = format!("{} {}", event.kind.label(), clock(event.time));
            let button = Button::new(WidgetText::from(text).color(Color32::DARK_GRAY))
                .small()
                .fill(bevy_color_to_egui(scene::event_color(event.kind)));
            if ui.add(button).on_hover_text("Jump a few seconds before this").clicked() {
                playback.time = (event.time - EVENT_ANTICIPATION).max(0.0);
                playback.playing = true;
            }
        }
    });
}

fn chart(ui: &mut Ui, results: &Results, now: &Now, kind: PlotKind) {
    let spec = Spec::of(kind, &Limits::default());
    let samples = &results.flight.samples;
    let stride = samples.len().div_ceil(MAX_POINTS).max(1);
    let points = |y: fn(&Sample) -> f64| -> PlotPoints<'static> {
        samples.iter().step_by(stride).chain(samples.last()).map(|s| [(spec.x)(s), y(s)]).collect()
    };

    Plot::new(kind.label()).legend(Legend::default()).x_axis_label(spec.x_label).y_axis_label(spec.y_label).show(
        ui,
        |plot| {
            for (name, y) in &spec.series {
                plot.line(Line::new(*name, points(*y)));
            }
            if let Some(limit) = spec.limit {
                plot.hline(HLine::new("limit", limit).color(Color32::from_rgb(235, 95, 90)));
            }
            if kind == PlotKind::Trajectory {
                let here = vec![[(spec.x)(now), (spec.series[0].1)(now)]];
                plot.points(Points::new("now", here).radius(5.0).color(Color32::GOLD));
            } else {
                plot.vline(VLine::new("now", now.time).color(Color32::GOLD));
            }
        },
    );
}
