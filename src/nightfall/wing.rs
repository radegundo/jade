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
    // The thumb lies on the inside of the left glove. A broad black cuff
    // separates its enamel back from the axle and its seven folding vanes.
    g.plate(
        &[
            [-29., -8.],
            [-44., 31.],
            [-38., 61.],
            [28., 67.],
            [45., 48.],
            [32., -9.],
        ],
        -27.,
        42.,
        BLACK,
    );
    g.slab([0., 40., -6.], [67., 30., 5.], 5., DECK);
    g.plate(
        &[
            [26., 25.],
            [48., 42.],
            [61., 46.],
            [63., 32.],
            [40., 3.],
            [28., 5.],
        ],
        -19.,
        26.,
        BLACK,
    );
    g.bar([45., 35., -5.], [58., 41., -5.], 3., 1.5, MOON);
    g.poly(
        &[
            [-34., 42.],
            [-30., 52.],
            [21., 53.],
            [29., 48.],
            [-12., 48.],
        ],
        -2.,
        LIVERY,
    );
    for x in [-22., -7., 8.] {
        g.bar([x, 35., -2.], [x + 5., 43., -2.], 3., 1., EDGE);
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

/// A hinged row of finger guards follows the heel of the hand. The tips
/// turn away from the player, with a shorter outside finger and exposed rims.
pub(super) fn knuckles() -> Geo {
    let mut g = Geo::default();
    for (x, h) in [(-30., 21.), (-10., 28.), (10., 31.), (30., 27.)] {
        g.slab([x, h * 0.5 - 2., 0.], [20., h + 10., 25.], 4., BLACK);
        g.slab([x, h * 0.5, 12.], [15., h, 3.], 3., SHADE);
        g.slab([x, h - 2., 14.], [13., 3., 1.], 1., MOON);
        g.slab([x, h - 4., -17.], [18., 19., 23.], 4., BLACK);
        g.slab([x, h - 6., -31.], [15., 14., 14.], 3., DUSK);
    }
    g
}
pub(super) fn clench(brace: f32) -> Transform {
    Transform::from_xyz(0., 56., -21.).with_rotation(Quat::from_rotation_x(-1.32 + 0.84 * brace))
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
    let Some(raised) = f.guard.raised_at else {
        return (1., 1.);
    };
    let open = f.age - raised;
    let Some((hit, _)) = f.guard.contact.filter(|(at, _)| *at >= raised) else {
        return (open, 1.);
    };
    // A bolt can be caught on the very tick the button goes down. The
    // held image must already show all seven vanes at their stops. Take
    // up the missing travel once, then let the springs run in real time.
    let impact = f.age - hit;
    (open.max(0.088 + impact), impact)
}

/// Catch the end of the dash low on the left. The arm yields to a real
/// counter as it rises. An uninterrupted stride needs less of a catch.
pub(super) fn recovery(f: &Fight, opt: &Options) -> f32 {
    if opt.calm || !opt.prefs.bob || f.ended() || f.dash_age >= 0.44 {
        return 0.;
    }
    let d = f.dash_age;
    let plant = ease((d - 0.024) / 0.123) * tail((d - 0.18).max(0.), 0.26);
    let settle = 0.1 * ease((d - 0.147) / 0.055) * tail((d - 0.202).max(0.), 0.07);
    let a = travel(f).0;
    let counter = ease(a / 0.063) * tail((a - 0.166).max(0.), 0.263);
    let brace = (plant - settle).max(0.) * (1. - 0.24 * f.run);
    brace.max(0.95 * f.slide.carry) * (1. - counter)
}
pub(super) fn wrist(f: &Fight, calm: bool, brace: f32) -> Option<Transform> {
    let (a, t) = travel(f);
    let finishing = t < 0.35 && f.stage() == Stage::Cleared;
    if calm || (a >= 0.49 && brace <= 0.) || (f.ended() && !finishing) {
        return None;
    }
    // Anticipation, extension, recoil on contact, then a short push on release.
    let lift = ease(a / 0.063) * tail((a - 0.166).max(0.), 0.263);
    let snap = ease(t / 0.035) * tail((t - 0.035).max(0.), 0.083);
    let push = ease((t - 0.061) / 0.045) * tail((t - 0.112).max(0.), 0.126);
    let roll = 0.28 * brace - 0.71 * (1. - lift) + 0.23 * snap - 0.17 * push;
    let pos = Vec3::new(
        -244. + 66. * brace + 112. * lift - 16. * snap + 15. * push,
        -295. + 163. * brace + 217. * lift - 9. * snap + 8. * push,
        -351. - 35. * brace - 46. * lift + 33. * snap - 41. * push,
    );
    let pitch = 0.28 - 0.5 * brace - 0.20 * lift - 0.17 * snap;
    let yaw = 0.31 - 0.36 * brace - 0.21 * lift + 0.086 * push;
    Some(
        Transform::from_translation(pos * 0.00018)
            .with_scale(Vec3::splat(0.00018))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)),
    )
}

pub(super) fn spread(f: &Fight, i: usize, brace: f32) -> Transform {
    let (a, t) = travel(f);
    let offset = (i as f32 - 3.).abs() * 0.008;
    let open = ease((a - 0.006 - offset) / 0.058);
    let close = tail(a - 0.178 - offset, 0.155);
    let spring = ease((a - 0.039 - offset) / 0.045) * tail((a - 0.085 - offset).max(0.), 0.081);
    let shock = ease((t - offset) / 0.044) * tail((t - 0.047 - offset).max(0.), 0.082);
    let full = open * close + 0.098 * spring - 0.13 * shock;
    let angle = 75. + (FINS[i].0 - 75.) * (0.075 + 0.925 * full);
    // Keep the leaves on separate planes throughout the fold.
    Transform::from_translation(Vec3::new(0., 0., i as f32 * 3.35 - 8.)).with_rotation(
        Quat::from_rotation_x(-1.07 * brace) * Quat::from_rotation_z(angle.to_radians()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dash_braces_below_the_sight_and_a_counter_can_interrupt_it() {
        let glove = knuckles();
        glove.verify();
        let palm = gauntlet();
        palm.verify();
        let leaves = (0..N).map(leaf).collect::<Vec<_>>();
        let mut opt = Options::default();
        let mut f = Fight {
            age: 1.,
            dash_age: 0.,
            ..default()
        };
        for pressed in [None, Some(0.055), Some(0.147), Some(0.24)] {
            let mut peak = 0f32;
            for tick in 0..100 {
                f.dash_age = tick as f32 * DT;
                f.age = 1. + f.dash_age;
                f.guard.raised_at = pressed.filter(|&t| t <= f.dash_age).map(|t| t + 1.);
                let brace = recovery(&f, &opt);
                peak = peak.max(brace);
                let Some(root) = wrist(&f, false, brace) else {
                    continue;
                };
                let clear = |p: Vec3| {
                    let v = root.transform_point(p);
                    assert!(v.x < 0. && v.z < -0.012, "tick {tick}: {v}");
                };
                for p in &palm.pos {
                    clear(Vec3::from_array(*p));
                }
                for p in &glove.pos {
                    clear(clench(brace).transform_point(Vec3::from_array(*p)));
                }
                for (i, leaf) in leaves.iter().enumerate() {
                    let hinge = spread(&f, i, brace);
                    for p in &leaf.pos {
                        clear(hinge.transform_point(Vec3::from_array(*p)));
                    }
                }
            }
            if pressed.is_none() {
                assert!(peak > 0.97);
            }
            assert!(wrist(&f, false, recovery(&f, &opt)).is_none());
        }
        f.guard.raised_at = None;
        f.dash_age = 0.145;
        opt.calm = true;
        assert_eq!(recovery(&f, &opt), 0.);
        opt.calm = false;
        opt.prefs.bob = false;
        assert_eq!(recovery(&f, &opt), 0.);
    }
    #[test]
    fn every_catch_opens_the_guard_before_the_freeze_and_keeps_the_aim_clear() {
        let bolt = Bolt {
            start: Vec3::X,
            pos: Vec3::X,
            dir: Vec3::NEG_X,
            passed: false,
        };
        let mut f = Fight::default();
        let vanes = (0..N).map(leaf).collect::<Vec<_>>();
        let mut opt = Options::default();
        f.guard.raised_at = Some(1.);
        for delay in 0..counter::OPEN {
            let at = 1. + f32::from(delay) * DT;
            f.guard.contact = Some((at, bolt));
            f.age = at;
            f.dash_age = 0.137;
            assert_eq!(recovery(&f, &opt), 0.);
            let anchor = wrist(&f, false, 0.).unwrap();
            assert!(anchor.translation.y > -0.015);
            let dir = |i| (spread(&f, i, 0.).rotation * Vec3::X).xy().to_angle();
            assert!(dir(N - 1) - dir(0) > 2.15);
            for tick in 0..55 {
                f.age = at + tick as f32 * DT;
                let Some(root) = wrist(&f, false, 0.) else {
                    continue;
                };
                for (i, vane) in vanes.iter().enumerate() {
                    let hinge = spread(&f, i, 0.);
                    for &p in &vane.pos {
                        let v = root.transform_point(hinge.transform_point(Vec3::from_array(p)));
                        assert!(v.x < 0. && v.z < -0.012, "{delay} {tick} {v}");
                    }
                }
            }
        }
        f.age = 2.;
        f.guard.raised_at = Some(2.);
        assert_eq!(travel(&f), (0., 1.));
        f.guard.contact = Some((2., bolt));
        f.hp = [0; 3];
        f.age += 0.103;
        assert!(wrist(&f, false, 0.).is_some());
        opt.calm = true;
        assert!(wrist(&f, opt.calm, 0.).is_none());
        f.hull = 0;
        assert!(wrist(&f, false, 0.).is_none());
        f.hull = 100;
        f.age += 0.27;
        assert!(wrist(&f, false, 0.).is_none());
        f.guard.interrupt();
        assert_eq!(travel(&f), (1., 1.));
    }
    #[test]
    fn guard_is_articulated_then_clears_the_sight_without_moving_the_barrel() {
        gauntlet().verify();
        let mut f = Fight::default();
        assert!(wrist(&f, false, 0.).is_none());
        f.guard.raised_at = Some(0.);
        f.age = 0.109;
        let a = rig::weapon_pose(&f, false, Vec2::X).transform;
        let mut last = -1.;
        for i in 0..N {
            let shape = leaf(i);
            shape.verify();
            let at = spread(&f, i, 0.);
            let dir = (at.rotation * Vec3::X).xy().to_angle();
            assert!(dir > last);
            last = dir;
            let grip = wrist(&f, false, 0.).unwrap();
            for p in shape.pos {
                let v = grip.transform_point(at.transform_point(Vec3::from(p)));
                assert!(v.x < 0. && v.z < -0.012);
            }
        }
        assert!(wrist(&f, true, 0.).is_none());
        f.guard.raised_at = None;
        assert_eq!(rig::weapon_pose(&f, false, Vec2::X).transform, a);
        f.guard.raised_at = Some(0.);
        f.age = 0.5;
        assert!(wrist(&f, false, 0.).is_none());
    }
}
