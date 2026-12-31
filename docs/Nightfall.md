# Nightfall · The Heron Line

[Build Jade](../README.md#play) · [Controls](#controls) · [Stations](#stations) · [Saves and maps](#saves-and-maps) · [Edit the Kestrel](#edit-the-kestrel)

This guide covers the regular two-weapon campaign. For the eight-weapon build that opens with `cargo run`, see [Nightfall Preview](Preview.md).

From the repository root, run `cargo run --release --locked --no-default-features -- --nightfall-menu`. Choose **New run** to start at Boiler Floor. Take a walk before firing. Your first shot wakes the station.

Combat includes rapid flashes, recoil and camera movement. Press **V** at the title for **Low Motion**. **F2** opens settings, **F3** opens practice and **F4** shows credits.

## Controls

| Key | Action |
| --- | --- |
| WASD and mouse | Move and aim |
| Left click | Fire. Hold for repeat fire |
| F or right click | Catch one bolt and send it back |
| 1 / 2 / Q | Kestrel / Kiln / switch weapon |
| Space | Tap to dash. Hold with a direction through landing to slide |
| Esc / R | Pause / restart the fight |
| Enter | Board once the station is clear |
| T | Return to the title from pause or results in episode mode |
| M | Mute or unmute |

The two feathers show your dashes. A dash covers 11.5 units in 125 ms. Hold through landing to slide another 4.5 units in 300 ms on a clear straight. You can steer through a right angle. Release either the direction or **Space** to brake.

### Learn the counter

Open **F3 → Signal Drill**. Turn towards the eye that lights up. When the marks beside your sight close, tap **F** once. Release before the next bolt. Land three returns to finish the drill. Press **R** to retry or **Esc**, then **T**, to leave.

![An open red shield and a RETURN cue on Boiler Floor](catch.jpg)

Listen for the steel snap and low blast as the shield opens. A second strike comes from the machine if the bolt hits. The bolt retraces its path, so cover can stop it and a moving guard can dodge it. A catch refills your dash either way. The results show catches and hits separately.

Change the binding under **F2 → Keys → Counter**. A custom binding replaces both defaults.

### Light and motion

Under **F2 → View**, choose **Ink → Red Moon** for the red moon and cool grey platforms. With **Station Light** on, the [scene shader](../src/nightfall/print.wgsl) uses 24 colours and groups a 1920 × 1080 view into a 320 × 180 grid. Switch **Station Light** off for flatter lighting. Try **Ash**, **Midnight**, **Oxblood** or **Amber** for a different palette.

**Dash Lens** controls camera banking and field of view. **Motion Blur** controls streaks. **Flashes** controls light bursts and impact frames. In full motion a catch can hold the picture for up to 45 ms while the bolt keeps flying. Turning quickly breaks the hold. **Low Motion** removes the hold and camera roll. Switch it off to restore your individual settings.

## Stations

| Station | Route | Map |
| --- | --- | --- |
| Boiler Floor | Listen for three metal clicks. Strafe before the bolt leaves. Break a machine within 15 units to recover up to 20 hull. | `nightfall` |
| Gallery | Take the high relay to restore a dash and wake the guard or slip underneath. Both routes meet at the train. | `nf_gallery` |
| Last Platform | Your first shot starts a 38-second clock. Clear the machines and board. **More Time** extends the limit to 58 seconds. | `nf_platform` |

For a single fight without opening a campaign slot, run `./target/release/jade --nightfall nf_gallery` after building. Substitute any map name from the table.

### Steam Siding

Choose **F3 → Steam Siding** or run `./target/release/jade --nightfall nf_siding`. Follow the railway east or take the pale arrows around the north loop. Your first shot starts the pressure cycle. When the ratchet clicks, you have 0.9 seconds to clear the grate. Steam costs 20 hull per opening. The shield can’t stop it. Practice leaves your campaign checkpoint alone.

To hear the station music, press **F2**, then **Up** for **Test Mix**. From **Left Right**, press **Left** once for Last Riff, twice for Gallery Riff or three times for Boiler Riff. **Enter** plays the selection. The [sound credits](../audio/CREDITS.md) list the music and recordings. The game ships with the samples it needs in `audio/bank`.

## Saves and maps

On Linux, progress lives in `$XDG_DATA_HOME/jade-nightfall/<slot>/`, normally `~/.local/share/jade-nightfall/<slot>/`. The default slot is `main`. To keep another run separate, launch with `JADE_NIGHTFALL_SLOT=second ./target/release/jade --nightfall-menu`. An absolute `JADE_NIGHTFALL_HOME` overrides the save directory.

Keep the campaign files intact. Open a copy in [Jade-ed’s encounter workshop](https://github.com/radegundo/jade-ed/blob/main/docs/Encounters.md). Press **F6** to choose colours. Slots **1–5** shade the masonry and **6–8** colour reflected light. **Apply** updates the draft. **Save pair** keeps the change. Custom colours need a version 3 encounter file and a matching game.

Keep `assets/maps/NAME.json` and `assets/encounters/NAME.json` from the same revision. To check a pair before playing it, run the following from the game root.

```sh
./target/release/jade --check-encounter nf_gallery
./target/release/jade --nightfall nf_gallery
```

## Edit the Kestrel

This step is optional. Jade builds with the [mesh data](../src/nightfall/models/lock.rs) already in the repository. To change the drum or hammer, edit [lock.sculta](../src/nightfall/models/lock.sculta) in millimetres. Keep the five part names intact.

With Python 3 and Sculta 0.6.0 on your path, run the [bake script](../src/nightfall/models/bake.py) from the game root. The first command rewrites `lock.rs`. The second checks that it matches the scene without changing it.

```sh
python3 src/nightfall/models/bake.py
python3 src/nightfall/models/bake.py --check
cargo test --release --locked --no-default-features
```

Use `--sculta /path/to/sculta` on either Python command to select another executable. Rebuild and fire the Kestrel to check the moving parts.
