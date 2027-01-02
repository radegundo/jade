//! A visible target, never a free follow-up. Every live core belongs to one
//! wreck. The shot that opens it cannot also open one of its descendants.
use super::*;

const SHELL: f32 = 0.685;
const RANGE: f32 = 37.;
const FLIGHT: f32 = 1.36;

#[derive(Clone, Copy)]
pub(super) struct Core {
    pub pos: Vec3,
    pub age: f32,
    velocity: Vec3,
    gravity: f32,
}
#[derive(Default)]
pub(super) struct Encore {
    pub cores: [Option<Core>; MAX_FOES],
    pub pending: u16,
    pub opened: u32,
}
impl Core {
    fn launch(map: &Map, pos: Vec3, eye: Vec3) -> Option<Self> {
        // Near a low ceiling use a shallower arc with the same shooting
        // window. A core must have room to separate from its casting.
        let top = trace::surface(map, pos, pos + Vec3::Z * 5.).unwrap_or(1.) * 5.;
        let rise = (top - SHELL - 0.1).min(3.15);
        if rise < 0.45 || pos.z < trace::ground(map, pos.xy()) + SHELL {
            return None;
        }
        let gravity = 8. * rise / (FLIGHT * FLIGHT);
        let back = (eye - pos).xy().normalize_or_zero();
        let drift = back * 0.84 + back.perp() * 0.54;
        let mut core = Self {
            pos,
            age: 0.,
            velocity: drift.extend(4. * rise / FLIGHT),
            gravity,
        };
        // A tight alcove can still eject vertically.
        if trace::surface(map, pos, pos + drift.extend(0.) * 2.35).is_some() {
            core.velocity = Vec3::Z * core.velocity.z;
        }
        core.clear(map, pos).then_some(core)
    }
    fn clear(&self, map: &Map, next: Vec3) -> bool {
        // The six furnace eyes are also the outside of the moving shell.
        // Trace the centre and the axial tips, including the leading cap.
        trace::surface(map, self.pos, next).is_none()
            && [Vec3::X, Vec3::Y, Vec3::Z].into_iter().all(|axis| {
                [-SHELL, SHELL]
                    .into_iter()
                    .all(|s| trace::surface(map, next, next + s * axis).is_none())
            })
    }
    fn step(&mut self, map: &Map) -> bool {
        let fall = Vec3::Z * (self.gravity * DT);
        let next = self.pos + (self.velocity - fall * 0.5) * DT;
        if self.age >= 2.1 || !self.clear(map, next) {
            return false;
        }
        self.age += DT;
        self.pos = next;
        self.velocity -= fall;
        true
    }
}
impl Fight {
    pub(super) fn cast_cores(&mut self, map: &Map, eye: Vec3) {
        let spawn = std::mem::take(&mut self.encore.pending);
        if self.ended() {
            self.encore.cores = [None; MAX_FOES];
            return;
        }
        for (i, slot) in self.encore.cores.iter_mut().enumerate() {
            if let Some(core) = slot
                && !core.step(map)
            {
                *slot = None;
            }
            if spawn & (1 << i) != 0 {
                *slot = Core::launch(map, self.centers[i], eye);
            }
        }
    }

    pub(super) fn core_target(
        &self,
        map: &Map,
        eye: Vec3,
        dir: Vec3,
        limit: f32,
    ) -> Option<(f32, usize)> {
        self.encore
            .cores
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let at = slot.as_ref()?.pos;
                let d = trace::sphere(eye, dir, at, SHELL)?;
                (d > 0.
                    && d < limit
                    && trace::surface(map, eye, at).is_none()
                    && trace::surface(map, self.muzzle, at).is_none())
                .then_some((d, i))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(super) fn fire_core(&mut self, map: &Map, eye: Vec3, aim: Vec3, i: usize) {
        let from = self.encore.cores[i].take().unwrap().pos;
        self.encore.opened = self.encore.opened.saturating_add(1);
        self.choir.trick = choir::Trick::Encore;
        self.choir.notice = 0.82;
        self.streak = 0.;
        self.aim_end = from;
        self.rack.streak(self.muzzle, from, 0.048, 0.16);
        self.rack.ring(from, aim, 1.76);
        self.fx.burst(from, self.serial, fx::Kind::Shatter);
        // The first vent faces the nearest exposed machine. The rest tear
        // across the room in a fan. Each physical ray pierces bodies until
        // it meets masonry. No ray can pop a second core by itself.
        let bearing = (0..MAX_FOES)
            .filter(|&j| self.active(j))
            .map(|j| self.centers[j] - from)
            .filter(|to| {
                to.length_squared() > 0.01
                    && to.length_squared() < RANGE * RANGE
                    && trace::surface(map, from, from + *to).is_none()
            })
            .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))
            .map_or(aim, Vec3::normalize);
        let mut hit = [false; MAX_FOES];
        for lane in 0..12 {
            let ray = if lane == 0 {
                bearing
            } else {
                let yaw = std::f32::consts::TAU * lane as f32 / 12.;
                let flat = Vec2::from_angle(bearing.y.atan2(bearing.x) + yaw);
                flat.extend(if lane % 2 == 0 {
                    bearing.z.clamp(-0.45, 0.45)
                } else {
                    0.12
                })
                .normalize()
            };
            let stop = trace::surface(map, from, from + ray * RANGE).unwrap_or(1.) * RANGE;
            self.rack.streak(
                from,
                from + ray * stop,
                if lane == 0 { 0.105 } else { 0.039 },
                0.36,
            );
            for (j, scored) in hit.iter_mut().enumerate() {
                if *scored || !self.active(j) {
                    continue;
                }
                let open = self.joint_contact(j, from, ray).filter(|&d| {
                    d < stop && trace::body_exposed(map, from + d * ray, self.centers[j])
                });
                let Some(t) = open.or_else(|| self.sight(j, from, ray)) else {
                    continue;
                };
                let point = from + ray * t;
                if t >= stop || !trace::body_exposed(map, point, self.centers[j]) {
                    continue;
                }
                *scored = true;
                let damage = if lane == 0 { 4 } else { 2 };
                if !self.counter_hit(
                    j,
                    from,
                    point,
                    breach::Impact::Shot,
                    damage,
                    eye.distance(point),
                ) {
                    self.hit_machine(j, point, eye, damage);
                }
                if let Some(hold) = &mut self.wreck.stills[j] {
                    hold.core = Some(from);
                }
            }
        }
        if hit.contains(&true) {
            self.landed = self.landed.saturating_add(1);
        }
        self.cues.push(Cue::Encore);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EYE: Vec3 = Vec3::new(50., 50., 1.6);
    fn charged() -> (Map, Fight) {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.rack.mounted = 0;
        f.rack.draw = 0;
        f.swap_age = 1.;
        f.muzzle = EYE;
        f.centers = trio([7., 18., 26.].map(|s| EYE + Vec3::X * s));
        f.hit_machine(0, f.centers[0], EYE, 4);
        for _ in 0..20 {
            f.feedback(EYE);
            f.cast_cores(&map, EYE);
        }
        assert!(f.encore.cores[0].is_some());
        (map, f)
    }
    #[test]
    fn one_paid_shot_can_pierce_both_targets_but_cannot_double_count_either() {
        let (map, mut f) = charged();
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
        assert_eq!(f.hp, [0; MAX_FOES]);
        assert_eq!(f.encore.opened, 1);
        assert!(f.encore.cores[0].is_none());
        assert_eq!(f.cues.last(), Some(&Cue::Encore));
        assert_eq!((f.serial, f.landed), (1, 1));
        assert_eq!(f.supply.mag[0], rounds - 1);
        assert_eq!(f.choir.trick, choir::Trick::Encore);
        assert!(f.wreck.held(1) && f.wreck.held(2));
        for j in [1, 2] {
            assert_eq!(f.wreck.stills[j].unwrap().core, Some(f.centers[0]));
        }
    }
    #[test]
    fn a_fresh_core_needs_a_fresh_shot_and_lands_if_ignored() {
        let (map, mut f) = charged();
        f.centers[2] = EYE + Vec3::new(32., 9., 0.);
        f.shoot(&map, EYE, Vec3::X);
        assert!(f.wreck.held(1));
        assert_eq!(f.hp[2], 3);
        for _ in 0..20 {
            f.feedback(EYE);
            f.cast_cores(&map, EYE);
        }
        assert!(f.encore.cores[1].is_some());
        assert_eq!((f.serial, f.encore.opened), (1, 1));
        let mut life = 0;
        for _ in 0..270 {
            f.feedback(EYE);
            f.cast_cores(&map, EYE);
            life += u32::from(f.encore.cores[1].is_some());
        }
        assert!((140..=241).contains(&life), "{life}");
        assert_eq!((f.hp[2], f.encore.opened), (3, 1));
        assert!(f.encore.cores.iter().all(Option::is_none));
    }
    #[test]
    fn a_core_is_solid_for_aim_only_before_ground_contact_and_behind_no_cover() {
        let (map, mut f) = charged();
        let mut core = f.encore.cores[0].unwrap();
        let p = core.pos;
        for _ in 0..42 {
            assert!(core.step(&map));
        }
        assert!(core.pos.z > p.z + 1.);
        assert!(Core::launch(&map, Vec3::new(57., 29., 1.6), EYE).is_none());
        let eye = Vec3::new(52., 29., 1.6);
        f.muzzle = eye;
        f.encore.cores[0].as_mut().unwrap().pos = Vec3::new(63., 29., 1.6);
        assert!(f.core_target(&map, eye, Vec3::X, 220.).is_none());
        f.encore.cores[0].as_mut().unwrap().pos = eye + Vec3::X * 2.;
        f.muzzle = Vec3::new(63., 29., 1.6);
        assert!(f.core_target(&map, eye, Vec3::X, 220.).is_none());
        f.muzzle = eye;
        assert!(f.core_target(&map, eye, Vec3::X, 220.).is_some());
        f.centers[1] = Vec3::new(62., 29., 1.6);
        f.fire_core(&map, eye, Vec3::X, 0);
        assert_eq!(f.hp[1], 3);
    }
    #[test]
    fn bullets_cannot_choose_a_core_behind_a_live_body_or_award_a_near_miss() {
        let (map, mut f) = charged();
        f.centers[1] = EYE + Vec3::X * 4.;
        f.shoot(&map, EYE, Vec3::X);
        assert_eq!((f.hp[1], f.encore.opened), (2, 0));
        assert!(f.encore.cores[0].is_some());
        f.shoot(&map, EYE, Vec3::Y);
        assert_eq!((f.serial, f.landed, f.encore.opened), (2, 1, 0));
    }
    #[test]
    fn a_closed_red_moon_casting_rests_in_low_motion() {
        let shell = clapper::core();
        shell.verify();
        for p in &shell.pos {
            assert!(Vec3::from_array(*p).length() <= SHELL);
        }
        assert_eq!(shell.mesh().indices().unwrap().len(), 956 * 3);
        assert_eq!(clapper::pose(EYE, 0., true), clapper::pose(EYE, 1., true));
        assert_ne!(clapper::pose(EYE, 0., false), clapper::pose(EYE, 1., false));
    }
}
