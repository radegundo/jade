//! Private Preview. The Heron Line. Numbered Sculta castings, bound once at startup.
//! Joint coordinates match the drawings in centimetres. Meshes and transforms
//! use game units, local X across, Y up, Z forward in rig::basis.
use super::{
    Quat, Transform, Vec3,
    geo::{Geo, Ink},
};
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(super) struct Motion {
    pub clock: f32,
    pub stride: f32,
    pub speed: f32,
    pub charge: f32,
    pub shot: f32,
    pub hurt: f32,
    pub fall: f32,
    pub calm: bool,
}

type Animator = fn(usize, Frame) -> Joint;
const PACKETS: &[&[u8]] = &[
    include_bytes!("models/specimens/01-stilt.jnf"),
    include_bytes!("models/specimens/02-spur.jnf"),
    include_bytes!("models/specimens/03-toll.jnf"),
    include_bytes!("models/specimens/04-shears.jnf"),
    include_bytes!("models/specimens/05-wick.jnf"),
    include_bytes!("models/specimens/06-needle.jnf"),
    include_bytes!("models/specimens/07-shroud.jnf"),
    include_bytes!("models/specimens/08-chime.jnf"),
    include_bytes!("models/specimens/09-surveyor.jnf"),
    include_bytes!("models/specimens/10-welder.jnf"),
    include_bytes!("models/specimens/11-switchman.jnf"),
    include_bytes!("models/specimens/12-pile-driver.jnf"),
    include_bytes!("models/specimens/13-tender.jnf"),
    include_bytes!("models/specimens/14-lattice.jnf"),
    include_bytes!("models/specimens/15-magpie.jnf"),
    include_bytes!("models/specimens/16-turntable.jnf"),
];
const ANIMATE: &[Animator] = &[
    stilt,
    spur,
    toll,
    shears,
    wick,
    needle,
    shroud,
    chime,
    surveyor,
    welder,
    switchman,
    pile_driver,
    tender,
    lattice,
    magpie,
    turntable,
];

struct Packet(&'static [u8]);
impl Packet {
    fn take<const N: usize>(&mut self) -> [u8; N] {
        let (head, rest) = self.0.split_at(N);
        self.0 = rest;
        head.try_into().unwrap()
    }
    fn byte(&mut self) -> u8 {
        self.take::<1>()[0]
    }
    fn count(&mut self) -> usize {
        u16::from_le_bytes(self.take()) as usize
    }
    fn scalar(&mut self) -> f32 {
        f32::from_le_bytes(self.take())
    }
    fn point(&mut self) -> Vec3 {
        Vec3::new(self.scalar(), self.scalar(), self.scalar())
    }
}

pub(super) struct Group {
    pub id: u8,
    bone: usize,
    scale: f32,
    center: Vec3,
    height: f32,
    verts: Vec<Vec3>,
    faces: Vec<(Ink, [usize; 3])>,
}
pub(super) static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    let mut groups = Vec::new();
    for (index, data) in PACKETS.iter().enumerate() {
        let mut p = Packet(data);
        assert_eq!(&p.take::<4>(), b"JNE1");
        let id = p.byte();
        assert_eq!(id as usize, index + 1);
        let count = p.byte() as usize;
        let scale = p.scalar();
        let height = p.scalar();
        let center = p.point();
        for bone in 0..count {
            let nv = p.count();
            let nf = p.count();
            let verts = (0..nv).map(|_| p.point()).collect();
            let faces = (0..nf)
                .map(|_| (p.byte() as Ink, [p.count(), p.count(), p.count()]))
                .collect();
            groups.push(Group {
                id,
                bone,
                scale,
                center,
                height,
                verts,
                faces,
            });
        }
        assert!(p.0.is_empty());
    }
    groups
});
pub(super) fn height(id: u8) -> f32 {
    PACKETS
        .get(id.wrapping_sub(1) as usize)
        .map_or(2.6, |p| f32::from_le_bytes(p[10..14].try_into().unwrap()))
}
impl Group {
    pub fn triangles(&self) -> impl Iterator<Item = (Ink, [Vec3; 3])> + '_ {
        self.faces
            .iter()
            .map(|&(ink, face)| (ink, face.map(|i| self.verts[i])))
    }
    pub fn shape(&self) -> Geo {
        let mut g = Geo::default();
        for (ink, face) in self.triangles() {
            g.face(&face, ink);
        }
        g
    }
    pub fn sample(&self, m: Motion) -> Transform {
        let f = Frame::from(m);
        let pose = ANIMATE[self.id as usize - 1](self.bone, f);
        // Keep ground contact through the collapse, even with no parent scale.
        let q = (pose.q).normalize();
        let k = (1. - ramp((m.fall - 0.18) / 0.70) * f.dead).max(0.001);
        let shift = (pose.apply(self.center) - self.center) * self.scale;
        let pivot = Vec3::NEG_Y * self.height;
        Transform {
            translation: pivot + (shift - pivot) * k,
            rotation: q,
            scale: Vec3::splat(k * pose.size),
        }
    }
}

fn ramp(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[derive(Clone, Copy)]
struct Frame {
    time: f32,
    phase: f32,
    walk: f32,
    idle: f32,
    wind: f32,
    hit: f32,
    drift: f32,
    death: f32,
    dead: f32,
    shot: f32,
    quiet: f32,
}
impl From<Motion> for Frame {
    fn from(m: Motion) -> Self {
        let quiet = if m.calm { 0.25 } else { 1. };
        let dead = if m.fall < 9. { 1. } else { 0. };
        let fall = dead * ramp(m.fall / 0.53);
        let live = 1. - fall;
        let wind = m.charge.clamp(0., 1.) * (1. - ramp((0.4 - m.shot) / 0.1));
        let base = wind.max(1. - ramp(m.shot / 0.115)) * live;
        let walk = m.speed.clamp(0., 1.) * (1. - 0.8 * base) * live;
        Self {
            time: m.clock,
            phase: m.stride,
            walk: walk * quiet,
            idle: quiet * live,
            wind: base * (0.62 + 0.38 * quiet),
            hit: (1. - ramp(m.hurt / 0.18)) * quiet * live,
            drift: m.stride.sin() * walk * quiet,
            death: fall,
            dead,
            shot: m.shot,
            quiet,
        }
    }
}
impl Frame {
    fn action(self, peak: f32, end: f32) -> f32 {
        ramp(self.shot / peak)
            * (1. - ramp((self.shot - peak) / (end - peak)))
            * (1. - self.death)
            * (0.58 + 0.42 * self.quiet)
    }
}
#[derive(Clone, Copy)]
struct Joint {
    t: Vec3,
    q: Quat,
    size: f32,
}
fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn turn(x: f32, y: f32, z: f32) -> Quat {
    Quat::from_rotation_y(y) * Quat::from_rotation_x(x) * Quat::from_rotation_z(z)
}
fn shift(t: Vec3) -> Joint {
    Joint {
        t,
        q: Quat::IDENTITY,
        size: 1.,
    }
}
fn pivot(p: Vec3, q: Quat) -> Joint {
    Joint {
        q,
        t: p - q * p,
        size: 1.,
    }
}
impl Joint {
    fn apply(self, p: Vec3) -> Vec3 {
        self.t + self.q * (p * self.size)
    }
    fn bend(self, p: Vec3, q: Quat) -> Self {
        let local = pivot(p, q);
        Self {
            t: self.apply(local.t),
            q: self.q * q,
            size: self.size,
        }
    }
    fn offset(self, d: Vec3) -> Self {
        Self {
            t: self.t + d,
            ..self
        }
    }
}
fn link(a: Vec3, b: Vec3, u: Vec3, v: Vec3) -> Joint {
    let d = b - a;
    let e = v - u;
    let size = e.length() / d.length();
    let q = Quat::from_rotation_arc(d.normalize(), e.normalize());
    Joint {
        t: u - q * (a * size),
        q,
        size,
    }
}
// Two links track a planted sole. A spring may extend past its straight
// length during a long step, but both faces of the pin still meet.
fn leg(piece: usize, bones: [Vec3; 3], hip: Vec3, foot: Vec3) -> Joint {
    let [a, b, c] = bones;
    if piece == 2 {
        return shift(foot - c);
    }
    let axis = (foot - hip).normalize();
    let span = hip.distance(foot);
    let l = a.distance(b);
    let r = b.distance(c);
    let reach = span.clamp((l - r).abs() + 0.01, l + r - 0.01);
    let x = (reach * reach + l * l - r * r) / (2. * reach);
    let y = (l * l - x * x).max(0.).sqrt();
    let hinge = b - a;
    let bend = (hinge - axis * hinge.dot(axis)).normalize_or_zero();
    let knee = hip + (axis * x + bend * y) * (span / reach);
    if piece == 0 {
        link(a, b, hip, knee)
    } else {
        link(b, c, knee, foot)
    }
}

// 01 Stilt. The lower leg folds back around a high hock. Shoulder,
// throat, nape and bill all have separate pivots on the long thrust.
fn stilt(i: usize, f: Frame) -> Joint {
    let jab = f.action(0.078, 0.34);
    let breath = (f.time * 2.7).sin() * f.idle;
    let rise = 1.1 * breath + 2.6 * f.drift.abs() - 3.5 * f.wind - 5. * f.death;
    let body = pivot(
        v(0., 101., 2.),
        turn(
            0.08 * f.wind + 0.12 * jab - 0.09 * f.hit,
            0.,
            0.055 * f.drift,
        ),
    )
    .offset(v(0., rise, 4. * jab - 3. * f.hit));
    if i == 0 {
        return body;
    }
    if i <= 2 {
        let side = if i == 1 { -1. } else { 1. };
        let fold = 0.07 * breath + 0.36 * f.wind - 0.14 * jab - 0.46 * f.death;
        return body.bend(
            v(side * 13., 116., -3.),
            turn(fold, -side * fold * 0.68, 0.03 * f.drift),
        );
    }
    if i < 7 {
        let throat = body.bend(
            v(0., 125., 30.),
            turn(
                -0.2 * f.wind + 0.73 * jab + 0.85 * f.death,
                0.,
                0.04 * f.drift,
            ),
        );
        if i == 3 {
            return throat;
        }
        let nape = throat.bend(
            v(0., 146., 6.),
            turn(
                -0.29 * f.wind + 0.16 * jab - 0.12 * f.hit,
                0.05 * breath,
                0.,
            ),
        );
        if i == 4 {
            return nape;
        }
        let head = nape.bend(
            v(0., 164., 28.),
            turn(
                0.48 * f.wind - 0.90 * jab + 0.26 * f.death,
                0.,
                0.04 * breath,
            ),
        );
        if i == 5 {
            return head;
        }
        return head.bend(
            v(0., 157., 43.),
            Quat::from_rotation_x(0.22 * f.wind + 0.055 * jab + 0.23 * f.death),
        );
    }
    let right = i >= 11;
    let s = if right { 1. } else { -1. };
    let j = (i - 7) % 4;
    let p = v(13. * s, 99., 1.);
    let k = v(16.9 * s, 76., if right { 31. } else { 15. });
    let h = v(
        20.8 * s,
        if right { 58. } else { 49. },
        if right { -5. } else { -21. },
    );
    let a = v(
        22.49 * s,
        if right { 37. } else { 6. },
        if right { 37. } else { 1. },
    );
    let step = f.walk * s * f.phase.cos();
    let swing = body.bend(p, Quat::from_rotation_x(0.35 * step + 0.13 * f.wind * s));
    if j == 0 {
        return swing;
    }
    let lift = (s * f.phase.sin()).max(0.) * f.walk * 17.;
    let land = ramp(f.walk * 4.);
    let offset = if right {
        lift - 31. * land
    } else {
        lift * ramp((f.walk - 0.25) / 0.38)
    };
    let goal = a + v(
        0.,
        offset,
        -18. * step - if right { 19. * land } else { 0. },
    );
    leg(j - 1, [k, h, a], swing.apply(k), goal)
}

// 02 Spur. Diagonal paw pairs exchange load. The back compresses
// behind the collar, then the skull and last tail segment follow.
fn spur(i: usize, f: Frame) -> Joint {
    let dash = f.action(0.091, 0.42);
    let sway = (f.time * 3.1).sin() * f.idle;
    let body = pivot(
        v(0., 48., 2.),
        turn(
            0.055 * f.wind - 0.07 * dash,
            0.045 * f.drift,
            0.055 * f.drift,
        ),
    )
    .offset(v(
        0.,
        0.94 * sway + 2.8 * f.drift.abs() - 8. * f.wind - 9. * f.death,
        4. * dash - 2. * f.hit,
    ));
    match i {
        0 => body,
        1 | 2 => {
            let whip = 0.19 * sway + 0.31 * f.drift + 0.21 * f.wind;
            let base = body.bend(
                v(0., 53., -54.),
                turn(whip - 0.17 * f.death, -0.23 * f.drift, 0.),
            );
            if i == 1 {
                base
            } else {
                base.bend(
                    v(0., 33., -82.),
                    turn(
                        0.31 * f.wind - 0.34 * dash - 0.46 * f.death,
                        0.3 * f.drift,
                        0.,
                    ),
                )
            }
        }
        3 => body.bend(
            v(0., 46., 41.),
            turn(
                0.11 * f.wind - 0.16 * dash - 0.18 * f.hit + 0.25 * f.death,
                0.06 * sway,
                0.09 * f.drift,
            ),
        ),
        _ => {
            let k = (i - 4) / 3;
            let side = if k.is_multiple_of(2) { -1. } else { 1. };
            let lead = k >= 2;
            let s = if lead { side } else { -side };
            let origin = if lead {
                v(19. * side, 49., 19.)
            } else {
                v(14. * side, 52., -43.)
            };
            let knee = if lead {
                v(24.7 * side, 25., if side > 0. { 6. } else { 29. })
            } else {
                v(21. * side, 32., if side < 0. { -27. } else { -19. })
            };
            let ankle = if lead {
                v(28.88 * side, 6., if side > 0. { 36. } else { 64. })
            } else {
                v(23.8 * side, 6., if side < 0. { -75. } else { -42. })
            };
            let step = f.phase.cos() * s * f.walk;
            let target = ankle + v(0., 10. * (f.phase.sin() * s).max(0.) * f.walk, -12. * step);
            leg(
                (i - 4) % 3,
                [origin, knee, ankle],
                body.apply(origin),
                target,
            )
        }
    }
}

// 03 Toll. Lift the yoke before a stamp. The striker changes direction
// after the pressure wave. Both feet support the return of the bell.
fn toll(i: usize, f: Frame) -> Joint {
    let stamp = f.action(0.072, 0.34);
    let ring = f.action(0.18, 0.48);
    let sway = 0.042 * (f.time * 1.95).sin() * f.idle;
    let roll = sway + 0.078 * f.drift - 0.07 * f.hit;
    let body = pivot(v(0., 81., 0.), turn(0.04 * f.wind, 0., roll)).offset(v(
        0.,
        8. * f.wind - 6. * stamp + 3. * ring - 7. * f.death,
        0.,
    ));
    match i {
        0 => body,
        1 => body.bend(
            v(0., 124., 0.),
            Quat::from_rotation_x(0.19 * f.drift + 0.42 * stamp - 0.27 * ring - 0.87 * f.death),
        ),
        2 => body.bend(
            v(0., 106., 0.),
            turn(
                0.17 * f.wind - 0.21 * stamp,
                0.,
                -2. * roll + 0.19 * f.drift + 0.32 * stamp - 0.23 * ring,
            ),
        ),
        _ => {
            let s = if i < 6 { -1. } else { 1. };
            let a = v(29. * s, 68., 0.);
            let b = v(56. * s, 35., 7.);
            let c = v(65. * s, 11., -4.);
            let goal = c + v(
                0.,
                (s * f.drift).max(0.) * 11.,
                -13. * s * f.phase.cos() * f.walk,
            );
            leg((i - 3) % 3, [a, b, c], body.apply(a), goal)
        }
    }
}

// 04 Shears. Alternate opposing tripods. The two blades open in stages
// and close towards the same lane, around the actual vertical pins.
fn shears(i: usize, f: Frame) -> Joint {
    let cut = f.action(0.074, 0.30);
    let body = pivot(
        v(0., 25., 0.),
        Quat::from_rotation_y(0.04 * f.drift + 0.09 * cut),
    )
    .offset(v(
        0.,
        1.4 * (f.time * 3.5).sin() * f.idle + 3. * f.wind - 2. * cut - 3. * f.death,
        -2. * f.hit,
    ));
    if i == 0 {
        return body;
    }
    if i <= 2 {
        let s = if i == 1 { -1. } else { 1. };
        let spread = ramp((f.wind - if s < 0. { 0.11 } else { 0.25 }) / 0.75);
        return body.bend(
            v(s * 39., 36., 38.),
            turn(
                -0.09 * f.wind,
                s * (0.39 * spread - 0.49 * cut + 0.03 * f.drift + 0.45 * f.death),
                s * (0.17 * f.wind - 0.11 * cut),
            ),
        );
    }
    let n = (i - 3) / 2;
    let s = if n < 3 { -1. } else { 1. };
    let j = (n % 3) as f32 - 1.;
    let tripod = if n.is_multiple_of(2) { 1. } else { -1. };
    let hip = v(s * 24., 25., j * 15.);
    let knee = v(s * (57. - 13. * j.abs()), 30. + 5. * j, j * 40. - 10.);
    let tip = match n % 3 {
        0 => v(s * 52.93, 0.65, -65.28),
        1 => v(s * 73.03, 1.02, -10.),
        _ => v(s * 52.91, 0.85, 45.11),
    };
    let goal = tip
        + v(
            0.,
            (f.drift * tripod).max(0.) * 10.,
            -13. * f.phase.cos() * tripod * f.walk,
        );
    leg((i - 3) % 2, [hip, knee, tip], body.apply(hip), goal)
}

// 05 Wick. The hood leans away as the belly shutter opens. The hanging
// cable carries the disturbance down to a hook with three successive lags.
fn wick(i: usize, f: Frame) -> Joint {
    let spit = f.action(0.068, 0.28);
    let wave = |lag: f32| (f.time * 3.65 - lag).sin() * f.idle;
    let base = pivot(
        v(0., 87., 0.),
        turn(
            0.13 * f.walk - 0.18 * spit + 0.12 * f.wind,
            0.,
            0.09 * wave(0.) + 0.26 * f.death,
        ),
    )
    .offset(v(0., 0., -4. * f.hit));
    match i {
        0 => base,
        1 => base.bend(
            v(0., 97., 0.),
            turn(
                -0.15 * f.wind + 0.14 * spit + 0.42 * f.death,
                0.11 * wave(0.9),
                0.04 * wave(0.2),
            ),
        ),
        2 | 3 => {
            let s = if i == 2 { -1. } else { 1. };
            let open = 0.65 * f.wind + 0.29 * spit - 0.22 * f.death;
            base.bend(
                v(s * 14., 93., 17.),
                turn(-0.05 * wave(0.6), -s * open, s * open),
            )
        }
        _ => {
            let cord = base.bend(
                v(0., 57., 0.),
                turn(
                    0.21 * wave(0.5) + 0.13 * f.walk - 0.18 * spit,
                    -0.25 - 0.13 * f.drift,
                    0.3 * wave(1.6),
                ),
            );
            if i == 4 {
                return cord;
            }
            let middle = cord.bend(
                v(0., 40., -5.),
                turn(
                    0.16 * wave(1.2) - 0.25 * f.wind + 0.27 * spit,
                    0.21 * wave(1.1),
                    0.,
                ),
            );
            if i == 5 {
                return middle;
            }
            let end = middle.bend(
                v(4., 24., -43.),
                turn(0.19 * wave(1.9) - 0.27 * f.death, -0.23 * wave(1.8), 0.),
            );
            if i == 6 {
                return end;
            }
            end.bend(
                v(12., 15., -64.),
                turn(
                    0.42 * wave(2.4) - 0.19 * spit,
                    0.88 + 0.28 * wave(2.6),
                    0.19 * f.drift,
                ),
            )
        }
    }
}

// 06 Needle. Opposed wing pairs beat at different phases. On the tell
// they straighten towards the same elevation, then fold back for the dive.
fn needle(i: usize, f: Frame) -> Joint {
    let dive = f.action(0.11, 0.45);
    let flare = f.action(0.33, 0.54);
    let cycle = f.time * 16.8;
    let ease_off = 1. - f.wind.max(dive);
    let body = pivot(
        v(0., 94., 2.),
        turn(
            0.095 * f.walk - 0.11 * f.wind + 0.29 * dive - 0.18 * flare + 0.72 * f.death,
            0.045 * f.drift,
            0.08 * f.drift + 0.08 * f.hit + 0.29 * f.death,
        ),
    );
    let float = (f.time * 3.7).sin() * f.idle;
    match i {
        0 => body,
        1 => body.bend(
            v(0., 103., -30.),
            turn(
                0.15 * float + 0.16 * flare - 0.24 * dive,
                -0.17 * f.drift,
                0.,
            ),
        ),
        2 | 3 => {
            let head = body.bend(
                v(0., 90., 29.),
                turn(0.13 * f.wind - 0.14 * dive + 0.09 * f.hit, 0.06 * float, 0.),
            );
            if i == 2 {
                head
            } else {
                head.bend(
                    v(0., 83., 42.),
                    Quat::from_rotation_x(0.34 * f.wind - 0.12 * dive + 0.39 * f.death),
                )
            }
        }
        _ => {
            let s = if i < 7 { -1. } else { 1. };
            let part = (i - 4) % 3;
            if part == 2 {
                return body.bend(
                    v(8. * s, 85., 0.),
                    turn(0.09 * float + 0.47 * dive, 0., 0.12 * s * f.wind),
                );
            }
            let front = part == 0;
            let hinge = if front {
                v(s * 7., 96., 12.)
            } else {
                v(s * 7., 96., -10.)
            };
            let lag = if front { 0. } else { 1.36 };
            let flutter = ((cycle - lag).sin() * 0.32 + (2. * cycle - 0.6 - lag).sin() * 0.065)
                * ease_off
                * f.idle;
            let close = if front {
                -0.18 * f.wind + 0.34 * dive
            } else {
                0.04 * f.wind - 0.19 * dive
            };
            let bank = flutter + close + 0.34 * flare - (0.96 - lag * 0.19) * f.death;
            let sweep = if front {
                0.15 * f.wind + 0.73 * dive
            } else {
                -0.11 * f.wind + 0.48 * dive
            };
            body.bend(hinge, turn(0.06 * float, s * sweep, s * bank))
        }
    }
}

// 07 Shroud. The tell passes from port to starboard before the drop.
// A second bend at each wrist lets the tips trail the loaded shoulder.
fn shroud(i: usize, f: Frame) -> Joint {
    let drop = f.action(0.092, 0.37);
    let glide = |lag: f32| (f.time * 3.35 - lag).sin() * f.idle;
    let bank = f.drift * 0.14 + 0.07 * glide(0.) + 0.17 * f.hit;
    let body = pivot(
        v(0., 107., 5.),
        turn(0.07 * glide(0.6) + 0.14 * drop + 0.23 * f.death, 0., bank),
    );
    if i == 0 {
        return body;
    }
    if i == 1 {
        return body.bend(
            v(0., 106.2, 57.),
            turn(0.22 * f.wind - 0.23 * drop + 0.17 * f.death, 0., 0.),
        );
    }
    let s = if i < 7 { -1. } else { 1. };
    let part = (i - 2) % 5;
    let dip = ramp((f.wind - if s < 0. { 0.04 } else { 0.41 }) / 0.53);
    let flap = 0.22 * glide(0.3) - 0.14 * dip + 0.19 * drop + 0.41 * f.death;
    let wing = body.bend(
        v(19. * s, 109., 11.),
        turn(0.06 * glide(0.7), s * 0.09 * drop, flap * s),
    );
    match part {
        0 => wing,
        1 => wing.bend(
            v(s * 74., 126., 15.),
            turn(
                0.,
                s * 0.08 * glide(1.2),
                s * (0.17 * glide(1.) - 0.29 * dip + 0.32 * drop - 0.76 * f.death),
            ),
        ),
        2 => wing.bend(
            v(s * 40., 104., -15.),
            turn(0.24 * glide(1.7) + 0.28 * drop, s * 0.14 * dip, 0.),
        ),
        _ => {
            let tail = body.bend(
                v(s * 11., 106., -28.),
                turn(
                    0.16 * glide(1.1) + 0.22 * dip,
                    0.19 * bank - s * 0.21 * drop,
                    0.,
                ),
            );
            if part == 3 {
                tail
            } else {
                tail.bend(
                    v(s * 21., 114., -99.),
                    turn(
                        0.19 * glide(1.8) - 0.28 * drop,
                        0.12 * f.drift - s * 0.12 * dip,
                        0.,
                    ),
                )
            }
        }
    }
}

// 08 Chime. The three ceramic weights are independent orbiting bodies.
// Their orbit rises clear of the hanger and widens above the two horns.
// Each brass foot points down while the hoop oscillates behind it.
fn chime(i: usize, f: Frame) -> Joint {
    let note = f.action(0.084, 0.42);
    let swing = 0.19 * (f.time * 2.35).sin() * f.idle + 0.21 * f.drift;
    let center = v(0., 102., 0.);
    let body = pivot(
        center,
        turn(
            0.11 * f.hit + 0.08 * f.wind,
            0.16 * f.drift,
            swing + 0.39 * f.death,
        ),
    );
    if i == 0 {
        return body;
    }
    if i == 1 {
        return body.bend(
            v(0., 144., 0.),
            turn(0.16 * f.wind, 0., -1.6 * swing + 0.26 * note),
        );
    }
    if i <= 3 {
        let side = if i == 2 { -1. } else { 1. };
        return body.bend(
            v(43. * side, 134., 0.),
            Quat::from_rotation_z(side * (0.31 * f.wind - 0.27 * note - 0.47 * f.death)),
        );
    }
    let j = i - 4;
    let p = [v(-78., 66., 21.), v(83., 112., -12.), v(24., 17., 21.)][j];
    let angle = (p.y - center.y).atan2(p.x) + f.time * (0.98 * f.quiet);
    let (sn, cs) = angle.sin_cos();
    let tick = j as f32 * 0.105;
    let strike = (ramp((f.shot - tick) / 0.07) - ramp((f.shot - tick - 0.07) / 0.20)) * f.quiet;
    let preload = ramp((f.wind - j as f32 * 0.19) / 0.59);
    let r = 88. + 35. * ramp((sn + 0.12) / 0.73) + 5. * preload + 4. * f.death;
    let target = center
        + v(
            r * cs,
            r * sn,
            21. * (angle * 2.).sin() + 24. + 28. * ramp((sn + 0.05) / 0.55) + 14. * strike,
        );
    let lean = turn(
        0.41 * preload - 0.53 * strike,
        0.17 * cs * f.quiet,
        0.16 * sn + 0.32 * f.death,
    );
    pivot(p, lean).offset(target - p)
}

// 09 Surveyor. Three different strut lengths, a plumb bob that lags the
// tripod and an objective sleeve that advances as the sight locks.
fn surveyor(i: usize, f: Frame) -> Joint {
    let report = f.action(0.061, 0.31);
    let sweep = (f.time * 1.94).sin() * f.idle * (1. - f.wind);
    let base = shift(v(
        0.,
        2.8 * f.drift.abs() - 3.3 * f.wind - 8. * f.death,
        -3. * f.hit,
    ));
    if i == 0 {
        return base;
    }
    if i == 1 {
        return base.bend(
            v(-36., 81., -13.),
            turn(0.29 * f.drift - 0.18 * report, 0., 0.17 * sweep),
        );
    }
    if i < 5 {
        let yoke = base.bend(
            v(0., 111., 0.),
            Quat::from_rotation_y(0.23 * sweep + 0.07 * f.drift),
        );
        if i == 2 {
            return yoke;
        }
        let angle = 0.07 * sweep - 0.12 * report + 0.19 * f.hit + 0.76 * f.death;
        let tube = yoke.bend(v(0., 130., 0.), Quat::from_rotation_x(angle));
        if i == 3 {
            return tube;
        }
        return tube.offset(tube.q * Vec3::Z * (16. * f.wind - 9. * report));
    }
    let j = (i - 5) / 2;
    let c = [v(59., 7., 39.), v(-50., 7., 27.), v(-14., 7., -72.)][j];
    let a = v(0.19 * c.x, 98., 0.19 * c.z);
    let wave = f.phase + std::f32::consts::TAU * j as f32 / 3.;
    let reach = c + v(
        0.,
        (wave.sin() - 0.5).max(0.) * 23. * f.walk,
        -wave.cos() * 15. * f.walk,
    );
    if i.is_multiple_of(2) {
        shift(reach - c)
    } else {
        link(a, c, base.apply(a), reach)
    }
}

// 10 Welder. While the tank leans, the pressure valve and the rear
// needle track the charge. The final hose elbow follows the torch.
fn welder(i: usize, f: Frame) -> Joint {
    let sweep = f.action(0.155, 0.51);
    let vent = f.action(0.072, 0.27);
    let breath = (f.time * 2.35).sin() * f.idle;
    let body = pivot(
        v(0., 74., -3.),
        turn(
            0.045 * breath + 0.09 * f.wind - 0.11 * vent - 0.09 * f.hit + 0.32 * f.death,
            0.06 * f.drift + 0.13 * f.wind - 0.23 * sweep,
            0.065 * f.drift,
        ),
    )
    .offset(v(
        0.,
        1.4 * breath + 2. * f.drift.abs() - 4.2 * f.wind - 8. * f.death,
        -4. * f.hit,
    ));
    match i {
        0 => body,
        1 => body.bend(
            v(0., 159., -32.),
            Quat::from_rotation_y(1.6 * f.wind - 0.7 * vent),
        ),
        2 => body.bend(
            v(0., 92., -69.),
            Quat::from_rotation_z(-1.85 * f.wind + 0.64 * vent + 0.09 * breath),
        ),
        3 => body.bend(
            v(0., 106., 20.),
            turn(
                0.12 * f.wind + 0.18 * f.hit + 0.32 * f.death,
                -0.17 * sweep - 0.06 * f.drift,
                0.,
            ),
        ),
        4..=6 => {
            let arm = body.bend(
                v(-27., 99., 10.),
                turn(0.37 * f.drift - 0.16 * f.wind, 0., -0.27 * sweep),
            );
            if i == 4 {
                return arm;
            }
            let fist = arm.bend(
                v(-47., 73., 15.),
                turn(-0.2 * f.drift - 0.5 * f.wind + 0.29 * sweep, 0., 0.),
            );
            if i == 5 {
                fist
            } else {
                fist.bend(
                    v(-55., 52., 35.),
                    Quat::from_rotation_x(0.39 * f.wind - 0.16 * sweep),
                )
            }
        }
        7..=10 => {
            let arm = body.bend(
                v(22., 99., 2.),
                turn(-0.12 * f.drift - 0.17 * f.wind, 0.05 * sweep, 0.13 * f.wind),
            );
            if i == 7 {
                return arm;
            }
            let gun = arm.bend(
                v(49., 74., 14.),
                turn(
                    0.07 * f.drift - 0.13 * f.wind - 0.15 * vent + 0.20 * f.death,
                    0.24 * f.wind - 0.58 * sweep,
                    0.,
                ),
            );
            if i == 8 {
                return gun;
            }
            let a = v(21., 133., -24.);
            let b = v(77., 95., 6.);
            let c = v(65., 82., 20.);
            let pipe = body.bend(a, turn(-0.09 * f.wind + 0.04 * vent, 0., 0.09 * f.wind));
            if i == 9 {
                pipe
            } else {
                link(b, c, pipe.apply(b), gun.apply(c))
            }
        }
        _ => {
            let s = if i < 14 { -1. } else { 1. };
            let a = v(s * 14.4, 69., -4.);
            let b = v(s * 27.36, 46., 11. - s * 13.);
            let c = v(s * 24., 13., -s * 13.);
            let goal = c + v(
                0.,
                (s * f.drift).max(0.) * 9.,
                -12. * s * f.phase.cos() * f.walk,
            );
            leg((i - 11) % 3, [a, b, c], body.apply(a), goal)
        }
    }
}

// 11 Switchman. The semaphore's linkage follows the two physical pins.
// On release the opposite arm swings its hook across the indicated lane.
fn switchman(i: usize, f: Frame) -> Joint {
    let catch = f.action(0.098, 0.39);
    let retract = f.action(0.26, 0.48);
    let sway = (f.time * 2.6).sin() * f.idle;
    let post = pivot(
        v(0., 61., 0.),
        turn(
            0.06 * f.walk - 0.09 * f.hit,
            0.12 * f.wind - 0.19 * catch,
            0.047 * f.drift + 0.13 * f.death,
        ),
    )
    .offset(v(
        0.,
        3. * f.drift.abs() - 2.5 * f.wind - 7. * f.death,
        -3. * f.hit,
    ));
    match i {
        0 => post,
        1 => post.bend(
            v(0., 131., 0.),
            turn(
                0.04 * sway,
                0.21 * sway * (1. - f.wind),
                0.17 * f.hit - 0.27 * f.death,
            ),
        ),
        2..=4 => {
            let flag = post.bend(
                v(0., 130., 4.),
                Quat::from_rotation_z(
                    -0.41 + 0.06 * sway + 0.78 * f.wind - 0.34 * catch + 0.17 * retract
                        - 0.42 * f.death,
                ),
            );
            if i == 2 {
                return flag;
            }
            let a = v(7., 104., 4.);
            let b = v(51., 126., 4.);
            let c = v(64., 161., 4.);
            leg(i - 3, [a, b, c], post.apply(a), flag.apply(c))
        }
        5..=7 => {
            let upper = post.bend(
                v(-8., 122., 1.),
                turn(
                    -0.34 * f.drift + 0.23 * f.wind - 0.79 * catch,
                    0.,
                    -0.39 * f.wind + 0.15 * catch,
                ),
            );
            if i == 5 {
                return upper;
            }
            let wrist = upper.bend(
                v(-44., 93., -7.),
                turn(
                    -0.07 * sway - 0.46 * f.wind + 0.77 * catch,
                    0.69 * catch - 0.17 * retract,
                    0.,
                ),
            );
            if i == 6 {
                return wrist;
            }
            wrist.bend(
                v(-64., 75., 40.),
                turn(
                    -0.18 * f.wind,
                    0.09 * catch,
                    0.42 * f.wind - 0.86 * catch + 0.22 * retract,
                ),
            )
        }
        _ => {
            let side = if i < 11 { -1. } else { 1. };
            let a = v(10. * side, 57., 0.);
            let b = v(24. * side, 34., 15. * side);
            let c = v(31. * side, 7., 18. * side);
            let goal = c + v(
                0.,
                9. * (side * f.drift).max(0.),
                -12. * side * f.phase.cos() * f.walk,
            );
            leg((i - 8) % 3, [a, b, c], post.apply(a), goal)
        }
    }
}

// 12 Pile Driver. Four moving outriggers widen the stance before the
// ram drops. The exposed piston and cap answer with a delayed rebound.
fn pile_driver(i: usize, f: Frame) -> Joint {
    let drop = f.action(0.112, 0.30);
    let spring = f.action(0.235, 0.52);
    let track = (f.time * 2.2).sin() * f.idle;
    let lift = 2.1 * f.drift.abs() + 1.2 * track + 2.9 * f.wind - 1.6 * drop - 3. * f.death;
    let body = shift(Vec3::Y * lift);
    match i {
        0 => body,
        1 => shift(Vec3::Y * (0.6 * track + 25. * f.wind - 8.8 * drop + 6. * spring)),
        2 => body.offset(Vec3::Y * (10. * f.wind - 15. * drop + 6. * spring)),
        3 => body.bend(
            v(0., 164., 0.),
            Quat::from_rotation_y(0.16 * track * (1. - f.wind) + 0.14 * f.hit + 0.31 * f.death),
        ),
        4 => body.offset(Vec3::Y * (5. * drop - 3. * spring)),
        _ => {
            let j = (i - 5) / 4;
            let s = if j < 2 { -1. } else { 1. };
            let r = if j.is_multiple_of(2) { -1. } else { 1. };
            let a = v(24. * s, 67., 18. * r);
            let b = v(65. * s, 74., 47. * r);
            let c = v(97. * s, 12., 70. * r);
            let extend = 10. * f.wind + 5. * drop - 3. * spring;
            let delta = v(
                s * extend,
                (f.drift * s * r).max(0.) * 10.,
                r * extend * 0.68 - f.walk * f.phase.cos() * s * r * 17.,
            );
            let section = (i - 5) % 4;
            if section == 3 {
                let start = v(29. * s, 62., 22. * r);
                let end = v(89. * s, 12., 63. * r);
                link(start, end, body.apply(start), end + delta)
            } else {
                leg(section, [a, b, c], body.apply(a), c + delta)
            }
        }
    }
}

// 13 Tender. The centre of a ten-sided wheel rises between flats. Solve
// the support radius once per sample and keep the cable on the moving jib.
fn tender(i: usize, f: Frame) -> Joint {
    let cast = f.action(0.13, 0.51);
    let pull = f.action(0.36, 0.62);
    let turn_angle = f.phase * 2.;
    let pitch = std::f32::consts::PI / 5.;
    let lift = 19. * ((turn_angle.rem_euclid(pitch) - 0.5 * pitch).cos() - (0.5 * pitch).cos());
    let base = shift(Vec3::Y * lift);
    let swing = 0.16 * (f.time * 2.7).sin() * f.idle + 0.12 * f.drift;
    match i {
        0 => base,
        1..=4 => {
            let x = if i < 3 { -36. } else { 36. };
            let z = if i.is_multiple_of(2) { 30. } else { -30. };
            base.bend(v(x, 18., z), Quat::from_rotation_x(turn_angle))
        }
        5 => base.bend(
            v(0., 66., -24.),
            Quat::from_rotation_x(-0.49 * f.wind + 1.93 * cast - 0.6 * pull),
        ),
        _ => {
            let mast = base.bend(
                v(0., 60., 20.),
                turn(
                    0.28 * f.wind - 0.19 * cast - 0.09 * f.hit + 0.49 * f.death,
                    swing,
                    0.,
                ),
            );
            if i == 6 {
                return mast;
            }
            let jib = mast.bend(
                v(0., 114., 10.),
                turn(
                    -0.47 * f.wind + 0.49 * cast - 0.12 * pull + 0.40 * f.death,
                    0.,
                    0.,
                ),
            );
            if i == 7 {
                // The brace touches both arms along its outer corners. Seat both
                // pivots inside those overlaps to retain contact through the stroke.
                let a = v(0., 75.733, 26.338);
                let b = v(0., 115.869, 42.94);
                return link(a, b, mast.apply(a), jib.apply(b));
            }
            if i == 8 {
                return jib;
            }
            if i == 9 {
                let a = v(0., 80., -30.);
                let b = v(0., 122., 5.);
                return link(a, b, base.apply(a), jib.apply(b));
            }
            let swing_arm = jib.bend(
                v(0., 137., 68.),
                turn(
                    0.12 * f.wind - 0.52 * cast - 0.22 * f.drift,
                    0.,
                    0.11 * swing,
                ),
            );
            if i == 10 {
                return swing_arm;
            }
            let a = v(0., 110., 86.);
            let b = v(0., 92., 86.);
            let low = swing_arm.apply(b) + v(swing * 7., -5. * cast + 2. * pull, 5. * cast);
            if i == 11 {
                return link(a, b, swing_arm.apply(a), low);
            }
            pivot(b, turn(0.22 * swing - 0.33 * cast, swing, 0.07 * f.drift)).offset(low - b)
        }
    }
}

// 14 Lattice. Two shutters close one beat apart behind the centre blade.
// The two moving straps trace the full path of a weighted shuttle.
fn lattice(i: usize, f: Frame) -> Joint {
    let snap = f.action(0.105, 0.4);
    let wake = f.action(0.25, 0.55);
    let swing = (f.time * 2.75).sin() * f.idle;
    let base = pivot(
        v(0., 90., -6.),
        turn(
            0.09 * f.walk - 0.16 * f.hit + 0.28 * f.death,
            0.16 * f.drift + 0.25 * snap,
            0.04 * swing,
        ),
    );
    match i {
        0 => base,
        1 | 2 => {
            let s = if i == 1 { -1. } else { 1. };
            let close = ramp((f.wind - if s < 0. { 0.02 } else { 0.25 }) / 0.70);
            base.bend(
                v(25. * s, 69., -28.),
                turn(
                    0.,
                    s * 0.13 * snap,
                    s * (0.39 * close - 0.26 * snap - 0.1 * wake - 0.57 * f.death) + 0.06 * swing,
                ),
            )
        }
        3 => base.bend(
            v(0., 69., 0.),
            turn(
                0.15 * f.wind - 0.23 * snap - 0.41 * f.death,
                0.10 * swing,
                0.04 * f.drift,
            ),
        ),
        _ => {
            // The top hinge centres are 62 cm apart, the shuttle eyes 40.
            // Close the four-bar linkage in the plane of the hanging wires.
            let theta = (0.31 * swing + 0.21 * f.wind - 0.40 * snap).clamp(-0.58, 0.58);
            let beta = theta - (1.55 * theta.sin()).asin();
            let (s, c) = beta.sin_cos();
            let radius =
                (41. * 41. + 11. * 11. - (20. * c - 31.).powi(2) - (20. * s).powi(2)).sqrt();
            let delta = v(radius * theta.sin(), 41. - radius * theta.cos(), 0.);
            let shuttle = base
                .bend(v(0., 24., 0.), Quat::from_rotation_z(beta))
                .offset(base.q * delta);
            if i == 6 {
                return shuttle;
            }
            let s = if i == 4 { -1. } else { 1. };
            let a = v(31. * s, 65., -3.);
            let b = v(20. * s, 24., 0.);
            link(a, b, base.apply(a), shuttle.apply(b))
        }
    }
}

// 15 Magpie. Spring compression begins on the ground, followed by a
// short unsupported hop. Both arms share the axle of the throwing basket.
fn magpie(i: usize, f: Frame) -> Joint {
    let toss = f.action(0.096, 0.37);
    let shake = f.action(0.247, 0.47);
    let airborne = f.phase.sin().max(0.).powi(2) * f.walk;
    let jump = 16. * airborne;
    let cock = 0.09 * (f.time * 4.6).sin() * f.idle;
    let body = pivot(
        v(0., 81., 4.),
        turn(
            0.10 * f.walk - 0.15 * f.wind + 0.26 * toss - 0.18 * f.hit + 0.14 * f.death,
            0.13 * f.drift + 0.09 * shake,
            0.06 * f.drift,
        ),
    )
    .offset(v(
        0.,
        jump + 6. * airborne - 6. * (-f.drift).max(0.) - 7. * f.wind + 2. * toss - 15. * f.death,
        0.,
    ));
    match i {
        0 => body,
        1..=3 => {
            let a = v(0., 78., 1.);
            let b = v(0., 47., -21.);
            let c = v(0., 8., 4.);
            let toe = c + v(0., jump, -9. * f.walk * f.phase.cos());
            leg(i - 1, [a, b, c], body.apply(a), toe)
        }
        4 | 5 => {
            let s = if i == 4 { -1. } else { 1. };
            body.bend(
                v(s * 7., 85., -28.),
                turn(
                    0.19 * f.drift + 0.18 * f.wind - 0.21 * toss - 0.24 * f.death,
                    -s * (0.13 * airborne + 0.25 * f.wind + 0.06 * shake),
                    0.,
                ),
            )
        }
        6 | 7 => {
            let s = if i == 6 { -1. } else { 1. };
            let flap = 0.45 * airborne + 0.39 * f.wind - 0.23 * toss;
            body.bend(
                v(s * 16., 91., 5.),
                turn(
                    0.12 * f.drift + 0.12 * shake,
                    s * (flap + 0.18 * f.death),
                    s * (flap + cock),
                ),
            )
        }
        8 => body.bend(
            v(0., 103., 16.),
            turn(
                0.17 * f.wind - 0.27 * toss + 0.29 * f.death,
                cock - 0.13 * f.drift,
                cock,
            ),
        ),
        _ => {
            let arms = body.bend(
                v(0., 80., 6.),
                turn(
                    0.11 * f.drift + 0.14 * f.wind - 0.37 * toss + 0.31 * f.death,
                    0.,
                    0.,
                ),
            );
            if i == 9 {
                return arms;
            }
            arms.bend(
                v(0., 75., 56.),
                turn(
                    0.72 * f.wind - 0.38 * toss + 0.16 * shake + 0.31 * f.death,
                    0.,
                    0.,
                ),
            )
        }
    }
}

// 16 Turntable. The drive follows the tread independently. A brass
// stack lifts on the firing side before its own barrel recoils.
fn turntable(i: usize, f: Frame) -> Joint {
    let push = f.action(0.086, 0.38);
    let salvo = f.action(0.25, 0.55);
    let hunt = 0.17 * (f.time * 1.41).sin() * f.idle * (1. - f.wind);
    if i == 0 {
        return pivot(Vec3::ZERO, Quat::from_rotation_y(-f.phase));
    }
    if i <= 2 {
        let side = if i == 1 { -1. } else { 1. };
        return pivot(
            v(34. * side, 29., 34.),
            turn(
                -0.095 * f.wind,
                side * (0.22 * f.wind + 0.05 * push + 0.34 * f.death),
                0.,
            ),
        );
    }
    let body = pivot(
        v(0., 57., 0.),
        Quat::from_rotation_y(hunt + 0.16 * f.drift - 0.11 * push + 0.14 * salvo + 0.45 * f.death),
    )
    .offset(v(0., -7. * f.death, -2.8 * f.hit));
    if i == 3 {
        return body;
    }
    if i == 4 {
        return body.bend(
            v(0., 86., -85.),
            Quat::from_rotation_z(f.phase * 2. + 1.47 * f.wind + 0.93 * push),
        );
    }
    let port = i < 7;
    let fire = if port { push } else { salvo };
    if i.is_multiple_of(2) {
        let vent = if port {
            f.wind
        } else {
            0.08 * f.wind + 0.92 * push
        };
        return body.offset(Vec3::Y * (7. * vent - 4. * fire - 9. * f.death));
    }
    let side = if port { -1. } else { 1. };
    let aim = turn(
        -0.08 * f.wind - 0.087 * fire + 0.11 * f.death,
        -0.05 * side * f.wind,
        0.,
    );
    let barrel = body.bend(v(60. * side, 93. + 14. * side, 0.), aim);
    barrel.offset(barrel.q * Vec3::Z * (-21. * fire + 4. * f.wind))
}
