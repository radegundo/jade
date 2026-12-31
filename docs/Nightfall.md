# Nightfall • The Heron Line

Three stations. One departing train. The station stays quiet until your first shot. Read the sight lines, choose your route and start the fight when ready.

## Play

Run from the root of this checkout. See the [Jade build requirements](../README.md#take-a-walk) for Rust and Linux graphics dependencies.

```sh
cargo build --locked --release
JADE_NIGHTFALL_SLOT=sprint085 ./target/release/jade --nightfall-menu
```

Choose **New run**. **F3** opens practice and **F4** shows credits. For a short session without opening a campaign slot, use `./target/release/jade --nightfall nf_gallery`. Use `nightfall` for Boiler Floor, `nf_platform` for Last Platform or `nf_siding` for Steam Siding. Use a fresh slot to keep your earlier best times in their original ruleset. Running Jade without flags still opens the original level picker.

**Light and motion.** Combat includes rapid contrast changes, recoil and bursts of debris. Press **V** at the title for low motion. Open **F2** for individual effects, display, input and mix options. **M** mutes the game.

| Key | Action |
| --- | --- |
| Mouse and WASD | Aim and move |
| Left mouse | Fire or hold for repeat fire |
| F or right mouse | Catch one incoming bolt and return it |
| 1 / 2 / Q | Kestrel / Kiln / switch weapon |
| Space | Tap to dash. Hold with a direction through landing to slide |
| Esc / R | Pause / restart the current fight |
| Enter | Board after the room is clear |
| T | Return to the title from pause or results in episode mode |

## Speed and visibility

Hold a direction to run at 30 map units per second. Tap **Space** for an 11.5-unit dash over 125 ms. The two feathers refill in 875 ms, or immediately after a clean counter. The Kestrel shoots 7.5 rounds per second while held. To slide, hold the dash button and a direction through landing. Steer up to a right angle around a corner. Release either input to brake. A full slide buys another 4.5 units over 300 ms on a clear straight.

Under **F2 → View**, switch **Dash Lens** off to stop the camera banking and changing its field of view. **Motion Blur** controls the streaks on moving objects and the camera. The sight and status stay sharp. **Station Light** adds pools of light, bloom and a dithered colour pass. Turn it off for flat colours.

**Flashes** controls the brief impact frames and light bursts. **V** switches to Low Motion, which also removes the impact hold and camera roll. You can still slide, counter and hear the catch. Your individual settings return when you turn Low Motion off.

## Steam Siding

Choose **F3 → Steam Siding** at the title. Go straight along the railway or follow the pale arrows through the north loop. The first shot starts the pressure cycle. A ratchet warns you for 0.9 seconds before the valve opens. Clear the marked grate until the steam subsides. A blast costs 20 hull once per opening and cannot be countered. The longer path behind the grate stays safe.

Clear the machines and reach the eastern exit. Practice leaves your campaign checkpoint alone. Use **R** to restart the yard or **Esc**, then **T**, to return to the title.

## Learn the counter

Open **F3 → Signal Drill** at the title. Turn toward the eye that wakes up. The two small wings beside the sight close as its shot approaches. Tap **F** once at that signal. Send three bolts home to clear the drill. The pad holds you in place, keeps the guns safe and absorbs missed shots. Press **R** to retry, or **Esc** then **T** to leave. A completed drill also accepts **Enter** for an immediate rematch.

A catch has two sounds. The latch snaps as you catch the bolt. The heavier clang comes when it strikes a machine. In full motion, the fan opens on contact and the image holds for up to 45 ms. The bolt keeps flying. Turning quickly breaks the hold.

![The open guard catches an incoming bolt on Boiler Floor](catch.jpg)

In a fight, a catch refills your dash. The bolt travels back along its actual path. Cover or another machine can intercept it and a moving guard can dodge it. A miss takes longer to recover from. Release the control before trying again. The ticket shows catches over attempts and the separate tally of returns that hit a machine.

Use **F2 → Keys → Counter** to change the binding. A custom binding replaces both defaults. An older setup keeps any action already using F or right mouse. Check the key shown in the menu before starting. Low motion keeps the sight cue and a compact return dart.

## Read the room

- **Boiler Floor.** The sentry braces. Three metal catches mark its charge. Strafe away before the bolt leaves. Break a machine within 15 units to recover up to 20 hull.
- **Gallery.** A moving guard gives two pairs of wrench clicks. Take the high relay to restore a dash and wake the guard or slip underneath. Both routes meet at the train.
- **Last Platform.** First fire starts the 38-second clock. Clear the machines and board. The More Time option extends the limit to 58 seconds.

To audition the mix, press **F2**, then **Up** for Test Mix. From Left Right, press **Left** one, two or three times to select Last Riff, Gallery Riff or Boiler Riff. **Enter** plays the selection. See the [source credits](../audio/CREDITS.md) for recording details, music attribution and licensing. Compiled samples come from `audio/bank`. Building and playing require no recording downloads. The offline audio recipe uses a separate field library.

## Saves and maps

On Linux the menu stores progress under `$XDG_DATA_HOME/jade-nightfall/<slot>/`, normally `~/.local/share/jade-nightfall/<slot>/`. The default slot is `main`. Give a test slot a different name. An absolute `JADE_NIGHTFALL_HOME` selects a directory directly. Keep the six stock files unchanged for campaign play. Test edited pairs separately in [Jade-ed](https://github.com/radegundo/jade-ed/blob/main/docs/Encounters.md).

Each encounter has `assets/maps/NAME.json` and `assets/encounters/NAME.json`. Check the pair before running it.

```sh
./target/release/jade --check-encounter nf_gallery
cargo test --locked --release
```
