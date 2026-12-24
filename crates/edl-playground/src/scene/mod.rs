//! Everything drawn in the world: the planet, the vehicle and its trail.

mod palette;
mod planet;
mod shapes;
mod trail;
mod vehicle;

use bevy::prelude::*;

use palette::palette;
pub use planet::{get_ground_ticks, tick_spacing};
pub use trail::event_color;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((planet::PlanetPlugin, vehicle::VehiclePlugin, trail::TrailPlugin));
    }
}

/// Draw order, back to front.
mod depth {
    pub const ATMOSPHERE: f32 = -20.0;
    pub const GROUND: f32 = -10.0;
    pub const VEHICLE: f32 = 10.0;
}
