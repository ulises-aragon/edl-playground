//! Equations of motion: a point mass in the plane of flight around a round,
//! non-rotating planet, integrated with classic fourth-order Runge–Kutta.
// straight from google and existing code

use glam::DVec2;

use crate::aero;
use crate::planet::Planet;

/// Position and velocity in a planet-centred inertial frame [m, m/s].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub pos: DVec2,
    pub vel: DVec2,
}

impl State {
    pub fn altitude(&self, planet: &Planet) -> f64 {
        self.pos.length() - planet.radius
    }

    /// Local vertical, pointing away from the planet.
    pub fn up(&self) -> DVec2 {
        self.pos.normalize()
    }

    /// Local horizontal, pointing downrange (flight goes clockwise).
    pub fn downrange(&self) -> DVec2 {
        let up = self.up();
        DVec2::new(up.y, -up.x)
    }
}

/// Everything held fixed during one integration step.
#[derive(Clone, Copy, Debug)]
pub struct Configuration {
    pub mass: f64,
    /// Reference area for the body's drag and lift [m²].
    pub body_area: f64,
    /// Canopy area currently catching air, inflation included [m²].
    pub canopy_area: f64,
    /// Zero whenever the body is not flying as a lifting capsule.
    pub lift_to_drag: f64,
    /// Rotation of the lift vector about the velocity [rad]. Only the in-plane part, cos(bank), acts.
    pub bank_angle: f64,
    /// Engine force [N].
    pub thrust: DVec2,
}

/// Aerodynamic state and forces at one instant.
#[derive(Clone, Copy, Debug)]
pub struct Aerodynamics {
    pub density: f64,
    pub mach: f64,
    pub dynamic_pressure: f64,
    pub body_drag: DVec2,
    pub canopy_drag: DVec2,
    pub lift: DVec2,
}

impl Aerodynamics {
    pub fn new(planet: &Planet, state: &State, config: &Configuration) -> Self {
        let density = planet.density(state.altitude(planet));
        let speed = state.vel.length();
        let mach = speed / planet.speed_of_sound;
        let q = 0.5 * density * speed * speed;
        let backwards = if speed > 0.0 { -state.vel / speed } else { DVec2::ZERO };

        let body_drag = q * aero::capsule_cd(mach) * config.body_area;
        let canopy_drag = q * aero::canopy_cd(mach) * config.canopy_area;

        // Lift acts at right angles to the velocity, on the side facing away from the planet.
        let normal = if backwards.perp().dot(state.up()) >= 0.0 { backwards.perp() } else { -backwards.perp() };
        let lift = body_drag * config.lift_to_drag * config.bank_angle.cos();

        Self {
            density,
            mach,
            dynamic_pressure: q,
            body_drag: backwards * body_drag,
            canopy_drag: backwards * canopy_drag,
            lift: normal * lift,
        }
    }

    pub fn force(&self) -> DVec2 {
        self.body_drag + self.canopy_drag + self.lift
    }
}

fn acceleration(planet: &Planet, state: &State, config: &Configuration) -> DVec2 {
    let r = state.pos.length();
    let gravity = -state.pos * (planet.mu() / (r * r * r));
    let aero = Aerodynamics::new(planet, state, config);
    gravity + (aero.force() + config.thrust) / config.mass
}

/// Advance the state by `dt` seconds.
pub fn rk4_step(planet: &Planet, state: &State, config: &Configuration, dt: f64) -> State {
    let derivative = |s: &State| (s.vel, acceleration(planet, s, config));
    let offset = |(dp, dv): (DVec2, DVec2), h: f64| State { pos: state.pos + dp * h, vel: state.vel + dv * h };

    let k1 = derivative(state);
    let k2 = derivative(&offset(k1, dt / 2.0));
    let k3 = derivative(&offset(k2, dt / 2.0));
    let k4 = derivative(&offset(k3, dt));

    State {
        pos: state.pos + (k1.0 + 2.0 * k2.0 + 2.0 * k3.0 + k4.0) * (dt / 6.0),
        vel: state.vel + (k1.1 + 2.0 * k2.1 + 2.0 * k3.1 + k4.1) * (dt / 6.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::EARTH;

    const COAST: Configuration = Configuration {
        mass: 1_000.0,
        body_area: 0.0,
        canopy_area: 0.0,
        lift_to_drag: 0.0,
        bank_angle: 0.0,
        thrust: DVec2::ZERO,
    };

    #[test]
    fn circular_orbit_keeps_its_energy_and_radius() {
        let planet = Planet { surface_density: 0.0, ..EARTH };
        let r = planet.radius + 400e3;
        let v = (planet.mu() / r).sqrt();
        let mut state = State { pos: DVec2::new(0.0, r), vel: DVec2::new(v, 0.0) };
        let energy = |s: &State| 0.5 * s.vel.length_squared() - planet.mu() / s.pos.length();
        let start = energy(&state);

        for _ in 0..5_600 {
            state = rk4_step(&planet, &state, &COAST, 1.0); // about one full orbit
        }
        assert!(((energy(&state) - start) / start).abs() < 1e-9);
        assert!((state.pos.length() - r).abs() < 1.0);
    }

    #[test]
    fn lift_points_away_from_the_planet() {
        let state = State { pos: DVec2::new(0.0, EARTH.radius + 50e3), vel: DVec2::new(5e3, -500.0) };
        let config = Configuration { body_area: 10.0, lift_to_drag: 0.3, ..COAST };
        let aero = Aerodynamics::new(&EARTH, &state, &config);
        assert!(aero.lift.dot(state.up()) > 0.0);
        assert!(aero.lift.dot(state.vel).abs() < 1e-6 * aero.lift.length() * state.vel.length());
        let ratio = aero.lift.length() / aero.body_drag.length();
        assert!((ratio - 0.3).abs() < 1e-12);
    }
}
