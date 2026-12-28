# Jade

A first-person rendering experiment in **Rust and Bevy**. Jade casts rays across a 2D floor plan to decide which parts of a 3D world to draw. Walk through a doorway and the camera follows the change in floor height.

![Jade running on Linux: looking across the main room toward the raised copper passage.](docs/jade.png)

## Take a walk

Use a recent stable Rust toolchain with Cargo and a graphics-capable desktop. The checked-in lockfile was tested on Linux with Rust 1.96.1 and Bevy 0.19.0. On Linux, install [Bevy’s native build dependencies](https://github.com/bevyengine/bevy/blob/v0.19.0/docs/linux_dependencies.md) first.

```sh
git clone --filter=blob:none --sparse https://github.com/radegundo/jade.git
cd jade
git sparse-checkout set src assets/maps assets/jade docs
cargo run --locked
```

Run from the repository root so Jade can find `assets/maps/`. The window is fixed at 1920 × 1080 and captures the mouse on startup. The first build compiles Bevy. The sparse checkout skips the legacy texture archive; a regular clone also works.

| Control | Action |
| --- | --- |
| W / S | Move forward / backward |
| A / D | Strafe left / right |
| Mouse | Turn and look up or down |
| F1 | Toggle the FPS counter |

**Try this first:** keep the starting view and hold **W** briefly toward the opening. The second room is seven units higher. Watch the red fan on the minimap: it stops at the current sector’s boundary, while the 3D visibility check continues through portals.

Solid walls and low boxes stop you. Walk under the suspended platform, or cross the portal to step up into the second room. [Collision](src/collision.rs) sweeps a point along each axis, so fast movement cannot skip a thin wall. This is a rendering experiment, not a full physics simulation. Use your desktop’s close-window shortcut to exit.

![Floor plan with example sight lines, obstacles and the step between rooms.](docs/test-map.svg)

## How the renderer works

1. **Build once.** [The map loader](src/map/save.rs) reads the JSON format shared with `jade-ed`, the separate editor. [The renderer](src/render.rs) builds textured meshes for walls, floors, ceilings, portal steps and obstacles.
2. **Trace the view.** [Ray intersections](src/ray.rs) locate the nearest wall for each direction. When that wall has a back side, the renderer continues into the neighboring sector and tracks visits per ray to prevent loops. All crossings share one 300-unit range.
3. **Show the visible geometry.** Bevy draws the selected meshes. A portal step shared by two rooms stays visible if either room’s walls are visible. The [minimap](src/map/relative_map.rs) draws the plan relative to the player.

## Switch levels

Change `MAP_NAME` in [`src/map/save.rs`](src/map/save.rs), then rerun `cargo run --locked`.

| Name | Layout |
| --- | --- |
| [`test`](assets/maps/test.json) | Default · two sectors, two obstacles and a raised room |
| [`sample`](assets/maps/sample.json) | Three sectors connected by two portals |

For a custom level, put the JSON in `assets/maps/` and use the filename without `.json`. Sector IDs must match their zero-based positions. Start the layout around the fixed spawn at `(50, 50)`. Use closed, ordered wall loops, paired portals and texture paths relative to `assets/`. If loading fails, Jade logs the reason and loads an embedded copy of `sample`.

## Textures

Both levels use five original panel designs in [`assets/jade`](assets/jade). The older `assets/TEXTURES` collection and the two loose PNGs are not required. No redistribution license was found for that collection in the repository; do not assume those files are free to reuse.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The tests exercise the bundled maps, invalid vertex and portal references, minimap orientation, collision, camera timing, ray range and shared portal visibility. They run without opening a window.