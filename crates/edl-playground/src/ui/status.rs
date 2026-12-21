//! Right panel: what the vehicle is doing now, how the flight scores, and the fleet's decision sheet.

use bevy_egui::egui::{self, Color32, RichText, Ui};

use super::format::{FAIL, PASS, check_limit, check_value, clock, distance, number};
use crate::mission::{Results, Setup};
use crate::playback::Now;

pub fn show(ui: &mut Ui, results: &Results, now: &Now, setup: &mut Setup) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        live(ui, results, now);
        ui.separator();
        limits(ui, results);
        ui.separator();
        fleet(ui, results, setup);
    });
}

fn live(ui: &mut Ui, results: &Results, now: &Now) {
    let s = &now.0;
    let ended = s.time >= results.flight.duration();
    let headline = if ended { results.flight.outcome.label() } else { s.phase.label().to_owned() };
    ui.heading(format!("T+{}  {headline}", clock(s.time)));

    egui::Grid::new("live").num_columns(2).striped(true).show(ui, |ui| {
        let mut row = |label: &str, value: String| {
            ui.label(label);
            ui.monospace(value);
            ui.end_row();
        };
        row("Altitude", distance(s.altitude));
        row("Speed", format!("{} m/s  (Mach {:.1})", number(s.speed), s.mach));
        row("Deceleration", format!("{:.2} g", s.g_load));
        row("Dynamic pressure", format!("{} kPa", number(s.dynamic_pressure / 1e3)));
        row("Heat flux", format!("{} W/cm²", number(s.heat_flux / 1e4)));
        row("Canopy load", format!("{} kN", number(s.canopy_load / 1e3)));
        row("Mass", format!("{} kg", number(s.mass)));
        row("Propellant", format!("{} kg", number(s.propellant)));
        row("Throttle", format!("{:.0} %", 100.0 * s.throttle));
    });
}

fn limits(ui: &mut Ui, results: &Results) {
    ui.strong("Limits over the whole flight");
    egui::Grid::new("limits").num_columns(4).striped(true).show(ui, |ui| {
        for check in &results.checks {
            ui.label(check.label);
            ui.monospace(check_value(check));
            ui.monospace(check_limit(check));
            match check.passed() {
                Some(true) => ui.colored_label(PASS, "✔"),
                Some(false) => ui.colored_label(FAIL, "✘"),
                None => ui.label(""),
            };
            ui.end_row();
        }
    });
}

fn fleet(ui: &mut Ui, results: &Results, setup: &mut Setup) {
    ui.strong(format!("Decision sheet: {}", setup.planet().name));
    ui.small("Lightest vehicle meeting every limit wins (★). Click a vehicle to fly it.");
    egui::Grid::new("fleet").num_columns(5).striped(true).show(ui, |ui| {
        ui.label("");
        ui.label("Mass");
        ui.label("Simulation");
        ui.label("Workshop");
        ui.label("Outcome");
        ui.end_row();
        for (i, row) in results.fleet.iter().enumerate() {
            if ui.selectable_label(setup.selected == i, &row.name).clicked() {
                setup.selected = i;
            }
            ui.monospace(format!("{} kg", number(row.total_mass)));
            ui.label(score(row.score, results.winner == Some(i)));
            ui.label(score(row.workshop_score, results.workshop_winner == Some(i)));
            ui.small(row.outcome.label());
            ui.end_row();
        }
    });
}

fn score((passed, total): (usize, usize), winner: bool) -> RichText {
    let text = RichText::new(format!("{passed}/{total}{}", if winner { " ★" } else { "" })).monospace();
    match (winner, passed == total) {
        (true, _) => text.color(Color32::GOLD).strong(),
        (false, true) => text.color(PASS),
        (false, false) => text,
    }
}
