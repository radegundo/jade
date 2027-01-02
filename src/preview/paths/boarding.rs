//! Directions to the train. Planning must never open a gate or push the player.
use super::*;

impl Paths {
    // The ground graph treats rolling stock as solid. On a roof, find a
    // real landing before asking the ground graph to plan the next leg.
    // Avoid a full map search each frame and do not steer into higher cars.
    pub(in crate::nightfall) fn dismount(
        &self,
        map: &Map,
        p: Vec2,
        feet: f32,
        exit: Vec2,
    ) -> Option<Vec2> {
        let mut options: Vec<_> = self
            .nodes
            .iter()
            .filter(|n| n.free && n.p.distance_squared(p) < 24. * 24.)
            .map(|n| (n.p, p.distance(n.p) + 0.75 * n.p.distance(exit)))
            .collect();
        options.sort_unstable_by(|a, b| a.1.total_cmp(&b.1));
        options.into_iter().map(|(q, _)| q).find(|&q| {
            if crate::map::find_player_sector(q, map) != crate::map::find_player_sector(p, map) {
                return false;
            }
            // The navigation mesh also goes *under* bridges. An exit point
            // there can still be on this roof, or under a different lip.
            if flight::Flight::support(map, q, feet) > trace::ground(map, q) + 0.0001 {
                return false;
            }
            let mut here = p;
            let steps = (q.distance(p) * 2.).ceil() as u32;
            for j in 1..=steps {
                let target = p.lerp(q, j as f32 / steps as f32);
                let Some(eye) = crate::map::combat_eye(here, map) else {
                    return false;
                };
                let mut probe = flight::Flight::default();
                probe.deck = (feet - (eye - crate::EYE_OFFSET)).max(0.);
                let delta = probe.clip_axis(map, here, target - here, true);
                here = collision::walk_above(map, here, delta, feet + 0.0001, |_, _| {});
                if here.distance_squared(target) > 0.0001 {
                    return false;
                }
            }
            true
        })
    }

    // The enemy graph leaves 1.36 units around walls. A player can stand
    // much closer than that. Step *a copy* through real collision to check
    // the short connection from the edge of a room to a safe waypoint.
    pub(in crate::nightfall) fn footpath(map: &Map, p: Vec2, q: Vec2) -> bool {
        let n = (q.distance(p) / 0.25).ceil().max(1.) as usize;
        // Long, unobstructed lanes can now cross an entire High Line yard.
        // Bound malformed input while keeping the same quarter-unit sweep.
        if n > 4096 {
            return false;
        }
        let mut at = p;
        for i in 1..=n {
            let aim = p.lerp(q, i as f32 / n as f32);
            at = collision::walk(map, at, aim - at);
            if at.distance_squared(aim) > 1e-6 {
                return false;
            }
        }
        true
    }

    pub(in crate::nightfall) fn boarding_turn(
        &self,
        map: &Map,
        p: Vec2,
        exit: Vec2,
    ) -> Option<Vec2> {
        if !p.is_finite() || !exit.is_finite() {
            return None;
        }
        find_player_sector(p, map)?;
        find_player_sector(exit, map)?;
        if self.clear(p, exit) {
            return Some(exit);
        }
        // Centre of a clear lane. Prefer the normal route, with the same
        // obstacle checks used by moving bodies in this station.
        if self.clear(p, p) {
            let next = self.turn(p, exit);
            if p.distance_squared(next) > 0.25 && self.clear(p, next) {
                return Some(next);
            }
        }
        // Do not get stuck pointing into a post when the camera brushes it.
        // Leave the margin along the longest clear part of the next lane.
        let mut candidates = self
            .nodes
            .iter()
            .filter(|node| node.free && p.distance_squared(node.p) < (self.step * 3.1).powi(2))
            .map(|n| n.p)
            .collect::<Vec<_>>();
        candidates.sort_by(|a, b| p.distance_squared(*a).total_cmp(&p.distance_squared(*b)));
        for near in candidates {
            if !Self::footpath(map, p, near) {
                continue;
            }
            let step = self.turn(near, exit);
            if p.distance_squared(step) > 0.25 && Self::footpath(map, p, step) {
                return Some(step);
            }
            if p.distance_squared(near) > 0.25 && step != near {
                return Some(near);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shoulder_against_the_gallery_post_still_has_a_way_out() {
        let (m, mut f) = episode::level("nf_gallery", 0.).unwrap();
        f.set_hunt(&m, 2);
        f.hp.fill(0);
        f.started = true;
        let mut p = Vec2::new(77.35, 55.221226);
        let exit = f.route.sheet.exit.unwrap();
        let paths = Paths::new(&m);
        assert!(p.distance(exit) > 45.);
        assert_eq!(paths.turn(p, exit), p);
        let gates = f.route.opened;
        let target = paths.boarding_turn(&m, p, exit).expect("reachable bend");
        assert_ne!(target, exit);
        assert!(Paths::footpath(&m, p, target));
        f.hunt_move(&m, p.extend(crate::EYE_OFFSET), Vec2::X);
        assert_eq!(f.boarding_hint(), Some(target));
        assert_eq!(f.route.opened, gates);
        for tick in 1..=840 {
            f.combat_ticks = tick;
            f.hunt_move(&m, p.extend(crate::EYE_OFFSET), Vec2::X);
            let bend = f.boarding_hint().expect("route to train");
            let step = (bend - p).clamp_length_max(0.25);
            p = f.walk(&m, p, step);
            f.update_route(p);
            if f.route.extracted {
                return;
            }
        }
        panic!("no train at {p}");
    }

    #[test]
    fn waking_a_guard_clears_the_boarding_hint() {
        let (m, mut f) = episode::level("nf_platform", 0.).unwrap();
        f.set_hunt(&m, 3);
        f.hp.fill(0);
        f.started = true;
        let pos = f.route.sheet.spawn.extend(crate::EYE_OFFSET);
        f.hunt_move(&m, pos, Vec2::X);
        assert!(f.boarding_hint().is_some());
        f.hp[0] = 1;
        assert!(f.boarding_hint().is_none());
        f.hunt_move(&m, pos, Vec2::X);
        f.hp[0] = 0;
        assert!(f.boarding_hint().is_none());
    }
}
