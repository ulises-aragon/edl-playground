//! Colours of each planet, in team order (same as `edl_core::planet::PLANETS`).

use bevy::prelude::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub sky: Color,
    /// How opaque the sky is at the surface: thick atmospheres hide the stars.
    pub haze: f32,
    pub ground: Color,
    pub ground_deep: Color,
}

const PALETTES: [Palette; 5] = [
    // Kepler-452b
    Palette {
        sky: Color::srgb(0.45, 0.68, 0.72),
        haze: 1.0,
        ground: Color::srgb(0.26, 0.33, 0.22),
        ground_deep: Color::srgb(0.10, 0.11, 0.09),
    },
    // Earth
    Palette {
        sky: Color::srgb(0.36, 0.60, 0.92),
        haze: 1.0,
        ground: Color::srgb(0.30, 0.42, 0.22),
        ground_deep: Color::srgb(0.12, 0.13, 0.10),
    },
    // Titan
    Palette {
        sky: Color::srgb(0.80, 0.55, 0.25),
        haze: 1.0,
        ground: Color::srgb(0.42, 0.30, 0.18),
        ground_deep: Color::srgb(0.16, 0.11, 0.07),
    },
    // Venus
    Palette {
        sky: Color::srgb(0.88, 0.76, 0.48),
        haze: 1.0,
        ground: Color::srgb(0.32, 0.25, 0.20),
        ground_deep: Color::srgb(0.12, 0.09, 0.07),
    },
    // Mars
    Palette {
        sky: Color::srgb(0.78, 0.58, 0.42),
        haze: 0.55,
        ground: Color::srgb(0.60, 0.30, 0.18),
        ground_deep: Color::srgb(0.22, 0.10, 0.06),
    },
];

pub fn palette(planet: usize) -> Palette {
    PALETTES[planet]
}
