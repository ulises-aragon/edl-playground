//! Print the events and a coarse trace of one flight.
//!
//! `cargo run --release -p edl-core --example trace <planet 0-4> <vehicle 0-4> [entry_angle] [bank]`

use edl_core::flight::{Mission, simulate};
use edl_core::planet::PLANETS;
use edl_core::vehicle::fleet;

fn main() {
    let arg = |i: usize| std::env::args().nth(i).and_then(|a| a.parse::<f64>().ok());
    let planet = PLANETS[arg(1).unwrap_or(1.0) as usize];
    let vehicle = fleet()[arg(2).unwrap_or(0.0) as usize].clone();
    let base = Mission::new(planet, vehicle);
    let mission = Mission {
        entry_angle_deg: arg(3).unwrap_or(base.entry_angle_deg),
        bank_angle_deg: arg(4).unwrap_or(base.bank_angle_deg),
        ..base
    };
    let flight = simulate(&mission);
    println!("{} / {}: {}", mission.planet.name, mission.vehicle.name, flight.outcome.label());
    for e in &flight.events {
        println!("  t={:8.1}s  {}", e.time, e.kind.label());
    }
    let mut next = 0.0;
    for s in &flight.samples {
        if s.time >= next || s.altitude < 2_500.0 && s.time >= next - 0.9 * (next - s.time).abs() {
            println!(
                "  t={:8.1} {:16} h={:9.0} v={:7.1} vy={:7.1} M={:5.2} g={:5.2} q={:6.0} canopy={:4.2} throttle={:4.2} prop={:6.1}",
                s.time,
                s.phase.label(),
                s.altitude,
                s.speed,
                s.vel.dot(s.pos.normalize()),
                s.mach,
                s.g_load,
                s.dynamic_pressure,
                s.canopy_inflation,
                s.throttle,
                s.propellant
            );
            next = s.time + if s.altitude < 2_500.0 { 2.0 } else { 20.0 };
        }
    }
}
