# EDL Playground

[![CI](https://github.com/ulises-aragon/edl-playground/actions/workflows/ci.yml/badge.svg)](https://github.com/ulises-aragon/edl-playground/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/ulises-aragon/edl-playground)](https://github.com/ulises-aragon/edl-playground/releases/latest)

An interactive 2D simulation of planetary **entry, descent and landing (EDL)**, built in Rust with
[Bevy](https://bevyengine.org) and [egui](https://github.com/emilk/egui).

It is a port of the Python notebooks of the *InspiraSTEM 2026 — Aeronáutica para el futuro*
workshop ([OscarTejada-Eng/InspiraSTEM2026-WorkshopAeronautica](https://github.com/OscarTejada-Eng/InspiraSTEM2026-WorkshopAeronautica)):
there are five planets, five vehicles, and one question — *which vehicle can land here?* Instead of
three separate charts per phase, the playground flies the whole descent and shows it
happening.

During InspiraSTEM 2026 I had such a great time! Now that I'm learning Rust and Bevy I'm going back to the notebooks I used during those days
to create something out of it.

![A capsule enters Earth's atmosphere, opens its parachute, drops its heat shield and lowers itself to the ground on its engines](docs/descent.gif)

## Download

Prebuilt builds are on the [Releases page](https://github.com/ulises-aragon/edl-playground/releases/latest). Each one is a
single program, with nothing else to install next to it.

- **Windows**: download the `.zip`, extract it and run `edl-playground.exe`. The app isn't signed, so SmartScreen may
  warn you the first time: choose *More info*, then *Run anyway*.
- **macOS** (Apple Silicon): download the `macos-arm64` `.tar.gz`, extract it and run `./edl-playground`. The app isn't
  signed, so the first time right-click it and choose *Open*, or run `xattr -d com.apple.quarantine edl-playground`.
- **Linux**: download the `linux-x86_64` `.tar.gz`, extract it and run `./edl-playground`. It needs X11's keyboard
  library (`sudo dnf install libxkbcommon-x11` on Fedora, `libxkbcommon-x11-0` on Debian/Ubuntu) and working graphics
  drivers.

## Running from source

```sh
cargo run --release -p edl-playground
```

On Linux the window needs X11's keyboard library. On Fedora: `sudo dnf install libxkbcommon-x11`
(on Debian/Ubuntu: `libxkbcommon-x11-0`). For a native Wayland window instead, install the Wayland
development files and run with `--features wayland`.

### Controls

![The whole window on Earth, just after the parachute opened: settings on the left, telemetry, limits and the decision sheet on the right, the timeline and plots below](docs/parachute-earth.png)

| | |
|---|---|
| Left panel | Planet, vehicle (mass, shield, canopy, thrust, propellant) and entry (angle, lift-to-drag, bank) |
| Right panel | Live telemetry, the flight's pass/fail limits, and the decision sheet for the whole fleet |
| Bottom panel | Play/pause, speed, time scrubber, jump-to-event buttons, telemetry plots |
| Space | Play / pause |
| Mouse wheel | Zoom (on top of the automatic zoom); *Reset zoom* undoes it |
| Follow / Overview | Track the vehicle, or show the whole trajectory |
| F12 | Save a screenshot to `screenshots/` |

Every change re-simulates all five vehicles instantly (a flight takes a few milliseconds), so the
decision sheet always reflects the current settings.

![Dragging the vehicle's sliders: the limits and the decision sheet update as each slider moves](docs/resimulate.gif)

## Layout

```
crates/
  edl-core/         physics, no graphics; fully unit-tested
    planet.rs         the five environments
    vehicle.rs        the five-vehicle fleet
    limits.rs         structural and mission limits
    checks.rs         pass/fail checks and the "lightest passing vehicle wins" rule
    aero.rs           Mach-dependent drag, canopy inflation, heating
    workshop.rs       line-for-line port of the notebooks' model (reference)
    flight/           the full simulation
      dynamics.rs       equations of motion + RK4
      guidance.rs       powered-descent guidance
      sim.rs            sequencing: deploy, jettison, separation, ignition, touchdown
    examples/         survey (decision sheet for every planet) and trace (one flight, step by step)
  edl-playground/   the Bevy app
    mission.rs        what the user set up → simulated results
    playback.rs       the clock and the sample on screen
    camera.rs         framing, zoom, and f64 → screen mapping
    scene/            planet, vehicle and trail drawing
    ui/               the three egui panels
```

## The physics

### Five planets

| Earth | Kepler-452b | Titan | Venus | Mars (Olympus Mons) |
|---|---|---|---|---|
| ![Entry over Earth](docs/planets/earth.png) | ![Entry over Kepler-452b](docs/planets/kepler-452b.png) | ![Entry over Titan](docs/planets/titan.png) | ![Entry over Venus](docs/planets/venus.png) | ![Entry over Mars](docs/planets/mars.png) |

Each one has its own gravity, atmosphere and entry speed; the left panel shows the values in use.

### There are two modes

`edl_core::workshop` reproduces the notebooks exactly — flat ground, constant flight-path angle,
no lift, constant drag coefficients, instant parachute, and a landing phase solved with the
Tsiolkovsky and thrust-to-weight formulas. Its tests check all 25 planet × vehicle combinations
against values produced by running the original notebooks.

`edl_core::flight` is what the playground animates:

| | Workshop notebooks | Full simulation |
|---|---|---|
| Planet | Flat | Round, inverse-square gravity |
| Trajectory | Fixed angle (entry), vertical (parachute) | Free 2D motion in the plane of flight |
| Lift | None | Lift-to-drag ratio with a held bank angle (MSL ≈ 0.24) |
| Drag | Constant Cd | Cd varies with Mach for the capsule and the disk-gap-band canopy |
| Parachute | Full area instantly | Finite fill time and overinflation, so the opening load emerges |
| Heating | — | Sutton–Graves stagnation heat flux and heat load |
| Landing | Two formulas | Flown: guided, throttled, propellant burns off, touchdown speed checked |
| Integration | Euler, adaptive step | RK4, step sized to the drag time constant |

The atmosphere stays exponential, with the workshop's surface density and scale height, and the
speed of sound is constant per planet.

### Assumptions to know about

These are in one place each, as named constants:

- **Entry angles** (`planet.rs`). On a round planet the notebooks' 1.5°–4.5° angles skip back out
  of the atmosphere, so the full model uses angles from real missions where one exists
  (MSL 15.5° for Mars, Huygens 65° for Titan). The notebooks' angles stay in `workshop_entry_angle_deg`.
- **Planet radii** (`planet.rs`). Real values; Kepler-452b is estimated at 1.63 Earth radii.
- **Jettisoned masses** (`flight/sim.rs`). Heat shield 6 % of dry mass (from the notebooks);
  backshell and canopy 10 % (assumed). The bare lander's frontal area is half the shield's.
- **Guidance** (`flight/guidance.rs`). Lights the engines once braking needs 95 % of full thrust,
  brakes to 0.75 m/s at 20 m, then descends at that rate — the sky-crane phase.
- **Touchdown limit** 3 m/s and a **5 % propellant reserve** (for the fly-away) replace the
  notebooks' Δv and burn-time checks, since the landing is now flown rather than estimated.

Because the physics differs, the winners differ too. With the default settings only Earth has a
winner (Atlas) in the full model, while the workshop model finds one on every planet. The
decision sheet shows both scores side by side; explaining the gap is a good discussion topic.

| Atlas lands on Kepler-452b at 0.75 m/s | Huygens' engines can't stop its fall on Earth |
|---|---|
| ![Atlas lowers itself on its engines and touches down gently](docs/touchdown.gif) | ![Huygens fires its engines but hits the ground at 118 m/s](docs/crash.gif) |

![Huygens under its parachute over Titan, where the decision sheet picks it as the lightest vehicle passing the workshop's checks](docs/parachute-titan.png)

## Development

```sh
cargo test --workspace                                   # physics tests, incl. the notebook comparison
cargo run --release -p edl-core --example survey         # decision sheet for every planet
cargo run --release -p edl-core --example trace -- 1 0   # one flight step by step (planet, vehicle)
```

## Credits

Planet and vehicle data, limits and the original model come from the InspiraSTEM 2026 workshop
by Oscar Tejada and Patricia Ortíz. Those values were built for training and are not exact
planetary or mission data.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

The workshop's data and original model, ported in `edl-core`, belong to their authors and are
credited above.
