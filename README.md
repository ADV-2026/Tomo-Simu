# Simple Tomography Simulator

A very simple simulator of how a CT (computed tomography) image is formed,
written in Rust with [egui](https://github.com/emilk/egui). It builds both as a native desktop app and for the web (WebAssembly).

It is a recreation of the classic LabVIEW tomography example: an X-ray source makes one 360° turn around a round body with a hidden test object, and you can watch the image of the interior being formed, projection by projection.

![](assets/tomo.gif)

## What you see

- **Real situation:** the body, the test object, the moving source and the
  edges of the beam.
- **Current scan:** the shadows of the latest projection, smeared back along
  the rays from the source (back-projection).
- **Results:** the sum of all projections so far: the reconstructed image.
- **Sinogram:** one row per projection (0° at the top, 360° at the bottom),
  showing what a detector opposite the source would measure.

## Test objects

Choose one with the **test object** buttons at the top:

- **Christmas tree** (default): three-tier branches, a trunk and four baubles
  of a denser material, so they show up brightest.
- **Snowflake**: six straight arms.
- **3 flaws (classic)**: the three round flaws of the original LabVIEW demo.

## Controls

| Control | Range | Default | Meaning |
|---|---|---|---|
| Run / Pause, Step, Reset | | | run the scan, advance one projection, start over |
| Loop | | off | restart automatically after a full turn |
| Show beam | | on | draw the beam edges in the real-situation view |
| Ramp filter (sharper) | | off | show a filtered back-projection instead of the plain sum |
| filter strength | 0 – 1 | 0.5 | 0 = plain sum, 1 = full ramp filter (crisp, true density values) |
| number of projections | 4 – 1440 | 720 | source positions on the full circle |
| size of the DDA | 16 – 256 | 128 | image size N × N, and number of detector bins |
| shots/s | 1 – 400 | 80 | animation speed, projections per second |

Without the filter, the result is the plain, unfiltered back-projection of the
LabVIEW demo: objects show up but are blurred. With the ramp filter on, every
projection is filtered before it is added. The blur disappears, and at full
strength the values match the real material densities.

## Build and run

You need a [Rust toolchain](https://rustup.rs/).

Desktop:

```sh
cargo run --release
```

Web (WebAssembly), using [Trunk](https://trunkrs.dev/):

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk
trunk serve --release            # open http://127.0.0.1:8080
```

On Windows, `build.cmd` builds both the desktop and the web release
(the web build goes to `dist/`).

Run the tests of the simulation core:

```sh
cargo test
```

## Project layout

```
src/main.rs   entry points for desktop and web
src/app.rs    egui user interface
src/sim.rs    simulation core: phantoms, ray integrals, back-projection, filter (no GUI code)
index.html    page used by Trunk for the web build
assets/       animation and LabVIEW reference screenshots
```

## References

1. R. C. Gonzalez and R. E. Woods, *Digital Image Processing*, 4th ed.
   Pearson, 2018. Chapter 5 covers image reconstruction from projections:
   back-projection, the Radon transform and filtered back-projection.
2. A. Rosenfeld and A. C. Kak, *Digital Picture Processing*, 2nd ed.,
   Vol. 1. Academic Press, 1982. Chapter 8, "Reconstruction", covers
   reconstruction from parallel and fan-beam projections.
