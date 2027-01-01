# Nightfall Preview

Preview is the default build. Follow the [setup instructions](../README.md#play) and run this from the repository root.

```sh
cargo run
```

For an optimized build, use `cargo run --release --locked`. Preview uses the `preview087` save slot. To play the [regular campaign](Nightfall.md) with its `main` slot, use `cargo run --no-default-features -- --nightfall-menu`. Both builds respect explicit save path overrides.

**V** at the title reduces motion. Combat has rapid flashes. **F2** opens controls, captions, and the audio mixer. **F3** opens Practice.

## Try a hunt

From the title, press **F3**, then **1** and **Enter** to face Stilt’s crew. Attack to start. Try letting Stilt set its foot, then dash sideways as the bill comes down.

In Practice, **↑ ↓** select a station. **← →** change the lead enemy and its two wingmen. Pick **Classic** for the campaign enemies or **Hunt / Original** to let them roam. **Tab** toggles limited ammo. Practice runs leave campaign records alone.

| Key | Crew | Members in rotation |
| --- | --- | --- |
| 1 | Pursuit | 01 Stilt · 02 Spur · 03 Toll · 04 Shears |
| 2 | Air | 05 Wick · 06 Needle · 07 Shroud · 08 Chime |
| 3 | Heavy machinery | 09 Surveyor · 10 Welder · 11 Switchman · 12 Pile Driver |
| 4 | Support and boss | 13 Tender · 14 Lattice · 15 Magpie · 16 Turntable |

## Find the train

The red edge follows live, awake machines. It stops at cover. A sleeping guard gets its edge when it wakes.

The top strip turns with you. The fixed notch is straight ahead. When the crew is down, a white mark points along a walkable route.

| Mark | Move |
| --- | --- |
| Chevron | Turn until it sits under the notch. Walk forward to the next turn. |
| Side arrow | Keep turning that way. The turn lies outside your view. |
| Bent arrow | Turn around. |
| Triangle beside the mark | Crossing the next gate will wake a guard. Watch the gate or find a way around. |
| Train | Approach the platform to board. |

Hold **F1** to read the directions. If a guard wakes, the route mark returns when the fight ends. Gallery, Last Platform and Steam Siding have trains. Boiler Floor finishes as soon as the crew is down.

## Stay alive

- You start with **Shrike**. Press **1**, **E** or the **rear thumb button** to draw it again. Face an incoming bolt and tap right click to return it. The cut stops immediately. Holding the button gives one attempt. Each successful parry restores 20 health up to 100.
- **Space** jumps. Tap once more in the air for a second jump. Your feet must touch down before you can do it again. Jump out of a slide to carry speed. Tap again just before or as you land to build speed. Holding Space never repeats a jump.
- **Left Ctrl** slides in the direction of travel. Hold it in the air to slide on landing. Let go to brake.
- **Left Shift** dashes in your movement direction or straight ahead. Ground and air dashes share one cooldown. Steer into a wall while falling to slow your descent, then tap Shift to kick away. Hold a ground dash through the catch to slide. A close dodge gives a short slowdown and half a magazine. Cut across an incoming bolt or a charging enemy in the last fifth of a second. Overfill up to half a magazine beyond normal capacity. With Shrike out, the bonus goes to the last gun you held. Before your first switch, it goes to the gun with the least ammunition relative to capacity.
- **Weapon jumps** cost health, even with unlimited ammunition. Face the floor and fire Grapnel (2) for a low kick costing 6 health. Blast the floor or a wall nearby with Furnace (4) for a higher jump costing 20. A remote detonation works within reach. Cover blocks the blast. Both can kill you.
- **F** sends a hook from the left wrist with any weapon. Aim at an enemy or the scenery to pull yourself forward. An enemy latch briefly slows the action. The six brass marks at the wrist refill in 0.85 seconds after a pull ends, or 0.33 seconds after a miss. A click means the hook is ready. Changing weapons keeps the wait.
- **R** reloads. **LOAD** shows progress and **READY** confirms the magazine seated. **R LOAD** means you still have spare rounds. **EMPTY** means you need a close dodge or a crate. Practice starts with unlimited reserves. In limited mode, gold-striped supply crates feed your current weapon and the hungriest other gun. Look for five crates per station. They return after 18 seconds.
- **Backspace** retries. **F5** opens controls. Select an action and press Enter, then a key or mouse button. Enter confirms a swap. Escape cancels. Once you remap an action, Preview keeps its controls in `desk-movement.json` so you can switch back to an older build without changing its bindings.

## Attack and switch

Left click attacks. Shrike starts low in both hands. The first cut comes down from the right shoulder and finishes to the left. A parry interrupts the cut at its current angle. Watch the hilt kick back on a catch and carry the bolt away. Hold left click to link a rising cut from the low finish. Wait for the blade to settle and the next cut comes from the right shoulder again. The left hand releases the grip for a hook and returns when the line winds in. You can attack in the air or while pulling yourself toward a machine. Use **1–8** or scroll to switch. Tap **Q** to return to the last weapon. Hold **Q** until the wheel appears, move the mouse toward a weapon and release. Release at the centre to keep your current weapon. Escape cancels.

| Slot | Weapon | Right click |
| --- | --- | --- |
| 1 | Shrike | Turn the blade to parry |
| 2 | Grapnel | Fire a tighter nine-pellet group with both shells |
| 3 | Riveter | Spend three rounds to pin a target |
| 4 | Furnace | Detonate the oldest live rocket |
| 5 | Dynamo | Clear nearby incoming bolts |
| 6 | Sawbill | Redirect a flying disc toward the sight |
| 7 | Trestle | Hold to use the 3× scope. Release to lower it. The bolt cycles in view after a shot. Keep holding to aim again. The brass marks count remaining rounds. |
| 8 | Kestrel | Fan up to three rounds |

With Trestle, **jump first, then hold aim** to slow combat to 32% speed. The first 150 ms of the jump stay at full speed. You can press aim during that delay. Jumping with the scope already up keeps normal speed, even on a second jump. The ring around the crosshair shows how much of your 1.2 seconds is left. A settled scope tightens the airborne spread while the ring lasts. Release to save it. A second jump, dash or new press cannot refill it. Land to recharge.

Stop and let the sight close for a precise shot. The gap widens when you run, slide or jump. Hip fire is quickest and least accurate. A single round can pass through several exposed machines. A high metal ding confirms that Trestle hit an exposed head or sensor and dealt damage. Armor, body hits and misses stay quiet.

Grapnel fires nine pellets. One stays on the crosshair. Each pellet leaves a short-lived chip where it hits a solid surface. The others spread up, down and sideways. A wide shot can catch two machines. Hold your fire until a flank clears cover, or use the two-shell choke to put the pattern through a narrow opening. Only the centre pellet can trigger a shotgun jump.

## Trick shots

**Brass Choir.** Fire Grapnel, tap **R** and watch the breech. Aim at a machine as the hulls leave the gun. Switch to **8** and shoot a flying hull to send nine pellets back toward that spot. For two fans, start with right click to spend both shells. Switch to **7** as the hulls rise, hold the scope and shoot when they cross. Switching too early cancels ejection.

**Last Stop.** Face a bolt with Shrike drawn. Tap right click as the wings close, press **8** immediately and shoot the bright tip of the returning bolt. The return punches through the first two machines in its original path. Kestrel, Riveter, Dynamo and Trestle can all make the shot. If you miss, the bolt continues normally and you keep the repair.

**Encore.** Shoot the hot core that rises out of an overkill. The first fragment heads for the nearest exposed machine within 37 units. Eleven more fan out around the room. They can pierce several enemies, but a wall stops them. If a second machine throws a core, shoot that one too. Let it land and the chain ends. Use the same four guns as Last Stop.

Try it at Boiler Floor. Stay at the start, fire Kestrel once at the middle bird, then right click with a full Grapnel. Switch back to Kestrel and raise the sight just above the wreck. You have about a second and a half in open space. A low ceiling changes the arc.

A killing shot with power to spare triggers an **overkill**. Grapnel deals one hit for each group of up to three pellets that strikes a given machine. Nine pellets finish a fresh three-hit bird cleanly. The same load on a wounded bird leaves a hit to spare. A close sword cut can also do it.

The screen turns red for a brief beat. The outline shows the machine, then the holes appear in order or a cut runs across it. Turning away releases the picture. **Low Motion** or turning off **Flashes** skips the red screen. The core stays playable.

## Watch the reload

**R** starts the action. Switching weapons cancels it. The latch clicks just before **READY**. In limited mode the counter only moves rounds you have in reserve. With **V** enabled the gun stays steady and the same sounds and counter tell you when to fire.

| Weapon | What to watch for |
| --- | --- |
| Kestrel | The cylinder swings out and spins under the speedloader. |
| Grapnel | After one shot only the spent hull flies out. Fire both barrels with right click to see the paired loader at work. |
| Riveter | The feed rail rolls up to meet the new strip. |
| Furnace | The collar turns and the next rocket slides in from the rear. |
| Dynamo | The coil turns as the cell seats between the arms. |
| Sawbill | The blade brakes and drops clear. The glove presses the new wheel onto the axle by its hub. |
| Trestle | The scope drops and the bolt runs forward after the magazine seats. Count the brass marks in the slot to see how many rounds it holds. |

## Read the attack

Bolts travel at 42 units per second in a fight. Signal Drill keeps its 33-unit practice speed. Turn on attack captions in settings to see which machine is winding up.

| Machine | How to respond |
| --- | --- |
| Stilt | Step aside once its short rush begins. |
| Spur | It aims ahead of a moving target. Reverse direction once it commits. |
| Toll | Dash through the expanding ground wave. |
| Shears | Move past the charge before the wide blades close. |
| Wick | At range the two sparks leave a gap down the middle. |
| Needle | Dodge the low pass, then shoot as it climbs. |
| Shroud | Cross the trail of five ash marks before they burst in sequence. |
| Chime | Count three shots. Pin it after the first to cut the volley short. |
| Surveyor | The jaws close around its lamp as it tracks you. The sight freezes for the final 0.2 seconds at normal speed. Break across the line, take cover or face the lamp and parry. The fading beam cannot hit twice. |
| Welder | Back out of the fan or cross behind its nozzle. |
| Switchman | Step off the chain line or catch the chain before it pulls you in. |
| Pile Driver | Leave the marked circle. A low wall may let the shell over. |
| Tender | Break its repair link by separating it from the damaged machine. |
| Lattice | Circle around its frontal guard. |
| Magpie | It can snatch a projectile. Shoot it again to knock the catch loose. |
| Turntable | Watch the turret as the chassis turns. It alternates a ram with a volley of paired shots. |

## Break a volley

In **Steam Siding**, press **2** then **→** three times for Chime. Start the fight and listen for three impacts. On the second run, equip the Riveter in slot **3**. Pin Chime with right click just after its first shot. The other two stay in the gun, but the first can still hit you.

When a machine sees you, nearby allies may turn toward your last position. Break sight and take another route. They have to find you again to aim.

## Make a mixed crew

This needs a [Jade-ed](https://github.com/radegundo/jade-ed) build with **Preview machines** in the encounter workshop. Enable it, choose one machine for each of the three guards, save a new pair, and point Playtest at the Preview executable. For a first run, put Stilt in front, Chime on the flank, and Surveyor behind a wake gate.

Version 4 adds a top-level three-number field, for example `"lineup": [1, 8, 9]`. Numbers match the crew table above. Each machine uses its own movement and the slot's authored position, health, gate and delay. Remove the lineup in the editor to save a regular encounter again.

## Test the build

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

[Recordings and score](../audio/CREDITS.md) · [Enemy cues](../audio/hunt/CREDITS.md)
