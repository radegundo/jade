//! A single enamel tag for the machine actually under the reticle. An
//! intentional F1 hold trades the short label for the full Practice hint.
use super::*;

#[derive(Default)]
pub(in crate::nightfall) struct Focus {
    lock: Option<(usize, u8, f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Watch,
    Open,
    Broken,
}

fn visible(f: &Fight, map: &Map, eye: Vec3, aim: Vec3) -> Option<usize> {
    // Use the weapon ray, including altitude, pitch and each machine's own
    // radius. A nearer body wins even if the rear machine has an open part.
    let (i, near) = f.trace_round(map, eye, aim, 220.).1?;
    let hit = eye + aim * near;
    (f.hunt.id[i] != 0
        && trace::surface(map, eye, hit).is_none()
        && trace::body_exposed(map, hit, f.centers[i]))
    .then_some(i)
}

impl Focus {
    // A passing swipe should not flash a succession of unrelated labels.
    // Losing the ray or starting a new fight discards the old acquisition.
    fn held(&mut self, target: Option<(usize, u8)>, age: f32) -> bool {
        let Some((i, id)) = target else {
            self.lock = None;
            return false;
        };
        if let Some((previous, kind, start)) = self.lock
            && (i, id) == (previous, kind)
            && age >= start
        {
            return age - start >= 0.10;
        }
        self.lock = Some((i, id, age));
        false
    }

    pub(super) fn draw(
        &mut self,
        d: &mut Draw<'_>,
        f: &Fight,
        map: &Map,
        player: &Transform,
        view: &ViewInfo,
        words: bool,
    ) {
        // The break is authoritative even when the hit removed the last target.
        if let Some((message, remaining)) = f.recent_breach()
            && remaining > 0.
        {
            self.lock = None;
            d.counter_tag(message, Mark::Broken, false);
            return;
        }
        let eye = f.player_eye(map, player.translation.xy(), view.eye_height);
        let aim = (player.rotation * Vec3::X)
            .xy()
            .extend(view.pitch)
            .normalize_or_zero();
        let target = visible(f, map, eye, aim).map(|i| (i, f.hunt.id[i]));
        let held = self.held(target, f.age);
        if let Some((i, _)) = target
            && (held || words)
        {
            let cue = f.breach_cue(i);
            d.counter_tag(
                if words { cue.hint } else { cue.label },
                if cue.armed { Mark::Open } else { Mark::Watch },
                !words,
            );
        }
    }
}

impl Draw<'_> {
    // Below captions and left of the scope. Hollow diamond, filled diamond
    // and check mark keep the three states distinct in every ink edition.
    fn counter_tag(&mut self, text: &str, mark: Mark, key: bool) {
        let right = 37 + text.len() as i32 * 8 + if key { 26 } else { 0 };
        let success = mark == Mark::Broken;
        let ink = match mark {
            Mark::Watch => MOON,
            Mark::Open => press::HONEY,
            Mark::Broken => BLACK,
        };
        self.cut(
            &[(12, 69), (right + 5, 69), (right - 1, 86), (12, 86)],
            if success { press::HONEY } else { BLACK },
        );
        let at = IVec2::new;
        if success {
            for y in 0..2 {
                self.line(at(17, 77 + y), at(20, 80 + y), ink);
                self.line(at(20, 80 + y), at(27, 73 + y), ink);
            }
        } else {
            for dy in -4i32..=4 {
                let r = 4 - dy.abs();
                if mark == Mark::Open {
                    self.rect(22 - r, 77 + dy, 2 * r + 1, 1, ink);
                } else {
                    self.rect(22 - r, 77 + dy, 1, 1, ink);
                    self.rect(22 + r, 77 + dy, 1, 1, ink);
                }
            }
        }
        self.print(33, 74, text, 1, ink);
        if key {
            self.rect(right - 25, 71, 22, 13, SHADE);
            self.print(right - 22, 74, "F1", 1, BONE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swipes_occlusion_slot_changes_and_retries_restart_focus() {
        let mut focus = Focus::default();
        for (t, target, visible) in [
            (1., Some((0, 1)), false),
            (1.05, Some((0, 1)), false),
            (1.12, Some((0, 1)), true),
            (1.13, None, false),
            (1.14, Some((0, 1)), false),
            (1.30, Some((0, 1)), true),
            (1.37, Some((1, 1)), false),
            (1.50, Some((1, 2)), false),
            (1.65, Some((1, 2)), true),
            (0., Some((1, 2)), false),
        ] {
            assert_eq!(focus.held(target, t), visible);
        }
    }

    #[test]
    fn nearest_visible_live_machine_wins_and_cover_blocks_the_tag() {
        let (mut map, mut f) = episode::level("nightfall", 0.).unwrap();
        map.sectors[0].obstacles[0].top = 2.;
        let eye = Vec3::new(52., 29., 1.);
        f.hunt.id = [1, 5, 9];
        f.centers = [eye + Vec3::X * 11., eye + Vec3::X * 3., eye - Vec3::X * 3.];
        assert_eq!(visible(&f, &map, eye, Vec3::X), Some(1));
        assert_eq!(visible(&f, &map, eye, Vec3::Z), None);
        f.hp[1] = 0;
        // The low block at x=56 stands between the eye and the far machine.
        assert_eq!(visible(&f, &map, eye, Vec3::X), None);
        f.centers[0].z = 5.;
        let upward = (f.centers[0] - eye).normalize();
        assert_eq!(visible(&f, &map, eye, upward), Some(0));
        f.hunt.id[0] = 0;
        assert_eq!(visible(&f, &map, eye, upward), None);
    }

    #[test]
    fn counter_tag_clears_captions_scope_and_sight_with_large_or_normal_text() {
        for palette in EDITIONS {
            for large in [false, true] {
                for (mark, key, text) in [
                    (Mark::Watch, true, "STEERING PLATE"),
                    (Mark::Open, true, "STEERING PLATE"),
                    (Mark::Broken, false, "BELLOWS RUPTURED"),
                    (Mark::Open, false, "HOLD THE LINE AND HIT THE OPEN VENT"),
                ] {
                    let mut pixels = vec![0; (W * H * 4) as usize];
                    Draw(&mut pixels, palette, large).counter_tag(text, mark, key);
                    let mut count = 0;
                    for (n, px) in pixels.as_chunks::<4>().0.iter().enumerate() {
                        if px[3] == 0 {
                            continue;
                        }
                        count += 1;
                        let (x, y) = (n as i32 % W, n as i32 / W);
                        assert!((69..86).contains(&y));
                        if key || mark == Mark::Broken {
                            assert!((x - W / 2).pow(2) + (y - H / 2).pow(2) > 168 * 168);
                        }
                    }
                    assert!(count > 1000);
                }
            }
        }
    }
}
