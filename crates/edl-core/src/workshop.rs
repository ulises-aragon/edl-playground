//! A line-for-line port of the planet notebooks' model, kept as a reference.
//!
//! Flat ground, constant flight-path angle, no lift, constant drag coefficients,
//! an instant parachute and a powered phase solved with two formulas instead
//! of being flown. The tests check it against numbers produced by the notebooks.

use crate::G0;
use crate::aero::{CANOPY_CD, SHIELD_CD};
use crate::checks::{Bound, Check};
use crate::limits::Limits;
use crate::planet::Planet;
use crate::vehicle::{SPECIFIC_IMPULSE, Vehicle};

/// Mass dropped with the heat shield, as a share of dry mass.
const SHIELD_DROP_SHARE: f64 = 0.06;
/// Seconds after deployment when the heat shield drops.
const SHIELD_DROP_TIME: f64 = 20.0;
/// Extra seconds of gravity loss the notebooks add on top of the hover time.
const BRAKING_TIME: f64 = 15.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkshopResult {
    pub total_mass: f64,
    pub peak_g_load: f64,
    /// [Pa]
    pub peak_dynamic_pressure: f64,
    /// Where entry ended: at Mach 2 if the canopy opens, at the ground if not [m].
    pub deploy_altitude: f64,
    pub deploy_speed: f64,
    /// Present only when the canopy opened above the separation altitude.
    pub canopy: Option<CanopyPhase>,
    /// Speed handed to the engines [m/s].
    pub handoff_speed: f64,
    pub thrust_to_weight: f64,
    pub delta_v_available: f64,
    pub delta_v_required: f64,
    pub burn_time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanopyPhase {
    /// [N]
    pub peak_load: f64,
    pub terminal_speed: f64,
    pub duration: f64,
}

pub fn evaluate(planet: &Planet, vehicle: &Vehicle, limits: &Limits) -> WorkshopResult {
    let total_mass = vehicle.total_mass();

    let entry = Leg {
        h0: planet.entry_altitude,
        v0: planet.entry_speed,
        floor: 0.0,
        mass: total_mass,
        cd: SHIELD_CD,
        area: vehicle.shield_area,
        gamma_deg: planet.workshop_entry_angle_deg,
        drop_mass: 0.0,
        drop_time: f64::INFINITY,
        stop_mach: Some(limits.deploy_mach),
    }
    .fly(planet);

    let canopy = (entry.h > limits.separation_altitude).then(|| {
        let leg = Leg {
            h0: entry.h,
            v0: entry.v,
            floor: limits.separation_altitude,
            mass: total_mass,
            cd: CANOPY_CD,
            area: vehicle.canopy_area,
            gamma_deg: 90.0,
            drop_mass: vehicle.dry_mass * SHIELD_DROP_SHARE,
            drop_time: SHIELD_DROP_TIME,
            stop_mach: None,
        }
        .fly(planet);
        (leg, CanopyPhase { peak_load: leg.peak_drag, terminal_speed: leg.last_terminal_speed, duration: leg.t })
    });

    let handoff_speed = canopy.map_or(entry.v, |(leg, _)| leg.v);
    let exhaust_speed = SPECIFIC_IMPULSE * G0;

    WorkshopResult {
        total_mass,
        peak_g_load: entry.peak_g,
        peak_dynamic_pressure: entry.peak_q,
        deploy_altitude: entry.h,
        deploy_speed: entry.v,
        canopy: canopy.map(|(_, phase)| phase),
        handoff_speed,
        thrust_to_weight: vehicle.max_thrust / (total_mass * planet.gravity),
        delta_v_available: exhaust_speed * (total_mass / vehicle.dry_mass).ln(),
        delta_v_required: handoff_speed + planet.gravity * (limits.hover_time + BRAKING_TIME),
        burn_time: vehicle.propellant * exhaust_speed / vehicle.max_thrust,
    }
}

impl WorkshopResult {
    /// The notebooks' eight limits, plus terminal speed for information.
    pub fn checks(&self, limits: &Limits) -> Vec<Check> {
        let deployed = self.canopy.is_some();
        vec![
            Check::limit("Peak load", "g", Some(self.peak_g_load), Bound::AtMost(limits.max_g_load)),
            Check::limit(
                "Dynamic pressure",
                "kPa",
                Some(self.peak_dynamic_pressure / 1e3),
                Bound::AtMost(limits.max_dynamic_pressure / 1e3),
            ),
            Check::limit(
                "Canopy altitude",
                "km",
                deployed.then_some(self.deploy_altitude / 1e3),
                Bound::AtLeast(limits.separation_altitude / 1e3),
            ),
            Check::limit(
                "Canopy load",
                "kN",
                self.canopy.map(|c| c.peak_load / 1e3),
                Bound::AtMost(limits.max_canopy_load / 1e3),
            ),
            Check::info("Terminal speed", "m/s", self.canopy.map(|c| c.terminal_speed)),
            Check::limit(
                "Descent time",
                "min",
                self.canopy.map(|c| c.duration / 60.0),
                Bound::AtMost(limits.max_descent_time / 60.0),
            ),
            Check::limit("Thrust-to-weight", "", Some(self.thrust_to_weight), Bound::AtLeast(1.0)),
            Check::limit("Delta-v", "m/s", Some(self.delta_v_available), Bound::AtLeast(self.delta_v_required)),
            Check::limit("Burn time", "s", Some(self.burn_time), Bound::AtLeast(limits.hover_time)),
        ]
    }
}

/// One call of the notebooks' `volar()` function.
#[derive(Clone, Copy)]
struct Leg {
    h0: f64,
    v0: f64,
    floor: f64,
    mass: f64,
    cd: f64,
    area: f64,
    gamma_deg: f64,
    drop_mass: f64,
    drop_time: f64,
    stop_mach: Option<f64>,
}

/// What the notebooks read back from a leg.
#[derive(Clone, Copy)]
struct LegEnd {
    t: f64,
    h: f64,
    v: f64,
    peak_q: f64,
    peak_g: f64,
    peak_drag: f64,
    last_terminal_speed: f64,
}

impl Leg {
    /// Explicit Euler with the notebooks' acceleration-based step size.
    fn fly(&self, planet: &Planet) -> LegEnd {
        let sin_gamma = self.gamma_deg.to_radians().sin();
        let (mut t, mut h, mut v, mut m) = (0.0, self.h0, self.v0, self.mass);
        let mut end = LegEnd { t, h, v, peak_q: 0.0, peak_g: 0.0, peak_drag: 0.0, last_terminal_speed: f64::NAN };

        while h > self.floor && v > 0.0 && t < 3e4 {
            if self.stop_mach.is_some_and(|mach| v / planet.speed_of_sound <= mach) {
                break;
            }
            if t > self.drop_time {
                m = self.mass - self.drop_mass;
            }
            let rho = planet.surface_density * (-h / planet.scale_height).exp();
            let q = 0.5 * rho * v * v;
            let drag = q * self.cd * self.area;
            let a = planet.gravity * sin_gamma - drag / m;

            end.peak_q = end.peak_q.max(q);
            end.peak_g = end.peak_g.max(drag / (m * G0));
            end.peak_drag = end.peak_drag.max(drag);
            end.last_terminal_speed =
                (2.0 * m * planet.gravity * sin_gamma / (rho * self.cd * self.area).max(1e-12)).sqrt();

            let dt = (1.0 / (0.2 + a.abs())).clamp(0.002, 5.0);
            v += a * dt;
            h -= v * sin_gamma * dt;
            t += dt;
        }
        LegEnd { t, h, v, ..end }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planet::{EARTH, KEPLER_452B, MARS, TITAN, VENUS};
    use crate::vehicle::fleet;

    /// Values printed by the original notebooks, in fleet order:
    /// peak g, peak q [kPa], deploy altitude [m], canopy load [kN] or NaN, descent [s] or NaN,
    /// handoff speed [m/s], delta-v required [m/s].
    #[rustfmt::skip]
    const REFERENCE: [(&Planet, [[f64; 7]; 5]); 5] = [
        (&KEPLER_452B, [
            [13.62, 21.2646, 46543.4, 244.013, 270.518, 47.3228, 879.823],
            [13.6277, 32.2694, 43624.7, 169.214, 604.381, 21.8972, 854.397],
            [13.6426, 73.8396, 37838.8, 63.5298, 165.269, 72.5459, 905.046],
            [13.6361, 51.2528, 40391.0, 205.652, 149.264, 81.3894, 913.889],
            [13.6101, 12.2773, 50383.0, 286.165, 1238.9, 11.2443, 843.744],
        ]),
        (&EARTH, [
            [5.99568, 9.3609, 48480.7, 144.554, 286.067, 51.2643, 492.714],
            [6.00025, 14.2082, 44939.8, 177.248, 653.886, 22.8868, 464.337],
            [6.0112, 32.5351, 37913.2, 38.84, 166.386, 79.2121, 520.662],
            [6.00614, 22.5748, 41011.5, 120.73, 151.258, 88.7823, 530.232],
            [5.99138, 5.40464, 53147.7, 304.064, 1367.27, 12.0057, 453.456],
        ]),
        (&TITAN, [
            [2.68574, 4.19317, 147061.0, 19.6356, 4478.28, 8.48307, 69.2331],
            [2.6851, 6.35814, 138724.0, 49.1166, 10009.0, 3.60933, 64.3593],
            [2.68591, 14.5373, 122187.0, 5.64156, 2837.92, 12.9077, 73.6577],
            [2.68531, 10.0931, 129490.0, 16.0472, 2543.23, 14.4584, 75.2084],
            [2.68854, 2.42525, 158016.0, 84.142, 20351.5, 2.24751, 62.9975],
        ]),
        (&VENUS, [
            [9.59894, 14.9866, 168433.0, 122.548, 4939.47, 6.7725, 405.923],
            [7.18266, 17.008, 162556.0, 98.6654, 11008.8, 3.30045, 402.45],
            [5.24533, 28.3899, 150258.0, 31.8589, 3220.3, 9.27357, 408.424],
            [5.83944, 21.9482, 155763.0, 103.844, 2879.37, 10.4404, 409.59],
            [16.414, 14.8066, 175662.0, 194.011, 22317.5, 1.84284, 400.993],
        ]),
        (&MARS, [
            [1.55167, 2.42258, 449.272, f64::NAN, f64::NAN, 479.648, 646.598],
            [1.55315, 3.67776, -5.16225, f64::NAN, f64::NAN, 1035.9, 1202.85],
            [1.55613, 8.42241, -3.64769, f64::NAN, f64::NAN, 2754.66, 2921.61],
            [1.55481, 5.84395, -2.61412, f64::NAN, f64::NAN, 1968.6, 2135.55],
            [1.54974, 1.39798, 6538.82, 71.1608, 11.7448, 337.774, 504.724],
        ]),
    ];

    /// The notebooks print 6 significant figures; altitudes near zero get an absolute tolerance.
    fn assert_close(label: &str, got: f64, want: f64) {
        if want.is_nan() {
            assert!(got.is_nan(), "{label}: expected none, got {got}");
            return;
        }
        let tolerance = (want.abs() * 1e-5).max(0.01);
        assert!((got - want).abs() <= tolerance, "{label}: got {got}, want {want}");
    }

    #[test]
    fn matches_the_notebooks() {
        let limits = Limits::default();
        for (planet, rows) in REFERENCE {
            for (vehicle, want) in fleet().iter().zip(rows) {
                let r = evaluate(planet, vehicle, &limits);
                let label = |field: &str| format!("{} / {} / {field}", planet.name, vehicle.name);
                let canopy = |f: fn(&CanopyPhase) -> f64| r.canopy.as_ref().map_or(f64::NAN, f);
                assert_close(&label("peak g"), r.peak_g_load, want[0]);
                assert_close(&label("peak q"), r.peak_dynamic_pressure / 1e3, want[1]);
                assert_close(&label("deploy altitude"), r.deploy_altitude, want[2]);
                assert_close(&label("canopy load"), canopy(|c| c.peak_load / 1e3), want[3]);
                assert_close(&label("descent time"), canopy(|c| c.duration), want[4]);
                assert_close(&label("handoff speed"), r.handoff_speed, want[5]);
                assert_close(&label("delta-v required"), r.delta_v_required, want[6]);
            }
        }
    }

    #[test]
    fn engine_formulas_match_the_notebooks() {
        let atlas = &fleet()[0];
        let r = evaluate(&EARTH, atlas, &Limits::default());
        assert_close("twr", r.thrust_to_weight, 2.03874);
        assert_close("delta-v", r.delta_v_available, 912.786);
        assert_close("burn time", r.burn_time, 39.24);
    }
}
