//! Sculta workbench packets. Read once at startup. All moving groups share
//! the trigger clock with collision and audio, including during wheel slowdown.
use super::{geo::*, *};
use std::sync::LazyLock;
const PACKETS: [&[u8]; 7] = [
    include_bytes!("models/works/grapnel.jnf"),
    include_bytes!("models/works/riveter.jnf"),
    include_bytes!("models/works/furnace.jnf"),
    include_bytes!("models/works/dynamo.jnf"),
    include_bytes!("models/works/sawbill.jnf"),
    include_bytes!("models/works/trestle.jnf"),
    include_bytes!("models/works/bellows.jnf"),
];
struct Packet(&'static [u8]);
impl Packet {
    fn take(&mut self, n: usize) -> &'static [u8] {
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head
    }
    fn byte(&mut self) -> usize {
        self.take(1)[0] as usize
    }
    fn count(&mut self) -> usize {
        u16::from_le_bytes(self.take(2).try_into().unwrap()) as usize
    }
    fn scalar(&mut self) -> f32 {
        f32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn point(&mut self) -> Vec3 {
        Vec3::new(self.scalar(), self.scalar(), self.scalar())
    }
}
pub(super) struct Group {
    pub slot: usize,
    pub name: &'static str,
    verts: Vec<Vec3>,
    faces: Vec<(Ink, [usize; 3])>,
    keys: Vec<Transform>,
}
pub(super) static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    let mut groups = Vec::new();
    for (index, data) in PACKETS.iter().enumerate() {
        let mut p = Packet(data);
        assert_eq!(p.take(4), b"JNF1");
        let slot = p.byte();
        assert_eq!(slot, index + 1);
        let count = p.byte();
        assert_eq!(p.count(), if slot == 1 { 2 } else { 1 });
        assert_eq!(p.point(), rack::TIPS[slot]);
        for _ in 0..count {
            let nv = p.count();
            let nf = p.count();
            let frames = p.byte();
            assert!(matches!(frames, 1 | 121));
            let size = p.byte();
            let name = std::str::from_utf8(p.take(size)).unwrap();
            let verts = (0..nv).map(|_| p.point()).collect();
            let faces = (0..nf)
                .map(|_| (p.byte(), [p.count(), p.count(), p.count()]))
                .collect();
            let keys = (0..frames)
                .map(|_| {
                    let q =
                        Quat::from_xyzw(p.scalar(), p.scalar(), p.scalar(), p.scalar()).normalize();
                    Transform::from_translation(p.point()).with_rotation(q)
                })
                .collect();
            groups.push(Group {
                slot,
                name,
                verts,
                faces,
                keys,
            });
        }
        assert!(p.0.is_empty());
    }
    groups
});
impl Group {
    pub fn shape(&self) -> Geo {
        let mut m = Geo::default();
        for (ink, face) in &self.faces {
            m.face(&face.map(|i| self.verts[i]), *ink);
        }
        m
    }
    pub fn sample(&self, age: f32) -> Transform {
        let t = (age * 200.).clamp(0., (self.keys.len() - 1) as f32);
        let a = self.keys[t.floor() as usize];
        let b = self.keys[t.ceil() as usize];
        Transform::from_translation(a.translation.lerp(b.translation, t.fract()))
            .with_rotation(a.rotation.slerp(b.rotation, t.fract()))
    }
}

fn press(age: f32, start: f32, full: f32, release: f32, end: f32) -> f32 {
    ease((age - start) / (full - start)) * tail((age - release).max(0.), end - release)
}
/// Separate mechanical actions, wrist recoil and recovery. No change to the eye,
/// aim vector or physical muzzle. Each weapon settles within its own refire period.
pub(super) fn present(f: &Fight, opt: &Options, wp: &mut rig::WeaponPose) {
    if opt.calm || !opt.prefs.kick {
        return;
    }
    let slot = f.weapon_slot();
    let t = f.mechanism_age();
    let arc = |a, b, c, d| press(t, a, b, c, d);
    let primary = wp.kick;
    let (shift, angles) = match slot {
        0 => {
            let recock = arc(0.028, 0.058, 0.074, 0.131);
            (
                Vec3::new(-0.005 * primary, 0.003 * recock, 0.006 * recock),
                Vec3::new(
                    -0.032 * recock,
                    -0.016 * primary,
                    0.065 * primary - 0.045 * recock,
                ),
            )
        }
        1 => {
            // Keep the breech shut after firing. It hinges on R. A straight
            // kick and a shorter counter-motion pull the stock back on target.
            let lift = arc(0.0, 0.045, 0.066, 0.21);
            let settle = arc(0.087, 0.194, 0.211, 0.35);
            (
                Vec3::new(
                    -0.014 * lift + 0.005 * settle,
                    0.022 * lift - 0.010 * settle,
                    0.040 * primary - 0.014 * settle,
                ),
                Vec3::new(
                    0.14 * lift - 0.055 * settle,
                    0.052 * lift - 0.017 * settle,
                    -0.17 * lift + 0.073 * settle,
                ),
            )
        }
        2 => {
            let driven = arc(0.012, 0.039, 0.043, 0.074);
            let latch = arc(0.063, 0.082, 0.091, 0.13);
            let bias = if f.serial.is_multiple_of(2) { 1. } else { -1. };
            (
                Vec3::new(
                    0.003 * driven * bias,
                    -0.004 * driven,
                    0.006 * driven - 0.01 * latch,
                ),
                Vec3::new(
                    -0.094 * primary + 0.018 * latch,
                    0.012 * bias * driven,
                    0.037 * bias * latch,
                ),
            )
        }
        3 => {
            let buck = arc(0., 0.043, 0.064, 0.263);
            let lock = arc(0.085, 0.196, 0.285, 0.505);
            let clamp = arc(0.32, 0.429, 0.456, 0.602);
            (
                Vec3::new(
                    -0.018 * buck,
                    0.011 * buck - 0.018 * lock,
                    0.052 * buck - 0.017 * clamp,
                ),
                Vec3::new(
                    0.146 * buck - 0.081 * lock + 0.04 * clamp,
                    0.025 * buck,
                    0.31 * lock - 0.128 * clamp,
                ),
            )
        }
        4 => {
            let open = arc(0., 0.063, 0.095, 0.238);
            let bleed = arc(0.105, 0.181, 0.21, 0.41);
            (
                Vec3::new(-0.016 * open, 0.015 * bleed, -0.017 * open + 0.024 * bleed),
                Vec3::new(
                    -0.111 * primary + 0.052 * bleed,
                    0.066 * open,
                    -0.223 * open + 0.125 * bleed,
                ),
            )
        }
        5 => {
            let cut = arc(0., 0.038, 0.053, 0.169);
            let swing = arc(0.041, 0.13, 0.17, 0.375);
            (
                Vec3::new(
                    0.017 * cut - 0.026 * swing,
                    0.012 * cut,
                    -0.032 * cut + 0.02 * swing,
                ),
                Vec3::new(
                    -0.094 * primary,
                    -0.109 * cut + 0.082 * swing,
                    0.368 * cut - 0.169 * swing,
                ),
            )
        }
        6 => {
            let punch = arc(0., 0.028, 0.067, 0.281);
            let vent = arc(0.081, tool::BOLT_OPEN, 0.265, 0.52);
            let close = arc(0.327, tool::BOLT_LOCK, 0.486, tool::BOLT_READY);
            (
                Vec3::new(
                    -0.023 * vent,
                    0.014 * vent - 0.006 * close,
                    0.067 * punch - 0.016 * close,
                ),
                Vec3::new(
                    -0.065 * primary + 0.09 * punch - 0.054 * close,
                    0.06 * vent,
                    -0.314 * vent + 0.096 * close,
                ),
            )
        }
        _ => {
            let push = arc(0., 0.067, 0.084, 0.22);
            let fill = arc(0.086, 0.189, 0.239, 0.505);
            let stop = arc(0.212, 0.3, 0.322, 0.419);
            (
                Vec3::new(
                    -0.012 * fill,
                    -0.024 * push + 0.018 * fill,
                    0.055 * push - 0.026 * fill + 0.018 * stop,
                ),
                Vec3::new(
                    0.098 * push - 0.086 * fill + 0.044 * stop,
                    -0.063 * push,
                    0.173 * fill,
                ),
            )
        }
    };
    wp.transform.translation += shift;
    wp.transform.rotation *= Quat::from_euler(EulerRot::XYZ, angles.x, angles.y, angles.z);
}
/// The spent hulls and the next pair move on different tracks. Both start
/// on the same seat and travel along the fork axis until the rim is clear.
pub(super) fn cartridge(spent: bool) -> Geo {
    let mut m = Geo::default();
    m.wheel(
        [0., 0., -28.42],
        13.36,
        if spent { 11. } else { 0. },
        41.12,
        10,
        if spent { WINE } else { LIVERY },
    );
    m.wheel([0., 0., -3.94], 13.46, 0., 7.92, 10, BRONZE);
    m.wheel([0., 0., 1.05], 16.62, 0., 2.1, 10, HONEY);
    m.wheel(
        [0., 0., 2.14],
        4.,
        0.,
        0.09,
        8,
        if spent { BLACK } else { BONE },
    );
    m
}
fn seat(side: f32, t: f32) -> Transform {
    let part = GROUPS
        .iter()
        .find(|g| g.slot == 1 && g.name == "extractor")
        .unwrap();
    part.sample(t)
        .mul_transform(Transform::from_xyz(23. * side, 3., -25.))
}
// The right chamber stays loaded after a single discharge. Keep its live
// shell on the extractor while only the empty side meets the loading ram.
pub(super) fn chamber(
    s: &supply::Supply,
    side: f32,
    spent: bool,
    t: f32,
    gun: Transform,
) -> Option<Transform> {
    let index = u8::from(side < 0.);
    // A pickup changes the usable ammo immediately. During a moving
    // stroke only the untouched barrel keeps its live round on the fork.
    let feeding = t > 0. && s.feeding & (1 << index) != 0;
    if index < s.mag[1] && !feeding {
        return (!spent).then(|| seat(side, t));
    }
    if t < 0.225 {
        return spent.then(|| seat(side, t));
    }
    if !spent && index >= s.mag[1] + s.refill(1) {
        return None;
    }
    shell(side, spent, t, gun)
}
fn shell(side: f32, spent: bool, t: f32, gun: Transform) -> Option<Transform> {
    if spent {
        let age = t - 0.225;
        if !(0.0..0.242).contains(&age) {
            return None;
        }
        let mut p = seat(side, 0.225);
        let clear = (age - 0.036).max(0.);
        p.translation += p.rotation * Vec3::Z * (2190. * age);
        p.translation += Vec3::new(
            side * 846. * clear,
            -6350. * clear * clear,
            366. * clear * clear,
        );
        p.rotation *=
            Quat::from_euler(EulerRot::XYZ, 17. * clear, side * 27. * clear, -11. * clear);
        Some(p)
    } else {
        if (0.225..0.348).contains(&t) {
            return Some(loader(t, gun).mul_transform(Transform::from_xyz(23. * side, 0., 0.)));
        }
        Some(seat(side, t))
    }
}

/// Two magnetic cups on a shared ram. Sweep in from the left, index before
/// the shells enter, then back clear of the joint before the action closes.
pub(super) fn feeder() -> Geo {
    let mut m = Geo::default();
    for x in [-23., 23.] {
        m.wheel([x, 0., 5.4], 15.7, 6., 6.4, 10, DECK);
        m.wheel([x, 0., 9.2], 14.8, 4., 3., 10, BRONZE);
        m.wheel([x, 0., 12.4], 7.9, 0., 7.5, 8, BLACK);
    }
    m.slab([0., 0., 19.], [78., 23., 13.], 4., SHADE);
    m.slab([-22., 0., 27.], [81., 16., 12.], 3., WINE);
    m.mount(palm(), Vec3::ZERO, Quat::IDENTITY, 1.);
    m
}
pub(super) fn palm() -> Geo {
    let mut m = Geo::default();
    // Three knuckles grip the loader. The wrist pin is the end of the forearm.
    m.slab([-61., -3., 26.], [50., 33., 29.], 6., DUSK);
    m.bar([-76., -9., 31.], [-49., 6., 31.], 24., 22., SHADE);
    for (n, x) in [-66., -54., -42.].into_iter().enumerate() {
        let y = 5. - (n as f32 - 1.).abs() * 2.;
        m.slab([x, y, 35.], [10., 29., 17.], 3., DECK);
        m.slab([x, y + 5., 44.], [9., 13., 5.], 1.7, WINE);
        m.slab([x, y + 10., 47.], [8., 4., 2.], 1., LIVERY);
        m.slab([x, y + 15., 29.], [10., 9., 18.], 2., SHADE);
    }
    m.bar([-72., -12., 34.], [-44., -15., 34.], 10., 14., DECK);
    m.wheel([-82., -9., 29.], 18., 0., 27., 8, BLACK);
    m.wheel([-82., -9., 43.], 14., 6., 5., 8, BRONZE);
    m.wheel([-82., -9., 44.], 6.1, 0., 6., 8, HONEY);
    m
}
pub(super) fn loader(t: f32, gun: Transform) -> Transform {
    let mut mount = seat(0., t.clamp(0.225, 0.372));
    let out = t > 0.348;
    let slide = if out {
        ease((t - 0.348) / 0.046)
    } else {
        tail(t - 0.288, 0.060)
    };
    let bank = if out {
        ease((t - 0.364) / 0.109)
    } else {
        tail(t - 0.225, 0.068)
    };
    mount.translation += mount.rotation * Vec3::Z * (slide * 104.);
    // Travel from below the eye in camera space. The end of the stroke
    // returns to the extractor's own axes, even while dashing or turning.
    let low = Vec3::new(-0.233, -0.305, -0.308);
    let aligned = gun.transform_point(mount.translation);
    let arc = aligned.lerp(low, bank) + Vec3::new(-0.063, 0.013, 0.009) * (4. * bank * (1. - bank));
    mount.translation = gun.rotation.inverse() * (arc - gun.translation) / gun.scale;
    mount.rotation *= Quat::from_euler(EulerRot::XYZ, -0.24 * bank, -0.12 * bank, 0.52 * bank);
    mount
}

/// Two rigid castings. Lengths and pivot locations are in the same mm units
/// as the models. The sleeve and the thumb meet at the wrist bearing.
const FORE: f32 = 265.;
const UPPER: f32 = 280.;
const PIN: Vec3 = Vec3::new(-82., -9., 29.);
pub(super) fn arm_mesh(upper: bool) -> Geo {
    let mut m = Geo::default();
    if upper {
        m.wheel([0., 0., 140.], 36., 0., 274., 8, DUSK);
        m.wheel([0., 0., 24.], 37., 0., 27., 8, SHADE);
        m.wheel([0., 0., 45.], 37., 0., 7., 8, BRONZE);
        return m;
    }
    m.wheel([0., 0., 132.], 23., 0., 259., 8, BLACK);
    m.wheel([0., 0., 34.], 25., 0., 34., 8, SHADE);
    m.wheel([0., 0., 56.], 27., 0., 10., 8, BRONZE);
    m.wheel([0., 0., 67.], 26., 0., 9., 8, DUSK);
    m.wheel([0., 0., 147.], 32., 0., 150., 8, DECK);
    m.wheel([0., 0., 221.], 36., 0., 22., 8, SHADE);
    m.wheel([0., 0., 203.], 34., 0., 11., 8, WINE);
    // Three fluted faces and a short raised spine, like the folding shield.
    for i in -1..=1 {
        let mut plate = Geo::default();
        plate.slab([0., 30., 136.], [21., 6., 119.], 2., DUSK);
        plate.slab(
            [0., 33., 119.],
            [11., 3., 79.],
            1.,
            if i == 0 { LIVERY } else { SHADE },
        );
        plate.slab([0., 34., 89.], [11., 3., 9.], 1., BRONZE);
        m.mount(
            plate,
            Vec3::ZERO,
            Quat::from_rotation_z(i as f32 * std::f32::consts::FRAC_PI_4),
            1.,
        );
    }
    m.wheel([0., 0., 259.], 31., 0., 32., 8, BLACK);
    m
}
/// Solve in metres before moving both links into the same first-person
/// projection as the gun. Never stretch a link to chase a moving socket.
pub(super) fn arm(t: f32, gun: Transform) -> [Transform; 2] {
    arm_at(loader(t, gun), gun)
}
pub(super) fn wrist_pin(hand: Transform, gun: Transform) -> Vec3 {
    gun.transform_point(hand.transform_point(PIN))
}
pub(super) fn arm_at(hand: Transform, gun: Transform) -> [Transform; 2] {
    let a = wrist_pin(hand, gun);
    let b = Vec3::new(-0.165, -0.241, -0.128);
    let d = b - a;
    let axis = d.normalize_or(Vec3::NEG_Y);
    let pole = Vec3::new(-0.46, -1., -0.18);
    let side = (pole - axis * axis.dot(pole)).normalize_or(axis.any_orthonormal_vector());
    let length = d.length().clamp(0.016, 0.545);
    let along = (length * length + (FORE * FORE - UPPER * UPPER) * 1e-6) / (2. * length);
    let elbow = a + axis * along + side * ((FORE * 0.001).powi(2) - along * along).max(0.).sqrt();
    let link = |p: Vec3, q: Vec3| {
        let z = (q - p).normalize_or(Vec3::Z);
        let x = Vec3::Z.cross(z).normalize_or(Vec3::X);
        let y = z.cross(x);
        Transform::from_translation(p * 0.18)
            .with_rotation(Quat::from_mat3(&bevy::math::Mat3::from_cols(x, y, z)))
            .with_scale(Vec3::splat(0.00018))
    };
    [link(a, elbow), link(elbow, b)]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mid_stroke_top_up_keeps_each_spent_case_then_feeds_its_replacement() {
        for both in [false, true] {
            let (map, mut f) = episode::level("nightfall", 0.).unwrap();
            let eye = Vec3::new(50., 50., 1.6);
            f.burst = true;
            f.rack.mounted = 1;
            f.supply.mag[1] = u8::from(!both);
            f.choir.spent = if both { 3 } else { 2 };
            f.supply.reload = true;
            f.supplies(&map, eye);
            f.supply.crates[0] = Some(eye.with_z(0.));
            for _ in 0..supply::LOAD[1] {
                f.supplies(&map, eye);
                f.eject(&map, eye, Vec3::X, Vec2::ZERO);
                assert_eq!(f.supply.mag[1], 2);
                let t = reload::Stroke::current(&f, &Options::default()).map_or(0., |s| s.fork());
                for side in [1., -1.] {
                    let gun = Transform::IDENTITY;
                    let moves = both || side < 0.;
                    let spent = moves && t > 0. && t < 0.225;
                    assert_eq!(f.choir.seated(side), spent);
                    if spent {
                        assert_eq!(chamber(&f.supply, side, true, t, gun), Some(seat(side, t)));
                    }
                    let live = if spent {
                        None
                    } else if moves {
                        shell(side, false, t, gun)
                    } else {
                        Some(seat(side, t))
                    };
                    assert_eq!(chamber(&f.supply, side, false, t, gun), live);
                    // Idle and Calm never draw the open action.
                    assert_eq!(
                        chamber(&f.supply, side, false, 0., gun),
                        Some(seat(side, 0.))
                    );
                }
            }
        }
    }
    #[test]
    fn grapnel_keeps_live_shells_and_only_feeds_the_ones_we_have() {
        let gun = Transform::IDENTITY;
        for (loaded, reserve, limited, add) in [
            (0, 2, true, 2),
            (1, 1, true, 1),
            (0, 1, true, 1),
            (1, 0, false, 1),
            (0, 0, false, 2),
            (3, 2, true, 0),
        ] {
            let mut s = supply::Supply::default();
            s.mag[1] = loaded;
            s.reserve[1] = reserve;
            s.limited = limited;
            assert_eq!(s.refill(1), add);
            let count = |spent, t| {
                [-1., 1.]
                    .into_iter()
                    .filter(|&side| chamber(&s, side, spent, t, gun).is_some())
                    .count() as u8
            };
            assert_eq!(count(true, 0.19), 2u8.saturating_sub(loaded));
            assert_eq!(count(false, 0.19), loaded.min(2));
            assert_eq!(count(true, 0.30), 2u8.saturating_sub(loaded));
            assert_eq!(count(false, 0.30), loaded.min(2) + add);
            assert_eq!(count(false, 0.43), loaded.min(2) + add);
            if loaded == 1 {
                for t in [0.19, 0.26, 0.32, 0.348, 0.40] {
                    assert_eq!(chamber(&s, 1., false, t, gun), Some(seat(1., t)));
                    assert!(chamber(&s, 1., true, t, gun).is_none());
                }
            }
        }
    }
    #[test]
    fn loader_locks_at_both_rims_and_arm_lengths_do_not_stretch() {
        for geo in [
            feeder(),
            arm_mesh(true),
            arm_mesh(false),
            cartridge(true),
            cartridge(false),
        ] {
            geo.verify();
        }
        let mut f = Fight {
            burst: true,
            fired_kiln: true,
            age: 3.,
            ..default()
        };
        f.rack.mounted = 1;
        f.rack.fired = 1;
        for i in 201..=473 {
            let t = i as f32 * 0.001;
            f.fire_age = t;
            let gun = rig::display_pose(&f, &Options::default(), Vec2::X).transform;
            let links = arm(t, gun);
            let fore = links[0];
            let upper = links[1];
            let latch = gun.transform_point(loader(t, gun).transform_point(PIN)) * 0.18;
            assert!(fore.translation.distance(latch) < 1e-6);
            let elbow = fore.transform_point(Vec3::Z * FORE);
            assert!(elbow.distance(upper.translation) < 1e-5, "{i} {elbow:?}");
            let shoulder = upper.transform_point(Vec3::Z * UPPER);
            assert!(
                shoulder.distance(Vec3::new(-0.165, -0.241, -0.128) * 0.18) < 1e-5,
                "{i} {shoulder:?}"
            );
            assert!(
                elbow.z < -0.012 && latch.z < -0.012,
                "{i} {elbow:?} {latch:?}"
            );
            for side in [-1., 1.] {
                let fresh = shell(side, false, t, gun).unwrap();
                if (225..348).contains(&i) {
                    let feeder = loader(t, gun);
                    assert!(
                        fresh
                            .translation
                            .distance(feeder.transform_point(Vec3::X * 23. * side))
                            < 0.001
                    );
                    assert!(fresh.rotation.dot(feeder.rotation).abs() > 0.99999);
                }
                if i == 348 {
                    let cup = loader(t, gun).transform_point(Vec3::X * 23. * side);
                    assert!(fresh.translation.distance(cup) < 0.001);
                }
                assert_eq!(
                    shell(side, true, t, gun).is_some(),
                    (0.225..0.467).contains(&t)
                );
            }
        }
    }
}
