//! One decision per real input frame, independent of the combat clock.
//! Hold the swap binding to preview a weapon. Only releasing commits it.
use super::{
    settings::{Action::Swap, Prefs, SLOTS},
    *,
};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use std::f32::consts::FRAC_PI_4;

const HOLD: f64 = 0.170;
const STEP: f32 = FRAC_PI_4;
pub(super) const ROLES: [&str; 8] = [
    "GREATSWORD",
    "TWIN SHOTGUN",
    "SPIKE REPEATER",
    "HEAVY ROCKET",
    "CHAIN LIGHTNING",
    "RICOCHET DISCS",
    "PIERCING RAIL",
    "REVOLVER",
];
pub(super) fn vector(slot: usize) -> Vec2 {
    let (x, y) = (slot as f32 * STEP).sin_cos();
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
            direct: SLOTS
                .iter()
                .position(|&a| pref.read(a, keys, buttons, true))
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
        let angle = self.cursor.x.atan2(-self.cursor.y);
        self.preview = Some(((angle / STEP).round() as i32).rem_euclid(8) as usize);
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
        let target = input.direct.or_else(|| {
            scroll.map(|offset| {
                let from = self.preview.unwrap_or(current);
                (from as i32 + offset).rem_euclid(8) as usize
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
        } else if !input.down && self.start.take().is_some() && previous != current {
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
    fn tap_previous_is_distinct_from_holding_in_place() {
        for now in [0.01, 0.169, 0.17, 0.31, 1.2] {
            let mut w = Wheel::default();
            let start = w.step(hold(0., Vec2::X * 180.), 2, 3);
            assert!(!start.block && start.pick.is_none());
            let up = w.step(release(now), 2, 3);
            assert_eq!(up.pick, Some(3));
            assert!(!up.block && !up.slow);
            assert!(!w.active());
            assert_eq!(w.step(release(now + 0.01), 2, 3).pick, None);
        }
        for now in [0.17, 0.31, 1.2] {
            let mut w = Wheel::default();
            w.step(hold(0., Vec2::ZERO), 2, 3);
            let held = w.step(hold(now, Vec2::ZERO), 2, 3);
            assert!(held.slow && held.block && w.active());
            let up = w.step(release(now + 0.01), 2, 3);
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
        for slot in 0..8 {
            for gap in [0.001, 0.17, 0.41] {
                let mut w = Wheel::default();
                let (from, last) = ((slot + 1) % 8, (slot + 3) % 8);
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
        for slot in 0..8 {
            let mut w = Wheel::default();
            let from = (slot + 1) % 8;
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
        w.aim(Vec2::new(18., 0.)); // 24 degrees
        assert_eq!(w.preview, Some(0));
        w.aim(Vec2::new(6., 0.));
        assert_eq!(w.preview, Some(1));
        w.aim(Vec2::new(-20., 30.));
        assert!(w.preview.is_some());
        w.aim(Vec2::new(-4., 10.));
        assert_eq!(w.preview, None);
    }
    #[test]
    fn interruptions_drop_both_open_and_pending_swaps() {
        for now in [0.01, 0.2] {
            for mode in 0..3 {
                let mut w = Wheel::default();
                w.step(hold(0., Vec2::ZERO), 2, 0);
                w.step(hold(now, Vec2::X * 30.), 2, 0);
                if mode == 0 {
                    w.cancel();
                } else {
                    let d = w.step(
                        Input {
                            escape: mode == 1,
                            cancel: mode == 2,
                            ..release(now + 0.01)
                        },
                        2,
                        0,
                    );
                    assert!(d.block && d.pick.is_none() && d.consume_escape == (mode == 1));
                }
                assert_eq!(w.step(release(now + 0.02), 2, 0).pick, None);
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
            w.step(hold(0., Vec2::ZERO), 2, 0);
            let d = w.step(
                Input {
                    direct: Some(6),
                    lines: -1.,
                    ..hold(time, Vec2::ZERO)
                },
                2,
                0,
            );
            let end = w.step(release(time + 0.01), 2, 0);
            assert_eq!(d.pick.into_iter().chain(end.pick).collect::<Vec<_>>(), [6]);
        }
    }
}
