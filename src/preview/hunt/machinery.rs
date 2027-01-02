//! Lane attacks. The visible sweep, cable, reticle and contact check all use
//! the same clipped world-space endpoints. A late sidestep leaves the mark behind.
use super::*;

pub(super) fn clip(map: &Map, p: Vec3, q: Vec3) -> Vec3 {
    p.lerp(q, trace::surface(map, p, q).unwrap_or(1.))
}
const BEAM_RANGE: f32 = 72.;
pub(super) fn beam_contact(map: &Map, q: Vec3, aim: Vec3, eye: Vec3) -> Option<Vec3> {
    let d = trace::sphere(q, aim, eye, 1.2)?;
    let contact = q + aim * d;
    (d <= BEAM_RANGE
        && trace::surface(map, q, contact).is_none()
        && trace::surface(map, q, eye).is_none()
        && trace::body_exposed(map, contact, eye))
    .then_some(contact)
}
fn sweep(map: &Map, q: Vec3, axis: Vec3, phase: f32, side: f32) -> Vec3 {
    let yaw = (ease(phase) - 0.5) * 1.44 * side;
    let dir = Quat::from_rotation_z(yaw) * axis;
    clip(map, q, q + dir * 16.5)
}
pub(super) const CHAIN_START: f32 = 0.12;
pub(super) const CHAIN_END: f32 = 0.16;
pub(super) fn chain_end(map: &Map, q: Vec3, aim: Vec3) -> Vec3 {
    clip(map, q, q + aim * 34.)
}
pub(super) fn chain_lane(map: &Map, q: Vec3, end: Vec3, eye: Vec3) -> bool {
    covers(q, end, eye, 1.7) && trace::surface(map, q, eye).is_none()
}
fn covers(p: Vec3, q: Vec3, eye: Vec3, r: f32) -> bool {
    let d = q - p;
    let t = (eye - p).dot(d) / d.length_squared().max(1e-5);
    t > 0. && p.lerp(q, sat(t)).distance(eye) < r
}
pub(super) fn lob(map: &Map, start: Vec3, target: Vec3) -> Option<[Vec3; 3]> {
    let ground = target
        .xy()
        .extend(elevation::strike_plane(map, target.xy(), target.z) + 0.12);
    crate::map::find_player_sector(target.xy(), map)?;
    // A shell may cross the top of a low parapet. Both legs must clear
    // walls and the overhead beams. Try the high arc first.
    for rise in [4.1, 2.4, 0.84] {
        let apex = start
            .lerp(ground, 0.5)
            .xy()
            .extend(start.z.max(target.z) + rise);
        if trace::surface(map, start, apex).is_none() && trace::surface(map, apex, ground).is_none()
        {
            return Some([start, apex, ground]);
        }
    }
    None
}
impl Fight {
    pub(in crate::nightfall) fn mark_beam_risk(&mut self, eye: Vec3) {
        for i in 0..MAX_FOES {
            if self.hunt.id[i] == 9 {
                let live = self.active(i) && self.supply.pin[i] <= 0.;
                let a = &mut self.hunt.actors[i];
                a.dash_origin = (live && a.locked).then_some(eye);
            }
        }
    }

    // Instant contact once, on release. The remaining light is a fixed
    // afterimage. A dash earns ammo only if that exact ray would have hit.
    pub(super) fn fire_beam(
        &mut self,
        i: usize,
        map: &Map,
        eye: Vec3,
        front: Vec2,
        a: &mut Agent,
    ) -> i32 {
        let q = self.centers[i];
        let from = a.dash_origin.take();
        a.report = Some(Report::Beam);
        if let Some(contact) = beam_contact(map, q, a.aim, eye) {
            let away = (q - eye).xy().normalize_or_zero();
            if self.guard.open > 0 && front.dot(away) > 0.48 {
                a.ray = Some([q, contact]);
                self.reflect(
                    Bolt {
                        start: q,
                        pos: contact,
                        dir: a.aim,
                        passed: false,
                    },
                    true,
                );
                return 0;
            }
            self.hit_dir = away;
            return 1;
        }
        if self.dash_age < supply::WINDOW
            && from.is_some_and(|p| beam_contact(map, q, a.aim, p).is_some())
        {
            self.pay_dodge(q);
        }
        0
    }

    pub(super) fn machines(
        &mut self,
        i: usize,
        map: &Map,
        eye: Vec3,
        front: Vec2,
        a: &mut Agent,
    ) -> i32 {
        let id = self.hunt.id[i];
        let q = self.centers[i];
        let age = self.sent[i];
        let mut danger = false;
        if id == 10 && age < 0.63 {
            let end = sweep(map, q, a.aim, age / 0.63, wing(i, a.rounds));
            a.ray = Some([q, end]);
            danger = covers(q, end, eye, 1.66) && trace::surface(map, q, eye).is_none();
        }
        if id == 11 && age < 0.33 {
            let end = chain_end(map, q, a.aim);
            let extent = ease(age / CHAIN_START) * tail((age - CHAIN_END).max(0.), 0.17);
            a.ray = Some([q, q.lerp(end, extent)]);
            if (CHAIN_START..CHAIN_END).contains(&age) && chain_lane(map, q, end, eye) && !a.hit {
                if self.guard.open > 0 && front.dot((q - eye).xy().normalize_or_zero()) > 0.48 {
                    self.repel(i, eye);
                    a.hit = true;
                } else {
                    danger = true;
                }
            }
        }
        if id == 12
            && (MORTAR_DELAY..0.77).contains(&age)
            && let Some([_, _, ground]) = a.drop
        {
            // The player can leave the ring at any point in the flight.
            danger = ground.xy().distance(eye.xy()) < MORTAR_RADIUS
                && trace::surface(map, ground, eye).is_none();
        }
        if a.hit || !danger {
            return 0;
        }
        a.hit = true;
        if self.dash_age < BURST {
            self.pay_dodge(q);
            return 0;
        }
        if id == 11 {
            a.tug = 0.21;
        }
        self.hit_dir = (q - eye).xy().normalize_or_zero();
        1
    }
    pub(super) fn machine_tell(&self, i: usize, map: &Map, a: &mut Agent) {
        let id = self.hunt.id[i];
        let q = self.centers[i];
        a.ray = match id {
            9 | 11 => {
                let length = if id == 9 { BEAM_RANGE } else { 34. };
                Some([q, clip(map, q, q + a.aim * length)])
            }
            10 => Some([
                q,
                sweep(map, q, a.aim, 0., wing(i, a.rounds.wrapping_add(1))),
            ]),
            _ => None,
        };
        if id == 12 {
            a.drop = lob(map, q, a.marked);
        }
    }
    pub(super) fn dispatch(&mut self, i: usize, map: &Map, mark: Vec3) {
        let q = self.centers[i];
        for j in 0..MAX_FOES {
            if i == j || !self.active(j) || self.hunt.id[j] == 9 || self.timers[j] <= 0.60 {
                continue;
            }
            let ally = self.centers[j];
            if ally.distance(q) > 45. || trace::surface(map, q, ally).is_some() {
                continue;
            }
            let a = &mut self.hunt.actors[j];
            a.order = 1.48;
            a.flank = (mark - q).xy().normalize_or_zero().perp() * wing(j, a.rounds) * 12.;
            a.next = 0;
        }
    }
}
