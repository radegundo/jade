//! Last Stop. The gun selects a flying return. Its existing velocity, not
//! the gun's bearing or the sender's current position, determines the rail.
use super::*;

impl Fight {
    pub(super) fn return_target(
        &self,
        map: &Map,
        eye: Vec3,
        aim: Vec3,
        limit: f32,
    ) -> Option<(f32, usize)> {
        self.guard
            .darts
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                // Use the ivory vanes' scale from Effect::Return. The long
                // decorative tail cannot catch a shot after the head passes.
                let radius = 0.52 * sat(0.1 + eye.distance(b.pos) * 0.1);
                let d = trace::sphere(eye, aim, b.pos, radius)?;
                (d > 0.
                    && d < limit
                    && trace::surface(map, eye, b.pos).is_none()
                    && trace::surface(map, self.muzzle, b.pos).is_none())
                .then_some((d, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(super) fn last_stop(&mut self, map: &Map, eye: Vec3, index: usize) {
        // Consume before damage so advance_returns cannot land this dart again.
        let b = self.guard.darts.remove(index);
        let remaining = (counter::RANGE - b.pos.distance(b.start)).max(0.);
        let wall = trace::surface(map, b.pos, b.pos + b.dir * remaining);
        let limit = wall.unwrap_or(1.) * remaining;
        let mut contacts = [(f32::INFINITY, 0); MAX_FOES];
        for (i, entry) in contacts.iter_mut().enumerate() {
            if !self.active(i) {
                continue;
            }
            let open = self.joint_contact(i, b.pos, b.dir).filter(|&d| {
                d < limit && trace::body_exposed(map, b.pos + b.dir * d, self.centers[i])
            });
            if let Some(d) = open.or_else(|| self.sight(i, b.pos, b.dir))
                && d < limit
                && trace::body_exposed(map, b.pos + b.dir * d, self.centers[i])
            {
                *entry = (d, i);
            }
        }
        contacts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

        self.streak = 0.;
        self.aim_end = b.pos;
        self.rack.streak(self.muzzle, b.pos, 0.052, 0.16);
        self.fx.burst(b.pos, self.serial, fx::Kind::Hit);
        self.rack.ring(b.pos, b.dir, 0.94);
        let end = b.pos + b.dir * contacts[1].0.min(limit);
        self.rack.streak(b.pos, end, 0.115, 0.26);
        if contacts[0].0.is_finite() {
            // One return and one trigger pull, even with two distinct kills.
            self.guard.hits = self.guard.hits.saturating_add(1);
            self.landed = self.landed.saturating_add(1);
        }
        for (rank, &(d, target)) in contacts[..2].iter().enumerate() {
            if !d.is_finite() {
                break;
            }
            let at = b.pos + b.dir * d;
            self.rack.ring(at, b.dir, if rank == 0 { 1.6 } else { 2.3 });
            let kind = if b.beam {
                breach::Impact::Beam
            } else {
                breach::Impact::LastStop
            };
            if !self.counter_hit(target, b.pos, at, kind, 3, eye.distance(at)) {
                self.hit_machine(target, at, eye, 3);
            }
        }
        if wall.is_some() && !contacts[1].0.is_finite() {
            self.fx
                .burst(end - b.dir * 0.05, self.serial, fx::Kind::Miss);
        }
        self.cues.push(Cue::LastStop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EYE: Vec3 = Vec3::new(50., 50., 1.6);

    fn returned(eye: Vec3, distance: f32) -> (Map, Fight) {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.rack.mounted = 0;
        f.rack.draw = 0;
        f.swap_age = 1.;
        f.hull = 45;
        f.muzzle = eye;
        f.centers = trio([33., 26., 20.].map(|d| eye + Vec3::X * d));
        f.reflect(
            Bolt {
                start: f.centers[2],
                pos: eye + Vec3::X * distance,
                dir: Vec3::NEG_X,
                passed: false,
            },
            false,
        );
        assert_eq!((f.guard.caught, f.hull, f.repair_total), (1, 65, 20));
        (map, f)
    }

    #[test]
    fn one_paid_shot_pierces_two_in_distance_order_only_once() {
        let (map, mut f) = returned(EYE, 5.);
        let rounds = f.supply.mag[0];
        f.trigger = true;
        f.triggers(
            &map,
            EYE,
            Control {
                front: Vec2::X,
                ..default()
            },
        );
        assert_eq!(f.supply.mag[0], rounds - 1);
        assert!(f.guard.darts.is_empty());
        assert_eq!(f.cues.last(), Some(&Cue::LastStop));
        assert_eq!(f.hp, trio([3, 0, 0]));
        assert_eq!(f.rack.trails.last().unwrap().end, f.contact[1]);
        assert!(f.contact[2].x < f.contact[1].x);
        f.counter(&map, EYE, Vec3::X);
        assert_eq!(
            (f.guard.caught, f.guard.hits, f.serial, f.landed),
            (1, 1, 1, 1)
        );
        assert_eq!((f.hull, f.repair_total), (65, 20));
        assert_eq!(f.hp, trio([3, 0, 0]));
    }

    #[test]
    fn missing_the_return_keeps_the_repair_and_normal_single_hit() {
        let (map, mut f) = returned(EYE, 4.);
        f.shoot(&map, EYE, Vec3::Y);
        assert_eq!(f.guard.darts.len(), 1);
        assert!(!f.cues.contains(&Cue::LastStop));
        for _ in 0..360 {
            f.counter(&map, EYE, Vec3::Y);
            if f.guard.darts.is_empty() {
                break;
            }
        }
        assert_eq!(f.hp, trio([3, 3, 0]));
        assert_eq!(
            (f.guard.hits, f.landed, f.hull, f.repair_total),
            (1, 0, 65, 20)
        );
    }

    #[test]
    fn strafing_shooter_and_moving_sender_cannot_redirect_the_line() {
        let (map, mut f) = returned(EYE, 6.);
        f.centers[2].y += 4.;
        let eye = EYE + Vec3::new(0., 4., 1.);
        let aim = (f.guard.darts[0].pos - eye).normalize();
        f.shoot(&map, eye, aim);
        assert_eq!(f.hp, trio([0, 0, 3]));
        assert_eq!(f.contact[1].y, EYE.y);
        assert_eq!(f.contact[0].z, EYE.z);
        assert_eq!((f.serial, f.landed), (1, 1));
    }

    #[test]
    fn nearest_visible_return_must_beat_the_first_body_and_the_barrel() {
        let (map, mut f) = returned(EYE, 6.);
        let mut near = f.guard.darts[0];
        near.pos.x -= 2.;
        near.start = near.pos;
        f.guard.darts.push(near);
        let (d, index) = f.return_target(&map, EYE, Vec3::X, 220.).unwrap();
        assert_eq!(index, 1);
        assert!(d > 3. && d < 4.);
        assert!(f.return_target(&map, EYE, Vec3::X, d).is_none());
        f.centers[0] = EYE + Vec3::X * 3.;
        f.shoot(&map, EYE, Vec3::X);
        assert_eq!(f.guard.darts.len(), 2);
        assert!(f.hp[0] < 3);
        // Boiler's press covers x=56..61 at y=29. A clear eye alone
        // does not suffice if the barrel would shoot through the press.
        let eye = Vec3::new(53., 29., 1.6);
        f.muzzle = Vec3::new(63., 29., 1.6);
        f.guard.darts[0].pos = eye + Vec3::X * 2.;
        f.guard.darts[1].pos = f.muzzle;
        assert!(f.return_target(&map, eye, Vec3::X, 220.).is_none());
    }

    #[test]
    fn hitting_a_bolt_with_no_machine_in_its_path_grants_no_score() {
        let (map, mut f) = returned(EYE, 5.);
        for center in &mut f.centers {
            center.y += 4.;
        }
        f.shoot(&map, EYE, Vec3::X);
        assert!(f.guard.darts.is_empty());
        assert_eq!(f.cues.last(), Some(&Cue::LastStop));
        assert_eq!(f.hp, trio([3, 3, 3]));
        assert_eq!((f.guard.hits, f.serial, f.landed), (0, 1, 0));
        assert_eq!((f.hull, f.repair_total), (65, 20));
    }

    #[test]
    fn press_clips_the_rail_and_even_a_protruding_body_sphere() {
        let eye = Vec3::new(46., 29., 1.6);
        let (map, mut f) = returned(eye, 4.);
        f.centers = trio([63., 56.4, 54.].map(|x| Vec3::new(x, 29., 1.6)));
        f.hp[..LEADS].fill(6);
        f.shoot(&map, eye, Vec3::X);
        assert_eq!(f.hp, trio([6, 6, 3]));
        assert!((f.rack.trails.last().unwrap().end.x - 56.).abs() < 0.001);
        assert_eq!((f.guard.hits, f.landed), (1, 1));
    }

    #[test]
    fn real_catch_leaves_a_deliberate_follow_up_after_the_draw_and_retains_the_repair() {
        for used in [0, 6] {
            let (map, mut f) = episode::level("nightfall", 0.).unwrap();
            f.ready_blade();
            f.hull = 53;
            f.timers.fill(200.);
            f.centers = trio([23., 31., 36.].map(|d| EYE + Vec3::X * d));
            f.shots.push(Bolt {
                pos: EYE + Vec3::X * 6.,
                start: f.centers[0],
                dir: Vec3::NEG_X,
                passed: false,
            });
            let c = Control {
                front: Vec2::X,
                eye: 1.6,
                ..default()
            };
            let mut p = SPAWN;
            f.guard.input(true, true);
            f.tick(&map, &mut p, c);
            assert_eq!(f.guard.caught, 1);
            let rounds = f.supply.mag[used];
            for _ in 0..12 {
                f.tick(&map, &mut p, c);
            }
            f.choose_slot(used);
            for _ in 0..46 {
                f.tick(&map, &mut p, c);
            }
            assert_eq!(f.weapon_slot(), used);
            assert_eq!(f.guard.darts.len(), 1);
            f.press_fire(Vec3::X);
            f.tick(&map, &mut p, c);
            assert_eq!(f.choir.trick, choir::Trick::LastStop, "{used}");
            assert!(f.guard.darts.is_empty() && f.choir.notice > 0.);
            assert_eq!(f.hp, trio([0, 0, 3]));
            assert_eq!(
                (f.guard.caught, f.guard.hits, f.serial, f.landed),
                (1, 1, 1, 1)
            );
            assert_eq!(
                (f.hull, f.repair_total, f.supply.mag[used]),
                (73, 20, rounds - 1)
            );
        }
    }

    #[test]
    fn cadence_cannot_overrun_the_return_pool() {
        let steps = (counter::ARC / counter::ARC_STEP).ceil()
            + ((counter::RANGE - counter::ARC) / (82. * DT)).ceil();
        assert!(steps < f32::from(counter::FOLLOW_THROUGH) * counter::RETURNS as f32);
    }
}
