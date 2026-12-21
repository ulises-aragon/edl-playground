//! Physics core for the entry, descent and landing (EDL) playground.
pub mod aero;
pub mod checks;
pub mod flight;
pub mod limits;
pub mod planet;
pub mod vehicle;
pub mod workshop;

pub use glam::DVec2;
/// standard gravity [m/s²], used for g-loads and specific impulse.
/// the workshop rounds it to 9.81, and so do i
pub const G0: f64 = 9.81;
