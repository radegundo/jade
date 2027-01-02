//! Support equipment has a finite physical effect. A cart carries two spare
//! parts and the basket gets one catch. Neither can stall a nearly won fight.
use super::*;

// The High Line crews spread across a whole yard. Their reel reaches the
// edge of the cart's existing search radius, with slack only after a catch.
const SEARCH: f32 = 42.;

impl Fight {
    pub(super) fn patient(&self, i: usize) -> Option<usize> {
        // Navigation can pursue a wounded ally around cover.
        self.patient_where(i, |_| true)
    }
    fn patient_where(&self, i: usize, reachable: impl Fn(usize) -> bool) -> Option<usize> {
        let a = self.hunt.actors[i];
        if self.hunt.id[i] != 13
            || a.repairs >= 2
            || self.hurt[i] < 0.82
            || self.timers[i] <= 0.60
            || self.sent[i] < 0.55
            || a.rest > 0.
        {
            return None;
        }
        let wounded = |j: usize| j != i && self.active(j) && self.hp[j] < self.hunt.actors[j].full;
        // Never transfer partial progress to a second ally on a broken line.
        if let Some(j) = a.link {
            return (wounded(j) && reachable(j)).then_some(j);
        }
        let d = |j: usize| self.centers[j].distance_squared(self.centers[i]);
        (0..MAX_FOES)
            .filter(|&j| wounded(j) && d(j) <= SEARCH * SEARCH && reachable(j))
            .min_by(|&j, &k| d(j).total_cmp(&d(k)))
    }
    pub(super) fn mend(&mut self, i: usize, map: &Map, a: &mut Agent) -> bool {
        let q = self.centers[i];
        let (reach, slack, duration) = if self.express().is_some() {
            (SEARCH, 3., 1.2)
        } else {
            (13., 2., 0.8)
        };
        let limit = if a.link.is_some() {
            reach + slack
        } else {
            reach
        };
        // Choose among clear spans. A nearer patient behind a crate must
        // not hide a second one whose cable can actually pay out.
        let Some(j) = self.patient_where(i, |j| {
            q.distance_squared(self.centers[j]) <= limit * limit
                && trace::surface(map, q, self.centers[j]).is_none()
        }) else {
            if a.link.take().is_some() {
                a.rest = 0.32;
                a.next = 0;
            }
            a.ray = None;
            a.elapsed = 0.;
            return false;
        };
        if a.link != Some(j) {
            a.link = Some(j);
            a.elapsed = 0.;
            self.cues.push(Cue::Tell(i));
        }
        let end = self.centers[j];
        a.ray = Some([q, end]);
        a.elapsed += DT;
        let scale = if self.route.support.longer_tells {
            2.
        } else {
            1.
        };
        if a.elapsed >= duration * scale {
            self.hp[j] += 1;
            a.link = None;
            a.ray = None;
            a.repairs += 1;
            a.rest = 1.8;
            a.elapsed = 0.;
            self.fx.burst(end, self.serial, fx::Kind::Repair);
            self.release(i);
            self.sent[i] = 0.;
            a.rounds = a.rounds.wrapping_add(1);
            self.timers[i] = 1.64;
        }
        true
    }
    pub(in crate::nightfall) fn intercept(&mut self, map: &Map, p: Vec3, q: Vec3) -> bool {
        let dir = (q - p).normalize_or_zero();
        let candidate = (0..MAX_FOES)
            .filter(|&i| {
                self.hunt.id[i] == 15
                    && self.active(i)
                    && !self.hunt.actors[i].spent
                    && self.supply.pin[i] <= 0.
                    && self.hurt[i] >= 0.20
            })
            .find(|&i| {
                let c = self.centers[i];
                let nearest = p + dir * (c - p).dot(dir).clamp(0., q.distance(p));
                nearest.distance(c) < 3.12 && trace::surface(map, c, nearest).is_none()
            });
        let Some(i) = candidate else {
            return false;
        };
        let a = &mut self.hunt.actors[i];
        a.spent = true;
        a.stolen = true;
        a.locked = false;
        a.next = 0;
        self.timers[i] = 1.24;
        self.fx.burst(self.centers[i], self.serial, fx::Kind::Hit);
        self.cues.push(Cue::CatchLine);
        true
    }
    pub(in crate::nightfall) fn shutters(&self, i: usize) -> bool {
        self.hunt.id[i] == 14
            && self.active(i)
            && self.started
            && self.supply.pin[i] <= 0.
            && self.timers[i] < 0.86
            && self.sent[i] > 0.77
    }
    pub(in crate::nightfall) fn iron_damage(&mut self, i: usize) -> u8 {
        let hit = self.contact[i] - self.centers[i];
        let front = Vec2::from_angle(self.facing[i]).dot(hit.xy().normalize_or_zero());
        if self.shutters(i) && front > 0.42 && hit.z < 1.38 {
            self.fx.burst(self.contact[i], self.serial, fx::Kind::Miss);
            return 0;
        }
        if self.hunt.actors[i].stolen {
            // Strike the extended basket before its throw and it drops the prize.
            self.hunt.actors[i].stolen = false;
            self.hunt.actors[i].locked = false;
            self.timers[i] = 1.77;
        }
        if self.hunt.id[i] == 13 {
            let a = &mut self.hunt.actors[i];
            a.link = None;
            a.elapsed = 0.;
            a.ray = None;
        }
        if self.hunt.id[i] == 16 && self.sent[i] < 1.24 && front < -0.52 {
            2
        } else {
            1
        }
    }
    pub(super) fn twin(&mut self, map: &Map, i: usize, aim: Vec3, port: f32) {
        let q = self.centers[i];
        let muzzle =
            q + (aim.xy().normalize_or_zero().perp() * port * 0.71).extend(0.13 + 0.12 * port);
        let from = if trace::surface(map, q, muzzle).is_none() {
            muzzle
        } else {
            q
        };
        if self.shots.len() < 12 {
            self.shots.push(Bolt {
                passed: false,
                start: from,
                pos: from,
                dir: aim,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spillway() -> (Map, Fight, Vec3) {
        let (map, mut f) = episode::express_level(1, 0.).unwrap();
        let relay = f.route.sheet.exit.unwrap();
        f.hp.fill(0);
        f.trip_relay(&map, relay);
        assert!(f.started);
        assert_eq!(f.hunt.id[..LEADS], [14, 2, 13]);
        assert_eq!(f.left(), 8);
        (map, f, relay.extend(5.6))
    }

    #[test]
    fn spillway_tender_needs_a_clear_span_to_a_wounded_ally() {
        let (m, mut f, eye) = spillway();
        // Lattice starts behind a low freight crate. A short move left
        // clears its corner while still over forty units from Tender.
        let start = f.centers[0];
        let clear = start - Vec3::X * 6.;
        let cart = f.centers[2];
        assert!(trace::surface(&m, cart, start).is_some());
        assert!(trace::surface(&m, cart, clear).is_none());
        assert!(cart.distance(clear) > 40.);
        f.centers[0] = clear;
        f.hunt_attack(2, &m, eye, Vec2::X);
        assert!(!f.joint_open(2));
        f.hp[0] -= 1;
        f.centers[0] = start;
        f.hunt_attack(2, &m, eye, Vec2::X);
        assert!(!f.joint_open(2));
        f.centers[0] = clear;
        f.hunt_attack(2, &m, eye, Vec2::X);
        assert_eq!(f.live_cable(2), Some([cart, clear]));
        assert!(f.joint_open(2));
        f.centers[0] = start;
        f.hunt_attack(2, &m, eye, Vec2::X);
        assert!(f.live_cable(2).is_none() && !f.joint_open(2));
        assert_eq!(f.hunt.actors[2].elapsed, 0.);
        assert_eq!(f.hunt.actors[2].repairs, 0);
    }

    #[test]
    fn a_nearer_blocked_patient_cannot_mask_a_clear_one() {
        for (longer, ticks) in [(false, 144), (true, 288)] {
            let (m, mut f, eye) = spillway();
            f.route.support.longer_tells = longer;
            f.centers[1] = f.centers[0] - Vec3::X * 6.;
            f.hp[0] -= 1;
            f.hp[1] -= 1;
            let before = f.hp;
            assert_eq!(f.patient(2), Some(0));
            for _ in 0..ticks - 1 {
                f.hunt_attack(2, &m, eye, Vec2::X);
                assert_eq!(f.hunt.actors[2].link, Some(1));
                assert_eq!(f.hp, before);
            }
            // Accumulating DT in f32 can take one extra tick.
            for _ in 0..2 {
                f.hunt_attack(2, &m, eye, Vec2::X);
            }
            assert!(f.just_repaired(2) && !f.joint_open(2));
            let mut after = before;
            after[1] += 1;
            assert_eq!(f.hp, after);
            assert_eq!(f.hunt.actors[2].repairs, 1);
        }
    }

    #[test]
    fn high_line_slack_only_holds_an_existing_cable() {
        let (m, mut f, eye) = spillway();
        let cart = Vec3::new(240., 150., 5.3);
        f.centers[2] = cart;
        f.hp[0] -= 1;
        for (span, open) in [(42.1, false), (42., true), (45., true), (45.1, false)] {
            f.centers[0] = cart + Vec3::X * span;
            f.hunt_attack(2, &m, eye, Vec2::X);
            assert_eq!(f.joint_open(2), open, "span {span}");
        }
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Tell(2)).count(), 1);
    }
}
