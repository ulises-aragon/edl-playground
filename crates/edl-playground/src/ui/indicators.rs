//! Drawing on-screen information about the simulation.
use bevy_egui::egui::{Color32, FontId, Painter, Rect, Stroke, pos2, vec2};

use edl_core::planet::Planet;

use super::format::{round_distance, tick_distance};
use crate::camera::{ScreenArea, View};
use crate::scene::{get_ground_ticks, tick_spacing};

const MARGIN: f32 = 12.0;
const PADDING: f32 = 8.0;
const GAP: f32 = 4.0;

const SCALE_BAR_MAX: f32 = 150.0;
const SCALE_BAR_CAP: f32 = 8.0;
/// Label minor ticks if they are this far apart [px]
const TICK_MINOR_LABEL_GAP: f64 = 80.0;

fn get_zoom_label(zoom_level: f64) -> String {
    let magnification = 1.0 / zoom_level;
    if magnification >= 100.0 {
        format!("Zoom: {magnification:.0}x")
    } else if magnification >= 1.0 {
        format!("Zoom: {magnification:.1}x")
    } else {
        format!("Zoom: {magnification:.3}x")
    }
}

fn round_bar_length(max: f64) -> f64 {
    let power = 10f64.powf(max.log10().floor());
    let leading = max / power;
    let step = if leading >= 5.0 {
        5.0
    } else if leading >= 2.0 {
        2.0
    } else {
        1.0
    };
    step * power
}

pub fn show_tick_labels(painter: &Painter, viewport_rect: Rect, view: &View, area: &ScreenArea, planet: &Planet) {
    let Some(spacing) = tick_spacing(planet, view, area) else { return };
    let label_all = spacing / view.meters_per_pixel >= TICK_MINOR_LABEL_GAP;
    let label_spacing = if label_all { spacing } else { 10.0 * spacing };

    for tick in get_ground_ticks(planet, view, area, spacing) {
        if !(label_all || tick.major) {
            continue;
        }

        let label = painter.layout_no_wrap(
            tick_distance(tick.distance, label_spacing),
            FontId::proportional(12.0),
            Color32::WHITE,
        );
        let foot = view.to_screen(tick.base, area);
        let pos = pos2(foot.x - label.size().x / 2.0, foot.y + GAP);
        if viewport_rect.contains_rect(Rect::from_min_size(pos, label.size())) {
            painter.galley(pos, label, Color32::WHITE);
        }
    }
}

pub fn show(painter: &Painter, viewport_rect: Rect, view: &View) {
    let scale_bar_length = round_bar_length(f64::from(SCALE_BAR_MAX) * view.meters_per_pixel);
    let scale_bar_width = (scale_bar_length / view.meters_per_pixel) as f32;

    let font = FontId::proportional(14.0);
    let zoom_label = painter.layout_no_wrap(get_zoom_label(view.zoom), font.clone(), Color32::WHITE);
    let scale_label = painter.layout_no_wrap(round_distance(scale_bar_length), font, Color32::WHITE);

    let content = viewport_rect.min + vec2(MARGIN + PADDING, MARGIN + PADDING);
    let scale_label_pos = content + vec2(0.0, zoom_label.size().y + GAP);
    let scale_bar_pos = scale_label_pos + vec2(0.0, scale_label.size().y + GAP);
    let content_rect = Rect::from_min_max(content, scale_bar_pos + vec2(SCALE_BAR_MAX, SCALE_BAR_CAP));

    painter.rect_filled(content_rect.expand(PADDING), 4.0, Color32::from_black_alpha(160));
    painter.galley(content, zoom_label, Color32::WHITE);
    painter.galley(scale_label_pos, scale_label, Color32::WHITE);

    let stroke = Stroke::new(1.5, Color32::WHITE);
    let (left, right) = (scale_bar_pos.x, scale_bar_pos.x + scale_bar_width);
    let (top, bottom) = (scale_bar_pos.y, scale_bar_pos.y + SCALE_BAR_CAP);
    painter.line_segment(
        [scale_bar_pos + vec2(0.0, SCALE_BAR_CAP / 2.0), scale_bar_pos + vec2(scale_bar_width, SCALE_BAR_CAP / 2.0)],
        stroke,
    );
    painter.vline(left, top..=bottom, stroke);
    painter.vline(right, top..=bottom, stroke);
}
