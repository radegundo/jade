//! One decision per real input frame, independent of the combat clock.
//! Hold the swap binding to preview a weapon. Only releasing commits it.
use super::{
    settings::{Action::Swap, PLAYABLE, Prefs, SLOTS},
    *,
};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use std::f32::consts::TAU;

const HOLD: f64 = 0.170;
const STEP: f32 = TAU / PLAYABLE.len() as f32;
pub(super) const ROLES: [&str; 8] = [
    "GREATSWORD",
    "TWIN SHOTGUN",
    "SPIKE REPEATER",
    "ROCKET LAUNCHER",
    "CHAIN LIGHTNING",
    "RICOCHET DISCS",
    "SNIPER RIFLE",
    "REVOLVER",
];
fn index(slot: usize) -> usize {
    PLAYABLE
        .iter()
        .position(|&s| s == slot)
        .expect("playable slot")
}
fn wrap(i: i32) -> usize {
    PLAYABLE[i.rem_euclid(PLAYABLE.len() as i32) as usize]
}
// Draw and aim in the same angular coordinates. Keep the stable player slot
// in previews and decisions, including after scrolling across a skipped key.
pub(super) fn sector(p: Vec2) -> (usize, f32) {
    let angle = p.x.atan2(-p.y) / STEP;
    let nearest = angle.round();
    (wrap(nearest as i32), (angle - nearest).abs())
}
pub(super) fn vector(slot: usize) -> Vec2 {
    let (x, y) = (index(slot) as f32 * STEP).sin_cos();
    Vec2::new(x, -y)
}

#[derive(Default)]
pub(super) struct Input {
    now: f64,
    pressed: bool,
    down: bool,
    escape: bool,
    cancel: bool,
    direct: Option<usize>,
    motion: Vec2,
    lines: f32,
    trackpad: bool,
}
impl Input {
    pub(super) fn read(
        pref: Prefs,
        keys: &ButtonInput<KeyCode>,
        buttons: &ButtonInput<MouseButton>,
        delta: Vec2,
        scroll: Option<&AccumulatedMouseScroll>,
        now: f64,
    ) -> Self {
        let vertical = scroll.map_or(0., |s| s.delta.y);
        let pixels = scroll.is_some_and(|s| matches!(s.unit, MouseScrollUnit::Pixel));
        let pressed = pref.read(Swap, keys, buttons, true);
        Self {
            now,
            pressed,
            down: pref.read(Swap, keys, buttons, false),
            escape: keys.just_pressed(KeyCode::Escape),
            // RMB is itself a possible binding for the wheel.
            cancel: buttons.just_pressed(MouseButton::Right)
                && !(pressed && pref.label(Swap) == "RMB"),
            direct: PLAYABLE
                .into_iter()
                .find(|&slot| pref.read(SLOTS[slot], keys, buttons, true))
                .or_else(|| {
                    pref.read(settings::Action::DrawBlade, keys, buttons, true)
                        .then_some(0)
                }),
            motion: if delta.is_finite() { delta } else { Vec2::ZERO },
            lines: if pixels { vertical / 42. } else { vertical },
            trackpad: pixels || vertical.fract() != 0.,
        }
    }
}

#[derive(Default)]
pub(super) struct Decision {
    pub pick: Option<usize>,
    pub block: bool,
    pub slow: bool,
    pub consume_escape: bool,
}

#[derive(Default)]
struct Scroll {
    last: f64,
    partial: f32,
    latched: bool,
}
impl Scroll {
    fn turn(&mut self, input: &Input) -> Option<i32> {
        let delta = input.lines;
        if !delta.is_finite() || delta == 0. {
            return None;
        }
        // A single trackpad gesture can produce dozens of momentum packets.
        // Re-arm after it stops, or immediately on a deliberate reversal.
        if input.now - self.last > 0.160 || self.partial.signum() != delta.signum() {
            *self = Self::default();
        }
        self.last = input.now;
        if self.latched {
            return None;
        }
        self.partial += delta;
        if self.partial.abs() < 1. - 1e-5 {
            return None;
        }
        self.latched = input.trackpad;
        self.partial = if self.latched { delta.signum() } else { 0. };
        Some(if delta < 0. { 1 } else { -1 })
    }
}

#[derive(Default)]
pub(super) struct Wheel {
    start: Option<f64>,
    open: bool,
    pub preview: Option<usize>,
    cursor: Vec2,
    scroll: Scroll,
}
impl Wheel {
    pub(super) fn active(&self) -> bool {
        self.open
    }
    pub(super) fn cancel(&mut self) {
        *self = Self::default();
    }
    fn aim(&mut self, delta: Vec2) {
        self.cursor = (self.cursor + delta).clamp_length_max(90.);
        let reach = self.cursor.length();
        // A smaller return radius prevents chatter without selecting a slot
        // from the unavoidable few pixels of motion on a key release.
        if reach < 9. {
            self.preview = None;
            return;
        }
        if let Some(slot) = self.preview {
            // Keep the old sector for an extra five degrees at a boundary.
            if self.cursor.dot(vector(slot)) >= reach * (STEP * 0.5 + 0.087).cos() {
                return;
            }
        } else if reach < 16. {
            return;
        }
        self.preview = Some(sector(self.cursor).0);
    }
    pub(super) fn step(&mut self, input: Input, current: usize, previous: usize) -> Decision {
        let mut out = Decision::default();
        if input.pressed && self.start.is_none() {
            self.start = Some(input.now);
        }
        if self.start.is_some() && (input.cancel || input.escape) {
            self.cancel();
            out.block = true;
            out.consume_escape = input.escape;
            return out;
        }
        let was_open = self.open;
        // A release can land after a long render stall. Only a sampled hold
        // can bring the wheel up. Never commit an unseen selection on key-up.
        self.open =
            was_open || (input.down && self.start.is_some_and(|t| input.now - t >= HOLD - 1e-9));
        let scroll = self.scroll.turn(&input);
        let target = input.direct.filter(|s| PLAYABLE.contains(s)).or_else(|| {
            scroll.map(|offset| {
                let from = self.preview.unwrap_or(current);
                wrap(index(from) as i32 + offset)
            })
        });
        if self.open {
            out.block = true;
            if let Some(slot) = target {
                self.preview = Some(slot);
                self.cursor = vector(slot) * 55.;
            } else {
                self.aim(input.motion);
            }
            if input.down {
                out.slow = true;
            } else {
                out.pick = self.preview.filter(|&s| s != current);
                self.finish();
            }
        } else if let Some(slot) = target {
            // A direct choice while Q is still pending consumes the tap.
            self.start = None;
            out.pick = (slot != current).then_some(slot);
        } else if !input.down
            && self.start.take().is_some()
            && previous != current
            && PLAYABLE.contains(&previous)
        {
            out.pick = Some(previous);
        }
        out
    }
    fn finish(&mut self) {
        // Keep a trackpad latch through release so momentum cannot switch twice.
        self.start = None;
        self.preview = None;
        self.open = false;
        self.cursor = Vec2::ZERO;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hold(now: f64, motion: Vec2) -> Input {
        Input {
            now,
            motion,
            pressed: now == 0.,
            down: true,
            ..default()
        }
    }
    fn release(now: f64) -> Input {
        Input { now, ..default() }
    }
    #[test]
    fn five_equal_sectors_start_at_twelve_and_follow_the_mouse_clockwise() {
        let order = [0, 1, 3, 6, 7];
        for (i, slot) in order.into_iter().enumerate() {
            for offset in [-35., 0., 35.] {
                let angle = (i as f32 * 72. + offset).to_radians();
                let axis = Vec2::new(angle.sin(), -angle.cos());
                if offset == 0. {
                    assert!(axis.distance(vector(slot)) < 1e-5);
                }
                let mut w = Wheel::default();
                w.aim(axis * 40.);
                assert_eq!(w.preview, Some(slot));
            }
        }
    }
    #[test]
    fn scroll_skips_stored_slots_both_in_play_and_on_the_open_dial() {
        for (lines, route) in [(-1., [1, 3, 6, 7, 0]), (1., [7, 6, 3, 1, 0])] {
            let mut closed = Wheel::default();
            let mut open = Wheel::default();
            open.step(hold(0., Vec2::ZERO), 0, 7);
            let mut current = 0;
            for (n, slot) in route.into_iter().enumerate() {
                let t = 0.2 + n as f64 * 0.01;
                let turn = Input {
                    lines,
                    ..release(t)
                };
                assert_eq!(closed.step(turn, current, 7).pick, Some(slot));
                current = slot;
                let turn = Input {
                    lines,
                    ..hold(t, Vec2::ZERO)
                };
                assert_eq!(open.step(turn, 0, 7).pick, None);
                assert_eq!(open.preview, Some(slot));
            }
            assert_eq!(open.step(release(0.3), 0, 7).pick, None);
        }
    }
    #[test]
    fn remapping_moves_the_playable_binding_without_waking_a_stored_gun() {
        use KeyCode::*;
        let mut prefs = Prefs::default();
        let direct = |p, key| {
            let mut keys = ButtonInput::default();
            keys.press(key);
            Input::read(p, &keys, &default(), Vec2::ZERO, None, 0.).direct
        };
        for (i, key) in [
            Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(direct(prefs, key), PLAYABLE.contains(&i).then_some(i));
        }
        for (stored, key) in [(2, Digit3), (4, Digit5), (5, Digit6)] {
            prefs.swap_keys(SLOTS[3] as usize, SLOTS[stored] as usize);
            let saved = serde_json::to_vec(&prefs).unwrap();
            let copy: Prefs = serde_json::from_slice(&saved).unwrap();
            assert_eq!(direct(copy, key), Some(3));
            assert_eq!(direct(copy, Digit4), None);
            assert_eq!(copy.label(SLOTS[stored]), "4");
            prefs = Prefs::default();
        }
    }
    #[test]
    fn tap_previous_is_distinct_from_holding_in_place() {
        for now in [0.01, 0.169, 0.17, 0.31, 1.2] {
            let mut w = Wheel::default();
            let start = w.step(hold(0., Vec2::X * 180.), 1, 3);
            assert!(!start.block && start.pick.is_none());
            let up = w.step(release(now), 1, 3);
            assert_eq!(up.pick, Some(3));
            assert!(!up.block && !up.slow);
            assert!(!w.active());
            assert_eq!(w.step(release(now + 0.01), 1, 3).pick, None);
        }
        for now in [0.17, 0.31, 1.2] {
            let mut w = Wheel::default();
            w.step(hold(0., Vec2::ZERO), 1, 3);
            let held = w.step(hold(now, Vec2::ZERO), 1, 3);
            assert!(held.slow && held.block && w.active());
            let up = w.step(release(now + 0.01), 1, 3);
            assert!(up.block && !up.slow && up.pick.is_none());
            assert!(!w.active());
        }
        let mut w = Wheel::default();
        let same_frame = Input {
            pressed: true,
            ..default()
        };
        assert_eq!(w.step(same_frame, 6, 0).pick, Some(0));
    }
    #[test]
    fn late_release_cannot_open_an_unseen_wheel_or_override_a_direct_pick() {
        for slot in PLAYABLE {
            for gap in [0.001, 0.17, 0.41] {
                let mut w = Wheel::default();
                let i = index(slot) as i32;
                let (from, last) = (wrap(i + 1), wrap(i + 3));
                w.step(hold(0., Vec2::ZERO), from, last);
                w.step(hold(0.162, vector(slot) * 55.), from, last);
                let mut input = release(0.162 + gap);
                input.motion = vector(slot) * 60.;
                let up = w.step(input, from, last);
                assert_eq!(up.pick, Some(last));
                assert!(!up.block && !up.slow && !w.active());
                assert_eq!(w.preview, None);
                w.step(hold(0., Vec2::ZERO), from, last);
                let mut release_and_pick = release(0.162 + gap);
                release_and_pick.direct = Some(slot);
                let direct = w.step(release_and_pick, from, last);
                assert_eq!(direct.pick, Some(slot));
                assert_eq!(w.step(release(1.), from, last).pick, None);
            }
        }
    }
    #[test]
    fn all_directions_select_on_release_only() {
        for slot in PLAYABLE {
            let mut w = Wheel::default();
            let from = wrap(index(slot) as i32 + 1);
            w.step(hold(0., Vec2::ZERO), from, slot);
            let d = w.step(hold(0.17, vector(slot) * 28.), from, slot);
            assert!(d.block && d.slow && d.pick.is_none());
            assert_eq!(w.preview, Some(slot));
            let end = w.step(release(0.4), from, slot);
            assert!(end.block && !end.slow && !w.active());
            assert_eq!(end.pick, Some(slot));
        }
    }
    #[test]
    fn radial_and_angular_hysteresis_are_independent() {
        let mut w = Wheel::default();
        w.aim(Vec2::new(0., -13.));
        assert_eq!(w.preview, None);
        w.aim(Vec2::new(0., -27.));
        assert_eq!(w.preview, Some(0));
        w.aim(Vec2::new(32., 0.)); // 39 degrees, inside the extra five
        assert_eq!(w.preview, Some(0));
        w.aim(Vec2::new(6., 0.));
        assert_eq!(w.preview, Some(1));
        w.aim(Vec2::new(-34., 30.));
        assert!(w.preview.is_some());
        w.aim(Vec2::new(-4., 10.));
        assert_eq!(w.preview, None);
    }
    #[test]
    fn interruptions_drop_both_open_and_pending_swaps() {
        for now in [0.01, 0.2] {
            for mode in 0..3 {
                let mut w = Wheel::default();
                w.step(hold(0., Vec2::ZERO), 1, 0);
                w.step(hold(now, Vec2::X * 30.), 1, 0);
                if mode == 0 {
                    w.cancel();
                } else {
                    let d = w.step(
                        Input {
                            escape: mode == 1,
                            cancel: mode == 2,
                            ..release(now + 0.01)
                        },
                        1,
                        0,
                    );
                    assert!(d.block && d.pick.is_none() && d.consume_escape == (mode == 1));
                }
                assert_eq!(w.step(release(now + 0.02), 1, 0).pick, None);
                assert!(!w.active());
            }
        }
    }
    #[test]
    fn pixel_and_fractional_scroll_have_one_result_per_gesture() {
        for (unit, quarter) in [
            (MouseScrollUnit::Line, 0.25),
            (MouseScrollUnit::Pixel, 10.5),
        ] {
            let mut w = Wheel::default();
            let mut picks = Vec::new();
            for frame in 0..20 {
                let scroll = AccumulatedMouseScroll {
                    unit,
                    delta: Vec2::new(0., quarter),
                };
                let input = Input::read(
                    default(),
                    &default(),
                    &default(),
                    Vec2::ZERO,
                    Some(&scroll),
                    frame as f64 / 60.,
                );
                picks.extend(w.step(input, 0, 1).pick);
            }
            assert_eq!(picks, [7]);
            let mut input = release(0.34);
            input.lines = -1.;
            assert_eq!(w.step(input, 7, 1).pick, Some(0));
        }
    }
    #[test]
    fn direct_then_release_and_scroll_then_release_cannot_double_switch() {
        for time in [0.03, 0.3] {
            let mut w = Wheel::default();
            w.step(hold(0., Vec2::ZERO), 1, 0);
            let d = w.step(
                Input {
                    direct: Some(6),
                    lines: -1.,
                    ..hold(time, Vec2::ZERO)
                },
                1,
                0,
            );
            let end = w.step(release(time + 0.01), 1, 0);
            assert_eq!(d.pick.into_iter().chain(end.pick).collect::<Vec<_>>(), [6]);
        }
    }
}
