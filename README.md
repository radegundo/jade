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

Run from the repository root so Jade can find `assets/maps/`. The window is fixed at 1920 × 1080 and opens a level picker. Use **↑ / ↓** or **W / S** and **Enter**, or click a level. The mouse locks when play starts. The first build compiles Bevy. The sparse checkout skips the legacy texture archive; a regular clone also works.

| Control | Action |
| --- | --- |
| W / S | Move forward / backward |
| A / D | Strafe left / right |
| Mouse | Turn and look up or down |
| Hold Shift | Sprint while moving |
| R | Reset position, heading and pitch |
| Esc | Pause to restart or change maps. Press Esc again or click Resume to continue |
| F1 | Toggle level, movement status, FPS and key hints |
| M | Toggle the minimap independently and skip its ray casts while hidden |

Switching windows releases the cursor. The resume prompt appears even with the HUD hidden.

**In Test:** keep the starting view and hold **W** briefly toward the opening. The second room is seven units higher. Watch the red fan on the minimap: it stops at the current sector’s boundary, while the 3D visibility check continues through portals.

Solid walls and low boxes stop you. Walk under the suspended platform, or cross the portal to step up into the second room. [Collision](src/collision.rs) sweeps a point along each axis, so fast movement cannot skip a thin wall. This is a rendering experiment, not a full physics simulation. Use your desktop’s close-window shortcut to exit.

![Floor plan with example sight lines, obstacles and the step between rooms.](docs/test-map.svg)

## Choose a route

![Jade level picker with Atrium selected](docs/menu.jpg)

| Foundry | Tidal |
| --- | --- |
| ![Furnace grilles, striped barriers and grating](docs/foundry.jpg) | ![Portholes and tiled pilings along the boardwalk](docs/tidal.jpg) |
| Follow the orange grates uphill. Turn at the furnaces, then descend under the striped lintel. | Walk under the blue canopy. Take either side pier or continue straight to the raised dock. |

## Walk the Atrium

![Atrium: a raised copper gallery seen from the central court](docs/atrium.png)

```sh
cargo run --locked -- --map atrium
```

Walk through the copper doorway and under the hanging block. Turn right, then follow the perimeter back to the gallery. The three wall finishes identify the wings. Each of the twelve passages works in both directions.

![A route through all nine rooms](docs/atrium.svg)

The visibility pass reuses its previous result when the player, view frustum, map and mesh references are unchanged. Movement and changes in viewing direction still trace the full fan.

## How the renderer works

1. **Build once per level.** [The map loader](src/map/save.rs) reads the JSON format shared with [Jade-ed](https://github.com/radegundo/jade-ed), the companion editor. [The renderer](src/render.rs) builds textured meshes for walls, floors, ceilings, portal steps and obstacles.
2. **Trace the view.** [Ray intersections](src/ray.rs) locate the nearest wall for each direction. When that wall has a back side, the renderer continues into the neighboring sector and tracks visits per ray to prevent loops. All crossings share one 300-unit range.
3. **Show the visible geometry.** Bevy draws the selected meshes. A portal step shared by two rooms stays visible if either room’s walls are visible. The [minimap](src/map/relative_map.rs) draws the plan relative to the player.

## Switch levels

From the repository root:

```sh
cargo run --locked -- --list
cargo run --locked -- --check sample
cargo run --locked -- --map sample
cargo run --locked -- --help
```

Only play opens a window. Check runs the same JSON and geometry validation as play and reports map counts; it does not load texture files or test rendering. Both explicit modes exit nonzero on errors, without substituting a different level. Names accept ASCII letters, digits, underscores and hyphens only.

| Name | Layout |
| --- | --- |
| [`test`](assets/maps/test.json) | Two sectors, two obstacles and a raised room |
| [`sample`](assets/maps/sample.json) | Three sectors connected by two portals |
| [`atrium`](assets/maps/atrium.json) | Nine sectors and twelve obstacles |
| [`foundry`](assets/maps/foundry.json) | Eight rooms on a stepped furnace line |
| [`tidal`](assets/maps/tidal.json) | Ten rooms with a three-way junction |

For a custom level, put the JSON in `assets/maps/` and use the filename without `.json`. Sector IDs must match their zero-based positions. Start the layout around the fixed spawn at `(50, 50)`. Use closed, ordered wall loops, paired portals and texture paths relative to `assets/`. The picker uses `test` as its backdrop, falling back to an embedded `sample` if necessary.

## Textures

The test and sample levels use five original panel designs in [`assets/jade`](assets/jade). The older `assets/TEXTURES` collection and the two loose PNGs are not required. No redistribution license was found for that collection in the repository; do not assume those files are free to reuse.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The tests exercise the bundled maps, invalid vertex and portal references, minimap orientation, collision, camera timing, ray range and shared portal visibility. They run without opening a window.
