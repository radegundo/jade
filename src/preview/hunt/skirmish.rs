//! Iris and the original flock. Each bird chooses a piece of floor, tips
//! into that run, then plants before raising the eye. A player can cut back
//! across a committed pass or punish the landing and the recoil.
use super::*;

#[derive(Clone, Copy, Default)]
pub(super) struct Pass {
    destination: Vec2,
    until: u32,
}

impl Agent {
    // The opening sight is deliberately steady for the first quick cut,
    // shell or hook. Wingmen peel off sooner on opposite sides.
    pub(super) fn settling(&self, f: &Fight, i: usize) -> bool {
        f.hurt[i] < 0.18
            || f.rack.line.is_some_and(|line| line.catch == Some(i))
            || self.seen && !f.flanker(i) && f.combat_ticks < [52, 14, 30][i]
    }

    pub(super) fn bird_goal(
        &mut self,
        f: &Fight,
        map: &Map,
        paths: &paths::Paths,
        i: usize,
        fix: Option<Vec3>,
    ) -> Vec2 {
        let home = &f.route.sheet.actors[i];
        let p = f.centers[i].xy();
        if f.flanker(i) && (p.x - home.at.x).abs() < 0.01 {
            // The workshop promises this exact axis and both endpoints.
            // Skids tuck in for the push, and the next release reverses it.
            let goal = home.at.y + f.lane_side[i] * home.lane;
            return Vec2::new(
                home.at.x,
                f.lane_start[i] + (goal - f.lane_start[i]) * ease((f.lane_time[i] - 0.07) / 0.48),
            );
        }
        if self.settling(f, i) || self.braced(f, i) {
            self.pass.until = 0;
            return p;
        }
        if self.pass.until > f.combat_ticks {
            return self.pass.destination;
        }
        let Some(mark) = fix else {
            // No line of sight or memory. Return to the roost and scan
            // instead of following the hidden player's current location.
            return home.at;
        };
        if !self.seen {
            return mark.xy();
        }
        let d = mark.xy() - p;
        let range = d.length();
        let forward = d.normalize_or_zero();
        let across = forward.perp();
        let side = wing(i, self.rounds);
        // The lead closes diagonally. Its two wings take wider arcs and
        // different ranges. At sword distance all three break across the
        // player's approach, leaving the charged blade a chance to connect.
        let (advance, cross, ticks) = if range < 9.5 {
            (-5.8, 6.5, 85)
        } else if range > 22. {
            ((range - 14.).min(12.), [5.8, 8.5, 7.][i], 115)
        } else {
            ((range - [13., 18., 15.][i]) * 0.62, [7.6, 9.4, 8.6][i], 92)
        };
        let mut best = f32::NEG_INFINITY;
        let mut destination = mark.xy();
        // Prefer a distinct firing lane, without running a graph search
        // every tick. If all three direct legs are obstructed the normal
        // path planner supplies a bend around cover or through the portal.
        for (bias, lateral) in [(1.4, side * cross), (0., -side * cross), (-3., 0.)] {
            let at = p + forward * advance + across * lateral;
            if !paths.clear(p, at) || crate::map::find_player_sector(at, map).is_none() {
                continue;
            }
            let at_eye = at.extend(trace::ground(map, at) + self.base);
            let mut score = bias;
            if trace::surface(map, at_eye, mark).is_some() {
                score -= 5.;
            }
            for j in 0..MAX_FOES {
                if j != i && f.active(j) {
                    let neighbor = f.centers[j].xy();
                    score -= (8. - at.distance(neighbor)).max(0.);
                    let lane = (neighbor - mark.xy()).normalize_or_zero();
                    let bearing = (at - mark.xy()).normalize_or_zero();
                    score -= 12. * (lane.dot(bearing) - 0.78).max(0.);
                }
            }
            if score > best {
                best = score;
                destination = at;
            }
        }
        self.pass = Pass {
            destination,
            until: f.combat_ticks.saturating_add(ticks),
        };
        self.next = 0;
        destination
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn still() -> Control {
        Control {
            front: Vec2::X,
            eye: crate::EYE_OFFSET,
            ..default()
        }
    }

    #[test]
    fn new_run_practice_and_an_authored_roost_all_break_formation() {
        let map = episode::level("nightfall", 0.).unwrap().0;
        for variant in 0..3 {
            let mut f = initial("nightfall", &map).unwrap();
            if variant == 1 {
                f.set_hunt(&map, 1);
            } else if variant == 2 {
                let mut sheet = f.route.sheet.clone();
                sheet.map = "workshop".into();
                sheet.actors[0].at.x += 1.;
                sheet.actors[0].id = "plover".into();
                sheet.validate("workshop", &map).unwrap();
                let text = serde_json::to_string(&sheet).unwrap();
                f = Fight::load_sheet(serde_json::from_str(&text).unwrap(), &map, 0.);
                f.ready_blade();
            }
            let mut p = f.route.sheet.spawn;
            let home = f.centers;
            let yaw = f.facing;
            for _ in 0..90 {
                f.tick(&map, &mut p, still());
            }
            assert_eq!(f.centers, home);
            assert!(!f.started && (f.facing[0] - yaw[0]).abs() > 0.2);
            f.tick(
                &map,
                &mut p,
                Control {
                    hold: true,
                    ..still()
                },
            );
            assert!(f.started && f.holding_blade());
            let mut angled = [0; 3];
            for tick in 1..157 {
                let old = f.centers;
                let bearing = f.facing;
                f.tick(&map, &mut p, still());
                assert_eq!(f.hunt.id, [0; MAX_FOES]);
                if tick < 50 {
                    assert_eq!(home[0], f.centers[0]);
                }
                for i in 0..3 {
                    let dir = Vec2::from_angle(f.facing[i]);
                    let leg = (f.centers[i] - old[i]).xy();
                    assert!(leg.length() < 0.13);
                    assert!((f.facing[i] - bearing[i]).abs() <= 5.2 * DT + 0.0001);
                    if leg.length() > 0.03
                        && dir.dot(leg.normalize()) > 0.89
                        && dir.dot((p - old[i].xy()).normalize()) < 0.95
                    {
                        angled[i] += 1;
                    }
                }
            }
            let moved = std::array::from_fn::<_, 3, _>(|i| (f.centers[i] - home[i]).xy());
            eprintln!("FLOCK {variant} movement {moved:?}, traveling yaw ticks {angled:?}");
            assert!(moved.iter().all(|d| d.length() > 5.));
            assert!(moved[0].x < -3. && moved[0].y.abs() > 2.);
            assert!(angled[0] >= 12 && angled.iter().sum::<i32>() > 60);
            assert_eq!(f.hunt.mode, u8::from(variant == 1));
            f.retry(&map, default());
            assert_eq!(f.centers, home);
            assert!(!f.started && f.hunt.actors[0].pass.until == 0);
        }
    }

    #[test]
    fn closing_range_changes_the_next_run_but_cannot_steer_this_one() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.hp = trio([3, 0, 0]);
        f.started = true;
        f.combat_ticks = 90;
        let home = f.centers[0].xy();
        let close = home - Vec2::X * 5.;
        f.hunt_move(&map, close.extend(1.6), Vec2::X);
        let turn = f.hunt.actors[0].pass;
        assert!(turn.destination.x > home.x + 4.);
        assert!((turn.destination.y - home.y).abs() > 4.);
        for k in 1..50 {
            f.combat_ticks += 1;
            let p = home - Vec2::X * 26. + Vec2::Y * if k < 25 { 6. } else { -6. };
            f.hunt_move(&map, p.extend(1.6), Vec2::X);
            assert_eq!(f.hunt.actors[0].pass.destination, turn.destination);
            assert_eq!(f.hunt.actors[0].pass.until, turn.until);
        }
        let far = home - Vec2::X * 26.;
        f.combat_ticks = turn.until;
        f.facing[0] = (far - f.centers[0].xy()).to_angle();
        f.hunt_move(&map, far.extend(1.6), Vec2::X);
        assert!(f.hunt.actors[0].pass.destination.x < home.x - 4.);
    }

    #[test]
    fn first_warning_stays_planted_the_locked_shot_misses_a_late_cut_then_iris_recovers() {
        for assist in [false, true] {
            let (map, mut f) = episode::level("nightfall", 0.).unwrap();
            f.hp = trio([3, 0, 0]);
            f.started = true;
            f.route.support.longer_tells = assist;
            let mut p = SPAWN;
            let mut plant = None;
            let mut locked = None;
            for t in 1i32..=370 {
                f.cues.clear();
                let motion = if locked.is_some() && p.y < 55. {
                    Vec2::Y
                } else {
                    Vec2::ZERO
                };
                f.tick(&map, &mut p, Control { motion, ..still() });
                if f.cues.contains(&Cue::Tell(0)) {
                    assert!(plant.replace((t, f.centers[0])).is_none());
                    assert!((t - 192).abs() <= 1, "late opening {t}");
                }
                if let Some((_, point)) = plant {
                    assert_eq!(point, f.centers[0]);
                }
                let a = f.hunt.actors[0];
                if a.locked {
                    assert_eq!(*locked.get_or_insert(a.aim), a.aim);
                    let heading = Vec2::from_angle(f.facing[0]);
                    assert!(heading.dot(a.aim.xy().normalize()) > 0.999);
                }
                if f.cues.contains(&Cue::Launch) {
                    assert_eq!(f.shots.len(), 1);
                    assert_eq!(f.shots[0].dir, locked.unwrap());
                    let duration = t - plant.unwrap().0;
                    assert!((duration - if assist { 144 } else { 72 }).abs() <= 1);
                    break;
                }
            }
            assert_eq!(f.hunt.actors[0].rounds, 1);
            let perch = f.centers[0];
            for t in 0..110 {
                f.tick(&map, &mut p, still());
                if t < 54 {
                    assert_eq!(perch, f.centers[0]);
                }
            }
            assert_eq!(f.hull, 100);
            assert!(perch.distance(f.centers[0]) > 2.);
        }
    }

    #[test]
    fn hearing_steers_a_bird_around_the_press_without_arming_a_shot_through_it() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.hp = trio([3, 0, 0]);
        f.started = true;
        f.combat_ticks = 128;
        f.serial = 1;
        f.timers[0] = 0.61;
        f.centers[0] = Vec3::new(64., 29., 1.8);
        f.route.sheet.actors[0].at = f.centers[0].xy();
        f.facing[0] = std::f32::consts::PI;
        let mut p = Vec2::new(51., 29.);
        let eye = p.extend(1.6);
        assert!(trace::surface(&map, f.centers[0], eye).is_some());
        let mut found = false;
        for tick in 0..300 {
            let old = f.centers[0];
            f.tick(&map, &mut p, still());
            assert!(
                f.hunt
                    .paths
                    .as_ref()
                    .unwrap()
                    .clear(old.xy(), f.centers[0].xy())
            );
            if f.hunt.actors[0].seen {
                found = true;
                assert!(tick > 20);
                break;
            }
            assert_eq!(f.hunt.actors[0].last, Vec3::ZERO);
            assert!(!f.cues.contains(&Cue::Tell(0)) && f.shots.is_empty());
        }
        assert!(found, "lost at {:?}", f.centers[0]);
    }

    #[test]
    fn a_rush_below_the_player_has_neither_a_counter_prompt_nor_contact_damage() {
        for id in [1, 2, 4, 6, 16] {
            let (map, mut f) = episode::level("nightfall", 0.).unwrap();
            f.set_hunt(&map, id + 1);
            f.hp[1..].fill(0);
            f.started = true;
            f.hunt.actors[0].aim = Vec3::NEG_X;
            f.hunt.actors[0].rounds = 1;
            f.centers[0] = Vec3::new(52.4, 50., f.hunt.actors[0].base);
            f.sent[0] = 0.22;
            let eye = SPAWN.extend(6.6);
            assert!(f.rush_risk(&map, eye).is_none());
            assert!(!f.contact_warning(&map, eye, Vec3::X));
            assert_eq!(f.hunt_attack(0, &map, eye, Vec2::X), 0);
            assert!(!f.hunt.actors[0].hit);
        }
    }

    #[test]
    fn the_animated_bill_clears_the_contact_ring_even_during_recoil() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        let eye = f.centers[0] - Vec3::X * 2.2 - Vec3::Z * 0.2;
        f.hunt_move(&map, eye, Vec2::X);
        assert_eq!(f.hunt.actors[0].tuck, 1.);
        let crown = metal::crown();
        for calm in [false, true] {
            for phase in 0..96 {
                f.age = phase as f32 * DT;
                f.started = true;
                f.hurt[0] = f.age;
                f.sent[0] = f.age;
                f.timers[0] = 0.8 - f.age;
                let posed = rig::body(&f, 0, calm).mul_transform(rig::neck_pose(&f, 0, calm));
                for v in &crown.pos {
                    let p = posed.transform_point(Vec3::from_array(*v));
                    assert!(
                        p.xy().distance(f.centers[0].xy()) < 2.04,
                        "crown {p} phase {phase}"
                    );
                }
            }
        }
        f.hunt_move(&map, SPAWN.extend(1.6), Vec2::X);
        assert_eq!(f.hunt.actors[0].tuck, 0.);
    }
}
