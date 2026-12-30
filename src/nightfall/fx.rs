//! Fixed pool for hot fragments and the returning repair charge. Positions live
//! in the world. The effect clock advances on the same ticks as projectiles.
use super::*;
use std::f32::consts::TAU;
pub(super) const COUNT: usize = 112;
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Hit,
    Miss,
    Shatter,
    Repair,
}
#[derive(Clone, Copy, Default)]
pub(super) struct Spark {
    pub p: Vec3,
    pub v: Vec3,
    pub start: Vec3,
    pub age: f32,
    pub life: f32,
    pub kind: Kind,
    pub phase: f32,
}
pub(super) struct Pool {
    pub row: [Spark; COUNT],
    head: usize,
}
impl Default for Pool {
    fn default() -> Self {
        Self {
            row: [default(); COUNT],
            head: 0,
        }
    }
}
impl Pool {
    fn push(&mut self, s: Spark) {
        self.row[self.head] = s;
        self.head = (self.head + 1) % COUNT;
    }
    pub(super) fn burst(&mut self, p: Vec3, seed: u32, kind: Kind) {
        let n = match kind {
            Kind::Shatter => 33,
            Kind::Hit => 15,
            _ => 9,
        };
        for k in 0..n {
            let w = (k as f32 + seed as f32 * 0.27) * 2.399963;
            let speed = 4. + (k * 7 % 11) as f32 * 0.87;
            let v = Vec2::from_angle(w)
                .extend(0.65 + 0.84 * (w * 2.7).sin())
                .normalize()
                * speed;
            let life = (0.17 + 0.18 * (w + 0.74).cos().abs())
                * if kind == Kind::Shatter { 2.35 } else { 1. };
            self.push(Spark {
                p,
                v,
                start: p,
                age: 0.,
                life,
                kind,
                phase: w,
            });
        }
    }
    pub(super) fn return_energy(&mut self, p: Vec3) {
        for i in 0..18 {
            self.push(Spark {
                p,
                start: p,
                life: 0.43 + (i % 6) as f32 * 0.04,
                kind: Kind::Repair,
                phase: i as f32 * TAU / 18.,
                ..default()
            });
        }
    }
    pub(super) fn tick(&mut self, eye: Vec3) {
        for s in &mut self.row {
            if s.age >= s.life {
                continue;
            }
            s.age += DT;
            if s.kind == Kind::Repair {
                let u = sat(s.age / s.life);
                let d = (eye - s.start).xy().normalize_or_zero().perp();
                let (a, b) = (s.phase + u * 4.4).sin_cos();
                let at = (std::f32::consts::PI * u).sin();
                let target = s.start.lerp(eye - Vec3::Z * 0.13, ease(u))
                    + (d * a).extend(0.5 + b) * at * 1.14;
                s.v = (target - s.p) / DT;
                s.p = target;
            } else {
                s.v.z -= DT * 24.;
                s.p += DT * s.v;
                if s.p.z < 0.042 {
                    s.p.z = 0.042;
                    s.v.z = s.v.z.abs() * 0.43;
                    s.v.x *= 0.76;
                    s.v.y *= 0.76;
                }
            }
        }
    }
}
