//! The flight sequencer: decides what the vehicle is doing at each instant,
//! steps the dynamics and records what happened.

use glam::DVec2;

use super::dynamics::{Aerodynamics, Configuration, State, rk4_step};
use super::guidance::DescentGuidance;
use super::{Deployment, Event, EventKind, Flight, Mission, Outcome, Phase, Sample, Summary};
use crate::G0;
use crate::aero;
use crate::vehicle::SPECIFIC_IMPULSE;

/// Heat shield mass, as a share of dry mass (from the workshop).
const SHIELD_SHARE: f64 = 0.06;
/// Backshell and canopy mass, as a share of dry mass (assumed).
const BACKSHELL_SHARE: f64 = 0.10;
/// Frontal area of the bare lander, as a share of the shield area (MSL: about 0.45).
const LANDER_AREA_SHARE: f64 = 0.5;
/// Seconds after canopy deploy when the heat shield drops (from the workshop).
const SHIELD_JETTISON_DELAY: f64 = 20.0;
/// Climbing this far above the entry interface counts as a skip-out [m].
const SKIP_OUT_MARGIN: f64 = 1_000.0;
/// Give up after this long [s].
const MAX_TIME: f64 = 8.0 * 3_600.0;

const MIN_STEP: f64 = 1e-3;
const MAX_STEP: f64 = 1.0;
const POWERED_MAX_STEP: f64 = 0.02;
/// Steps per drag time constant; RK4 stays stable up to about 2.8.
const STEP_PER_DRAG_TIME: f64 = 0.3;
/// Steps per canopy fill time while the canopy inflates.
const STEPS_PER_FILL: f64 = 50.0;

/// Record at most and at least this often [s].
const RECORD_MIN_GAP: f64 = 0.05;
const RECORD_MAX_GAP: f64 = 1.0;

pub fn simulate(mission: &Mission) -> Flight {
    Simulation::new(mission).run()
}

struct Simulation<'a> {
    mission: &'a Mission,
    guidance: DescentGuidance,
    time: f64,
    state: State,
    phase: Phase,
    structure_mass: f64,
    propellant: f64,
    shield_attached: bool,
    engines_lit: bool,
    fill_time: f64,
    summary: Summary,
    samples: Vec<Sample>,
    events: Vec<Event>,
    must_record: bool,
}

impl<'a> Simulation<'a> {
    fn new(mission: &'a Mission) -> Self {
        let planet = &mission.planet;
        let gamma = mission.entry_angle_deg.to_radians();
        let state = State {
            pos: DVec2::new(0.0, planet.radius + planet.entry_altitude),
            vel: planet.entry_speed * DVec2::new(gamma.cos(), -gamma.sin()),
        };
        Self {
            mission,
            guidance: DescentGuidance::default(),
            time: 0.0,
            state,
            phase: Phase::Entry,
            structure_mass: mission.vehicle.dry_mass,
            propellant: mission.vehicle.propellant,
            shield_attached: true,
            engines_lit: false,
            fill_time: 0.0,
            summary: Summary::default(),
            samples: Vec::new(),
            events: Vec::new(),
            must_record: true,
        }
    }

    fn run(mut self) -> Flight {
        loop {
            self.advance_sequence();
            let config = self.configuration();
            let aero = Aerodynamics::new(&self.mission.planet, &self.state, &config);
            let sample = self.sample(&config, &aero);
            self.track_peaks(&sample);

            let outcome = self.outcome();
            self.record(sample, outcome.is_some());
            if let Some(outcome) = outcome {
                return self.finish(outcome);
            }

            let dt = self.step_size(&config, &aero);
            self.state = rk4_step(&self.mission.planet, &self.state, &config, dt);
            self.burn(config.thrust.length(), dt);
            self.summary.heat_load += sample.heat_flux * dt;
            self.time += dt;
        }
    }

    fn mass(&self) -> f64 {
        self.structure_mass + self.propellant
    }

    fn altitude(&self) -> f64 {
        self.state.altitude(&self.mission.planet)
    }

    fn local_gravity(&self) -> f64 {
        self.mission.planet.gravity_at(self.altitude())
    }

    /// Velocity in local components: `x` downrange, `y` up.
    fn local_velocity(&self) -> DVec2 {
        DVec2::new(self.state.vel.dot(self.state.downrange()), self.state.vel.dot(self.state.up()))
    }

    fn event(&mut self, kind: EventKind) {
        self.events.push(Event { time: self.time, kind, pos: self.state.pos, vel: self.state.vel });
        self.must_record = true;
    }

    /// Stage the vehicle: canopy, jettisons, separation and ignition.
    fn advance_sequence(&mut self) {
        let limits = &self.mission.limits;
        let vehicle = &self.mission.vehicle;
        let altitude = self.altitude();
        let speed = self.state.vel.length();

        match self.phase {
            Phase::Entry
                if speed / self.mission.planet.speed_of_sound <= limits.deploy_mach
                    && altitude > limits.separation_altitude =>
            {
                self.summary.deploy = Some(Deployment { time: self.time, altitude, speed });
                self.fill_time = aero::canopy_fill_time(vehicle.canopy_diameter(), speed);
                self.phase = Phase::Parachute;
                self.event(EventKind::CanopyDeploy);
            }
            Phase::Parachute
                if self.shield_attached
                    && self.summary.deploy.is_some_and(|d| self.time >= d.time + SHIELD_JETTISON_DELAY) =>
            {
                self.jettison_shield();
            }
            _ => {}
        }

        if self.phase.in_aeroshell() && altitude <= self.mission.limits.separation_altitude {
            if self.shield_attached {
                self.jettison_shield();
            }
            self.structure_mass -= BACKSHELL_SHARE * self.mission.vehicle.dry_mass;
            self.summary.canopy_time = self.summary.deploy.map(|d| self.time - d.time);
            self.phase = Phase::FreeFall;
            self.event(EventKind::BackshellSeparation);
        }

        if self.phase == Phase::FreeFall {
            let gravity = self.local_gravity();
            let max_accel = self.mission.vehicle.max_thrust / self.mass();
            if self.guidance.should_ignite(self.altitude(), self.local_velocity(), gravity, max_accel) {
                self.engines_lit = true;
                self.summary.ignition_thrust_to_weight = Some(max_accel / gravity);
                self.phase = Phase::Powered;
                self.event(EventKind::Ignition);
            }
        }

        if self.engines_lit && self.propellant <= 0.0 {
            self.engines_lit = false;
            self.event(EventKind::PropellantDepleted);
        }
    }

    fn jettison_shield(&mut self) {
        self.shield_attached = false;
        self.structure_mass -= SHIELD_SHARE * self.mission.vehicle.dry_mass;
        self.event(EventKind::ShieldJettison);
    }

    fn configuration(&self) -> Configuration {
        let vehicle = &self.mission.vehicle;
        let mass = self.mass();
        let canopy_area = match (self.phase, self.summary.deploy) {
            (Phase::Parachute, Some(d)) => {
                vehicle.canopy_area * aero::canopy_inflation((self.time - d.time) / self.fill_time)
            }
            _ => 0.0,
        };
        let mut config = Configuration {
            mass,
            body_area: if self.phase.in_aeroshell() {
                vehicle.shield_area
            } else {
                vehicle.shield_area * LANDER_AREA_SHARE
            },
            canopy_area,
            lift_to_drag: if self.phase == Phase::Entry { self.mission.lift_to_drag } else { 0.0 },
            bank_angle: self.mission.bank_angle_deg.to_radians(),
            thrust: DVec2::ZERO,
        };
        if self.engines_lit {
            let accel = DescentGuidance::allocate(self.thrust_command(&config), vehicle.max_thrust / mass);
            config.thrust = mass * (accel.x * self.state.downrange() + accel.y * self.state.up());
        }
        config
    }

    /// Thrust acceleration the guidance wants, in local components, before engine limits.
    fn thrust_command(&self, config: &Configuration) -> DVec2 {
        let aero = Aerodynamics::new(&self.mission.planet, &self.state, config).force() / config.mass;
        let aero_local = DVec2::new(aero.dot(self.state.downrange()), aero.dot(self.state.up()));
        self.guidance.command(self.altitude(), self.local_velocity(), self.local_gravity(), aero_local)
    }

    fn burn(&mut self, thrust: f64, dt: f64) {
        let flow = thrust / (SPECIFIC_IMPULSE * G0);
        self.propellant = (self.propellant - flow * dt).max(0.0);
    }

    fn sample(&self, config: &Configuration, aero: &Aerodynamics) -> Sample {
        let planet = &self.mission.planet;
        let vehicle = &self.mission.vehicle;
        let speed = self.state.vel.length();
        let thrust = config.thrust.length();
        Sample {
            time: self.time,
            pos: self.state.pos,
            vel: self.state.vel,
            phase: self.phase,
            shield_attached: self.shield_attached,
            altitude: self.altitude().max(0.0),
            downrange: planet.radius * self.state.pos.x.atan2(self.state.pos.y),
            speed,
            mach: aero.mach,
            density: aero.density,
            dynamic_pressure: aero.dynamic_pressure,
            g_load: (aero.force() + config.thrust).length() / (config.mass * G0),
            heat_flux: aero::heat_flux(
                planet.heating_coefficient,
                aero.density,
                speed,
                aero::nose_radius(vehicle.shield_diameter()),
            ),
            canopy_load: aero.canopy_drag.length(),
            canopy_inflation: config.canopy_area / vehicle.canopy_area,
            mass: config.mass,
            propellant: self.propellant,
            throttle: thrust / vehicle.max_thrust,
            thrust_dir: if thrust > 0.0 { config.thrust / thrust } else { self.state.up() },
        }
    }

    fn track_peaks(&mut self, s: &Sample) {
        let summary = &mut self.summary;
        summary.peak_g_load = summary.peak_g_load.max(s.g_load);
        summary.peak_dynamic_pressure = summary.peak_dynamic_pressure.max(s.dynamic_pressure);
        summary.peak_heat_flux = summary.peak_heat_flux.max(s.heat_flux);
        if s.phase == Phase::Parachute {
            summary.peak_canopy_load = Some(summary.peak_canopy_load.unwrap_or(0.0).max(s.canopy_load));
        }
    }

    /// Keep a sample when something visible changed, without flooding long, steady descents.
    fn record(&mut self, sample: Sample, force: bool) {
        let keep = match self.samples.last() {
            None => true,
            Some(last) => {
                let gap = sample.time - last.time;
                let changed = (sample.speed - last.speed).abs() > 0.5
                    || (sample.altitude - last.altitude).abs() > 0.002 * sample.altitude + 0.5
                    || (sample.canopy_inflation - last.canopy_inflation).abs() > 0.02;
                force || self.must_record || gap >= RECORD_MAX_GAP || (gap >= RECORD_MIN_GAP && changed)
            }
        };
        if keep {
            self.samples.push(sample);
            self.must_record = false;
        }
    }

    fn outcome(&mut self) -> Option<Outcome> {
        let altitude = self.altitude();
        if altitude <= 0.0 {
            let speed = self.state.vel.length();
            self.event(EventKind::Touchdown);
            return Some(if speed <= self.mission.limits.max_touchdown_speed {
                Outcome::Landed { speed }
            } else {
                Outcome::Crashed { speed }
            });
        }
        let climbing = self.state.vel.dot(self.state.up()) > 0.0;
        if self.phase == Phase::Entry && climbing && altitude > self.mission.planet.entry_altitude + SKIP_OUT_MARGIN {
            return Some(Outcome::SkippedOut);
        }
        (self.time > MAX_TIME).then_some(Outcome::TimedOut)
    }

    fn step_size(&self, config: &Configuration, aero: &Aerodynamics) -> f64 {
        let speed = self.state.vel.length().max(1e-3);
        // Drag relaxes speed with time constant m·v / (2·D).
        let drag = aero.body_drag.length() + aero.canopy_drag.length();
        let drag_time = config.mass * speed / (2.0 * drag).max(1e-12);
        let mut dt = (STEP_PER_DRAG_TIME * drag_time).clamp(MIN_STEP, MAX_STEP);

        if let (Phase::Parachute, Some(d)) = (self.phase, self.summary.deploy)
            && self.time - d.time < 2.0 * self.fill_time
        {
            dt = dt.min(self.fill_time / STEPS_PER_FILL);
        }
        if matches!(self.phase, Phase::FreeFall | Phase::Powered) {
            dt = dt.min(POWERED_MAX_STEP);
        }

        // Slow down near the altitude where the next thing happens, so it happens on time.
        let sink_rate = -self.state.vel.dot(self.state.up());
        let gate = if self.phase.in_aeroshell() { self.mission.limits.separation_altitude } else { 0.0 };
        let height = self.altitude() - gate;
        if sink_rate > 0.0 && height > 0.0 {
            dt = dt.min((0.5 * height / sink_rate).max(MIN_STEP));
        }
        dt
    }

    fn finish(mut self, outcome: Outcome) -> Flight {
        self.summary.propellant_left = self.propellant;
        Flight {
            samples: self.samples,
            events: self.events,
            outcome,
            summary: self.summary,
            initial_mass: self.mission.vehicle.total_mass(),
            initial_propellant: self.mission.vehicle.propellant,
        }
    }
}
