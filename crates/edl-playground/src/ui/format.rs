//! Number formatting shared by the panels.

use bevy_egui::egui::Color32;
use edl_core::checks::Check;

pub const PASS: Color32 = Color32::from_rgb(110, 210, 120);
pub const FAIL: Color32 = Color32::from_rgb(235, 95, 90);

/// `m:ss` below an hour, `h:mm:ss` above.
pub fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Metres or kilometres, whichever reads better.
pub fn distance(meters: f64) -> String {
    if meters.abs() >= 10_000.0 { format!("{:.1} km", meters / 1e3) } else { format!("{meters:.0} m") }
}

/// Formats a round length in a unit that needs no decimals.
pub fn round_distance(meters: f64) -> String {
    if meters >= 1_000.0 {
        format!("{:.0} km", meters / 1e3)
    } else if meters >= 1.0 {
        format!("{meters:.0} m")
    } else if meters >= 0.01 {
        format!("{:.0} cm", meters * 1e2)
    } else {
        format!("{:.0} mm", meters * 1e3)
    }
}

/// Downrange distance in km
pub fn tick_distance(meters: f64, spacing: f64) -> String {
    let decimals = (3.0 - spacing.log10().round()).max(0.0) as usize;
    format!("{:.decimals$} km", meters / 1e3)
}

/// A value with up to three significant figures.
pub fn number(value: f64) -> String {
    let magnitude = value.abs();
    if magnitude >= 100.0 || magnitude == 0.0 {
        format!("{value:.0}")
    } else if magnitude >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    }
}

pub fn check_value(check: &Check) -> String {
    check.value.map_or("—".to_owned(), |v| format!("{} {}", number(v), check.unit).trim_end().to_owned())
}

pub fn check_limit(check: &Check) -> String {
    use edl_core::checks::Bound;
    match check.bound {
        Some(Bound::AtMost(v)) => format!("≤ {}", number(v)),
        Some(Bound::AtLeast(v)) => format!("≥ {}", number(v)),
        None => String::new(),
    }
}
