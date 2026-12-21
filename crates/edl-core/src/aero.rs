//! Aerodynamic coefficients, parachute inflation and heating.

/// Shield drag coefficient used by the workshop (hypersonic value in the full model).
pub const SHIELD_CD: f64 = 1.45;
/// Canopy drag coefficient used by the workshop (subsonic value in the full model).
pub const CANOPY_CD: f64 = 0.62;

/// Capsule drag relative to its hypersonic value, by Mach number.
const CAPSULE_CD_SHAPE: [(f64, f64); 7] =
    [(0.0, 0.65), (0.8, 0.70), (1.2, 0.88), (2.0, 0.95), (3.0, 0.98), (5.0, 1.00), (10.0, 1.00)];

/// Disk-gap-band canopy drag relative to its subsonic value, by Mach number.
/// Drag peaks just above Mach 1 and falls off as the canopy starts to breathe.
const CANOPY_CD_SHAPE: [(f64, f64); 6] = [(0.0, 1.00), (0.5, 1.00), (1.0, 1.03), (1.5, 1.05), (2.0, 0.92), (2.5, 0.80)];

/// Fill constant of a disk-gap-band canopy: inflation takes about this many
/// nominal diameters of travel.
const CANOPY_FILL_DIAMETERS: f64 = 8.0;

/// Peak canopy area during overinflation, relative to the steady area
/// (the "opening load factor").
const CANOPY_OVERINFLATION: f64 = 1.3;

pub fn capsule_cd(mach: f64) -> f64 {
    SHIELD_CD * interpolate(&CAPSULE_CD_SHAPE, mach)
}

pub fn canopy_cd(mach: f64) -> f64 {
    CANOPY_CD * interpolate(&CANOPY_CD_SHAPE, mach)
}

/// Time the canopy takes to inflate at a given deployment speed [s].
pub fn canopy_fill_time(canopy_diameter: f64, speed: f64) -> f64 {
    CANOPY_FILL_DIAMETERS * canopy_diameter / speed.max(1.0)
}

/// Canopy drag area relative to fully open, `progress` fill times after deployment.
/// The area grows with the square of time until the canopy is full, overshoots
/// while the fabric stretches, and settles one fill time later.
pub fn canopy_inflation(progress: f64) -> f64 {
    if progress <= 0.0 {
        0.0
    } else if progress < 1.0 {
        progress * progress
    } else if progress < 2.0 {
        let hump = (std::f64::consts::PI * (progress - 1.0)).sin();
        1.0 + (CANOPY_OVERINFLATION - 1.0) * hump
    } else {
        1.0
    }
}

/// Nose radius of a blunt capsule: about a quarter of the shield diameter (MSL: 1.125 m of 4.5 m).
pub fn nose_radius(shield_diameter: f64) -> f64 {
    0.25 * shield_diameter
}

/// Sutton–Graves convective heat flux at the stagnation point [W/m²].
pub fn heat_flux(heating_coefficient: f64, density: f64, speed: f64, nose_radius: f64) -> f64 {
    heating_coefficient * (density / nose_radius).sqrt() * speed.powi(3)
}

/// Piecewise-linear lookup, clamped at both ends.
fn interpolate(table: &[(f64, f64)], x: f64) -> f64 {
    let (first, last) = (table[0], table[table.len() - 1]);
    if x <= first.0 {
        return first.1;
    }
    if x >= last.0 {
        return last.1;
    }
    let i = table.partition_point(|&(xi, _)| xi <= x);
    let ((x0, y0), (x1, y1)) = (table[i - 1], table[i]);
    y0 + (y1 - y0) * (x - x0) / (x1 - x0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_is_clamped_and_linear() {
        let t = [(0.0, 0.0), (1.0, 10.0), (3.0, 30.0)];
        assert_eq!(interpolate(&t, -1.0), 0.0);
        assert_eq!(interpolate(&t, 0.5), 5.0);
        assert_eq!(interpolate(&t, 2.0), 20.0);
        assert_eq!(interpolate(&t, 9.0), 30.0);
    }

    #[test]
    fn reference_values_match_the_workshop() {
        assert_eq!(capsule_cd(25.0), SHIELD_CD);
        assert_eq!(canopy_cd(0.3), CANOPY_CD);
    }

    #[test]
    fn canopy_overinflates_then_settles() {
        assert_eq!(canopy_inflation(0.0), 0.0);
        assert!((canopy_inflation(1.5) - CANOPY_OVERINFLATION).abs() < 1e-12);
        assert_eq!(canopy_inflation(3.0), 1.0);
    }
}
