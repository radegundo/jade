//! Only the light runners can spring up after a player. They need a visual
//! fix, a clear takeoff and a landing beside that fix. The arc commits at
//! takeoff. Moving away or shooting the runner can spoil the intercept.
use super::*;

const HEAD: f32 = 3.25;
const READY: u8 = 16;

#[derive(Clone, Copy)]
pub(super) struct Leap {
    from: Vec3,
    to: Vec3,
    duration: f32,
    age: f32,
}

impl Leap {
    // Spring hard enough to clear the lip, then carry forward. The feet
    // follow a ballistic arc. The last sample sits exactly on the steel.
    fn foot(self, t: f32) -> Vec3 {
        let rise = 43. * self.duration * self.duration * t * (1. - t);
        let z = self.from.z + (self.to.z - self.from.z) * t + rise;
        self.from
            .xy()
            .lerp(self.to.xy(), ease((t - 0.18) / 0.82))
            .extend(z)
    }
}

impl Fight {
    fn landing(&self, map: &Map, i: usize, eye: Vec3) -> Option<Leap> {
        let q = self.centers[i];
        let from = q - Vec3::Z * self.hunt.actors[i].base;
        let level = crate::map::find_player_sector(q.xy(), map)?;
        let room = &map.sectors[level];
        let z = self.sole(eye);
        let gain = z - from.z;
        let target = eye.xy();
        if !(3.45..=10.6).contains(&gain) || !(5.5..=22.).contains(&q.xy().distance(target)) {
            return None;
        }
        let inside =
            |o: &crate::map::Obstacle, p| crate::map::inside_loop(p, &o.edges, &map.vertices);
        let deck = room.obstacles.iter().find(|o| {
            o.bottom > room.floor_height && (o.top - z).abs() < 0.01 && inside(o, target)
        })?;
        let toward = (target - from.xy()).normalize();
        let paths = self.hunt.paths.as_ref()?;
        let flank = toward.perp() * wing(i, self.hunt.actors[i].rounds);
        let duration = ((gain + 2.35) / 43.).sqrt() + (2.35_f32 / 43.).sqrt();
        // Prefer a free flank. Never target the player's feet, the air
        // above a box, or the far side of a wall. Stay on this exact slab.
        for side in [
            flank,
            -flank,
            toward,
            -toward,
            (toward + flank).normalize(),
            (toward - flank).normalize(),
        ] {
            let end = target + side * 4.8;
            let gap = from.xy().distance(end);
            if !(3.5..=19.).contains(&gap) || !inside(deck, end) || !paths.clear(from.xy(), end) {
                continue;
            }
            if deck.edges.iter().any(|e| {
                let p = *e.start(&map.vertices);
                let d = *e.end(&map.vertices) - p;
                let near = p + d * sat((end - p).dot(d) / d.length_squared().max(1e-8));
                near.distance_squared(end) < 1.36 * 1.36
            }) {
                continue;
            }
            let jump = Leap {
                from,
                to: end.extend(deck.top),
                age: 0.,
                duration,
            };
            // Check every simulation step against the real obstacle heights.
            // A top just under the ceiling and the underside of an adjacent
            // bridge are both solid, including during the initial rise.
            if (0..=(duration / DT).ceil() as u16).all(|n| {
                let foot = jump.foot(sat(f32::from(n) * DT / duration));
                foot.z + HEAD < room.ceiling_height
                    && self.hunt.spans.iter().all(|s| s.allows(foot, HEAD))
            }) && self.reach_clear(i, jump.to, eye)
            {
                return Some(jump);
            }
        }
        None
    }

    fn reach_clear(&self, i: usize, foot: Vec3, eye: Vec3) -> bool {
        let center = foot + Vec3::Z * self.hunt.actors[i].base;
        self.air_clear(i, center, eye)
            && (0..MAX_FOES).all(|j| {
                let other = self.centers[j];
                i == j
                    || !self.active(j)
                    || (other.z - self.hunt.actors[j].base - foot.z).abs() >= 3.45
                    || foot.xy().distance_squared(other.xy()) >= 3.2 * 3.2
            })
    }

    pub(super) fn pursue_up(&self, map: &Map, i: usize, eye: Vec3, a: &mut Agent) -> Option<Vec3> {
        if self.supply.pin[i] > 0. || a.recoil.is_some_and(|v| v.length_squared() > 0.25) {
            a.leap = None;
            return None;
        }
        if a.leap.is_none() {
            if a.sight_ticks < READY
                || self.flight.deck < 3.45
                || self.flight.airborne()
                || a.rest > 0.
                || a.locked
                || self.sent[i] < 0.62
                || self.timers[i] <= 0.60
                || self.express().is_none()
                || self
                    .hunt
                    .actors
                    .iter()
                    .enumerate()
                    .any(|(j, b)| self.active(j) && b.leap.is_some())
            {
                return None;
            }
            // Re-evaluate a missed route at most five times a second.
            a.rest = 0.2;
            a.leap = self.landing(map, i, eye);
            if a.leap.is_some() {
                a.rest = 2.65;
            }
        }
        let mut jump = a.leap?;
        jump.age += DT;
        let t = sat(jump.age / jump.duration);
        let foot = jump.foot(t);
        if !self.reach_clear(i, foot, eye) {
            // A body entered the path. Drop from the last clear position.
            a.leap = None;
            return None;
        }
        a.leap = (t < 1.).then_some(jump);
        a.elevation = elevation::Elevation::in_transit(foot.z);
        a.velocity = (foot.xy() - self.centers[i].xy()) / DT;
        a.stride += a.velocity.length() * DT;
        a.walk_velocity = Vec2::ZERO;
        a.traffic.rest(foot.xy(), self.combat_ticks);
        a.next = 0;
        Some(foot + Vec3::Z * a.base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Real spans and sight lines. The test scans edges so small changes
    // to the railings don't silently switch the case to empty air.
    fn lane(name: &str, id: u8) -> (Map, Fight, Vec3) {
        let (map, mut f) = episode::level(name, 0.).unwrap();
        assert!(f.board_line(&map, None));
        f.started = true;
        f.hp.fill(0);
        f.hp[0] = 6;
        f.hunt.id[0] = id;
        f.hunt.actors[0].base = specimens::height(id);
        f.timers[0] = 1.7;
        for room in &map.sectors {
            for o in &room.obstacles {
                if o.top - o.bottom != 0.75 {
                    continue;
                }
                let height = o.top - room.floor_height;
                f.flight.deck = height;
                let mid = o
                    .edges
                    .iter()
                    .map(|e| *e.start(&map.vertices))
                    .sum::<Vec2>()
                    / (o.edges.len() as f32);
                for edge in &o.edges {
                    let a = *edge.start(&map.vertices);
                    let b = *edge.end(&map.vertices);
                    if a.distance(b) < 8. {
                        continue;
                    }
                    let rim = (a + b) * 0.5;
                    let approach = (mid - rim).normalize();
                    let eye = (rim + approach * 0.55).extend(o.top + crate::EYE_OFFSET);
                    let floor = rim - approach * 13.4;
                    if crate::map::find_player_sector(floor, &map).is_none()
                        || flight::Flight::support(&map, floor, 100.) != room.floor_height
                    {
                        continue;
                    }
                    f.centers[0] = floor.extend(room.floor_height + specimens::height(id));
                    f.facing[0] = approach.to_angle();
                    if trace::surface(&map, f.centers[0], eye).is_none()
                        && f.landing(&map, 0, eye).is_some()
                    {
                        return (map, f, eye);
                    }
                }
            }
        }
        panic!("no clear takeoff in {name}")
    }

    #[test]
    fn both_runners_land_on_real_steel_before_attacking() {
        for name in highline::NAMES {
            for id in [1, 4] {
                let (map, mut f, eye) = lane(name, id);
                let mut airborne = 0;
                let mut arrival = None;
                let mut expected = None;
                let mut p = eye.xy();
                let c = Control {
                    eye: eye.z,
                    front: -Vec2::from_angle(f.facing[0]),
                    ..default()
                };
                for _ in 0..180 {
                    f.tick(&map, &mut p, c);
                    let a = f.hunt.actors[0];
                    let world = f.centers[0];
                    if let Some(leap) = a.leap {
                        airborne += 1;
                        expected = Some(leap.to);
                        assert_eq!(a.rounds, 0);
                        assert!(f.timers[0] > 0.60 && !a.locked);
                        assert!(f.air_clear(0, world, eye));
                        let foot = world - Vec3::Z * a.base;
                        assert!(f.hunt.spans.iter().all(|s| s.allows(foot, HEAD)));
                    } else if airborne > 0 {
                        arrival = Some(world - Vec3::Z * a.base);
                        break;
                    }
                }
                assert!(
                    airborne > 48,
                    "{name} {id} left at {} for {eye}, {airborne} ticks",
                    f.centers[0]
                );
                let end = arrival.unwrap();
                assert!(end.distance(expected.unwrap()) < 0.001);
                assert!((end.z - f.sole(eye)).abs() < 0.001 && end.xy().distance(p) > 3.);
                let mut attacked = false;
                for _ in 0..195 {
                    f.tick(&map, &mut p, c);
                    attacked |= f.hunt.actors[0].rounds > 0;
                    if attacked {
                        break;
                    }
                }
                assert!(attacked, "{name} {id} did not pursue on deck");
            }
        }
    }

    #[test]
    fn a_pin_interrupts_a_spring_and_no_machine_tracks_the_landing() {
        let (map, mut f, eye) = lane("nf_freight", 4);
        for _ in 0..READY + 18 {
            f.hunt_move(&map, eye, Vec2::X);
        }
        let here = f.centers[0];
        let goal = f.hunt.actors[0].leap.unwrap().to;
        f.hunt_move(&map, eye + Vec3::X * 33., Vec2::X);
        assert_eq!(f.hunt.actors[0].leap.unwrap().to, goal);
        f.supply.pin[0] = 1.;
        for _ in 0..110 {
            f.hunt_move(&map, eye, Vec2::X);
        }
        assert!(f.hunt.actors[0].leap.is_none() && f.centers[0].z < here.z);
        assert!(f.centers[0].xy().distance(here.xy()) < 0.35);
    }
}
