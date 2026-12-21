//! Fly every vehicle on every planet with the full model and print the decision sheet.
//!
//! `cargo run --release -p edl-core --example survey [bank_angle_deg]`

use std::time::Instant;

use edl_core::checks::{pick_winner, score};
use edl_core::flight::{Mission, simulate};
use edl_core::planet::PLANETS;
use edl_core::vehicle::fleet;

fn main() {
    let arg = |i: usize| std::env::args().nth(i).and_then(|a| a.parse::<f64>().ok());
    let bank = arg(1).unwrap_or(0.0);
    for planet in PLANETS {
        println!("\n{}  (bank {bank}°)", planet.name);
        let mut rows = Vec::new();
        for vehicle in fleet() {
            let base = Mission::new(planet, vehicle.clone());
            let mission =
                Mission { bank_angle_deg: bank, entry_angle_deg: arg(2).unwrap_or(base.entry_angle_deg), ..base };
            let start = Instant::now();
            let flight = simulate(&mission);
            let elapsed = start.elapsed();
            let checks = flight.checks(&mission.limits);
            let (passed, total) = score(&checks);
            let values: Vec<String> = checks
                .iter()
                .map(|c| {
                    let mark = match c.passed() {
                        Some(true) => "",
                        Some(false) => "✗",
                        None => "·",
                    };
                    format!("{}={}{mark}", c.label, c.value.map_or("—".into(), |v| format!("{v:.1}")))
                })
                .collect();
            println!(
                "  {:8} {passed}/{total}  {:32} {:>6} samples {:>7.1?}  {}",
                vehicle.name,
                flight.outcome.label(),
                flight.samples.len(),
                elapsed,
                values.join("  ")
            );
            rows.push((vehicle.total_mass(), checks));
        }
        let winner = pick_winner(rows.iter().map(|(m, c)| (*m, c.as_slice())));
        println!("  winner: {}", winner.map_or("none".into(), |i| fleet()[i].name.clone()));
    }
}
