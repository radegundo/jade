//! Brass Choir. Charged hulls leave the open breech. No
//! screen-space targeting: the fork, hulls and pellet hits use combat time.
use super::{geo::*, *};

const RADIUS: f32 = 0.235;
#[derive(Clone, Copy)]
pub(super) struct Hull {
    pub pos: Vec3,
    velocity: Vec3,
    acceleration: Vec3,
    focus: Vec3,
    age: f32,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trick {
    #[default]
    Brass,
    Twin,
    LastStop,
    Encore,
}
impl Trick {
    pub fn name(self) -> &'static str {
        match self {
            Self::Brass => "BRASS CHOIR",
            Self::Twin => "BRASS CHOIR  X2",
            Self::LastStop => "LAST STOP",
            Self::Encore => "ENCORE",
        }
    }
}
#[derive(Default)]
pub(super) struct Choir {
    // One bit per physical chamber. Reload cancellation cannot mint a hull.
    pub spent: u8,
    pub flying: [Option<Hull>; 2],
    pub notice: f32,
    pub trick: Trick,
}

pub(super) fn hull() -> Geo {
    let mut m = Geo::default();
    m.mount(works::cartridge(true), Vec3::Z * 22., Quat::IDENTITY, 1.);
    m.wheel([0., 0., 4.], 13.95, 10.9, 15., 10, HONEY);
    m.wheel([0., 0., -23.], 14.1, 10.8, 6., 10, BONE);
    m.wheel([0., 0., 24.5], 7., 0., 1., 8, LIGHT);
    m
}

impl Choir {
    pub fn seated(&self, side: f32) -> bool {
        self.spent & (1 << u8::from(side < 0.)) != 0
    }

    pub fn pose(&self, index: usize, calm: bool, eye: Vec3) -> Option<Transform> {
        let h = self.flying[index]?;
        if h.pos.distance_squared(eye) < 0.45 * 0.45 {
            return None;
        }
        let side = if index == 0 { 1. } else { -1. };
        let rotation = Quat::from_euler(
            EulerRot::ZYX,
            side * 0.5,
            side * (0.48 + h.age * if calm { 1. } else { 8. }),
            h.age * 3.,
        );
        let scale = 0.002 + 0.006 * ease(h.age / 0.265);
        Some(
            Transform::from_translation(h.pos)
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale)),
        )
    }
}

impl Fight {
    pub(super) fn eject(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        let c = &mut self.choir;
        c.notice = (c.notice - DT).max(0.);
        for entry in &mut c.flying {
            let Some(h) = entry else { continue };
            let next = h.pos + (h.velocity + 0.5 * DT * h.acceleration) * DT;
            h.velocity += h.acceleration * DT;
            h.age += DT;
            if h.age > 1.65 || trace::surface(map, h.pos, next).is_some() {
                *entry = None;
            } else {
                h.pos = next;
            }
        }
        // A supply pickup can fill empty chambers before the next reload.
        c.spent &= !((1 << self.supply.mag[1]) - 1);
        let left = self.supply.loading;
        if c.spent == 0
            || left == 0
            || self.weapon_slot() != 1
            || reload::Stroke::at(1, left).fork() < 0.225
        {
            return;
        }
        let right = aim.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(aim);
        // Keep the sight point when the breech opens. Moving sideways or
        // turning to catch a hull does not drag the far end of either cone.
        let focus = self.trace_round(map, eye, aim, 19.).0;
        let spent = std::mem::take(&mut self.choir.spent);
        for (i, slot) in self.choir.flying.iter_mut().enumerate() {
            if spent & (1 << i) == 0 {
                continue;
            }
            let side = if i == 0 { 1. } else { -1. };
            let out = right * side;
            let pos = eye + aim * 0.81 - up * 0.14 + out * 0.105;
            if trace::surface(map, eye, pos).is_some() {
                continue;
            }
            // The spring sends the two cases through the same sight line at
            // different depths. Gravity continues to act after the crossing.
            *slot = Some(Hull {
                pos,
                age: 0.,
                focus,
                velocity: aim * (6.45 + side * 0.96) + up * 4.99 + out * 1.88,
                acceleration: -Vec3::Z * 11.5 - out * 4.70,
            });
        }
    }

    pub(super) fn trick_shot(&mut self, map: &Map, eye: Vec3, aim: Vec3) -> bool {
        if self.choir.flying.iter().all(Option::is_none)
            && self.guard.darts.is_empty()
            && self.encore.cores.iter().all(Option::is_none)
        {
            return false;
        }
        let pierce = self.weapon_slot() == 6;
        let limit = self.trace_round(map, eye, aim, 220.).0.distance(eye);
        let mut order = [(f32::INFINITY, 0); 2];
        for (i, entry) in self.choir.flying.iter().enumerate() {
            let Some(h) = entry else { continue };
            let Some(d) = trace::sphere(eye, aim, h.pos, RADIUS) else {
                continue;
            };
            if d > 0.
                && d < limit
                && trace::surface(map, eye, h.pos).is_none()
                && trace::surface(map, self.muzzle, h.pos).is_none()
            {
                order[i] = (d, i);
            }
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        // The near face wins across cases, returns, hot cores and cover.
        let nearest = limit.min(order[0].0);
        let core = self.core_target(map, eye, aim, nearest);
        if let Some((_, i)) = self.return_target(map, eye, aim, core.map_or(nearest, |v| v.0)) {
            self.last_stop(map, eye, i);
            self.choir.trick = Trick::LastStop;
            self.choir.notice = 0.82;
            return true;
        }
        if let Some((_, i)) = core {
            self.fire_core(map, eye, aim, i);
            return true;
        }
        if !order[0].0.is_finite() {
            return false;
        }
        let pair = pierce && order[1].0.is_finite();
        self.choir.trick = if pair { Trick::Twin } else { Trick::Brass };
        self.choir.notice = 0.82;
        self.streak = 0.;
        let mut from = self.muzzle;
        let mut landed = false;
        for &(_, i) in &order[..1 + usize::from(pair)] {
            let h = self.choir.flying[i].take().unwrap();
            self.rack
                .streak(from, h.pos, if pierce { 0.084 } else { 0.046 }, 0.21);
            self.aim_end = h.pos;
            from = h.pos;
            let toward = h.focus - h.pos;
            let mut dir = toward.try_normalize().unwrap_or(aim);
            if dir.dot(aim) < 0.35 {
                dir = aim;
            }
            self.rack.ring(h.pos, dir, 1.05);
            self.fx
                .burst(h.pos, self.serial.wrapping_add(i as u32), fx::Kind::Hit);
            let across = Vec3::Z.cross(dir).normalize_or_zero();
            let up = dir.cross(across);
            let mut hits = [None; tool::PELLETS];
            for (j, &(x, y)) in tool::CONE.iter().enumerate() {
                let ray = (dir + (across * x + up * y) * 0.92).normalize_or_zero();
                let (point, victim, wall) = self.trace_round(map, h.pos, ray, 34.);
                self.rack
                    .streak(h.pos, point, if j == 0 { 0.045 } else { 0.029 }, 0.24);
                let seed = self.serial.wrapping_add((i * tool::PELLETS + j) as u32);
                if let Some((id, _)) = victim {
                    hits[j] = Some((id, eye.distance(point), point, seed));
                } else if wall {
                    self.marks.impact(map, h.pos, point, seed);
                }
            }
            landed |= self.pellet_hits(hits);
        }
        self.landed = self.landed.saturating_add(u32::from(landed));
        self.cues.push(Cue::Choir(pair));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EYE: Vec3 = Vec3::new(50., 50., 1.6);
    fn rack(slot: usize, f: &mut Fight) {
        f.want = slot == 1;
        f.burst = f.want;
        f.rack.mounted = slot;
        f.rack.draw = slot;
        f.swap_age = 1.;
    }

    fn fire(both: bool) -> (Map, Fight) {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        rack(1, &mut f);
        f.trigger = true;
        f.supply.alt = both;
        f.triggers(
            &map,
            EYE,
            Control {
                front: Vec2::X,
                ..default()
            },
        );
        f.trigger = false;
        assert_eq!(f.choir.spent, if both { 3 } else { 2 });
        f.supply.reload = true;
        (map, f)
    }
    fn open(map: &Map, f: &mut Fight) {
        for _ in 0..50 {
            f.supplies(map, EYE);
            f.eject(map, EYE, Vec3::X);
        }
        assert_eq!(f.choir.spent, 0);
    }
    fn crossing(map: &Map, f: &mut Fight) {
        open(map, f);
        for _ in 0..91 {
            f.eject(map, EYE, Vec3::X);
        }
    }

    #[test]
    fn one_press_one_case_even_after_a_cancelled_reload() {
        let (map, mut f) = fire(false);
        for _ in 0..15 {
            f.supplies(&map, EYE);
            f.eject(&map, EYE, Vec3::X);
        }
        assert!(f.choir.flying.iter().all(Option::is_none));
        f.supply.cancel();
        f.supply.reload = true;
        open(&map, &mut f);
        assert!(f.choir.flying[0].is_none());
        let at = f.choir.flying[1].unwrap().pos;
        f.supply.cancel();
        f.supply.reload = true;
        open(&map, &mut f);
        assert!(f.choir.flying[1].unwrap().pos.x > at.x + 2.);
        for _ in 0..200 {
            f.eject(&map, EYE, Vec3::X);
        }
        assert!(f.choir.flying.iter().all(Option::is_none));
    }

    #[test]
    fn the_near_case_swallows_a_single_shot_and_the_rifle_fires_both_fans() {
        for (slot, pair) in [(0, false), (2, false), (4, false), (6, true)] {
            let (map, mut f) = fire(true);
            f.hp[0] = 10;
            f.centers[0] = EYE + Vec3::X * 12.;
            crossing(&map, &mut f);
            rack(slot, &mut f);
            let before = f.landed;
            f.shoot(&map, EYE, Vec3::X);
            assert_eq!(f.choir.flying.iter().flatten().count(), usize::from(!pair));
            assert_eq!(f.choir.trick == Trick::Twin, pair);
            assert_eq!(f.cues.last(), Some(&Cue::Choir(pair)));
            assert_eq!(f.landed, before + 1);
            assert!(f.hp[0] <= if pair { 6 } else { 8 });
        }
    }

    #[test]
    fn brass_respects_a_miss_a_nearer_guard_and_the_press() {
        let (map, mut f) = fire(true);
        crossing(&map, &mut f);
        rack(6, &mut f);
        f.shoot(&map, EYE, Vec3::Y);
        f.hp[0] = 8;
        f.centers[0] = EYE + Vec3::X * 2.7;
        f.shoot(&map, EYE, Vec3::X);
        assert!(f.choir.flying.iter().all(Option::is_some));
        for h in f.choir.flying.iter_mut().flatten() {
            h.pos = Vec3::new(63., 29., 1.6);
        }
        f.shoot(&map, Vec3::new(53., 29., 1.6), Vec3::X);
        assert_eq!(f.choir.notice, 0.);
        for h in f.choir.flying.iter_mut().flatten() {
            h.pos = Vec3::new(55.99, 29., 1.6);
        }
        f.eject(&map, EYE, Vec3::X);
        assert!(f.choir.flying.iter().all(Option::is_none));
    }
}
