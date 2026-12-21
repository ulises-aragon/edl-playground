//! The five planetary environments of the workshop.
//!
//! Gravity, density, scale height, speed of sound and entry conditions come from
//! the workshop notebooks and are training values, not exact planetary data.
//! Radius, heating coefficient and the round-planet entry angle are additions
//! for the full model.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planet {
    pub name: &'static str,
    /// Surface gravity [m/s²].
    pub gravity: f64,
    /// Radius of the landing surface [m].
    pub radius: f64,
    /// Atmospheric density at the landing surface [kg/m³].
    pub surface_density: f64,
    /// Altitude over which density falls by a factor of e [m].
    pub scale_height: f64,
    /// Speed of sound, taken as constant with altitude [m/s].
    pub speed_of_sound: f64,
    /// Speed at the entry interface [m/s].
    pub entry_speed: f64,
    /// Altitude of the entry interface [m].
    pub entry_altitude: f64,
    /// Flight-path angle below the horizon at the entry interface, round planet [deg].
    /// Taken from real missions where one exists: shallower angles skip out.
    pub entry_angle_deg: f64,
    /// The notebooks' angle. On flat ground it stands in for a guided, lifting entry.
    pub workshop_entry_angle_deg: f64,
    /// Sutton–Graves stagnation heating coefficient for this gas mix [kg^0.5/m].
    pub heating_coefficient: f64,
}

impl Planet {
    /// Exponential atmosphere: density at `altitude` metres above the surface.
    pub fn density(&self, altitude: f64) -> f64 {
        self.surface_density * (-altitude.max(0.0) / self.scale_height).exp()
    }

    /// Gravitational parameter μ = g·R² [m³/s²].
    pub fn mu(&self) -> f64 {
        self.gravity * self.radius * self.radius
    }

    /// Inverse-square gravity at `altitude` [m/s²].
    pub fn gravity_at(&self, altitude: f64) -> f64 {
        let r = self.radius / (self.radius + altitude);
        self.gravity * r * r
    }
}

const SUTTON_GRAVES_N2: f64 = 1.7415e-4;
const SUTTON_GRAVES_CO2: f64 = 1.9027e-4;

/// Team 1. A fictional super-Earth: radius estimated at 1.63 Earth radii.
pub const KEPLER_452B: Planet = Planet {
    name: "Kepler-452b",
    gravity: 18.5,
    radius: 10_385e3,
    surface_density: 2.8,
    scale_height: 7_000.0,
    speed_of_sound: 350.0,
    entry_speed: 13_800.0,
    entry_altitude: 150e3,
    entry_angle_deg: 5.0,
    workshop_entry_angle_deg: 1.5,
    heating_coefficient: SUTTON_GRAVES_N2,
};

/// Team 2.
pub const EARTH: Planet = Planet {
    name: "Earth",
    gravity: 9.81,
    radius: 6_371e3,
    surface_density: 1.225,
    scale_height: 8_500.0,
    speed_of_sound: 340.0,
    entry_speed: 7_800.0,
    entry_altitude: 120e3,
    entry_angle_deg: 2.5,
    workshop_entry_angle_deg: 2.5,
    heating_coefficient: SUTTON_GRAVES_N2,
};

/// Team 3. Entry angle from Huygens (2005).
pub const TITAN: Planet = Planet {
    name: "Titan",
    gravity: 1.35,
    radius: 2_574.7e3,
    surface_density: 5.43,
    scale_height: 20_000.0,
    speed_of_sound: 194.0,
    entry_speed: 6_000.0,
    entry_altitude: 300e3,
    entry_angle_deg: 65.0,
    workshop_entry_angle_deg: 4.5,
    heating_coefficient: 1.7407e-4,
};

/// Team 4. Entry angle in the range of the Venera probes.
pub const VENUS: Planet = Planet {
    name: "Venus",
    gravity: 8.87,
    radius: 6_051.8e3,
    surface_density: 65.0,
    scale_height: 15_900.0,
    speed_of_sound: 410.0,
    entry_speed: 11_500.0,
    entry_altitude: 200e3,
    entry_angle_deg: 20.0,
    workshop_entry_angle_deg: 1.5,
    heating_coefficient: 1.896e-4,
};

/// Team 5. Landing on Olympus Mons, 21 km above the Martian datum. Entry angle from MSL (2012).
pub const MARS: Planet = Planet {
    name: "Mars (Olympus Mons)",
    gravity: 3.71,
    radius: 3_389.5e3 + 21e3,
    surface_density: 0.002,
    scale_height: 11_100.0,
    speed_of_sound: 240.0,
    entry_speed: 5_845.0,
    entry_altitude: 125e3,
    entry_angle_deg: 15.5,
    workshop_entry_angle_deg: 1.5,
    heating_coefficient: SUTTON_GRAVES_CO2,
};

/// All environments, in team order.
pub const PLANETS: [Planet; 5] = [KEPLER_452B, EARTH, TITAN, VENUS, MARS];
