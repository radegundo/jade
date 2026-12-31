# Jade

**Nightfall · The Heron Line** is a first-person shooter built in Rust and Bevy. Three stations stand between you and the last train. The machines wait for your first shot.

![A sentry crosses the red moonlit platform on Boiler Floor](docs/boiler-floor.jpg)

From the repository root, use a [working Rust and Bevy setup](#take-a-walk). On Linux you can keep your earlier runs separate with `export JADE_NIGHTFALL_SLOT=sprint085`.

```sh
cargo run --release --locked -- --nightfall-menu
```

Choose **New run** or open **F3 → Signal Drill** to practise returning fire. Watch the two marks beside the sight. When they close, tap **F** or **right mouse**. A good catch gives you a dash back, even if the bolt misses on its way home.

- **WASD** moves, **mouse** aims and **left click** fires. **Q** switches between the Kestrel and the Kiln.
- Tap **Space** to dash. Hold it with a direction through landing to slide. Release either to brake.
- Combat has rapid flashes and camera movement. Press **V** at the title for Low Motion. Open **F2 → View** for Flashes, Dash Lens, Motion Blur and Station Light.

[Station guide, save slots and controls](docs/Nightfall.md) · [Sound credits](audio/CREDITS.md) · [Build a room in Jade-ed](https://github.com/radegundo/jade-ed/blob/main/docs/Encounters.md)

## Free walk and Relay

Run `cargo run --locked` to open the seven original levels. Jade casts rays across a 2D floor plan to decide which parts of a 3D world to draw. Walk through a doorway and the camera follows the change in floor height.

![Jade level picker with Atrium selected](docs/menu.jpg)

Pick a destination with **↑ / ↓** or **W / S** and press **Enter**, or click a row. The ivory diamond and moss-green bar mark the keyboard selection. Press **Esc** during play to resume, restart or switch levels.

## Try Relay

Choose **Test · Platform 07** and press **T** in play. Hold **W** until the counter reads **1 / 2**. Now back up with **S** through the same door and keep going to the start. Beat your time with **T** or press **C** to explore. All seven maps start in free walk.

- Follow the hollow diamond on the minimap. Its arrow shows which way to cross. At the edge of the inset it points toward a distant goal. Prefer text? The HUD gives the next room, turn and distance. Room numbers start at 1.
- Cross the **marked opening** in the arrow's direction. Stopping on the seam doesn't count. If two doors lead to the same room, only the marked one scores, even on the return. **Rejoin** leads back to the room you need to leave; cross the marked door from there. After the last crossing the diamond marks spawn; get within five units to stop the clock.
- The timer starts at spawn. Esc and focus loss pause both movement and time. Resume keeps the run. Restart from the pause menu or select a level to return to free walk. Best times last only until you close Jade, separately for each map. No saves or map files are written.
- Try **Atrium** for a loop, **Foundry** for a switchback, **Tidal** for three branches or **Sample** for a straight run to the cinema screen. On custom maps, Relay follows paired doors with enough headroom. It cannot plan around arbitrary obstacles. No reachable door? Free walk stays available.

## Take a walk

Use a recent stable Rust toolchain with Cargo and a graphics-capable desktop. The checked-in lockfile was tested on Linux with Rust 1.96.1 and Bevy 0.19.0. On Linux, install [Bevy’s native build dependencies](https://github.com/bevyengine/bevy/blob/v0.19.0/docs/linux_dependencies.md) first.

```sh
cd jade
cargo run --locked
```

Run from the repository root so Jade can find `assets/maps/`. The game opens at 1920 × 1080. The mouse locks when play starts. The first build compiles Bevy. For a clean view, hide the HUD and minimap separately with **F1** and **M**.

| Control | Action |
| --- | --- |
| W / S | Move forward / backward |
| A / D | Strafe left / right |
| Mouse | Turn and look up or down |
| Hold Shift | Sprint while moving |
| T | Start or retry Relay at spawn |
| C | Cancel or dismiss Relay without moving. On that frame C overrides R, T, movement and mouse look; held movement resumes next frame |
| R | End Relay and reset position, heading and pitch |
| Esc | Pause to restart or change maps. Press Esc again or click Resume to continue |
| F1 | Toggle the HUD including directions, clock, best, FPS and key hints |
| M | Toggle the minimap independently and skip its ray casts while hidden |

Switching windows releases the cursor. The resume prompt appears even with the HUD hidden. Refocusing alone doesn't resume. Press **Esc** or choose **Resume**, then give your next movement or Relay command after the cursor locks. A failed level selection leaves the menu open; resume to keep your run.

**In Test:** keep the starting view and hold **W** briefly toward the opening. The stairs climb seven units to a landing beneath the clock. Walk between the cyan lines on the minimap. Amber marks solid obstacles; blue-gray marks overhead structures. Watch the red fan on the minimap: it stops at the current sector’s boundary, while the 3D visibility check continues through portals.

Try walking underneath the suspended deck at `(70, 80)`. Low luggage and solid walls block the way. [Collision](src/collision.rs) sweeps a disc with a 0.65-unit radius along each axis, including around the ends of wall segments. Leave room for it at corners. Use your desktop’s close-window shortcut to exit.

![Platform 07. Go east from the white arrow to the clock, then return west through the same gate.](docs/test-map.svg)

The hatched square marks the overhead deck. The two gold lines show opposite trips through the same doorway.

## Choose a route

The diamond points toward the next gate. Look for an open path around each obstacle. Press **Esc** to pause in the current room. **Resume** continues your run. **Restart** takes you back to spawn in free walk.

![Quiet Courtyard pause menu for Foundry with Resume selected](docs/pause.png)

- **Observatory** (`--map observatory`): go straight under the hanging Sun to (94, 50) **before** turning left. Cutting straight toward the second diamond can catch a vane. The blue shortcut to room 5 doesn't skip gates; follow **Rejoin** to room 2.
- **Sunken Cloister** (`--map cloister`): follow the four drops east, then turn left at (178, 50). In room 7 the exit is on the wall you entered through. Go wide around the north end of the screen, or cross the narrow slot west at y=238. Both lines use the same gates.

![Platform 07: the raised station clock seen from the ticket hall.](docs/jade.png)

| Foundry | Tidal |
| --- | --- |
| ![Furnace grilles, striped barriers and grating](docs/foundry.jpg) | ![Portholes and tiled pilings along the boardwalk](docs/tidal.jpg) |
| Follow the striped lintels past the furnaces. Turn back at the end of the line. | Pause at the fork to see the aquarium panels. Clear both side piers before the last dock. |

| Sample | Observatory | Sunken Cloister |
| --- | --- | --- |
| ![Airship over the cinema skyline](docs/matinee.jpg) | ![The sun suspended above the rotunda](docs/observatory.jpg) | ![A submerged court with tiled columns](docs/cloister.jpg) |

## Walk the Atrium

![Atrium: a glass garden with tiled arches, planted basins and brass columns](docs/atrium.png)

```sh
cargo run --locked -- --map atrium
```

Start at the white arrow in the glass court, facing east. Turn right and head south through **1** to `(50, 10)`. Turn right again and head west through **2** to `(10, 10)`. Follow the gold arrows clockwise around the garden. **10** takes you back through the door you started from.

![Atrium plan with the ten crossings of its nine-room circuit](docs/atrium.svg)

The visibility pass reuses its previous result when the player, view frustum, map and mesh references are unchanged. Movement and changes in viewing direction still trace the full fan.

## How the renderer works

1. **Build once per level.** [The map loader](src/map/save.rs) reads the JSON format shared with [Jade-ed](https://github.com/radegundo/jade-ed), the companion editor. [The renderer](src/render.rs) builds textured meshes for walls, floors, ceilings, portal steps and obstacles.
2. **Trace the view.** [Ray intersections](src/ray.rs) locate the nearest wall for each direction. When that wall has a back side, the renderer continues into the neighboring sector and tracks visits per ray to prevent loops. All crossings share one 300-unit range. The horizontal span accounts for the pitched camera’s corners, not just the center line.
3. **Show the visible geometry.** Bevy draws the selected meshes. Once a ray reaches a room, the renderer submits its complete props and lets the depth buffer resolve thin glimpses through doorways. A portal step shared by two rooms stays visible if either room’s walls are visible. The [minimap](src/map/relative_map.rs) draws the plan relative to the player.

## Switch levels

From the repository root:

```sh
cargo run --locked -- --list
cargo run --locked -- --check sample
cargo run --locked -- --map sample
cargo run --locked -- --help
```

Only play opens a window. Check runs the same JSON and geometry validation as play and reports map counts; it does not load texture files or test rendering. Both explicit modes exit nonzero on errors, without substituting a different level. Names accept ASCII letters, digits, underscores and hyphens only.

| Game file | Destination | Rooms | Obstacles | Relay gates |
| --- | --- | ---: | ---: | ---: |
| [`atrium`](assets/maps/atrium.json) | Glass garden | 9 | 35 | 10 |
| [`foundry`](assets/maps/foundry.json) | Furnace zigzag | 8 | 39 | 14 |
| [`tidal`](assets/maps/tidal.json) | Forked docks | 10 | 62 | 18 |
| [`test`](assets/maps/test.json) | Platform 07 · `station` in Jade-ed | 2 | 38 | 2 |
| [`sample`](assets/maps/sample.json) | Midnight Matinee | 3 | 42 | 4 |
| [`observatory`](assets/maps/observatory.json) | The Hanging Sun | 8 | 45 | 8 |
| [`cloister`](assets/maps/cloister.json) | Sunken Cloister | 10 | 171 | 10 |

Gate counts include returns. Obstacles include overhead structures you can pass under.

For a custom level, put the JSON in `assets/maps/` and use the filename without `.json`. Sector IDs must match their zero-based positions. Start the layout around the fixed spawn at `(50, 50)`. Use closed, ordered wall loops, paired portals and texture paths relative to `assets/`. The picker uses `test` as its backdrop, falling back to an embedded `sample` if necessary.

Keep spawn clear of solid sector walls, door jambs, closed portals and blocking interiors. An open seam is fine. For a room or doorway, the camera height (floor + 1.6, rounded to single precision) must be strictly above the floor and below the ceiling. At a door use the higher floor and lower ceiling. A closed link away from spawn can stay in the map, but neither walking nor Relay can use it.

## Menu art

The [level picker and pause menu](src/menu/art.rs) share the [Quiet Courtyard background](src/menu/courtyard.png), generated with OpenAI image generation. The game draws the beveled rows, ivory cursor and [bitmap lettering](src/menu/lettering.rs) as the selection changes. The buttons use the same coordinates as the artwork. Everything is embedded in the game so custom map folders can use the same menus.

## Textures

All seven destinations use original images in [`assets/jade`](assets/jade). They need neither the older `assets/TEXTURES` collection nor the two loose PNGs from the full repository. No redistribution license was found for that collection; do not assume those files are free to reuse.

- Give each side of a partition its own finish. Only the side facing the viewer draws. A shared step and lintel have one owner and are visible from either room. Their vertical edges split at the same heights as the jambs so the light samples meet.
- [Surface rules](src/surface.rs) keep floor and ceiling tiles on a 16-unit world grid. Wall repeats round to whole tiles, roughly 12 units each. A picture named `jade/panel_*.png` fills one wall instead of repeating. Distance filtering and [baked vertex colors](src/lighting.rs) keep fine detail steady without a second layer of geometry.
- Platforms in `test` and `sample` use [stair flights](src/stairs.rs). The rail and cinema textures replace the lower door face with a walkable run, not a second layer over the step. The camera follows the climb; the sides are solid. Cross the top to pass a Relay gate.
- After editing, approach each doorway from both sides, look up and down, then walk through. Check the same view at rest and in motion: a valid JSON file alone cannot catch a flickering seam.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

The tests exercise Relay crossings, picker and command-line selection, pause, focus loss, reset, session bests, invalid vertex and portal references, minimap orientation, collision, camera timing, ray range and shared portal visibility. They run without opening a window. Keep all seven maps and `assets/jade/` in place when running the suite. Tests include shared partitions, pitched views, doorway edges, obstacle caps, material orientation and distance filtering.
