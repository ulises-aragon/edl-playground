//! The workshop fleet. Every team gets the same five vehicles.

/// Specific impulse shared by the whole fleet [s].
pub const SPECIFIC_IMPULSE: f64 = 300.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Vehicle {
    pub name: String,
    /// Structure, engines and payload, without propellant [kg].
    pub dry_mass: f64,
    /// Frontal area of the heat shield [m²].
    pub shield_area: f64,
    /// Fabric area of the parachute canopy [m²].
    pub canopy_area: f64,
    /// Total engine thrust at full throttle [N].
    pub max_thrust: f64,
    /// Usable propellant [kg].
    pub propellant: f64,
}

impl Vehicle {
    fn new(name: &str, dry_mass: f64, shield_area: f64, canopy_area: f64, thrust_kn: f64, propellant: f64) -> Self {
        Self { name: name.to_owned(), dry_mass, shield_area, canopy_area, max_thrust: thrust_kn * 1e3, propellant }
    }

    /// Mass at the entry interface [kg].
    pub fn total_mass(&self) -> f64 {
        self.dry_mass + self.propellant
    }

    /// Ballistic coefficient β = m / (Cd·A) [kg/m²] for a given shield drag coefficient.
    pub fn ballistic_coefficient(&self, shield_cd: f64) -> f64 {
        self.total_mass() / (shield_cd * self.shield_area)
    }

    /// Diameter of a circle with the shield's area [m].
    pub fn shield_diameter(&self) -> f64 {
        (4.0 * self.shield_area / std::f64::consts::PI).sqrt()
    }

    /// Nominal canopy diameter: a circle with the canopy's fabric area [m].
    pub fn canopy_diameter(&self) -> f64 {
        (4.0 * self.canopy_area / std::f64::consts::PI).sqrt()
    }
}

/// The five vehicles, as given in the planet notebooks.
pub fn fleet() -> Vec<Vehicle> {
    vec![
        Vehicle::new("Atlas", 4_400.0, 26.0, 70.0, 120.0, 1_600.0),
        Vehicle::new("Terran", 2_600.0, 10.0, 200.0, 40.0, 900.0),
        Vehicle::new("Huygens", 1_400.0, 2.0, 8.0, 4.0, 200.0),
        Vehicle::new("Venera", 4_200.0, 9.0, 20.0, 60.0, 800.0),
        Vehicle::new("Manta", 3_300.0, 30.0, 900.0, 18.0, 700.0),
    ]
}
