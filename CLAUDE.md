# CLAUDE.md

Guidance for Claude (and other coding agents) working in this repository.
See also `AGENTS.md` (project overview, LabVIEW reference screenshots).

## What this is

**Simple Tomography Simulator**: a Rust/egui recreation of the LabVIEW
"Tomography" example. An X-ray source makes one 360° acquisition around a round
body (the unit circle) that contains a test object. The GUI animates the beam,
the per-take back-projection ("current scan"), the accumulated reconstruction
("results") and the sinogram, so you can watch CT image formation in progress.

Targets: native desktop and web (WASM via Trunk), from the same code.

## Test objects (phantoms)

Selected with the **"test object"** radio buttons at the top of the window;
switching restarts the acquisition.

| Phantom | Enum | Contents |
|---|---|---|
| **Christmas tree** (default) | `Phantom::ChristmasTree` | three-tier foliage polygon (non-convex, density 1.0), trunk rectangle (1.5), four round baubles (2.0) overlapping the foliage; no star. Sized to fill the body with a margin (max radius ≈ 0.89) |
| Snowflake | `Phantom::Snowflake` | one non-convex 18-vertex polygon: six straight arms, length 0.8, width 0.12, density 1.0 (`snowflake_outline`) |
| 3 flaws (classic) | `Phantom::ClassicFlaws` | the original LabVIEW phantom: three round flaws, density 1.0 |

`Phantom::default()` and `Tomograph::new()` both give the Christmas tree. Use
`Tomograph::with_phantom(n, takes, phantom)` for an explicit choice.

## Layout

```
Cargo.toml      eframe 0.37, edition 2024; wasm-only deps under cfg(target_arch = "wasm32")
build.cmd       release build: desktop (cargo) + web (trunk, --public-url .)
index.html      Trunk entry page (canvas id "the_canvas_id")
index.opt       same page with data-wasm-opt="2" (optimised WASM build)
src/main.rs     entry points: native eframe::run_native / wasm eframe::WebRunner
src/app.rs      egui front end (TomoApp): controls, phantom view, scan/result images, sinogram
src/sim.rs      simulation core, NO GUI dependencies (keep it that way)
assets/         README images: LabVIEW block diagrams, tomo_simu.gif
```

## Simulation model (`src/sim.rs`)

- World coordinates: body is the unit circle, y up. Images are `n × n`,
  row-major, row 0 = top (y = +1), covering [-1, 1]².
- `Object { shape, density, color }`; `Shape::Circle(Circle)` or
  `Shape::Polygon(Vec<(f32, f32)>)` (simple polygon, may be non-convex).
- Attenuation of a ray = Σ chord length × density over all objects.
  - circles: `cut_length` (port of LabVIEW "Cut Length.vi", slope-free form);
  - polygons: `polygon_cut_length` (sort edge crossings, sum alternate intervals).
- `Tomograph::step()` acquires one take:
  - one sinogram row: a fan of `detectors` rays spanning ±90° around the ray
    to the body centre (display only);
  - for each pixel inside the body, the attenuation along source→pixel is
    written to `scan` and added to `result` (unfiltered back-projection, as
    in LabVIEW — blurry);
  - a parallel-beam projection at the same angle (`detectors` bins over
    s ∈ [-1, 1]) is filtered with H(f) = |f|^a · Hann(f) (`filter_kernel`,
    inverse DFT over 2N points, then `convolve`) and back-projected into
    `result_filtered` (weight ½·2π/takes). `a` = `filter_strength`,
    default `DEFAULT_FILTER_STRENGTH` = 0.5: deliberately gentle, halfway
    between the blurry plain sum (a = 0) and full FBP (a = 1, values ≈ true
    density, very crisp). Negative undershoot is clamped by `to_rgb`.
    `set_filter_strength` rebuilds the kernel and restarts the scan.
  - Why parallel, not fan-beam FBP: the source sits on the body rim, so the
    fan-beam 1/L² weight explodes for pixels next to the source.
- `polygon_cut_length` runs per pixel per take: keep it allocation-free
  (stack buffer, max 64 crossings).
- `Object::shadow_edges(src)` gives the angular extent of an object seen from
  the source; the GUI draws these as the beam rays.
- `triangulate` (ear clipping) exists only so the GUI can fill non-convex
  polygons — egui's path fill handles convex shapes only.
- `to_rgb` / `colormap`: black → blue → white ramp, normalised per image.

All objects must lie inside the body with some space to the rim (test
`phantoms_fit_inside_body` checks radius < 0.92). When adding a phantom: add an enum variant, extend
`Phantom::ALL`, `label()`, `caption()`, `objects()`, and the description text
in `TomoApp::controls`. Non-convex polygons are fine (chords and drawing
both handle them); polygons must be simple (no self-intersection).

## Build & run

```sh
cargo run --release                 # desktop
cargo test                          # unit tests (sim.rs)
trunk serve --release               # web; needs: rustup target add wasm32-unknown-unknown, cargo install trunk
build.cmd                           # Windows release build of both
```

## GUI controls

Top to bottom: test object radio buttons; then one control row (wraps only
when the window is very narrow), grouped into compact columns so it stays
short and leaves no blank space above the images:

```
Run Step Reset ☐Loop ☐Show beam | ☐Ramp filter (sharper) | number of projections | size of the DDA
                                 | filter strength       | [slider]              | [slider]
                                 | [slider]              |                       | shots/s
                                 |                       |                       | [slider]
```

**Ramp filter (sharper)** (default **off**): "results (filtered)" shows
`result_filtered`; off shows the plain `result` sum, like LabVIEW; toggling
needs no restart. Default off so the app starts like the LabVIEW demo.
A fan-beam (cone) variant of the filtered result, with streaks matching the
current scan, was tried and reverted: the parallel-beam version looked better.
Every slider has its caption **above** it:

| Caption | Field | Range | Meaning |
|---|---|---|---|
| number of projections | `takes` | 4 – 1440 (default 720) | source positions on the full circle (LabVIEW "number of takes") |
| size of the DDA | `points` | 16 – 256 (default 128) | reconstruction grid size N × N and number of detector bins (LabVIEW "number of points") |
| shots/s | `speed` | 1 – 400 (default 80) | animation speed, projections acquired per second |
| filter strength | `filter_strength` | 0 – 1, step 0.05 (default 0.5) | exponent a of the \|f\|^a filter; greyed out when the ramp filter is off; changing restarts the scan |

Changing projections or DDA size restarts the acquisition. The status line
shows "projection i / N" and the source angle. In code the old names (`take`,
`takes`, `points`) are kept; only the UI wording changed.

Cost per take ≈ N² + 2·N ray integrals; at N = 256 a take takes a few ms
natively, so high shots/s values lag (the frame loop caps at 0.1 s of work).

## Conventions

- egui 0.37 API: `eframe::App::ui(&mut self, ui, frame)`; textures use
  `TextureOptions::NEAREST` to keep the blocky LabVIEW pixel look.
- Defaults: 720 projections, DDA size 128 (LabVIEW used 360 / 70).
- Keep `sim.rs` free of egui/eframe so it stays unit-testable without a GUI.
- Run `cargo test` and `cargo clippy` after changes to the core; check the
  web build still compiles when touching `main.rs` or dependencies.
