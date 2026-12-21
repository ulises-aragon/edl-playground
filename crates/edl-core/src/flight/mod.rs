//! The full landing simulation.
//!
//! [`simulate`] flies a [`Mission`] from the entry interface to the ground and
//! returns a [`Flight`]: a time series of [`Sample`]s, the [`Event`]s along the
//! way, and a [`Summary`] that the checks are built from.

mod dynamics;
mod guidance;
mod sim;

use glam::DVec2;

use crate::checks::{Bound, Check};
use crate::limits::Limits;
use crate::planet::Planet;
use crate::vehicle::Vehicle;

pub use guidance::DescentGuidance;
pub use sim::simulate;

/// Lift-to-drag ratio of an MSL-like capsule flying with an offset centre of mass.
pub const DEFAULT_LIFT_TO_DRAG: f64 = 0.24;

#[derive(Clone, Debug, PartialEq)]
pub struct Mission {
    pub planet: Planet,
    pub vehicle: Vehicle,
    /// Flight-path angle below the horizon at the entry interface [deg].
    pub entry_angle_deg: f64,
    pub lift_to_drag: f64,
    /// Bank angle held during entry [deg]: 0 is full lift up, 180 full lift down.
    pub bank_angle_deg: f64,
    pub limits: Limits,
}

impl Mission {
    pub fn new(planet: Planet, vehicle: Vehicle) -> Self {
        Self {
            entry_angle_deg: planet.entry_angle_deg,
            planet,
            vehicle,
            lift_to_drag: DEFAULT_LIFT_TO_DRAG,
            bank_angle_deg: 0.0,
            limits: Limits::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Flying on the heat shield.
    Entry,
    /// Hanging under the canopy.
    Parachute,
    /// The lander has left the backshell and falls with engines off.
    FreeFall,
    /// Engines lit (or run dry).
    Powered,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Entry => "Entry",
            Phase::Parachute => "Parachute",
            Phase::FreeFall => "Free fall",
            Phase::Powered => "Powered descent",
        }
    }

    /// Still inside the aeroshell (heat shield and/or backshell).
    pub fn in_aeroshell(self) -> bool {
        matches!(self, Phase::Entry | Phase::Parachute)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    CanopyDeploy,
    ShieldJettison,
    BackshellSeparation,
    Ignition,
    PropellantDepleted,
    Touchdown,
}

impl EventKind {
    pub fn label(self) -> &'static str {
        match self {
            EventKind::CanopyDeploy => "Canopy deploy",
            EventKind::ShieldJettison => "Heat shield jettison",
            EventKind::BackshellSeparation => "Backshell separation",
            EventKind::Ignition => "Engine ignition",
            EventKind::PropellantDepleted => "Propellant depleted",
            EventKind::Touchdown => "Touchdown",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub time: f64,
    pub kind: EventKind,
    /// Where it happened, for drawing debris and markers.
    pub pos: DVec2,
    pub vel: DVec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Landed {
        speed: f64,
    },
    Crashed {
        speed: f64,
    },
    /// Lifted back out of the atmosphere.
    SkippedOut,
    /// Still airborne when the simulation gave up.
    TimedOut,
}

impl Outcome {
    pub fn label(self) -> String {
        match self {
            Outcome::Landed { speed } => format!("Landed at {speed:.2} m/s"),
            Outcome::Crashed { speed } => format!("Crashed at {speed:.0} m/s"),
            Outcome::SkippedOut => "Skipped out of the atmosphere".into(),
            Outcome::TimedOut => "Still descending after 8 h".into(),
        }
    }
}

/// The vehicle at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub time: f64,
    pub pos: DVec2,
    pub vel: DVec2,
    pub phase: Phase,
    pub shield_attached: bool,
    pub altitude: f64,
    /// Distance flown over the ground since the entry interface [m].
    pub downrange: f64,
    pub speed: f64,
    pub mach: f64,
    pub density: f64,
    /// [Pa]
    pub dynamic_pressure: f64,
    /// Non-gravitational acceleration [g].
    pub g_load: f64,
    /// Stagnation-point heat flux [W/m²].
    pub heat_flux: f64,
    /// [N]
    pub canopy_load: f64,
    /// Canopy area relative to fully open; above 1 while overinflating, 0 when stowed or gone.
    pub canopy_inflation: f64,
    pub mass: f64,
    pub propellant: f64,
    /// Share of full thrust, 0 to 1.
    pub throttle: f64,
    /// Direction the engines push.
    pub thrust_dir: DVec2,
}

impl Sample {
    /// Blend towards `next` by `f` (0 to 1). Discrete fields come from `self`.
    pub fn lerp(&self, next: &Sample, f: f64) -> Sample {
        let mix = |a: f64, b: f64| a + (b - a) * f;
        Sample {
            time: mix(self.time, next.time),
            pos: self.pos.lerp(next.pos, f),
            vel: self.vel.lerp(next.vel, f),
            altitude: mix(self.altitude, next.altitude),
            downrange: mix(self.downrange, next.downrange),
            speed: mix(self.speed, next.speed),
            mach: mix(self.mach, next.mach),
            density: mix(self.density, next.density),
            dynamic_pressure: mix(self.dynamic_pressure, next.dynamic_pressure),
            g_load: mix(self.g_load, next.g_load),
            heat_flux: mix(self.heat_flux, next.heat_flux),
            canopy_load: mix(self.canopy_load, next.canopy_load),
            canopy_inflation: mix(self.canopy_inflation, next.canopy_inflation),
            mass: mix(self.mass, next.mass),
            propellant: mix(self.propellant, next.propellant),
            throttle: mix(self.throttle, next.throttle),
            thrust_dir: self.thrust_dir.lerp(next.thrust_dir, f).normalize_or(self.thrust_dir),
            ..*self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub peak_g_load: f64,
    /// [Pa]
    pub peak_dynamic_pressure: f64,
    /// [W/m²]
    pub peak_heat_flux: f64,
    /// Heat absorbed per unit area of the stagnation point [J/m²].
    pub heat_load: f64,
    pub deploy: Option<Deployment>,
    /// [N]
    pub peak_canopy_load: Option<f64>,
    /// Time from canopy deploy to backshell separation [s].
    pub canopy_time: Option<f64>,
    /// Thrust-to-weight ratio when the engines lit.
    pub ignition_thrust_to_weight: Option<f64>,
    pub propellant_left: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deployment {
    pub time: f64,
    pub altitude: f64,
    pub speed: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub samples: Vec<Sample>,
    pub events: Vec<Event>,
    pub outcome: Outcome,
    pub summary: Summary,
    pub initial_mass: f64,
    pub initial_propellant: f64,
}

impl Flight {
    pub fn duration(&self) -> f64 {
        self.samples.last().map_or(0.0, |s| s.time)
    }

    /// The vehicle at time `t`, interpolated between recorded samples.
    pub fn sample_at(&self, t: f64) -> Sample {
        let i = self.samples.partition_point(|s| s.time <= t);
        match (i.checked_sub(1).map(|j| &self.samples[j]), self.samples.get(i)) {
            (Some(a), Some(b)) => a.lerp(b, (t - a.time) / (b.time - a.time)),
            (Some(a), None) => *a,
            (None, Some(b)) => *b,
            (None, None) => panic!("a flight always has samples"),
        }
    }

    pub fn checks(&self, limits: &Limits) -> Vec<Check> {
        let s = &self.summary;
        let touchdown = match self.outcome {
            Outcome::Landed { speed } | Outcome::Crashed { speed } => Some(speed),
            _ => None,
        };
        let reserve = touchdown.map(|_| 100.0 * s.propellant_left / self.initial_propellant.max(1e-9));
        vec![
            Check::limit("Peak load", "g", Some(s.peak_g_load), Bound::AtMost(limits.max_g_load)),
            Check::limit(
                "Dynamic pressure",
                "kPa",
                Some(s.peak_dynamic_pressure / 1e3),
                Bound::AtMost(limits.max_dynamic_pressure / 1e3),
            ),
            Check::info("Peak heat flux", "W/cm²", Some(s.peak_heat_flux / 1e4)),
            Check::limit(
                "Canopy altitude",
                "km",
                s.deploy.map(|d| d.altitude / 1e3),
                Bound::AtLeast(limits.separation_altitude / 1e3),
            ),
            Check::limit(
                "Canopy load",
                "kN",
                s.peak_canopy_load.map(|f| f / 1e3),
                Bound::AtMost(limits.max_canopy_load / 1e3),
            ),
            Check::limit(
                "Descent time",
                "min",
                s.canopy_time.map(|t| t / 60.0),
                Bound::AtMost(limits.max_descent_time / 60.0),
            ),
            Check::limit("Thrust-to-weight", "", s.ignition_thrust_to_weight, Bound::AtLeast(1.0)),
            Check::limit("Touchdown speed", "m/s", touchdown, Bound::AtMost(limits.max_touchdown_speed)),
            Check::limit("Propellant reserve", "%", reserve, Bound::AtLeast(100.0 * limits.min_propellant_reserve)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aero;
    use crate::planet::{EARTH, MARS, TITAN};
    use crate::vehicle::fleet;

    fn fly(planet: Planet, vehicle: usize) -> (Mission, Flight) {
        let mission = Mission::new(planet, fleet()[vehicle].clone());
        let flight = simulate(&mission);
        (mission, flight)
    }

    #[test]
    fn atlas_lands_softly_on_earth() {
        let (mission, flight) = fly(EARTH, 0);
        assert!(matches!(flight.outcome, Outcome::Landed { speed } if speed < 1.0), "{:?}", flight.outcome);
        let kinds: Vec<_> = flight.events.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                EventKind::CanopyDeploy,
                EventKind::ShieldJettison,
                EventKind::BackshellSeparation,
                EventKind::Ignition,
                EventKind::Touchdown,
            ]
        );
        let checks = flight.checks(&mission.limits);
        assert!(checks.iter().all(|c| c.passed() != Some(false)), "{checks:#?}");
    }

    #[test]
    fn canopy_settles_at_terminal_speed() {
        let (mission, flight) = fly(TITAN, 1);
        let s = flight.samples.iter().rev().find(|s| s.phase == Phase::Parachute).unwrap();
        let v = &mission.vehicle;
        let drag_area = aero::canopy_cd(s.mach) * v.canopy_area + aero::capsule_cd(s.mach) * v.shield_area;
        let g = mission.planet.gravity_at(s.altitude);
        let terminal = (2.0 * s.mass * g / (s.density * drag_area)).sqrt();
        assert!((s.speed - terminal).abs() / terminal < 0.01, "speed {} vs terminal {terminal}", s.speed);
    }

    #[test]
    fn shallow_entry_skips_out() {
        let mission = Mission { entry_angle_deg: 2.0, ..Mission::new(MARS, fleet()[0].clone()) };
        assert_eq!(simulate(&mission).outcome, Outcome::SkippedOut);
    }

    #[test]
    fn samples_interpolate_in_order() {
        let (_, flight) = fly(EARTH, 0);
        assert!(flight.samples.windows(2).all(|w| w[0].time < w[1].time));
        let (a, b) = (&flight.samples[10], &flight.samples[11]);
        let mid = flight.sample_at((a.time + b.time) / 2.0);
        assert!((mid.altitude - (a.altitude + b.altitude) / 2.0).abs() < 1e-6);
        assert_eq!(flight.sample_at(-1.0).time, 0.0);
        assert_eq!(flight.sample_at(1e9).time, flight.duration());
    }
}
