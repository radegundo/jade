//! Grapnel fires nine finite rays. They resolve against the same
//! set of targets before damage is applied, so a kill cannot pierce a second bot.
use super::*;
pub(super) const LOCK: f32 = 0.32;
pub(super) const CYCLE: f32 = 0.65;
pub(super) const PELLETS: usize = 9;

// Trestle motion, the two mechanical stops and the return to glass
// all run on the same combat clock, including wheel slowdown.
pub(super) const BOLT_OPEN: f32 = 0.175;
pub(super) const BOLT_LOCK: f32 = 0.463;
pub(super) const BOLT_READY: f32 = 0.632;

// Sight-plane slopes, ordered from the centre out. Opposite pairs keep
// the pattern centred even when the shooter pitches straight down.
pub(super) const CONE: [(f32, f32); PELLETS] = [
    (0., 0.),
    (-0.033, -0.047),
    (0.033, 0.047),
    (-0.090, 0.056),
    (0.090, -0.056),
    (-0.056, -0.090),
    (0.056, 0.090),
    (-0.158, -0.022),
    (0.158, 0.022),
];

impl Fight {
    /// A newly drawn weapon is at rest, even if a different weapon is still cycling.
    pub(super) fn mechanism_age(&self) -> f32 {
        if self.fired_kiln == self.burst && self.rack.mounted == self.rack.fired {
            self.fire_age
        } else {
            CYCLE
        }
    }
    #[cfg(test)]
    pub(super) fn equip(&mut self, burst: bool) {
        if self.ended() || self.paused || self.want == burst || self.swap_age < LOCK {
            return;
        }
        self.choose_slot(usize::from(burst));
    }
    pub(super) fn lower(&self) -> f32 {
        ease(self.swap_age / 0.115) * tail((self.swap_age - 0.125).max(0.), LOCK - 0.125)
    }
    pub(super) fn chamber(&mut self) {
        let before = self.swap_age;
        self.swap_age += DT;
        // The finger catches Kestrel just before the wrist finishes settling.
        let catch = 35. * DT;
        if self.target_slot() == 0 && before < catch && self.swap_age >= catch {
            self.cues.push(Cue::Grip);
        }
        if self.weapon_slot() != self.target_slot() && self.swap_age >= 0.117 {
            self.rack.previous = Some(self.weapon_slot());
            self.rack.mounted = self.rack.draw;
            self.burst = self.want;
        }
    }
    pub(super) fn trace_round(
        &self,
        map: &Map,
        p: Vec3,
        dir: Vec3,
        range: f32,
    ) -> (Vec3, Option<(usize, f32)>, bool) {
        self.trace_machine(map, p, dir, range, true, None)
    }

    pub(super) fn trace_hull(
        &self,
        map: &Map,
        p: Vec3,
        dir: Vec3,
        range: f32,
    ) -> (Vec3, Option<(usize, f32)>, bool) {
        self.trace_machine(map, p, dir, range, false, None)
    }

    fn trace_machine(
        &self,
        map: &Map,
        p: Vec3,
        dir: Vec3,
        range: f32,
        parts: bool,
        muzzle: Option<Vec3>,
    ) -> (Vec3, Option<(usize, f32)>, bool) {
        let surface = trace::surface(map, p, p + dir * range);
        let max = surface.unwrap_or(1.) * range;
        let hit = self
            .centers
            .iter()
            .enumerate()
            .filter(|(i, _)| self.active(*i))
            .filter_map(|(i, _)| {
                // An inset part behind a wall, a barrel obstruction or the
                // end of the shot cannot screen a legal hit on the hull.
                let valid =
                    |&d: &f32| d < max && trace::body_exposed(map, p + dir * d, self.centers[i]);
                let open = if parts {
                    self.joint_contact(i, p, dir).filter(valid).filter(|&d| {
                        muzzle.is_none_or(|m| trace::surface(map, m, p + dir * d).is_none())
                    })
                } else {
                    None
                };
                open.or_else(|| self.sight(i, p, dir).filter(valid))
                    .map(|d| (i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        (
            p + dir * hit.map_or(max, |(_, d)| d),
            hit,
            surface.is_some(),
        )
    }
    pub(super) fn shoot(&mut self, map: &Map, p: Vec3, aim: Vec3) {
        self.started = true;
        self.fire_age = 0.;
        self.fired_kiln = self.burst;
        self.rack.fired = self.rack.mounted;
        self.rack.obstructed = false;
        self.fire = if self.burst { CYCLE } else { FIRE_PERIOD };
        self.serial = self.serial.wrapping_add(1);
        if self.weapon_slot() >= 2 {
            self.discharge(map, p, aim);
            return;
        }
        if !self.burst {
            self.shell_ticks[self.serial as usize % self.shell_ticks.len()] = 0;
        }
        self.cues
            .push(if self.burst { Cue::Burst } else { Cue::Shot });
        let side = Vec3::Z.cross(aim).try_normalize().unwrap_or(Vec3::Y);
        let up = aim.cross(side);
        // Capture the physical muzzle at discharge. A fast turn cannot drag
        // a fired rail or one of the Grapnel's trails through another target.
        self.muzzle = self.origin(p, aim, self.tip());
        // Resolve the off-centre barrel before following the reticle. It can
        // graze a jamb even when the centre sight line enters the opening.
        let barrel_block = trace::surface(map, p, self.muzzle).map(|t| p.lerp(self.muzzle, t));
        if let Some(point) = barrel_block {
            self.rack.obstructed = true;
            self.muzzle = point;
        }
        if !self.burst && barrel_block.is_none() && self.trick_shot(map, p, aim) {
            return;
        }
        let spread = if self.supply.tight { 0.25 } else { 1. };
        let range = if self.supply.tight {
            62.
        } else if self.burst {
            31.
        } else {
            220.
        };
        let count = if self.burst { PELLETS } else { 1 };
        let mut hits = [None; PELLETS];
        self.pellet_walls.fill(false);
        let mut wall_sparks = 0;
        for (j, &(x, y)) in CONE[..count].iter().enumerate() {
            let ray = (aim + (side * x + up * y) * spread).normalize_or_zero();
            let mut from = p;
            let (point, victim, wall) = if let Some(point) = barrel_block {
                (point, None, true)
            } else {
                let reticle = self.trace_machine(map, p, ray, range, true, Some(self.muzzle));
                // After the barrel has cleared the lip, the actual rail can
                // still encounter cover on its way to the reticle contact.
                match trace::surface(map, self.muzzle, reticle.0) {
                    Some(t) => {
                        from = self.muzzle;
                        if j == 0 && reticle.1.is_some() {
                            self.rack.obstructed = true;
                        }
                        (self.muzzle.lerp(reticle.0, t), None, true)
                    }
                    None => reticle,
                }
            };
            if j == 0 {
                self.aim_end = point;
                if self.burst && victim.is_none() && wall {
                    self.grapnel_jump(map, p, aim, point);
                }
                self.streak = if self.burst { 0.142 } else { 0.108 };
            } else {
                self.wings[j - 1] = point;
            }
            let seed = self.serial.wrapping_add(j as u32);
            if let Some((i, d)) = victim {
                hits[j] = Some((i, d, point, seed));
            } else if wall {
                self.pellet_walls[j] = true;
                if self.burst && (j == 0 || barrel_block.is_none()) {
                    self.marks.impact(map, from, point, seed);
                }
                // Wall marks keep every contact. Limit spark bursts to the
                // old budget so fragments don't evict the entire FX pool.
                if wall_sparks < 3 {
                    self.fx.burst(point - ray * 0.05, seed, fx::Kind::Miss);
                    wall_sparks += 1;
                }
            }
        }
        if self.impacts_from(hits, p, breach::Impact::Shot) {
            self.rack.obstructed = false;
            self.landed = self.landed.saturating_add(1);
        }
    }

    #[cfg(test)]
    pub(super) fn pellet_hits(&mut self, hits: [Option<(usize, f32, Vec3, u32)>; PELLETS]) -> bool {
        self.impacts_from(hits, Vec3::ZERO, breach::Impact::Shot)
    }

    pub(super) fn impacts_from(
        &mut self,
        hits: [Option<(usize, f32, Vec3, u32)>; PELLETS],
        from: Vec3,
        kind: breach::Impact,
    ) -> bool {
        let landed = hits.iter().any(Option::is_some);
        // One strike per started group of three on the same machine.
        // Armour and repair range use that pellet's own contact and distance.
        let mut sites = [[Vec3::ZERO; PELLETS]; MAX_FOES];
        let mut total = [0; MAX_FOES];
        for (i, _, point, _) in hits.iter().flatten() {
            sites[*i][total[*i]] = *point;
            total[*i] += 1;
        }
        // The working face may be under any one of the nine pellets.
        // Settle one hit per target before consuming the usual groups.
        let mut opened = [false; MAX_FOES];
        for &(i, d, point, _) in hits.iter().flatten() {
            if !opened[i] {
                opened[i] = self.counter_group(
                    i,
                    from,
                    point,
                    kind,
                    d,
                    breach::Volley {
                        groups: total[i].div_ceil(3),
                        sites: &sites[i][..total[i]],
                    },
                );
            }
        }
        // Resolve resistance once per discharge. A pellet stripping the
        // last plate cannot turn its siblings into a free second shot.
        // Choke spends both barrels. A caught case keeps the full fan.
        let groups: [usize; MAX_FOES] = std::array::from_fn(|i| {
            let hits = total[i].div_ceil(3);
            if kind == breach::Impact::Shot && self.plated(i) {
                hits.min(1 + usize::from(self.supply.tight))
            } else {
                hits
            }
        });
        let mut contacts = [0; MAX_FOES];
        for (i, d, point, seed) in hits.into_iter().flatten() {
            if opened[i] {
                continue;
            }
            contacts[i] += 1;
            if contacts[i] <= groups[i] * 3 && matches!(contacts[i], 1 | 4 | 7) {
                self.contact[i] = point;
                self.fx.burst(point, seed, fx::Kind::Hit);
                // Only an unused group on this same target is excess
                // force. Keep the actual order and position of every hit.
                if groups[i] * 3 >= contacts[i] + 3 {
                    self.damage_at(i, d, &sites[i][..total[i]]);
                } else {
                    self.strike(i, d);
                }
            }
        }
        landed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> Map {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        crate::map::save::load_map("nightfall", a.world().resource::<AssetServer>()).unwrap()
    }
    // A real position from Steam Siding. The eye clears the column,
    // but every shot in a stationary burst used to hit the edge at Y=44.
    #[test]
    fn sight_on_a_machine_and_barrel_behind_cover_requires_a_step() {
        let (map, mut f) = episode::level("nf_siding", 0.).unwrap();
        f.set_hunt(&map, 3);
        f.hp = trio([0, 6, 0]);
        let to = Vec3::new(89.10909, 40.664543, 1.76);
        f.centers[1] = to;
        f.started = true;
        f.rack.mounted = 2;
        f.rack.draw = 2;
        let eye = Vec3::new(77.318306, 47.15691, 1.6);
        let direction = (to - eye).normalize();
        assert!(trace::surface(&map, eye, to).is_none());
        assert_eq!(f.trace_round(&map, eye, direction, 220.).1.unwrap().0, 1);
        f.shoot(&map, eye, direction);
        assert!(f.rack.obstructed);
        assert_eq!(f.landed, 0);
        assert_eq!(f.hp[1], 6);
        assert!((f.aim_end.y - 44.).abs() < 1e-3);
        let around = eye + Vec3::Y * 3.;
        f.fire = 0.;
        f.shoot(&map, around, (to - around).normalize());
        assert!(!f.rack.obstructed);
        assert_eq!(f.landed, 1);
        assert_eq!(f.hp[1], 5);
    }
    #[test]
    fn ordinary_wall_fire_is_quiet_and_switching_cancels_the_notice() {
        let map = world();
        for slot in 0..SHRIKE {
            let mut f = Fight {
                hp: [0; MAX_FOES],
                ..default()
            };
            f.rack.mounted = slot;
            f.rack.draw = slot;
            f.burst = slot == 1;
            f.want = f.burst;
            f.rack.obstructed = true;
            f.shoot(&map, SPAWN.extend(1.6), Vec3::X);
            assert!(!f.rack.obstructed, "slot {slot}");
        }
        let (_, mut f) = episode::level("nightfall", 0.).unwrap();
        f.rack.obstructed = true;
        f.choose_slot(3);
        assert!(!f.rack.obstructed);
    }
    #[test]
    fn chambering_does_not_transfer_another_weapons_kick() {
        let map = world();
        for kiln in [false, true] {
            let mut f = Fight {
                burst: kiln,
                want: kiln,
                age: 1.,
                ..default()
            };
            f.shoot(&map, SPAWN.extend(1.6), Vec3::X);
            assert_eq!(f.fired_kiln, kiln);
            f.equip(!kiln);
            for _ in 0..14 {
                f.feedback(SPAWN.extend(1.6));
                assert_eq!(f.mechanism_age(), f.fire_age);
            }
            f.feedback(SPAWN.extend(1.6));
            assert_ne!(f.burst, kiln);
            assert_eq!(f.fired_kiln, kiln);
            assert!((f.fire_age - 15. * DT).abs() < 0.00001);
            assert!(f.fire > 0.);
            let active = rig::display_pose(&f, &Options::default(), Vec2::X);
            assert_eq!((active.kick, active.slide), (0., 0.));
            // Drawing the new tool cannot introduce a pump, even after it rises.
            for _ in 0..30 {
                let pose = rig::display_pose(&f, &Options::default(), Vec2::X);
                let age = f.fire_age;
                f.fire_age = 10.;
                let rested = rig::display_pose(&f, &Options::default(), Vec2::X);
                assert_eq!(pose.transform, rested.transform);
                f.fire_age = age;
                f.feedback(SPAWN.extend(1.6));
            }
        }
    }
    #[test]
    fn kiln_takes_one_near_target_but_not_its_shadow() {
        let m = world();
        let mut f = Fight {
            burst: true,
            want: true,
            hull: 60,
            ..default()
        };
        f.centers[0] = Vec3::new(61., 50., 1.8);
        f.centers[1] = Vec3::new(69., 50., 1.8);
        f.shoot(&m, SPAWN.extend(1.6), Vec3::X);
        assert_eq!(f.hp, trio([0, 3, 3]));
        assert_eq!(f.hull, 80);
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Repair).count(), 1);
        f.equip(false);
        assert!(f.burst);
        let mut p = SPAWN;
        for _ in 0..45 {
            f.tick(
                &m,
                &mut p,
                Control {
                    front: Vec2::X,
                    hold: true,
                    eye: 1.6,
                    ..default()
                },
            );
        }
        assert!(!f.burst);
        assert_eq!(f.serial, 1);
        assert!(f.fire > 0.);
    }
    #[test]
    fn kiln_spread_and_cover_limit_power_at_distance() {
        let m = world();
        let mut f = Fight {
            burst: true,
            want: true,
            ..default()
        };
        f.shoot(&m, SPAWN.extend(1.6), Vec3::X);
        assert_eq!(f.hp, trio([2, 3, 3]));
        f.centers[0] = Vec3::new(63., 29., 1.6);
        f.shoot(&m, Vec3::new(53., 29., 1.6), Vec3::X);
        assert_eq!(f.hp, trio([2, 3, 3]));
    }
    #[test]
    fn both_patterns_land_on_the_floor_and_only_the_centre_kicks() {
        let map = world();
        let eye = SPAWN.extend(1.6);
        for tight in [false, true] {
            let mut f = Fight {
                burst: true,
                want: true,
                hp: [0; MAX_FOES],
                ..default()
            };
            f.supply.tight = tight;
            f.shoot(&map, eye, Vec3::NEG_Z);
            assert_eq!(f.pellet_walls, [true; PELLETS]);
            assert_eq!((f.hull, f.taken), (94, 1));
            assert!(f.aim_end.distance(SPAWN.extend(0.)) < 0.001);
            for (end, &(x, y)) in f.wings.iter().zip(&CONE[1..]) {
                let offset = Vec3::new(y, x, 0.) * if tight { 0.4 } else { 1.6 };
                assert!(end.distance(f.aim_end + offset) < 0.001);
            }
        }
    }

    #[test]
    fn split_blast_counts_each_machine_separately_and_choke_can_miss_between() {
        let map = world();
        let eye = SPAWN.extend(1.6);
        for tight in [false, true] {
            let mut f = Fight {
                burst: true,
                want: true,
                hp: trio([6, 6, 0]),
                ..default()
            };
            f.centers[0] = eye + Vec3::new(15., 2.4, 0.);
            f.centers[1] = eye + Vec3::new(15., -2.4, 0.);
            f.supply.tight = tight;
            f.shoot(&map, eye, Vec3::X);
            assert_eq!(f.hp, trio(if tight { [6, 6, 0] } else { [5, 5, 0] }));
            assert_eq!(f.landed, u32::from(!tight));
        }
    }

    #[test]
    fn one_side_of_the_pattern_stops_at_the_siding_post() {
        let map = world();
        // The post runs from (56, 26) to (61, 32). Aim just past its lip.
        let eye = Vec3::new(50., 32.27, 1.6);
        let mut f = Fight {
            burst: true,
            want: true,
            hp: trio([6, 0, 0]),
            ..default()
        };
        f.centers[0] = eye + Vec3::X * 15.;
        f.shoot(&map, eye, Vec3::X);
        assert!(f.pellet_walls[7]);
        assert!((f.wings[6].x - 56.).abs() < 0.001);
        assert!(!f.pellet_walls[4]);
        assert!((f.wings[3].distance(f.centers[0]) - RADIUS).abs() < 0.001);
        assert!((4..=5).contains(&f.hp[0]));
    }

    #[test]
    fn close_cone_caps_damage_and_a_kill_does_not_redirect_later_pellets() {
        let map = world();
        let eye = SPAWN.extend(1.6);
        for health in [1, 8] {
            let mut f = Fight {
                burst: true,
                want: true,
                hp: trio([health, 6, 0]),
                ..default()
            };
            f.centers[0] = eye + Vec3::X * 6.;
            f.centers[1] = eye + Vec3::X * 10.;
            f.shoot(&map, eye, Vec3::X);
            assert_eq!(f.hp, trio([health.saturating_sub(3), 6, 0]));
            assert_eq!(f.pellet_walls, [false; PELLETS]);
            assert!(f.wings.iter().all(|p| p.x < f.centers[0].x));
        }
    }

    #[test]
    fn pause_and_repeat_selection_never_restart_the_swap() {
        let mut f = Fight {
            paused: true,
            ..default()
        };
        f.equip(true);
        assert!(!f.want);
        f.paused = false;
        f.equip(true);
        f.chamber();
        let start = f.swap_age;
        f.equip(false);
        assert_eq!(f.swap_age, start);
        assert!(f.want);
        for _ in 0..40 {
            f.chamber();
        }
        assert!(f.burst);
        assert_eq!(f.lower(), 0.);
    }
}
