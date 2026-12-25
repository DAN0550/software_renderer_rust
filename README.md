# Rust Software Renderer

Computer graphics from scratch: from a single 2D triangle to 3D teapots with shadows, all on the CPU.

I wrote these while learning Rust and how 3D rendering works. They are hobby projects, not polished software.

| Folder | What it is | Originally written |
|---|---|---|
| `shadow_teapot_renderer` | Two teapots with lighting and shadows. The main and latest working version | August 2025 to January 2026 |
| `earlier_versions` | Past versions, from oldest to newest below | April to August 2025 |
| `simd_attempts` | Attempts at using Intel SIMD intrinsics. None of them work as intended, if at all :P | October to December 2025 |

[HISTORY.md](HISTORY.md) describes what each version added.

## Running them

You need [Rust](https://rustup.rs). Go into the folder you want and run it from there, because some of them load `teapot.obj` from the current folder:

```bash
cd shadow_teapot_renderer
cargo run --release
```

Use `--release`, or it will be very slow. On Linux you may need these packages first:

```bash
sudo apt install libxkbcommon-dev libwayland-cursor0 libwayland-dev
```

Tested on Linux with stable Rust 1.98.1.

## Controls

| Keys | Action |
|---|---|
| W A S D | Move |
| E / Q | Up / down |
| I J K L | Look around |
| G | Start or stop the spinning (`shadow_teapot_renderer` and `block_teapot_renderer` only) |
| Esc | Quit |

## Earlier versions

| Folder | What it shows |
|---|---|
| `first_triangle` | One flat white triangle drawn using barycentric coordinates |
| `software_cube` | A cube with a movable camera. T and Y turn it. E and Q are swapped |
| `rainbow_cube` | A spinning cube with blended colors |
| `rainbow_cube_parallel` | The same cube, drawn on several threads |
| `blinn_phong_teapot` | A shiny teapot with lighting, but no shadows |
| `block_teapot_renderer` | The same scene as the main version, drawn a different way |

In `rainbow_cube_parallel`, set `PARALLEL` to `false` in `src/main.rs` to use one thread instead.

### How the block version differs from the main one

Both split the screen into bands of rows and draw the bands on several CPU threads.

- `shadow_teapot_renderer` draws each triangle straight into every band it touches. It goes over the triangle twice: once for depth, then once for color.
- `block_teapot_renderer` first draws each triangle once, into its own small image, with many triangles processed simultaneously. Then it merges those images into the bands, keeping whatever is closest.

The block version processes triangles independently, so it lights every pixel and only decides which ones to show afterwards, with a depth test. The main version does the depth test before lighting, so it can skip pixels that are already covered, but the triangles within each band have to be drawn one after another. The end result is identical.

## Changes since then

In December 2026 I renamed the projects and made small changes so the working ones build on stable Rust. Also fixed:

- a crash in `shadow_teapot_renderer` when an object is outside the area covered by the shadow map
- black lines across the picture in `block_teapot_renderer`
