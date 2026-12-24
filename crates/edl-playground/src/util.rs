//! Util methods for the app.

use bevy::color::Color;
use bevy_egui::egui::Color32;

pub fn bevy_color_to_egui(color: Color) -> Color32 {
    let srgb = color.to_srgba();
    Color32::from_rgba_unmultiplied(
        (srgb.red * 255.0).round() as u8,
        (srgb.green * 255.0).round() as u8,
        (srgb.blue * 255.0).round() as u8,
        (srgb.alpha * 255.0).round() as u8,
    )
}
