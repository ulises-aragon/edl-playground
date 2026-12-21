//! Powered-descent guidance.
//!
//! Above the hover point the lander follows a constant-deceleration profile:
//! it asks for the thrust that brings its descent rate down to the touchdown
//! rate exactly at the hover altitude, while nulling horizontal speed over the
//! same time. Below that it holds a slow, constant descent until touchdown,
//! the way the sky crane lowered Curiosity. Drag counts towards the braking,
//! so the engines only supply what the air does not.
//!
//! Commands are in local components: `x` downrange, `y` up.

use glam::DVec2;

#[derive(Clone, Copy, Debug)]
pub struct DescentGuidance {
    /// Altitude where braking ends and the slow final descent starts [m].
    pub hover_altitude: f64,
    /// Descent rate held during the final descent [m/s].
    pub touchdown_speed: f64,
    /// Light the engines once the profile needs this share of full thrust.
    pub ignition_margin: f64,
    /// How hard velocity errors are corrected in the final descent [1/s].
    pub gain: f64,
}

impl Default for DescentGuidance {
    fn default() -> Self {
        Self { hover_altitude: 20.0, touchdown_speed: 0.75, ignition_margin: 0.95, gain: 1.0 }
    }
}

impl DescentGuidance {
    /// Thrust acceleration needed, before engine limits [m/s²]: what the
    /// profile asks for, minus what aerodynamic forces already give (`aero_accel`).
    pub fn command(&self, altitude: f64, velocity: DVec2, gravity: f64, aero_accel: DVec2) -> DVec2 {
        self.profile(altitude, velocity, gravity) - aero_accel
    }

    /// Non-gravitational acceleration the descent profile asks for.
    fn profile(&self, altitude: f64, velocity: DVec2, gravity: f64) -> DVec2 {
        let sink_rate = -velocity.y;
        let height = altitude - self.hover_altitude;

        if height <= 0.0 || sink_rate <= self.touchdown_speed {
            let target = DVec2::new(0.0, -self.touchdown_speed);
            return DVec2::new(0.0, gravity) + (target - velocity) * self.gain;
        }

        let braking = (sink_rate * sink_rate - self.touchdown_speed.powi(2)) / (2.0 * height);
        let time_to_go = 2.0 * height / (sink_rate + self.touchdown_speed);
        DVec2::new(-velocity.x / time_to_go, gravity + braking)
    }

    /// Whether to light the engines now. Drag is left out on purpose: it fades
    /// as the lander slows, so counting it would light the engines too late.
    pub fn should_ignite(&self, altitude: f64, velocity: DVec2, gravity: f64, max_accel: f64) -> bool {
        altitude <= self.hover_altitude
            || max_accel <= gravity
            || self.profile(altitude, velocity, gravity).length() >= self.ignition_margin * max_accel
    }

    /// Fit a command within the engines' reach. Holding altitude comes first,
    /// whatever is left goes to killing horizontal speed. Engines cannot pull down.
    pub fn allocate(command: DVec2, max_accel: f64) -> DVec2 {
        let up = command.y.clamp(0.0, max_accel);
        let side = (max_accel * max_accel - up * up).max(0.0).sqrt();
        DVec2::new(command.x.clamp(-side, side), up)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braking_profile_stops_at_the_hover_point() {
        let g = DescentGuidance::default();
        // Falling at 60 m/s from 200 m: v² / (2 h) of deceleration on top of gravity.
        let cmd = g.command(220.0, DVec2::new(0.0, -60.0), 3.71, DVec2::ZERO);
        let expected = 3.71 + (60.0f64.powi(2) - 0.75f64.powi(2)) / (2.0 * 200.0);
        assert!((cmd.y - expected).abs() < 1e-12);
        // Drag already braking at 2 m/s² leaves less for the engines.
        let with_drag = g.command(220.0, DVec2::new(0.0, -60.0), 3.71, DVec2::new(0.0, 2.0));
        assert!((with_drag.y - (expected - 2.0)).abs() < 1e-12);
    }

    #[test]
    fn vertical_thrust_has_priority() {
        let a = DescentGuidance::allocate(DVec2::new(50.0, 8.0), 10.0);
        assert_eq!(a.y, 8.0);
        assert!((a.length() - 10.0).abs() < 1e-12);
        assert_eq!(DescentGuidance::allocate(DVec2::new(0.0, -3.0), 10.0).y, 0.0);
    }
}
