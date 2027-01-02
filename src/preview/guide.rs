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
    Stalled,
    Broken,
}

fn visible(f: &Fight, map: &Map, eye: Vec3, aim: Vec3) -> Option<(usize, f32)> {
    // Use the weapon ray, including altitude, pitch and each machine's own
    // radius. A nearer body wins even if the rear machine has an open part.
    let (i, near) = f.trace_round(map, eye, aim, 220.).1?;
    let hit = eye + aim * near;
    (f.hunt.id[i] != 0
        && trace::surface(map, eye, hit).is_none()
        && trace::body_exposed(map, hit, f.centers[i]))
    .then_some((i, near))
}

// Gold means the eye ray actually reaches the live part. Looking at the
// hull from the wrong side must never light up an inset plate. Use the
// traced distance too, so a covered part cannot borrow a visible hull.
// Muzzle, weapon spread and recovery still belong to the weapon itself.
fn on_part(f: &Fight, i: usize, eye: Vec3, aim: Vec3, near: f32) -> bool {
    f.joint_contact(i, eye, aim).is_some_and(|t| t == near)
}

// One short instruction takes the place of the name during an opening.
// The long F1 hint and Practice show how to set it up on the next pass.
fn action(f: &Fight, i: usize, eye: Vec3, cue: &breach::Cue, lined_up: bool) -> &'static str {
    let id = f.hunt.id[i];
    if f.holding_blade() {
        match id {
            3 if f.flight.airborne() => return "CUT IN MIDAIR",
            3 => return "JUMP AND CUT",
            4 if f.hunt.actors[i].hit => return "CUT THE PIN",
            4 => return "PARRY OR CUT",
            8 => return "PARRY A BOLT",
            9 => return "PARRY THE BEAM",
            11 if f.chain_parry_live(i) => return "PARRY THE CHAIN",
            12 if f.flight.airborne() && eye.z > f.centers[i].z => return "CUT FROM ABOVE",
            12 => return "JUMP ABOVE IT",
            15 => return "CUT THE BASKET",
            14 if f.shutters(i) => return "DRAW FURNACE",
            _ => return "DRAW TRESTLE",
        }
    }
    if f.weapon_slot() == 3 {
        return if f.shutters(i) {
            "ROCKET SHUTTERS"
        } else {
            "DRAW TRESTLE"
        };
    }
    // A real hit on the middle of the cable counts even when the mast
    // faces away. For other parts ask the same posed joint as the shot.
    let facing = lined_up
        || f.joint_contact(i, eye, (cue.point - eye).normalize_or_zero())
            .is_some();
    match id {
        1 if !facing => "SIDESTEP RUSH",
        1 => "SHOOT THE TAIL",
        2 if !facing => "FLANK THE JAW",
        2 => "SHOOT SIDE JAW",
        3 if !facing => "JUMP THE WAVE",
        3 => "SHOOT THE CROWN",
        4 if !facing => "GET ABOVE PIN",
        4 => "SHOOT TOP PIN",
        5 if !facing => "FACE THE LAMP",
        5 => "SHOOT LANTERN",
        6 if !facing => "SLIDE UNDER",
        6 => "SHOOT THE BELLY",
        7 if !facing => "USE BRASS CHOIR",
        7 => "SHOOT THE GILLS",
        8 if !facing => "FACE THE THROAT",
        8 => "SHOOT THE THROAT",
        9 if !facing => "FACE THE LENS",
        9 => "FIRE AT LENS",
        10 if !facing => "FLANK FOR TANK",
        10 => "SHOOT REAR TANK",
        11 if !facing => "FLANK FOR PAWL",
        11 => "SHOOT THE PAWL",
        12 if !facing => "DOUBLE JUMP",
        12 => "SHOOT PISTON CAP",
        13 => "SHOOT THE CABLE",
        14 if f.shutters(i) && !facing => "ROCKET SHUTTERS",
        14 if !facing => "GET BEHIND IT",
        14 => "SHOOT REAR RIBS",
        15 if !facing => "FLANK THE BASKET",
        15 => "SHOOT THE BASKET",
        16 if !facing => "CIRCLE TURRET",
        16 => "SHOOT REAR RING",
        _ => cue.label,
    }
}

// The normal pattern and the two-shell choke have different reach.
// The trigger's tight flag only exists inside the discharge itself.
#[derive(PartialEq, Eq, Debug)]
enum Pattern {
    Normal,
    Choke,
    Short,
}

fn pattern(f: &Fight, near: f32) -> Pattern {
    if f.weapon_slot() != 1 || near < 31. {
        Pattern::Normal
    } else if near < 62. && f.supply.mag[1] >= 2 && f.supply.alt_cool[1] <= 0. {
        Pattern::Choke
    } else {
        Pattern::Short
    }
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
            if f.stalled_breach() {
                d.counter_tag("STALLED / FINISH", Mark::Stalled, false);
            } else {
                d.counter_tag(message, Mark::Broken, false);
            }
            return;
        }
        let eye = f.player_eye(map, player.translation.xy(), view.eye_height);
        let aim = (player.rotation * Vec3::X)
            .xy()
            .extend(view.pitch)
            .normalize_or_zero();
        let target = visible(f, map, eye, aim);
        let held = self.held(target.map(|(i, _)| (i, f.hunt.id[i])), f.age);
        let Some((i, near)) = target else {
            return;
        };
        let cue = f.breach_cue(i);
        let lined_up = cue.armed && on_part(f, i, eye, aim, near);
        // Surveyor paints for 0.4 s before its 0.2 s lock. Give the
        // player the lead-in, and never spend half the lock on dwell.
        let painting = f.hunt.id[i] == 9 && f.timers[i] <= 0.60 && f.hunt.actors[i].ray.is_some();
        if !held && !words && !painting && !lined_up {
            return;
        }
        let shot = pattern(f, near);
        let text = if words {
            cue.hint
        } else if lined_up && shot == Pattern::Choke {
            "USE CHOKE"
        } else if lined_up && shot == Pattern::Short {
            "CLOSE THE GAP"
        } else if cue.armed {
            action(f, i, eye, &cue, lined_up)
        } else if painting {
            if f.weapon_slot() == 3 {
                "DRAW TRESTLE"
            } else if f.holding_blade() {
                "WATCH THE BEAM"
            } else {
                "AIM AT LENS"
            }
        } else {
            cue.label
        };
        // A rocket hits the hull. Only a live shutter takes the special
        // explosion. The guard sight already owns precise parry timing.
        let ready = match f.weapon_slot() {
            3 => f.shutters(i),
            sword::SHRIKE => false,
            1 => lined_up && shot != Pattern::Short,
            _ => lined_up,
        };
        d.counter_tag(
            text,
            if ready { Mark::Open } else { Mark::Watch },
            !words && !cue.armed,
        );
    }
}

impl Draw<'_> {
    // Below captions and left of the scope. A stall gets pause bars,
    // reserving the check for a completed break in every ink edition.
    fn counter_tag(&mut self, text: &str, mark: Mark, key: bool) {
        let right = 37 + text.len() as i32 * 8 + if key { 26 } else { 0 };
        let success = matches!(mark, Mark::Stalled | Mark::Broken);
        let ink = match mark {
            Mark::Watch => MOON,
            Mark::Open => press::HONEY,
            Mark::Stalled | Mark::Broken => BLACK,
        };
        self.cut(
            &[(12, 69), (right + 5, 69), (right - 1, 86), (12, 86)],
            if success { press::HONEY } else { BLACK },
        );
        let at = IVec2::new;
        if mark == Mark::Stalled {
            self.rect(18, 73, 3, 9, ink);
            self.rect(24, 73, 3, 9, ink);
        } else if success {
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
        f.hunt.id = trio([1, 5, 9]);
        f.centers = trio([eye + Vec3::X * 11., eye + Vec3::X * 3., eye - Vec3::X * 3.]);
        assert_eq!(visible(&f, &map, eye, Vec3::X).map(|h| h.0), Some(1));
        assert_eq!(visible(&f, &map, eye, Vec3::Z), None);
        f.hp[1] = 0;
        // The low block at x=56 stands between the eye and the far machine.
        assert_eq!(visible(&f, &map, eye, Vec3::X), None);
        f.centers[0].z = 5.;
        let upward = (f.centers[0] - eye).normalize();
        assert_eq!(visible(&f, &map, eye, upward).map(|h| h.0), Some(0));
        f.hunt.id[0] = 0;
        assert_eq!(visible(&f, &map, eye, upward), None);
    }

    #[test]
    fn closed_tags_identify_every_machine_and_share_the_practice_tip() {
        let mut f = Fight::default();
        for id in 1..=hunt::COUNT {
            f.hunt.id[0] = id;
            let cue = f.breach_cue(0);
            assert!(cue.label.starts_with(hunt::NAMES[id as usize]));
            assert!(cue.label.is_ascii() && cue.label.len() <= 14);
            assert_eq!(cue.hint, breach::hint(id));
            assert!(cue.hint.is_ascii() && cue.hint.len() <= 35);
        }
    }

    #[test]
    fn shutters_allow_a_rocket_but_the_front_cannot_claim_a_rib_shot() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let mut f = Fight {
            started: true,
            hull: 50,
            ..default()
        };
        f.set_hunt(&map, 15);
        f.timers[0] = 0.15;
        f.sent[0] = 10.;
        let cue = f.breach_cue(0);
        let n = rig::weak_parts::normal(&f, 0, f.sensor_calm);
        let front = cue.point - n * 5.;
        let rear = cue.point + n * 5.;
        assert!(cue.armed && f.shutters(0));
        assert!(!on_part(&f, 0, front, n, 5.));
        assert_eq!(action(&f, 0, front, &cue, false), "ROCKET SHUTTERS");
        let d = f.joint_contact(0, rear, -n).unwrap();
        assert!(!on_part(&f, 0, rear, -n, d - 1.));
        assert!(on_part(&f, 0, rear, -n, d));
        assert_eq!(action(&f, 0, rear, &cue, true), "SHOOT REAR RIBS");
    }

    #[test]
    fn grapnel_range_hint_checks_both_shells_and_the_choke_cooldown() {
        let (_, mut f) = episode::level("nightfall", 0.).unwrap();
        f.burst = true;
        f.want = true;
        f.supply.mag[1] = 2;
        assert_eq!(f.weapon_slot(), 1);
        assert_eq!(pattern(&f, 30.99), Pattern::Normal);
        assert_eq!(pattern(&f, 31.), Pattern::Choke);
        assert_eq!(pattern(&f, 62.), Pattern::Short);
        f.supply.alt_cool[1] = 0.1;
        assert_eq!(pattern(&f, 45.), Pattern::Short);
        f.supply.alt_cool[1] = 0.;
        f.supply.mag[1] = 1;
        assert_eq!(pattern(&f, 45.), Pattern::Short);
        f.burst = false;
        f.want = false;
        assert_eq!(pattern(&f, 45.), Pattern::Normal);
    }

    #[test]
    fn switchman_only_invites_the_parry_on_the_outgoing_chain() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&map, 12);
        f.ready_blade();
        f.started = true;
        let eye = f.centers[0] - Vec3::X * 7.;
        f.hunt.actors[0].rounds = 1;
        f.hunt.actors[0].ray = Some([f.centers[0], eye]);
        f.sent[0] = 0.1;
        let cue = f.breach_cue(0);
        assert!(cue.armed);
        assert_eq!(action(&f, 0, eye, &cue, false), "PARRY THE CHAIN");
        f.sent[0] = 0.19;
        assert!(f.joint_open(0));
        assert_eq!(action(&f, 0, eye, &cue, false), "DRAW TRESTLE");
        f.sent[0] = 0.1;
        f.hunt.actors[0].hit = true;
        assert!(!f.chain_parry_live(0));
        f.rack.mounted = 3;
        f.rack.draw = 3;
        assert_eq!(action(&f, 0, eye, &cue, true), "DRAW TRESTLE");
    }

    #[test]
    fn counter_tag_clears_captions_scope_and_sight_with_large_or_normal_text() {
        for palette in EDITIONS {
            for large in [false, true] {
                for (mark, key, text) in [
                    (Mark::Watch, true, "STEERING PLATE"),
                    (Mark::Open, true, "STEERING PLATE"),
                    (Mark::Broken, false, "BELLOWS RUPTURED"),
                    (Mark::Stalled, false, "STALLED / FINISH"),
                    (Mark::Open, false, "SHOOT THE BASKET"),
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
                        if key || text.len() <= 16 {
                            assert!((x - W / 2).pow(2) + (y - H / 2).pow(2) > 168 * 168);
                        }
                    }
                    assert!(count > 1000);
                }
            }
        }
    }
}
