//! The left gauntlet is mounted to the same near-space camera as the gun.
//! Seven stamped leaves share an axle, each with a separate stop and spring.
//! Local coordinates in millimetres. Nothing here changes the player or aim.
use super::{geo::*, *};

const FINS: [(f32, f32); 7] = [
    (19., 85.),
    (38., 106.),
    (59., 124.),
    (80., 134.),
    (101., 141.),
    (124., 137.),
    (148., 116.),
];
pub(super) const N: usize = FINS.len();

pub(super) fn gauntlet() -> Geo {
    let mut g = Geo::default();
    // Sleeve, two sliding cuffs, red ceramic plate, exposed piston and cable.
    g.plate(
        &[[-177., -180.], [-126., -208.], [14., -30.], [-34., 8.]],
        -11.,
        40.,
        BLACK,
    );
    g.bar([-145., -176., 10.], [-22., -18., 10.], 42., 8., SHADE);
    for i in 0..4 {
        let w = i as f32;
        let x = -109. + w * 20.;
        let y = -131. + w * 24.;
        g.bar(
            [x - 27., y + 17., 17.],
            [x + 23., y - 23., 17.],
            15.,
            6.,
            BLACK,
        );
        g.bar(
            [x - 26., y + 19., 21.],
            [x + 11., y - 11., 21.],
            3.,
            1.,
            EDGE,
        );
    }
    g.bar([-87., -50., 2.], [-23., 7., 2.], 15., 10., BLACK);
    g.bar([-85., -48., 8.], [-22., 8., 8.], 6., 3., LIGHT);
    g.bar([-62., -28., 12.], [-19., 11., 12.], 3., 2., BONE);
    g.plate(
        &[
            [-85., -55.],
            [-45., -105.],
            [31., -19.],
            [10., 21.],
            [-40., 12.],
        ],
        12.,
        12.,
        BLACK,
    );
    g.plate(
        &[
            [-75., -51.],
            [-46., -90.],
            [14., -20.],
            [-11., 4.],
            [-42., -1.],
        ],
        20.,
        3.,
        LIVERY,
    );
    g.poly(
        &[[-74., -51.], [-64., -63.], [-19., -21.], [-43., -4.]],
        22.,
        SUN,
    );
    g.bar([-56., -74., 24.], [-24., -35., 24.], 4., 2., MOON);
    for i in 0..3 {
        let x = -60. + i as f32 * 9.;
        g.bar([x, x + 16., 23.], [x + 13., x - 2., 23.], 4., 1.4, BLACK);
    }
    // A brass split pin and a single engraved Heron Line mark face the player.
    for (z, r, bore, c) in [
        (0., 32., 0., BLACK),
        (30., 29., 0., BLACK),
        (32., 25., 20., EDGE),
        (34., 21., 17., MOON),
        (36., 16., 0., DUSK),
    ] {
        g.wheel([0., 0., z], r, bore, 2., 12, c);
    }
    g.mount(
        metal::badge(BONE),
        Vec3::new(0., -1., 38.),
        Quat::IDENTITY,
        16.,
    );
    for side in [-1., 1.] {
        g.wheel([side * 25., 0., 35.], 2.65, 0., 1.5, 6, BLACK);
        g.wheel([side * 25., 0., 36.], 1.3, 0., 1., 6, BONE);
    }
    g
}

pub(super) fn leaf(i: usize) -> Geo {
    let mut g = Geo::default();
    let len = FINS[i].1;
    g.plate(
        &[
            [5., -5.],
            [44., -10.],
            [len - 19., -8.],
            [len, 7.],
            [len - 30., 11.],
            [43., 9.],
            [5., 5.],
        ],
        0.,
        2.,
        BLACK,
    );
    g.poly(
        &[[23., 1.], [len - 12., 4.], [len - 30., 8.], [46., 6.]],
        1.25,
        BONE,
    );
    g.poly(
        &[[23., -2.], [len - 25., -5.], [len - 9., 2.], [35., 0.]],
        1.22,
        if i % 3 == 0 { LIVERY } else { DECK },
    );
    g.poly(
        &[
            [len - 37., -5.],
            [len - 23., -5.],
            [len - 15., -1.],
            [len - 29., -1.],
        ],
        1.34,
        SUN,
    );
    for j in 0..3 {
        let a = len - 45. - 6. * j as f32;
        g.poly(
            &[[a, 1.], [a + 2., 1.], [a - 4., 8.], [a - 6., 8.]],
            1.51,
            BLACK,
        );
    }
    g.bar([23., 4., 1.8], [36., 4., 1.8], 1.4, 0.5, SIGNAL);
    g
}

fn travel(f: &Fight) -> (f32, f32) {
    let open = f.guard.raised_at.map_or(1., |at| f.age - at);
    let impact = f.guard.contact.map_or(1., |(at, _)| f.age - at);
    (open, impact)
}

pub(super) fn wrist(f: &Fight, calm: bool) -> Option<Transform> {
    let (a, t) = travel(f);
    if calm || a >= 0.49 || f.ended() {
        return None;
    }
    // Anticipation, extension, recoil on contact, then a short push on release.
    let lift = ease(a / 0.063) * tail((a - 0.166).max(0.), 0.263);
    let snap = ease(t / 0.035) * tail((t - 0.035).max(0.), 0.083);
    let push = ease((t - 0.061) / 0.045) * tail((t - 0.112).max(0.), 0.126);
    let roll = -0.71 * (1. - lift) + 0.23 * snap - 0.17 * push;
    let pos = Vec3::new(
        -244. + 112. * lift - 16. * snap + 15. * push,
        -295. + 217. * lift - 9. * snap + 8. * push,
        -351. - 46. * lift + 33. * snap - 41. * push,
    );
    let pitch = 0.28 - 0.20 * lift - 0.17 * snap;
    let yaw = 0.31 - 0.21 * lift + 0.086 * push;
    Some(
        Transform::from_translation(pos * 0.00018)
            .with_scale(Vec3::splat(0.00018))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)),
    )
}

pub(super) fn spread(f: &Fight, i: usize) -> Transform {
    let (a, t) = travel(f);
    let offset = (i as f32 - 3.).abs() * 0.008;
    let open = ease((a - 0.006 - offset) / 0.058);
    let close = tail(a - 0.178 - offset, 0.155);
    let spring = ease((a - 0.039 - offset) / 0.045) * tail((a - 0.085 - offset).max(0.), 0.081);
    let shock = ease((t - offset) / 0.044) * tail((t - 0.047 - offset).max(0.), 0.082);
    let full = open * close + 0.098 * spring - 0.13 * shock;
    let angle = 75. + (FINS[i].0 - 75.) * (0.075 + 0.925 * full);
    // Keep the leaves on separate planes throughout the fold.
    Transform::from_translation(Vec3::new(0., 0., i as f32 * 3.35 - 8.))
        .with_rotation(Quat::from_rotation_z(angle.to_radians()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guard_is_articulated_then_clears_the_sight_without_moving_the_barrel() {
        gauntlet().verify();
        let mut f = Fight::default();
        assert!(wrist(&f, false).is_none());
        f.guard.raised_at = Some(0.);
        f.age = 0.109;
        let a = rig::weapon_pose(&f, false, Vec2::X).transform;
        let mut last = -1.;
        for i in 0..N {
            let shape = leaf(i);
            shape.verify();
            let at = spread(&f, i);
            let dir = (at.rotation * Vec3::X).xy().to_angle();
            assert!(dir > last);
            last = dir;
            let grip = wrist(&f, false).unwrap();
            for p in shape.pos {
                let v = grip.transform_point(at.transform_point(Vec3::from(p)));
                assert!(v.x < 0. && v.z < -0.012);
            }
        }
        assert!(wrist(&f, true).is_none());
        f.guard.raised_at = None;
        assert_eq!(rig::weapon_pose(&f, false, Vec2::X).transform, a);
        f.guard.raised_at = Some(0.);
        f.age = 0.5;
        assert!(wrist(&f, false).is_none());
    }
}
