//! What is being flown: the setup the user edits, and everything simulated from it.

use bevy::prelude::*;
use edl_core::checks::{Check, pick_winner, score};
use edl_core::flight::{DEFAULT_LIFT_TO_DRAG, Flight, Mission, Outcome, simulate};
use edl_core::limits::Limits;
use edl_core::planet::{PLANETS, Planet};
use edl_core::vehicle::{Vehicle, fleet};
use edl_core::workshop;

use crate::Step;

pub struct MissionPlugin;

impl Plugin for MissionPlugin {
    fn build(&self, app: &mut App) {
        let setup = Setup::default();
        app.insert_resource(Results::compute(&setup))
            .insert_resource(setup)
            .add_systems(Update, resimulate.run_if(resource_changed::<Setup>).in_set(Step::Simulate));
    }
}

/// Everything the user can change. The UI edits it; the rest of the app reacts.
#[derive(Resource, Clone, PartialEq)]
pub struct Setup {
    pub planet: usize,
    /// The team's fleet, as edited.
    pub fleet: Vec<Vehicle>,
    /// The vehicle being flown.
    pub selected: usize,
    pub entry_angle_deg: f64,
    pub lift_to_drag: f64,
    pub bank_angle_deg: f64,
}

impl Default for Setup {
    fn default() -> Self {
        let planet = 1; // Earth: every phase happens, and the Atlas lands.
        Self {
            planet,
            fleet: fleet(),
            selected: 0,
            entry_angle_deg: PLANETS[planet].entry_angle_deg,
            lift_to_drag: DEFAULT_LIFT_TO_DRAG,
            bank_angle_deg: 0.0,
        }
    }
}

impl Setup {
    pub fn planet(&self) -> &Planet {
        &PLANETS[self.planet]
    }

    pub fn vehicle(&self) -> &Vehicle {
        &self.fleet[self.selected]
    }

    /// Switch planet and take its default entry angle.
    pub fn select_planet(&mut self, index: usize) {
        self.planet = index;
        self.entry_angle_deg = PLANETS[index].entry_angle_deg;
    }

    fn mission(&self, vehicle: &Vehicle) -> Mission {
        Mission {
            entry_angle_deg: self.entry_angle_deg,
            lift_to_drag: self.lift_to_drag,
            bank_angle_deg: self.bank_angle_deg,
            ..Mission::new(*self.planet(), vehicle.clone())
        }
    }
}

/// One row of the decision sheet.
pub struct FleetRow {
    pub name: String,
    pub total_mass: f64,
    pub outcome: Outcome,
    /// Limits met, out of how many, in the full model.
    pub score: (usize, usize),
    /// The same, in the workshop model.
    pub workshop_score: (usize, usize),
}

#[derive(Resource)]
pub struct Results {
    /// The selected vehicle's flight.
    pub flight: Flight,
    pub checks: Vec<Check>,
    pub fleet: Vec<FleetRow>,
    pub winner: Option<usize>,
    pub workshop_winner: Option<usize>,
}

impl Results {
    fn compute(setup: &Setup) -> Self {
        let limits = Limits::default();
        let flights: Vec<Flight> = setup.fleet.iter().map(|v| simulate(&setup.mission(v))).collect();
        let checks: Vec<Vec<Check>> = flights.iter().map(|f| f.checks(&limits)).collect();
        let workshop_checks: Vec<Vec<Check>> =
            setup.fleet.iter().map(|v| workshop::evaluate(setup.planet(), v, &limits).checks(&limits)).collect();

        let masses = setup.fleet.iter().map(Vehicle::total_mass);
        let winner = pick_winner(masses.clone().zip(checks.iter().map(Vec::as_slice)));
        let workshop_winner = pick_winner(masses.zip(workshop_checks.iter().map(Vec::as_slice)));

        let rows = setup
            .fleet
            .iter()
            .zip(&flights)
            .zip(checks.iter().zip(&workshop_checks))
            .map(|((vehicle, flight), (full, ws))| FleetRow {
                name: vehicle.name.clone(),
                total_mass: vehicle.total_mass(),
                outcome: flight.outcome,
                score: score(full),
                workshop_score: score(ws),
            })
            .collect();

        let selected = setup.selected;
        Self {
            flight: flights.into_iter().nth(selected).expect("selected vehicle exists"),
            checks: checks.into_iter().nth(selected).expect("selected vehicle exists"),
            fleet: rows,
            winner,
            workshop_winner,
        }
    }
}

fn resimulate(setup: Res<Setup>, mut results: ResMut<Results>) {
    *results = Results::compute(&setup);
}
