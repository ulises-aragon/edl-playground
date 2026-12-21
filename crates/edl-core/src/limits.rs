//! Structural and mission limits. They do not depend on the vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Peak deceleration the structure survives [g].
    pub max_g_load: f64,
    /// Peak dynamic pressure the heat shield survives [Pa].
    pub max_dynamic_pressure: f64,
    /// Peak load the canopy and its lines survive [N].
    pub max_canopy_load: f64,
    /// Longest descent under the canopy the onboard batteries allow [s].
    pub max_descent_time: f64,
    /// The canopy only survives inflation below this Mach number.
    pub deploy_mach: f64,
    /// Altitude where the lander leaves the backshell and canopy [m].
    pub separation_altitude: f64,
    /// Engine time the sky-crane hover needs (workshop model) [s].
    pub hover_time: f64,
    /// Fastest touchdown the landing gear survives (full model) [m/s].
    pub max_touchdown_speed: f64,
    /// Share of the propellant that must remain at touchdown for the fly-away (full model).
    pub min_propellant_reserve: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_g_load: 15.0,
            max_dynamic_pressure: 25e3,
            max_canopy_load: 289e3,
            max_descent_time: 3_600.0,
            deploy_mach: 2.0,
            separation_altitude: 1_800.0,
            hover_time: 30.0,
            max_touchdown_speed: 3.0,
            min_propellant_reserve: 0.05,
        }
    }
}
