//! Ground traffic uses the encounter's actual crossings. Only the player's
//! crossing code changes a gate or wakes a machine.
use super::*;

const APPROACH: f32 = 6.;
const GAP: f32 = 3.2;
const LEASE: u32 = 54; // 450 ms at the combat clock's 120 Hz

#[derive(Clone, Copy)]
pub(super) struct Pass {
    owner: usize,
    direction: f32,
    until: u32,
    queue: u16,
    opposed: bool,
}

// Decide once from the previous complete tick, before any body moves. Slot
// order only breaks equal distances. Expiry forces a new comparison.
pub(super) fn reserve(f: &Fight, paths: &paths::Paths) -> [Option<Pass>; 2] {
    std::array::from_fn(|k| {
        let gate = *f.route.sheet.gates.get(k)?;
        let c = gate.center();
        if gate.to_y - gate.from_y > 12. {
            return None;
        }
        let mut queue = 0u16;
        let mut nearest = f32::INFINITY;
        let mut owner = 0;
        let mut directions = [0.; MAX_FOES];
        for (i, direction) in directions.iter_mut().enumerate() {
            let a = f.hunt.actors[i];
            let p = f.centers[i].xy();
            let d = (a.goal.x - c.x).signum();
            let distance = (c.x - p.x) * d;
            if !f.active(i)
                || a.elevation.raised()
                || matches!(f.hunt.id[i], 5..=8 | 14)
                || f.supply.pin[i] > 0.
                || f.hurt[i] < 0.11
                || a.braced(f, i)
                || a.locked
                || a.recoil.is_some_and(|v| v.length_squared() > 0.25)
                || a.traffic.escape.is_some()
                || !(0.0..=APPROACH).contains(&distance)
                || (p.y - c.y).abs() > 4.
                || (a.goal.x - c.x).abs() < 0.5
                || (a.step.x - p.x) * d < -0.25
                || !paths.clear(p, c)
            {
                continue;
            }
            *direction = d;
            queue |= 1 << i;
            if distance < nearest {
                nearest = distance;
                owner = i;
            }
        }
        if queue.count_ones() < 2 {
            return None;
        }
        let mut until = f.combat_ticks.saturating_add(LEASE);
        if let Some(old) = f.hunt.passes[k]
            && old.until > f.combat_ticks
            && directions[old.owner] == old.direction
        {
            owner = old.owner;
            until = old.until;
        }
        let direction = directions[owner];
        Some(Pass {
            owner,
            direction,
            until,
            queue,
            opposed: directions.contains(&-direction),
        })
    })
}

fn shoulder(f: &Fight, paths: &paths::Paths, i: usize, goal: Vec2) -> Option<Vec2> {
    let p = f.centers[i].xy();
    for (gate, pass) in f.route.sheet.gates.iter().zip(f.hunt.passes) {
        let Some(pass) = pass.filter(|s| s.queue & (1 << i) != 0) else {
            continue;
        };
        let c = gate.center();
        let d = (goal.x - c.x).signum();
        if (c.x - p.x) * d < 0. {
            continue;
        }
        if i != pass.owner && d == pass.direction {
            // Queue behind a leader without pushing it or orbiting it.
            return Some(p);
        }
        if pass.opposed {
            // Opposing machines keep right. The yielding one backs into the
            // approach until the winner reaches the threshold.
            let x = if i == pass.owner {
                p.x + 2.5 * d
            } else {
                c.x - 4. * d
            };
            let at = Vec2::new(x, c.y - d * 2.35);
            if paths.clear(p, at) {
                return Some(at);
            }
            if i != pass.owner {
                let back = Vec2::new(x, p.y);
                return Some(if paths.clear(p, back) { back } else { p });
            }
        }
    }
    None
}

fn clear_of_crew(f: &Fight, i: usize, at: Vec2) -> bool {
    let p = f.centers[i].xy();
    let leg = at - p;
    (0..MAX_FOES).all(|j| {
        if j == i || f.hp[j] == 0 || !f.same_level(i, j) {
            return true;
        }
        let q = f.centers[j].xy();
        let near = p + leg * sat((q - p).dot(leg) / leg.length_squared().max(1e-8));
        near.distance_squared(q) >= GAP * GAP
    })
}

#[derive(Default, Clone, Copy)]
pub(super) struct Track {
    opened: [bool; 2],
    phase: Option<vent::Phase>,
    allies: [Option<Vec2>; MAX_FOES],
    target: Vec2,
    anchor: Vec2,
    since: u32,
    escape: Option<(Vec2, u32)>,
    dead_end: Option<Vec2>,
}
impl Track {
    pub(super) fn escaping(&self) -> bool {
        self.escape.is_some()
    }

    pub(super) fn rest(&mut self, p: Vec2, now: u32) {
        self.anchor = p;
        self.since = now;
        self.escape = None;
        self.dead_end = None;
    }

    pub(super) fn changed(&mut self, f: &Fight, i: usize, target: Vec2, new_fix: bool) -> bool {
        let p = f.centers[i].xy();
        let phase = f
            .route
            .sheet
            .vent
            .filter(|_| f.steam.armed)
            .map(|v| v.phase(f.steam.clock));
        let allies = std::array::from_fn(|j| {
            (i != j
                && f.active(j)
                && f.same_level(i, j)
                && p.distance_squared(f.centers[j].xy()) < 81.)
                .then(|| f.centers[j].xy())
        });
        // Compare with the last search, not with a one-tick displacement.
        let moved = allies.iter().zip(self.allies).any(|(a, b)| match (*a, b) {
            (Some(q), Some(old)) => q.distance_squared(old) > 4.,
            _ => a.is_some() != b.is_some(),
        });
        let changed = new_fix
            || moved
            || self.escape.is_some_and(|(at, _)| !clear_of_crew(f, i, at))
            || self.phase != phase
            || self.opened != f.route.opened
            || self.target.distance_squared(target) >= 16.;
        if !changed {
            let Some((at, until)) = self.escape else {
                return false;
            };
            if f.combat_ticks < until && p.distance_squared(at) >= 0.16 {
                return false;
            }
            // Replan from the mouth. Do not retry the same blind turn while
            // the target and the local obstruction remain unchanged.
            self.dead_end = (p.distance_squared(at) < 0.16).then_some(self.anchor);
            self.escape = None;
            self.anchor = p;
            self.since = f.combat_ticks;
            return true;
        }
        self.opened = f.route.opened;
        self.phase = phase;
        self.allies = allies;
        self.target = target;
        self.rest(p, f.combat_ticks);
        true
    }

    pub(super) fn steer(
        &mut self,
        f: &Fight,
        paths: &paths::Paths,
        i: usize,
        goal: Vec2,
        step: Vec2,
    ) -> Option<Vec2> {
        let p = f.centers[i].xy();
        let now = f.combat_ticks;
        if let Some((at, _)) = self.escape {
            return Some(at);
        }
        let crossing = shoulder(f, paths, i, goal);
        if crossing.is_some_and(|at| p.distance_squared(at) < 0.16) {
            self.rest(p, now);
            return crossing;
        }
        if let Some(dead) = self.dead_end {
            if (dead - p)
                .normalize_or_zero()
                .dot((step - p).normalize_or_zero())
                > 0.92
                && !paths.clear(p, goal)
            {
                return Some(p);
            }
            self.dead_end = None;
        }
        if p.distance_squared(goal) < 1. || p.distance_squared(self.anchor) > 0.36 {
            self.rest(p, now);
        }
        if now.saturating_sub(self.since) < 30 {
            return crossing;
        }
        // A quarter second with no net progress. Commit to one swept-clear
        // retreat, so adjacent wall slides cannot alternate from tick to tick.
        self.since = now;
        let back = (p - goal).normalize_or_zero();
        let side = back.perp() * wing(i, 0);
        let at = [back, back + side, back - side, side, -side]
            .into_iter()
            .map(|v| p + v.normalize_or_zero() * 4.)
            .find(|&at| paths.clear(p, at) && clear_of_crew(f, i, at))?;
        self.anchor = p;
        self.escape = Some((at, now.saturating_add(114)));
        Some(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(name: &str) -> (Map, Fight) {
        let (map, mut f) = episode::level(name, 0.).unwrap();
        f.set_hunt(&map, 1);
        f.started = true;
        f.timers = [10.; MAX_FOES];
        f.hp[2] = 0;
        (map, f)
    }
    fn place(f: &mut Fight, i: usize, p: Vec2, goal: Vec2) {
        f.centers[i] = p.extend(f.hunt.actors[i].base);
        f.route.sheet.actors[i].at = goal;
        f.hunt.actors[i].goal = goal;
        f.hunt.actors[i].step = goal;
    }
    // A silent, distant eye keeps both agents on their home routes.
    fn advance(map: &Map, f: &mut Fight) {
        let previous = f.centers;
        f.hunt_move(map, Vec3::new(-60., 50., 1.6), Vec2::X);
        f.combat_ticks += 1;
        for (old, new) in previous.into_iter().zip(f.centers) {
            assert!(old.xy().distance(new.xy()) <= 0.16);
            assert!(f.hunt.paths.as_ref().unwrap().clear(old.xy(), new.xy()));
        }
    }

    #[test]
    fn platform_jamb_rejects_a_hundredth_inside_the_swept_radius() {
        let (_, f) = setup("nf_platform");
        let paths = f.hunt.paths.as_ref().unwrap();
        let g = f.route.sheet.gates[0];
        for (edge, d) in [(g.from_y, 1.), (g.to_y, -1.)] {
            for (margin, legal) in [(-0.01, false), (0.01, true)] {
                let p = Vec2::new(g.x, edge + d * (1.36 + margin));
                assert_eq!(paths.clear(p - Vec2::X * 0.25, p + Vec2::X * 0.25), legal);
            }
        }
    }

    #[test]
    fn platform_crossings_queue_and_clear_without_sending_player_events() {
        for opposed in [false, true] {
            let (map, mut f) = setup("nf_platform");
            let c = f.route.sheet.gates[0].center();
            let x = Vec2::X;
            place(
                &mut f,
                0,
                c - x * if opposed { 4. } else { 2. },
                c + x * 14.,
            );
            let d = if opposed { -1. } else { 1. };
            place(
                &mut f,
                1,
                c - x * d * if opposed { 4. } else { 5.8 },
                c + x * d * if opposed { 14. } else { 8. },
            );
            let mut first = [None; 2];
            for tick in 0..280 {
                advance(&map, &mut f);
                if tick == 0 {
                    assert_eq!(f.hunt.passes[0].unwrap().owner, 0);
                }
                assert!(f.centers[0].xy().distance(f.centers[1].xy()) >= GAP - 0.001);
                for (i, sign) in [1., d].into_iter().enumerate() {
                    if (f.centers[i].x - c.x) * sign > 0. {
                        first[i].get_or_insert(tick);
                    }
                }
            }
            eprintln!(
                "AB04 Platform opposing={opposed} crossings={first:?} end={:?}",
                f.centers
            );
            assert!(first[0].unwrap() < first[1].unwrap());
            assert!(f.centers[0].x > c.x + 5. && (f.centers[1].x - c.x) * d > 3.);
            assert_eq!(f.route.opened, [false; 2]);
            assert!(f.hunt.passes[0].is_none());
        }
    }

    #[test]
    fn priority_expires_and_cannot_be_held_by_a_pinned_or_braced_body() {
        let (_, mut f) = setup("nf_gallery");
        let c = f.route.sheet.gates[0].center();
        place(&mut f, 0, c - Vec2::X * 4., c + Vec2::X * 12.);
        place(&mut f, 1, c + Vec2::X * 5., c - Vec2::X * 12.);
        let choose = |f: &Fight| reserve(f, f.hunt.paths.as_ref().unwrap());
        f.hunt.passes = choose(&f);
        f.centers[1].x = c.x + 2.;
        f.combat_ticks = LEASE - 1;
        assert_eq!(choose(&f)[0].unwrap().owner, 0);
        f.combat_ticks = LEASE;
        assert_eq!(choose(&f)[0].unwrap().owner, 1);
        f.supply.pin[1] = 0.1;
        assert!(choose(&f)[0].is_none());
        f.supply.pin[1] = 0.;
        f.timers[1] = 0.3;
        assert!(choose(&f)[0].is_none());
    }

    #[test]
    fn route_and_retreat_expire_on_a_changed_threat_ally_gate_or_vent() {
        let (_, mut f) = setup("nf_platform");
        let c = f.route.sheet.gates[0].center();
        let mut track = Track::default();
        assert!(track.changed(&f, 0, c, true));
        assert!(!track.changed(&f, 0, c, false));
        track.escape = Some((c, 90));
        f.crossing(c - Vec2::X, c + Vec2::X);
        assert!(track.changed(&f, 0, c, false) && !track.escaping());
        f.centers[1] = (c - Vec2::X * 3.).extend(2.);
        assert!(track.changed(&f, 0, c, false));
        f.centers[1].y += 2.2;
        assert!(track.changed(&f, 0, c, false));
        f.centers[1].y += 1.1;
        track.changed(&f, 0, c, true);
        track.escape = Some((c, 90));
        assert!(!track.changed(&f, 0, c, false));
        f.centers[1].y -= 0.2;
        assert!(track.changed(&f, 0, c, false) && !track.escaping());
        f.hp[1] = 0;
        assert!(track.changed(&f, 0, c, false));
        track.escape = Some((c, 90));
        f.combat_ticks = 90;
        assert!(track.changed(&f, 0, c, false) && !track.escaping());
        track.escape = Some((c, 180));
        assert!(track.changed(&f, 0, c + Vec2::Y * 5., false) && !track.escaping());
        let (_, mut f) = setup("nf_siding");
        let plate = f.route.sheet.vent.unwrap();
        f.steam.armed = true;
        track.changed(&f, 0, plate.at, true);
        for clock in [
            plate.idle,
            plate.idle + plate.warning,
            plate.idle + plate.warning + plate.blast,
        ] {
            track.escape = Some((plate.at, 90));
            f.steam.clock = clock;
            assert!(track.changed(&f, 0, plate.at, false) && !track.escaping());
            assert!(!track.changed(&f, 0, plate.at, false));
        }
    }

    #[test]
    fn backs_out_of_the_boiler_corner_once_then_takes_a_new_route() {
        let (map, mut f) = setup("nightfall");
        f.hp[1] = 0;
        // A flank projected beyond the north wall. Start in the pocket
        // between the last boiler column and the east wall.
        let goal = Vec2::new(99.18, 86.);
        let tip = f
            .hunt
            .paths
            .as_ref()
            .unwrap()
            .turn(Vec2::new(99.18, 81.86), goal);
        assert!(tip.y > 81. && tip.x > 98.);
        place(&mut f, 0, tip, goal);
        let mut escaped = false;
        for _ in 0..260 {
            let last = f.centers[0].y;
            advance(&map, &mut f);
            escaped |= f.hunt.actors[0].traffic.escaping();
            assert!(f.centers[0].y <= last + 0.005);
        }
        let mouth = f.centers[0].xy();
        eprintln!("AB04 Boiler pocket {tip} -> {mouth}");
        assert!(escaped && mouth.y < tip.y - 3.4 && mouth.y > tip.y - 5.);
        assert!(!f.hunt.actors[0].traffic.escaping());
        f.route.sheet.actors[0].at = mouth - Vec2::Y * 7.;
        for _ in 0..96 {
            advance(&map, &mut f);
        }
        assert!(f.centers[0].y < mouth.y - 3.);
    }
}
