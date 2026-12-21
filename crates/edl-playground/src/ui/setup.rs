//! Left panel: planet, vehicle and entry settings.

use bevy_egui::egui::{self, Slider, Ui};
use edl_core::aero::SHIELD_CD;
use edl_core::planet::PLANETS;
use edl_core::vehicle::fleet;

use super::format::number;
use crate::mission::Setup;

pub fn show(ui: &mut Ui, setup: &mut Setup) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        ui.heading("Planet");
        planet(ui, setup);
        ui.separator();
        ui.heading("Vehicle");
        vehicle(ui, setup);
        ui.separator();
        ui.heading("Entry");
        entry(ui, setup);
    });
}

fn planet(ui: &mut Ui, setup: &mut Setup) {
    let mut index = setup.planet;
    egui::ComboBox::from_id_salt("planet").selected_text(setup.planet().name).show_ui(ui, |ui| {
        for (i, p) in PLANETS.iter().enumerate() {
            ui.selectable_value(&mut index, i, p.name);
        }
    });
    if index != setup.planet {
        setup.select_planet(index);
    }

    let p = setup.planet();
    egui::Grid::new("planet facts").num_columns(2).show(ui, |ui| {
        let mut row = |label: &str, value: String| {
            ui.label(label);
            ui.label(value);
            ui.end_row();
        };
        row("Gravity", format!("{} m/s²", p.gravity));
        row("Surface density", format!("{} kg/m³", p.surface_density));
        row("Scale height", format!("{} km", p.scale_height / 1e3));
        row("Speed of sound", format!("{} m/s", p.speed_of_sound));
        row("Entry speed", format!("{} km/s", p.entry_speed / 1e3));
        row("Entry interface", format!("{} km", p.entry_altitude / 1e3));
    });
}

fn vehicle(ui: &mut Ui, setup: &mut Setup) {
    ui.horizontal_wrapped(|ui| {
        for i in 0..setup.fleet.len() {
            let name = setup.fleet[i].name.clone();
            ui.selectable_value(&mut setup.selected, i, name);
        }
    });

    let v = &mut setup.fleet[setup.selected];
    ui.add(Slider::new(&mut v.dry_mass, 200.0..=10_000.0).text("Dry mass").suffix(" kg"));
    ui.add(Slider::new(&mut v.shield_area, 0.5..=60.0).text("Shield area").suffix(" m²"));
    ui.add(Slider::new(&mut v.canopy_area, 1.0..=1_200.0).text("Canopy area").suffix(" m²"));
    let mut thrust_kn = v.max_thrust / 1e3;
    if ui.add(Slider::new(&mut thrust_kn, 0.0..=250.0).text("Thrust").suffix(" kN")).changed() {
        v.max_thrust = thrust_kn * 1e3;
    }
    ui.add(Slider::new(&mut v.propellant, 0.0..=3_000.0).text("Propellant").suffix(" kg"));

    ui.label(format!("Total {} kg · β = {} kg/m²", number(v.total_mass()), number(v.ballistic_coefficient(SHIELD_CD))));
    if ui.button("Reset to workshop values").clicked() {
        *v = fleet()[setup.selected].clone();
    }
}

fn entry(ui: &mut Ui, setup: &mut Setup) {
    ui.add(Slider::new(&mut setup.entry_angle_deg, 0.5..=90.0).text("Entry angle").suffix("°"))
        .on_hover_text("Below the horizon at the entry interface. Too shallow and the vehicle skips out.");
    ui.add(Slider::new(&mut setup.lift_to_drag, 0.0..=0.5).text("Lift-to-drag"))
        .on_hover_text("0 is a ballistic capsule. MSL flew at about 0.24.");
    ui.add(Slider::new(&mut setup.bank_angle_deg, 0.0..=180.0).text("Bank angle").suffix("°"))
        .on_hover_text("Where the lift points: 0° is straight up, 90° sideways, 180° down.");
    if ui.button("Reset entry").clicked() {
        let defaults = Setup::default();
        setup.entry_angle_deg = setup.planet().entry_angle_deg;
        setup.lift_to_drag = defaults.lift_to_drag;
        setup.bank_angle_deg = defaults.bank_angle_deg;
    }
}
