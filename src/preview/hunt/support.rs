//! Support equipment has a finite physical effect. A cart carries two spare
//! parts and the basket gets one catch. Neither can stall a nearly won fight.
use super::*;

impl Fight {
    pub(super) fn patient(&self, i: usize) -> Option<usize> {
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
        // Keep working on one damaged ally. Two targets passing one
        // another must not restart the cable every other tick.
        if let Some(j) = a.link {
            return (self.active(j) && self.hp[j] < self.hunt.actors[j].full).then_some(j);
        }
        (0..3)
            .filter(|&j| {
                j != i
                    && self.active(j)
                    && self.hp[j] < self.hunt.actors[j].full
                    && self.centers[j].distance(self.centers[i]) < 42.
            })
            .min_by(|&j, &k| {
                let d = |t: usize| self.centers[t].distance_squared(self.centers[i]);
                d(j).total_cmp(&d(k))
            })
    }
    pub(super) fn mend(&mut self, i: usize, map: &Map, a: &mut Agent) -> bool {
        let q = self.centers[i];
        let Some(j) = self.patient(i).filter(|&j| {
            let reach = if a.link == Some(j) { 15. } else { 13. };
            q.distance(self.centers[j]) <= reach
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
        if a.elapsed
            >= if self.route.support.longer_tells {
                1.6
            } else {
                0.8
            }
        {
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
        let candidate = (0..3)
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
