//! The wrist fires along the sight. Once taut the line controls the same
//! velocity that goes through footwork's wall, body, roof and gate checks.
use super::*;

const REACH: f32 = 39.;
const ENEMY_GAP: f32 = 4.3;
const WALL_GAP: f32 = 2.1;
const JUMP_WINDOW: f32 = 16. * DT;
const MAX_SPEED: f32 = 76.;

impl Rack {
    // A leap during travel or near first tension starts the swing. A
    // deliberate later jump releases it, even with no air step left.
    pub(in super::super) fn jump_on_line(&mut self, airborne: bool) -> bool {
        let Some(line) = self.line.as_mut().filter(|l| l.pulled && l.home.is_none()) else {
            return false;
        };
        if line.catch.is_some() || line.age - line.launch > JUMP_WINDOW {
            self.hook_requested = true;
            return false;
        }
        airborne && !line.boosted && std::mem::take(&mut line.grounded)
    }
}

impl Fight {
    // The reticle and the cast must agree, including the wrist sweep.
    fn hook_ray(
        &self,
        map: &Map,
        eye: Vec3,
        aim: Vec3,
        muzzle: Vec3,
    ) -> (Vec3, Option<usize>, bool) {
        let (mut end, hit, wall) = self.trace_hull(map, eye, aim, REACH);
        let mut catch = hit.map(|(i, _)| i);
        let mut solid = catch.is_some() || wall && marks::solid_face(map, end, aim);
        if wall
            && !solid
            && let Some(wire) = station::contact_wire::nearest(map, eye, end, REACH)
        {
            end = wire;
            solid = true;
        }
        solid &= eye.distance(end) >= 2.5;
        // A left-hand graze may shorten the cast but cannot substitute a
        // different anchor for the crosshair. Leave the hit face itself out.
        if let Some(t) = trace::surface(map, muzzle, end.lerp(muzzle, 0.0005)) {
            end = muzzle.lerp(end, t * 0.9995);
            catch = None;
            solid = false;
        }
        (end, catch, solid)
    }

    pub(in super::super) fn sight_hook(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        self.rack.anchor_sight = None;
        if self.drill
            || self.swap_age < tool::LOCK
            || self.rack.hook_cool > 1e-5
            || self.rack.line.is_some()
            || aim.z < 0.09
        {
            return;
        }
        let hand = Transform::from_translation(eye).looking_to(aim, Vec3::Z);
        let muzzle = hand.transform_point(wrist::port(0.));
        if trace::surface(map, eye, muzzle).is_some() {
            return;
        }
        let (point, _, solid) = self.hook_ray(map, eye, aim, muzzle);
        if solid {
            let offset = point - eye;
            let right = aim.cross(Vec3::Z).normalize_or_zero();
            let up = right.cross(aim);
            self.rack.anchor_sight =
                Some(Vec2::new(offset.dot(right), -offset.dot(up)) / offset.dot(aim).max(0.01));
        }
    }

    fn cast_line(&mut self, map: &Map, eye: Vec3, aim: Vec3, muzzle: Vec3) {
        if trace::surface(map, eye, muzzle).is_some() {
            self.rack.cool(20. * DT);
            return;
        }
        let (end, catch, solid) = self.hook_ray(map, eye, aim, muzzle);
        let range = eye.distance(end);
        self.rack.line = Some(Line {
            end,
            at: muzzle,
            catch,
            age: 0.,
            pulled: false,
            launch: (muzzle.distance(end) / 192.).clamp(0.042, 0.205),
            solid,
            heading: aim,
            reel: (24. + range * 1.15).min(66.),
            grounded: false,
            boosted: false,
            home: None,
        });
        self.cues.push(Cue::Winch);
    }

    pub(in super::super) fn line_velocity(
        &mut self,
        map: &Map,
        p: Vec2,
        c: Control,
    ) -> Option<Vec2> {
        let requested = std::mem::take(&mut self.rack.hook_requested);
        if !requested && self.rack.line.is_none() {
            return None;
        }
        let eye = self.player_eye(map, p, c.eye);
        let aim = c.front.extend(c.pitch).normalize_or_zero();
        let hand = Transform::from_translation(eye).looking_to(aim, Vec3::Z);
        if requested && self.rack.line.is_none() {
            if self.drill || self.swap_age < tool::LOCK || self.rack.hook_cool > 1e-5 {
                return None;
            }
            self.cast_line(map, eye, aim, hand.transform_point(wrist::port(0.)));
        } else if requested && let Some(mut line) = self.rack.line.take() {
            self.rack.finish(&mut line);
            self.rack.line = Some(line);
        }
        let mut line = self.rack.line.take()?;
        let prev = line.age;
        line.age += DT;
        let muzzle = hand.transform_point(wrist::port(line.age));
        let mut stride = None;
        if let Some((from, age)) = line.home {
            let u = (line.age - age) / 0.106;
            if u >= 1. {
                return None;
            }
            line.at = from.lerp(muzzle, ease(u));
        } else if line.catch.is_some_and(|i| !self.active(i)) || self.dash_age < BURST {
            self.rack.finish(&mut line);
        } else {
            if let Some(i) = line.catch {
                line.end = self.centers[i];
            }
            if line.age < line.launch {
                // Turning the camera moves the wrist, not the projectile.
                let next = line.at.lerp(line.end, DT / (line.launch - prev));
                if let Some(t) = trace::surface(map, line.at, next) {
                    line.at = line.at.lerp(next, t);
                    self.rack.finish(&mut line);
                } else {
                    line.at = next;
                }
            } else {
                line.at = line.end;
                let axis = (line.end - eye).normalize_or_zero();
                let past = axis.dot(line.heading) <= 0. || axis.dot(aim) < -0.18;
                let close = if line.catch.is_some() {
                    line.end.xy().distance(p) <= ENEMY_GAP
                } else {
                    line.end.distance(eye) <= WALL_GAP
                };
                if !line.solid
                    || close
                    || past
                    || line.age > line.launch + 1.05
                    || trace::surface(map, eye, line.end.lerp(eye, 0.0005)).is_some()
                    || trace::surface(map, muzzle, line.end.lerp(muzzle, 0.0005)).is_some()
                {
                    self.rack.finish(&mut line);
                } else {
                    if !line.pulled {
                        line.pulled = true;
                        line.grounded = !self.flight.airborne();
                        if line.catch.is_some() {
                            self.supply.flash(supply::Flash::Latch, 0);
                        }
                        self.fx.burst(line.end, self.serial, fx::Kind::Hit);
                        self.cues.push(Cue::CatchLine);
                        self.started = true;
                        self.steam.armed = self.route.sheet.vent.is_some();
                    }
                    self.flight.coasting = line.catch.is_none();
                    stride = Some(if line.catch.is_some() {
                        // A combat zip tracks the live target and brakes
                        // outside melee range, even with forward held.
                        let d = line.end.xy() - p;
                        d.normalize_or_zero() * ((d.length() - ENEMY_GAP) / DT).min(MAX_SPEED)
                    } else {
                        self.swing(&mut line, eye, axis, aim, c)
                    });
                }
            }
        }
        self.rack.line = Some(line);
        stride
    }

    fn swing(&mut self, line: &mut Line, eye: Vec3, axis: Vec3, aim: Vec3, c: Control) -> Vec2 {
        let f = &mut self.flight;
        let mut velocity = f.velocity.extend(f.up);
        if !line.boosted && f.recent_leap > 0 && line.age - line.launch <= JUMP_WINDOW {
            line.boosted = true;
            velocity.z += 5.5;
        }

        // Gravity already ran in vertical_step. Counter part of it on a
        // rising line so even a shallow shot can haul us onto a roof.
        let reach = line.end - eye;
        velocity.z += 45. * DT * sat(reach.z / 2.);

        // Project steering onto the tangent plane. Looking away and
        // strafing agree when banking around a column, while aiming down
        // the cable leaves an ordinary straight pull.
        let tangent = |v: Vec3| v - axis * v.dot(axis);
        let wish = c
            .motion
            .extend(c.pitch * c.motion.dot(c.front))
            .normalize_or_zero();
        let steer = tangent(wish + aim * 0.65).clamp_length_max(1.);
        velocity += steer * (106. * DT);

        // Tension cancels only outward radial speed. Reprojecting onto
        // the new axis each step bends the path without deleting sideways
        // momentum. Open the reel on a wide swing, tighten it on a zip.
        let side = tangent(velocity);
        let radial = velocity.dot(axis).max(0.);
        let pull = line.reel * (1. - 0.73 * sat(side.length() / 42.));
        let speed =
            (radial + (pull - radial).clamp(0., 195. * DT)).min((reach.length() - WALL_GAP) / DT);
        velocity = (side + axis * speed).clamp_length_max(MAX_SPEED);
        f.up = velocity.z.clamp(if f.height > 0. { -36. } else { 0. }, 36.);
        velocity.xy()
    }

    // Called after the one collision sweep. Measure the actual separation,
    // so a blocked pull cannot build up momentum behind a wall.
    pub(in super::super) fn haul(&mut self, map: &Map, p: &mut Vec2, c: Control) {
        let Some(mut line) = self.rack.line.filter(|l| l.pulled && l.home.is_none()) else {
            return;
        };
        let f = &self.flight;
        let body = line.catch.is_some();
        let stalled = f.velocity.length_squared() < 0.0001 && (body || f.up.abs() < 0.01);
        let arrived = if body {
            p.distance(line.end.xy()) <= ENEMY_GAP + 0.01
        } else {
            self.player_eye(map, *p, c.eye).distance(line.end) <= WALL_GAP + 0.01
        };
        if arrived || stalled {
            if !f.airborne() {
                self.flight.coasting = false;
            }
            self.rack.finish(&mut line);
            self.rack.line = Some(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane() -> (Map, Fight, Vec2) {
        let (mut map, _) = episode::level("nightfall", 0.).unwrap();
        // Keep the real station walls and ceiling. Clear the small presses
        // in this fixture to measure the full left and right arcs.
        map.sectors[0].obstacles.clear();
        let fight = Fight {
            timers: [100.; MAX_FOES],
            ..default()
        };
        (map, fight, SPAWN)
    }

    fn west(pitch: f32) -> Control {
        Control {
            front: Vec2::NEG_X,
            pitch,
            eye: crate::EYE_OFFSET,
            ..default()
        }
    }

    fn latch(map: &Map, f: &mut Fight, p: &mut Vec2, c: Control) {
        f.rack.hook_requested = true;
        for _ in 0..30 {
            f.tick(map, p, c);
            if f.rack.line.is_some_and(|l| l.pulled) {
                return;
            }
        }
        panic!("no catch on a clear lane");
    }

    #[test]
    fn freight_sight_and_hook_agree_on_wires_but_ignore_the_empty_sky() {
        let (map, mut f) = episode::level("nf_freight", 0.).unwrap();
        let eye = f.player_eye(&map, SPAWN, crate::EYE_OFFSET);
        f.swap_age = 1.;
        for (x, expected) in [(71., None), (75.7, Some(75.)), (67.3, Some(67.))] {
            let aim = (Vec3::new(x, 50., 16.) - eye).normalize();
            let hand = Transform::from_translation(eye).looking_to(aim, Vec3::Z);
            let muzzle = hand.transform_point(wrist::port(0.));
            f.sight_hook(&map, eye, aim);
            let sight = f.rack.anchor_sight;
            assert_eq!(sight.is_some(), expected.is_some());
            f.cast_line(&map, eye, aim, muzzle);
            let line = f.rack.line.take().unwrap();
            assert_eq!(line.solid, expected.is_some());
            if let Some(wire) = expected {
                assert_eq!(line.end, Vec3::new(wire, 50., 16.));
                let offset = sight.unwrap();
                assert!(offset.is_finite() && offset.length() < 0.073);
                let right = aim.cross(Vec3::Z).normalize();
                let ray = (aim + right * offset.x - right.cross(aim) * offset.y).normalize();
                assert!(ray.distance((line.end - eye).normalize()) < 0.0001);
            }
        }
        f.rack.cool(PULL_WAIT);
        f.sight_hook(&map, eye, Vec3::new(25., 0., 14.4).normalize());
        assert!(f.rack.anchor_sight.is_none());
    }

    #[test]
    fn a_throw_between_wires_gives_neither_lift_nor_a_full_spool_delay() {
        let (map, mut f) = episode::level("nf_freight", 0.).unwrap();
        let mut p = SPAWN;
        let c = Control {
            front: Vec2::X,
            pitch: 14.4 / 21.,
            eye: crate::EYE_OFFSET,
            ..default()
        };
        f.swap_age = 1.;
        f.rack.hook_requested = true;
        for _ in 0..28 {
            f.tick(&map, &mut p, c);
            assert!(!f.cues.contains(&Cue::CatchLine));
            assert_eq!(f.flight.height, 0.);
            assert_eq!(p, SPAWN);
        }
        assert!(!f.rack.casting() && f.rack.hook_cool > 0. && f.rack.hook_cool < MISS_WAIT);
    }

    #[test]
    fn acquisition_stays_on_the_reticle_and_preserves_cross_speed() {
        let (m, mut f, mut p) = lane();
        let c = Control {
            motion: Vec2::Y,
            ..west(0.)
        };
        f.rack.hook_requested = true;
        f.tick(&m, &mut p, c);
        let at = f.rack.line.unwrap().end;
        assert!(at.distance(Vec3::new(20., 50., crate::EYE_OFFSET)) < 0.001);
        let turn = Control {
            front: Vec2::from_angle(2.6),
            ..c
        };
        for _ in 0..28 {
            f.tick(&m, &mut p, turn);
            let line = f.rack.line.unwrap();
            assert_eq!(line.end, at);
            if line.pulled {
                assert!(f.flight.velocity.y > 0.92 * RUN_SPEED);
                assert!(f.flight.velocity.x < 0.);
                return;
            }
        }
        panic!("turning after firing moved the anchor");
    }

    #[test]
    fn one_tap_stops_at_the_wall_or_lifts_to_a_near_vertical_anchor() {
        let (mut m, mut f, mut p) = lane();
        latch(&m, &mut f, &mut p, west(0.));
        for _ in 0..110 {
            f.tick(&m, &mut p, west(0.));
        }
        assert!(!f.rack.casting());
        assert!((p.x - 20. - WALL_GAP).abs() < 0.02);
        assert_eq!(p.y, SPAWN.y);

        m.sectors[0].ceiling_height = 5.;
        let mut f = Fight::default();
        p = SPAWN;
        let c = west(1.6);
        latch(&m, &mut f, &mut p, c);
        assert!(f.rack.line.unwrap().end.xy().distance(SPAWN) < 2.5);
        let mut peak: f32 = 0.;
        for _ in 0..110 {
            f.tick(&m, &mut p, c);
            peak = peak.max(f.flight.height);
            assert!(f.player_eye(&m, p, c.eye).z <= 5. - 0.239);
        }
        assert!(peak > 1.2 && !f.rack.casting());
    }

    #[test]
    fn jumping_before_on_or_just_after_tension_keeps_the_air_step() {
        for offset in [-5, 0, 9] {
            let (m, mut f, mut p) = lane();
            let c = west(0.25);
            f.rack.hook_requested = true;
            f.tick(&m, &mut p, c);
            let catch = (f.rack.line.unwrap().launch / DT).ceil() as i32;
            for step in 2..=catch + 14 {
                f.flight.input(step == catch + offset, false, false);
                f.tick(&m, &mut p, c);
            }
            assert!(f.rack.casting() && f.rack.line.unwrap().boosted);
            assert!(f.flight.height > 0.75 && !f.flight.jumped_twice);
            assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Leap).count(), 1);
            for _ in 0..10 {
                f.tick(&m, &mut p, c);
            }
            let speed = f.flight.velocity;
            f.flight.input(true, false, false);
            f.tick(&m, &mut p, c);
            assert!(f.flight.jumped_twice && !f.rack.casting());
            assert!(f.flight.velocity.distance(speed) < 0.2);
            assert_eq!(f.rack.hook_cool, PULL_WAIT);
        }
    }

    #[test]
    fn strafing_bends_the_arc_and_a_second_press_carries_its_tangent() {
        for side in [-1., 1.] {
            let (m, mut f, mut p) = lane();
            // The ceiling hit leaves open space beyond the attachment.
            let c = west(0.48);
            latch(&m, &mut f, &mut p, c);
            let bank = Control {
                motion: Vec2::Y * side,
                ..c
            };
            let mut peak: f32 = 0.;
            for _ in 0..96 {
                f.tick(&m, &mut p, bank);
                assert!(f.rack.casting());
                let lateral = f.flight.velocity.y * side;
                peak = peak.max(lateral);
                if peak > 25. && lateral < peak * 0.7 {
                    break;
                }
            }
            assert!((p.y - SPAWN.y) * side > 7.);
            let speed = f.flight.velocity;
            assert!(speed.x < -45. && speed.y * side < peak * 0.7);
            assert!(speed.length() < MAX_SPEED + 0.01 && f.flight.airborne());
            f.rack.hook_requested = true;
            f.tick(&m, &mut p, c);
            assert!(!f.rack.casting() && f.rack.hook_cool == PULL_WAIT);
            assert!(f.flight.velocity.distance(speed) < 0.2);
            let release = p;
            for _ in 0..6 {
                f.tick(&m, &mut p, c);
            }
            assert!(release.x - p.x > 2.);
        }
    }

    #[test]
    fn firing_does_not_cut_a_swing_but_an_air_dash_takes_over() {
        let (m, mut f, mut p) = lane();
        let c = west(0.25);
        latch(&m, &mut f, &mut p, c);
        for _ in 0..22 {
            f.tick(&m, &mut p, c);
        }
        f.trigger = true;
        f.tick(&m, &mut p, c);
        assert!(f.rack.casting() && f.serial == 1 && f.flight.airborne());
        let release = p;
        f.jump = true;
        f.tick(
            &m,
            &mut p,
            Control {
                motion: Vec2::Y,
                ..c
            },
        );
        assert!(!f.rack.casting() && !f.flight.coasting);
        assert_eq!(f.rack.hook_cool, PULL_WAIT);
        assert!((p.x - release.x).abs() < 0.001 && p.y > release.y);
    }

    #[test]
    fn a_missed_cast_can_be_cancelled_without_drag_or_double_cooldown() {
        let (m, mut f, mut p) = lane();
        let c = Control {
            front: Vec2::X,
            ..west(0.)
        };
        f.centers[0].y = 63.;
        f.rack.hook_requested = true;
        f.tick(&m, &mut p, c);
        assert!(!f.rack.line.unwrap().solid);
        f.rack.hook_requested = true;
        f.tick(&m, &mut p, c);
        assert_eq!(f.rack.hook_cool, MISS_WAIT);
        for _ in 0..39 {
            f.tick(&m, &mut p, c);
        }
        assert_eq!(p, SPAWN);
        assert_eq!(f.rack.spool(), 1.);
        assert!(!f.cues.contains(&Cue::CatchLine));
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::HookReady).count(), 1);
    }
}
