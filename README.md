<h1 align="center"><img src="docs/jade.svg" width="430" alt="Jade Nightfall"></h1>

<p align="center">
  <a href="#play">Play</a> ·
  <a href="docs/Preview.md">Preview</a> ·
  <a href="docs/Nightfall.md">Controls and stations</a> ·
  <a href="https://github.com/radegundo/jade-ed">Map editor</a> ·
  <a href="#releases">Releases</a>
</p>

Jade is a first-person shooter built in Rust and Bevy. In **Nightfall · The Heron Line**, you have three stations to cross before the last train leaves. The mechanical herons wait for your first shot. Take a look around while it’s quiet.

| Boiler Floor | Returning a bolt |
| --- | --- |
| ![Three herons over the tracks beneath a red moon](docs/boiler-floor.jpg) | ![The folding shield opens on the left as a bolt turns back](docs/catch.jpg) |

## Play

Build from source with stable Rust, Cargo and Git. You’ll need a desktop with a graphics driver. On Linux, install [Bevy’s native dependencies](https://github.com/bevyengine/bevy/blob/v0.19.0/docs/linux_dependencies.md) first.

```sh
git clone --depth 1 https://github.com/radegundo/jade.git
cd jade
cargo run --release --locked -- --nightfall-menu
```

Choose **New run**. Move with **WASD**, aim with the mouse and fire with **left click**. Press **Q** to switch guns. Tap **Space** to dash or hold it with a direction through landing to slide.

Combat has rapid flashes and camera movement. Press **V** at the title for **Low Motion**. Open **F2 → View** to adjust individual effects.

## Preview

Try all eight weapons against 16 machines in Practice. Catch a bolt to recover health or dash through danger to earn ammunition. The Preview uses a separate save slot by default.

```sh
cargo run --release --locked --features preview -- --nightfall-menu
```

Press **F3**, then **1** and **Enter** to meet Stilt. Hold **Q** to choose a weapon. See [the field guide](docs/Preview.md) for all four crews, weapon abilities, and key bindings.

## Combat and editing

- A folding shield catches incoming fire. When the marks beside the sight close, tap **F** or **right click**. A catch refills your dash. Try **F3 → Signal Drill** to practise.
- The Kestrel has a moving hammer and an eight-sided brass drum. Watch the flats turn under the station lights.
- [Jade-ed](https://github.com/radegundo/jade-ed/blob/main/docs/Encounters.md) lets you repaint a station. Press **F6** in the encounter workshop to change the masonry and reflected light, then **Apply** and **Playtest**.

## Releases

For either source snapshot, extract the ZIP, open its folder and run `cargo run --release --locked -- --nightfall-menu`. There are no prebuilt binaries on [GitHub Releases](https://github.com/radegundo/jade/releases) yet.

| Build | Highlights | Source |
| --- | --- | --- |
| [08.6](https://github.com/radegundo/jade/tree/370131cfb2a2f44e452da0c0b2d6cccbeb24e08f) | Folding shield, station colours, moving signals at the screen edges | [ZIP](https://github.com/radegundo/jade/archive/370131cfb2a2f44e452da0c0b2d6cccbeb24e08f.zip) |
| [08.5](https://github.com/radegundo/jade/tree/5bff546742096d542ef5c5810859b9a1000583c8) | Directional bolt impacts and the earlier counter animation | [ZIP](https://github.com/radegundo/jade/archive/5bff546742096d542ef5c5810859b9a1000583c8.zip) |

## Free walk and Relay

Run `cargo run --release --locked` from the repository root to open the [original level picker](docs/menu.jpg). Choose a map with **↑ / ↓** and **Enter**. Use **Shift** to sprint, **F1** to hide the HUD, **M** to hide the minimap and **Esc** to [pause or change maps](docs/pause.png).

For a first Relay, choose **Test · Platform 07** and press **T**. Walk forward through the gate until you see **1 / 2**. Back up through the same gate and return to the start. Press **T** to retry or **C** to explore.

<details>
<summary>Seven routes, maps and screenshots</summary>

Follow the hollow diamond and cross the marked opening in the arrow’s direction. **Rejoin** leads back to the room you need to leave. Finish within five units of spawn. Pausing or switching windows stops the clock. Best times last until you quit.

| Map | Route | Gates |
| --- | --- | ---: |
| [Atrium](assets/maps/atrium.json) | Turn right in the [glass court](docs/atrium.png) and follow the [clockwise loop](docs/atrium.svg). | 10 |
| [Foundry](assets/maps/foundry.json) | Follow the [striped lintels](docs/foundry.jpg) and double back past the furnaces. | 14 |
| [Tidal](assets/maps/tidal.json) | Clear both side piers before the [last dock](docs/tidal.jpg). | 18 |
| [Platform 07](assets/maps/test.json) | Head for the [clock](docs/jade.png), then return through the [same gate](docs/test-map.svg). This map is `station` in Jade-ed. | 2 |
| [Sample](assets/maps/sample.json) | Go straight towards the [cinema screen](docs/matinee.jpg). | 4 |
| [Observatory](assets/maps/observatory.json) | Pass under the [hanging sun](docs/observatory.jpg) before turning left. | 8 |
| [Sunken Cloister](assets/maps/cloister.json) | Follow the [four drops](docs/cloister.jpg) east and turn left at (178, 50). | 10 |

</details>

<details>
<summary>Custom maps and renderer</summary>

Put `NAME.json` in `assets/maps/`. Use letters, digits, underscores or hyphens. Keep the spawn at (50, 50) clear and leave room for the player’s 0.65-unit [collision radius](src/collision.rs). Try the following with a stock map first.

```sh
cargo run --release --locked -- --list
cargo run --release --locked -- --check sample
cargo run --release --locked -- --map sample
```

The [map loader](src/map/save.rs) checks geometry. Walk through each doorway in both directions to check how the textures meet. The [renderer](src/render.rs) builds meshes once per map. [Rays](src/ray.rs) pass through open doors to find visible rooms. The [minimap](src/map/relative_map.rs) stops its rays at the current room’s boundary.

See [surface mapping](src/surface.rs), [vertex lighting](src/lighting.rs) and [stair flights](src/stairs.rs) for the details. To edit the Kestrel, start with the [Sculta drawing](src/nightfall/models/lock.sculta) and [build notes](docs/Nightfall.md#edit-the-kestrel).

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

</details>

## Credits and licence

Nightfall uses an edited version of **Eyesplit** by Shane Ivers under CC BY 4.0. See the [music and field recording credits](audio/CREDITS.md). The [original menus](src/menu/art.rs) combine an [OpenAI-generated background](src/menu/courtyard.png) with [bitmap lettering](src/menu/lettering.rs).

Jade has no project-wide licence. The seven free walk maps use [original textures](assets/jade). The older `assets/TEXTURES` collection has no documented redistribution licence.
