<h1 align="center"><img src="docs/jade.svg" width="430" alt="Jade Nightfall"></h1>

<p align="center">
  <a href="#play">Play</a> ·
  <a href="docs/Preview.md">Weapons and crews</a> ·
  <a href="#other-ways-to-play">Other modes</a> ·
  <a href="https://github.com/radegundo/jade-ed">Map editor</a> ·
  <a href="#releases">Releases</a>
</p>

Jade is a first-person shooter built in Rust and Bevy. In **Nightfall · The Heron Line**, you have three stations to cross before the last train leaves. The mechanical herons wait for your first attack. Take a look around while it’s quiet.

**Nightfall Preview opens by default.** Try eight weapons against 16 machines in Practice, or start a run through the stations.

| Shrike at Boiler Floor | Encore on the far platform |
| --- | --- |
| ![Two hands on Shrike, facing the Surveyor under the red moon](docs/preview-shrike.png) | ![Fragments from a shot core striking a machine during a red impact frame](docs/preview-encore.png) |

## Play

Build from source with stable Rust, Cargo and Git. You’ll need a desktop with a graphics driver. On Linux, install [Bevy’s native dependencies](https://github.com/bevyengine/bevy/blob/v0.19.0/docs/linux_dependencies.md) first.

```sh
git clone --depth 1 https://github.com/radegundo/jade.git
cd jade
cargo run
```

Already have a checkout? On `master`, run `git pull --ff-only` to get the latest changes, then `cargo run`. Cargo builds the source on your computer. For an optimized build, use `cargo run --release --locked`.

Choose **New run** to start at Boiler Floor. For a quick fight, press **F3** at the title, then **1** and **Enter** to face Stilt’s crew. Swing the sword to wake the station.

Combat has rapid flashes and camera movement. Press **V** at the title for **Low Motion**. **F2** opens settings and **F5** lets you remap controls.

## Preview controls

A thin red line follows each active machine. Watch the top of the screen when the firing stops. Turn until the white chevron meets the centre notch, then follow it around cover. A triangle warns of a gate that wakes a guard. A train marks the platform. Hold **F1** for directions in words.

| Action | Default control |
| --- | --- |
| Move and aim | WASD and mouse |
| Attack / weapon ability | Left click / right click |
| Airborne scope | With Trestle, jump first and then hold right click. The ring can start 150 ms after takeoff. Holding aim before the jump keeps normal speed. |
| Reload | R. Switch weapons to cancel. |
| Switch weapons | 1–8 or scroll. Tap Q for the last weapon or hold Q for the wheel. |
| Draw Shrike | 1, E or the rear mouse thumb button |
| Parry | With Shrike drawn, tap right click as the bolt reaches you. |
| Jump / slide | Tap Space twice to double jump. Left Ctrl slides. Jump out of a slide and tap as you land to carry speed. |
| Dash / wall slide | Left Shift dashes on the ground or in the air. Steer into a wall while falling to slide, then dash to kick away. |
| Grapple | F. Aim at a machine or the scenery. |

**Shrike** starts low in both hands. Hold left click to follow the downward cut with a rising one. Right click turns either cut into a parry. Watch the hilt kick back as it catches the bolt. The left hand lets go when you fire the hook.

A parry repairs you. A close dodge restores ammunition. Green marks a repair, yellow marks an ammo gain and red means damage.

### Three shots to try

| Trick | How to land it |
| --- | --- |
| Brass Choir | Fire Grapnel (**2**), reload and watch for the empty hull. Switch to Kestrel (**8**) and shoot the brass in the air. |
| Last Stop | Parry with Shrike, draw Kestrel and shoot the returning bolt. It can punch through two machines. |
| Encore | From the starting line at Boiler Floor, shoot the middle bird once with Kestrel. Switch to Grapnel and right click. Draw Kestrel again and hit the hot core as it rises out of the wreck. |

The [field guide](docs/Preview.md#trick-shots) covers the double ejection, the return window and how to chain Encore.

**Watch the reload.** Fire one shot with **7**, then press **R**. The magazine coming out has two brass marks. The full one going in has three. Try **6** to see Sawbill’s wheel brake, come off the axle and turn in the glove.

**Try the Surveyor.** Press **F3**, **3**, then **Enter** at the title. Swing once. Watch the four jaws around its lamp close. When they stop, dash across the beam or face the lamp and tap right click with Shrike to send the shot back. The [field guide](docs/Preview.md) covers each crew and all seven gun reloads.

## Other ways to play

| Mode | Run from the repository root |
| --- | --- |
| Nightfall Preview | `cargo run` |
| [Regular Nightfall campaign](docs/Nightfall.md) | `cargo run --no-default-features -- --nightfall-menu` |
| [Free walk and Relay](#free-walk-and-relay) | `cargo run -- --free-walk` |
| One encounter, skipping the title | `cargo run -- --nightfall nf_gallery` |

Preview keeps progress and settings in `preview087`. The regular campaign uses `main` and has its own controls. Both respect explicit save overrides. Running `cargo run --no-default-features` without a game option opens the original level picker.

Use [Jade-ed](https://github.com/radegundo/jade-ed/blob/main/docs/Encounters.md) to repaint a station. Press **F6** in the encounter workshop to change the masonry and reflected light, then **Apply** and **Playtest**.

## Releases

The [latest source on master](https://github.com/radegundo/jade/tree/master) launches Preview with `cargo run`. See [GitHub Releases](https://github.com/radegundo/jade/releases) for tagged versions.

The two older snapshots below predate the shortcut. Extract either ZIP, open its folder and run `cargo run --release --locked -- --nightfall-menu`.

| Build | Highlights | Source |
| --- | --- | --- |
| [08.6](https://github.com/radegundo/jade/tree/370131cfb2a2f44e452da0c0b2d6cccbeb24e08f) | [Folding shield](docs/catch.jpg), [station colours](docs/boiler-floor.jpg), moving signals at the screen edges | [ZIP](https://github.com/radegundo/jade/archive/370131cfb2a2f44e452da0c0b2d6cccbeb24e08f.zip) |
| [08.5](https://github.com/radegundo/jade/tree/5bff546742096d542ef5c5810859b9a1000583c8) | Directional bolt impacts and the earlier counter animation | [ZIP](https://github.com/radegundo/jade/archive/5bff546742096d542ef5c5810859b9a1000583c8.zip) |

## Free walk and Relay

Run `cargo run -- --free-walk` to open the [original level picker](docs/menu.jpg). Choose a map with **↑ / ↓** and **Enter**. Use **Shift** to sprint, **F1** to hide the HUD, **M** to hide the minimap and **Esc** to [pause or change maps](docs/pause.png).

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
cargo test --locked --no-default-features
cargo clippy --locked --all-targets -- -D warnings
```

</details>

## Credits and licence

Nightfall uses an edited version of **Eyesplit** by Shane Ivers under CC BY 4.0. See the [music and field recording credits](audio/CREDITS.md) and [machine sounds](audio/hunt/CREDITS.md). The [original menus](src/menu/art.rs) combine an [OpenAI-generated background](src/menu/courtyard.png) with [bitmap lettering](src/menu/lettering.rs).

Jade has no project-wide licence. The seven free walk maps use [original textures](assets/jade). The older `assets/TEXTURES` collection has no documented redistribution licence.
