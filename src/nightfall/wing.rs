//! Heron Line folding shield. All four moving meshes use the original
//! near-camera rig. Measurements are millimetres. Nothing drives aim or hits.
use super::{geo::*, *};

pub(super) const N: usize = 2;
const RAKE: f32 = 0.07;

// Closed rings run from the back to the front of a forging. Left and right
// plates are mirror images, so walk the left rim in the opposite direction.
fn forge<const M: usize>(
    g: &mut Geo,
    rings: &[[Vec3; M]],
    bands: &[[Ink; M]],
    back: Ink,
    front: Ink,
) {
    let base = rings[0];
    let mirrored = (base[1].x - base[0].x) * (base[2].y - base[0].y)
        < (base[1].y - base[0].y) * (base[2].x - base[0].x);
    shell(g, rings, bands, back, front, mirrored);
}

fn shell<const M: usize>(
    g: &mut Geo,
    rings: &[[Vec3; M]],
    bands: &[[Ink; M]],
    back: Ink,
    front: Ink,
    mirrored: bool,
) {
    debug_assert_eq!(rings.len(), bands.len() + 1);
    let mut base = rings[0];
    if !mirrored {
        base.reverse();
    }
    g.face(&base, back);
    for (pair, band) in rings.windows(2).zip(bands) {
        for (i, &ink) in band.iter().enumerate() {
            let j = (i + 1) % M;
            let mut face = [pair[0][i], pair[0][j], pair[1][j], pair[1][i]];
            if mirrored {
                face.reverse();
            }
            g.face(&face, ink);
        }
    }
    let mut cap = *rings.last().unwrap();
    if mirrored {
        cap.reverse();
    }
    g.face(&cap, front);
}

// Each outline vertex has its own inner cut so the steel band keeps its
// weight around both the sharp keel and the long, nearly vertical sides.
fn plate(g: &mut Geo, profile: [[f32; 4]; 6], silver: [Ink; 6], z: f32) {
    let path = |cut: f32, depth: f32| {
        profile.map(|[x, y, a, b]| Vec3::new(x + (a - x) * cut, y + (b - y) * cut, z + depth))
    };
    forge(
        g,
        &[
            path(1., -12.),
            path(0., -7.),
            path(0., 6.),
            path(0.51, 11.),
            path(0.81, 11.),
            path(1., 7.),
        ],
        &[
            [MIST, DECK, SHADE, MIST, DECK, SHADE],
            [BLACK, DUSK, BLACK, DUSK, BLACK, DUSK],
            silver,
            [SHADE, DUSK, SHADE, SHADE, DUSK, SHADE],
            [BLACK; 6],
        ],
        DECK,
        WINE,
    );
}

fn stamp<const M: usize>(g: &mut Geo, path: [[f32; 2]; M], bottom: f32, top: f32, ink: Ink) {
    let ring = |z| path.map(|[x, y]| Vec3::new(x, y, z));
    let (reverse, face) = if top < 0. { (ink, BLACK) } else { (BLACK, ink) };
    forge(g, &[ring(bottom), ring(top)], &[[DUSK; M]], reverse, face);
}

pub(super) fn gauntlet() -> Geo {
    let mut g = Geo::default();
    plate(
        &mut g,
        [
            [0., -109., 0., -85.],
            [53., -68., 42., -55.],
            [42., 88., 32., 73.],
            [0., 106., 0., 85.],
            [-42., 88., -32., 73.],
            [-53., -68., -42., -55.],
        ],
        [MIST, DECK, EDGE, MOON, MIST, EDGE],
        0.,
    );
    // A dark spine takes the blow on the reverse. The lower rail continues
    // under the shield, keeping the folded plates clear of the forearm.
    stamp(
        &mut g,
        [
            [0., -91.],
            [25., -63.],
            [20., 60.],
            [0., 85.],
            [-20., 60.],
            [-25., -63.],
        ],
        -18.,
        -10.,
        SHADE,
    );
    // The core of the arm runs along +Y. Use transverse sections in X,Z.
    let tube = |x: f32, y: f32, z: f32, w: f32, d: f32| {
        [
            [-0.65, 1.],
            [0.67, 1.],
            [1., 0.14],
            [0.52, -1.],
            [-0.71, -1.],
            [-1., -0.05],
        ]
        .map(|[a, b]| Vec3::new(x + w * a, y - w * a * 0.20, z + d * b))
    };
    let rings = [
        tube(-161., -207., -34., 70., 44.),
        tube(-72., -117., -49., 42., 26.),
        tube(-66., -110., -49., 46., 28.),
        tube(-41., -82., -53., 37., 26.),
        tube(0., -12., -31., 27., 20.),
    ];
    shell(
        &mut g,
        &rings,
        &[
            [SHADE, BLACK, BLACK, SHADE, DUSK, MOON],
            [BLACK, DUSK, BLACK, DUSK, DUSK, BLACK],
            [WINE, BLACK, DUSK, WINE, BLACK, LIVERY],
            [BLACK, DUSK, BLACK, DUSK, BLACK, SHADE],
        ],
        BLACK,
        BLACK,
        false,
    );
    // Each wing turns on a raked through-pin. Its steel shoulders bridge
    // the joint when the panel folds away from the enamelled face.
    for sign in [-1., 1.] {
        let pin = |y: f32, r: f32| {
            [
                [-0.52, 1.],
                [0.52, 1.],
                [1., 0.],
                [0.52, -1.],
                [-0.52, -1.],
                [-1., 0.],
            ]
            .map(|[a, b]| Vec3::new(sign * (48. - y * RAKE.tan()) + a * r, y, -10. + b * r))
        };
        shell(
            &mut g,
            &[pin(-64., 9.), pin(-46., 9.), pin(54., 9.), pin(75., 9.)],
            &[
                [DUSK, DECK, MIST, EDGE, DECK, DUSK],
                [BLACK, DUSK, SHADE, DUSK, SHADE, BLACK],
                [DUSK, DECK, MIST, EDGE, DECK, DUSK],
            ],
            BLACK,
            MIST,
            false,
        );
    }
    g
}

/// The original centre carriage now carries the moon and a barred feather.
/// They are inlaid into the enamel, with their own cut sides and end caps.
pub(super) fn knuckles() -> Geo {
    let mut g = Geo::default();
    let moon = |r: f32, z: f32| {
        [
            [-0.42, -1.],
            [0.42, -1.],
            [1., -0.42],
            [1., 0.42],
            [0.42, 1.],
            [-0.42, 1.],
            [-1., 0.42],
            [-1., -0.42],
        ]
        .map(|[x, y]| Vec3::new(r * x, 52. + r * y, z))
    };
    forge(
        &mut g,
        &[moon(19., 5.), moon(19., 11.), moon(16., 15.)],
        &[
            [BLACK; 8],
            [DUSK, BLACK, SHADE, EDGE, MOON, EDGE, DUSK, BLACK],
        ],
        BLACK,
        SUN,
    );
    // One barred flight feather. The dark gap down the centre makes the
    // shaft readable even when the shield rocks away from the viewer.
    stamp(
        &mut g,
        [[-29., -7.], [-13., 11.], [22., 29.], [3., -1.]],
        5.,
        12.,
        BONE,
    );
    stamp(
        &mut g,
        [[-31., -27.], [-27., -14.], [-1., -8.], [-12., -26.]],
        5.,
        12.,
        BONE,
    );
    stamp(
        &mut g,
        [[-31., -44.], [-31., -34.], [-15., -32.], [-23., -43.]],
        5.,
        12.,
        MOON,
    );
    stamp(
        &mut g,
        [[3., -16.], [29., 25.], [29., 3.], [16., -12.]],
        5.,
        12.,
        MOON,
    );
    stamp(
        &mut g,
        [[-15., -44.], [0., -23.], [16., -18.], [2., -36.]],
        5.,
        12.,
        EDGE,
    );
    stamp(
        &mut g,
        [[-32., -61.], [-14., -31.], [-18., -48.], [-28., -64.]],
        5.,
        12.,
        MOON,
    );
    g
}

pub(super) fn clench(brace: f32) -> Transform {
    Transform::from_xyz(0., 0., -2. * brace)
}

pub(super) fn leaf(i: usize) -> Geo {
    let mut g = Geo::default();
    let s = if i == 0 { 1. } else { -1. };
    let edge = if i == 0 { EDGE } else { MOON };
    plate(
        &mut g,
        [
            [1., -69., 6., -47.],
            [22., -51., 12., -41.],
            [46., -7., 32., -3.],
            [55., 58., 39., 49.],
            [43., 72., 34., 58.],
            [1., 90., 6., 69.],
        ]
        .map(|[x, y, a, b]| [x, s * y, a, s * b]),
        [MIST, MIST, edge, MOON, edge, DECK],
        10.,
    );
    // Stagger the two inset railway stripes. They unfold with each plate.
    stamp(
        &mut g,
        [[6., s * 38.], [38., s * 23.], [36., s * 10.], [6., s * 23.]],
        15.,
        19.,
        MIST,
    );
    stamp(
        &mut g,
        [[6., s * 12.], [30., s], [24., -s * 11.], [6., -s * 3.]],
        15.,
        19.,
        EDGE,
    );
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
    // held image must already show both side plates locked. Take up
    // the missing travel once, then let the recoil run in real time.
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
    let lift = ease((a + 0.005) / 0.069) * tail((a - 0.195).max(0.), 0.20);
    let wind = ease(a / 0.025) * tail((a - 0.025).max(0.), 0.044);
    let snap = ease(t / 0.038) * tail((t - 0.038).max(0.), 0.080);
    let push = ease((t - 0.066) / 0.046) * tail((t - 0.115).max(0.), 0.115);
    let roll = -0.56 + 0.45 * lift + 0.33 * brace + 0.21 * snap - 0.12 * push;
    let pos = Vec3::new(
        -266. + 66. * brace + 84. * lift - 21. * wind - 22. * snap + 12. * push,
        -295. + 149. * brace + 266. * lift + 23. * wind - 6. * snap + 15. * push,
        -382. - 38. * brace - 78. * lift + 29. * wind + 34. * snap - 48. * push,
    );
    let pitch = 0.20 - 0.29 * lift - 0.34 * brace - 0.10 * snap - 0.16 * push;
    let yaw = 0.45 - 0.24 * lift - 0.19 * brace + 0.33 * wind + 0.18 * snap;
    Some(
        Transform::from_translation(pos * 0.00018)
            .with_scale(Vec3::splat(0.00018))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)),
    )
}

pub(super) fn spread(f: &Fight, i: usize, brace: f32) -> Transform {
    let (a, t) = travel(f);
    let lag = i as f32 * 0.006;
    let deploy = ease((a - 0.012 - lag) / 0.056) * tail(a - 0.195 - lag, 0.115);
    let hit = ease((t - lag) / 0.035) * tail((t - 0.035).max(0.), 0.07);
    let fold = 1.18 * (1. - deploy) + 0.085 - 0.23 * brace + 0.29 * hit;
    let (axis, rake) = if i == 0 {
        (48., RAKE)
    } else {
        (-48., std::f32::consts::PI - RAKE)
    };
    Transform::from_xyz(axis, 0., -10.)
        .with_rotation(Quat::from_rotation_z(rake) * Quat::from_rotation_y(fold))
}

#[cfg(test)]
mod shield_tests {
    use super::*;

    #[test]
    fn both_plates_stay_on_their_pins_and_lock_before_the_window_ends() {
        let mut f = Fight::default();
        f.guard.raised_at = Some(0.);
        for i in 0..N {
            let mount = spread(&f, i, 0.).translation;
            for tick in 0..50 {
                f.age = tick as f32 * DT;
                let panel = spread(&f, i, 0.);
                let out = panel.rotation * Vec3::X;
                assert_eq!(mount, panel.translation);
                if (9..i32::from(counter::OPEN)).contains(&tick) {
                    assert!(out.x.abs() > 0.98 && out.z.abs() < 0.1);
                }
                if tick == 0 || tick >= 40 {
                    assert!(out.z < -0.9);
                }
            }
        }
    }

    #[test]
    fn full_shield_leaves_the_sight_clear_and_low_motion_hides_it() {
        let mut f = Fight::default();
        f.guard.raised_at = Some(0.);
        f.age = 0.1;
        let grip = wrist(&f, false, 0.).unwrap();
        let focal = 90. / (PerspectiveProjection::default().fov * 0.5).tan();
        let outer = |i| {
            let rail = spread(&f, i, 0.);
            let p = grip.transform_point(rail.transform_point(Vec3::X * 55.));
            p.x * focal / -p.z
        };
        let (right, left) = (outer(0), outer(1));
        assert!(right < -28. && left > -160. && right - left > 80.);
        let moon = grip.transform_point(clench(0.).transform_point(Vec3::new(0., 52., 15.)));
        assert!(moon.y > 0.);
        assert!(wrist(&f, true, 0.).is_none());
        f.guard.raised_at = None;
        f.dash_age = 0.145;
        let brace = recovery(&f, &Options::default());
        let dash = wrist(&f, false, brace).unwrap();
        let moon = dash.transform_point(clench(brace).transform_point(Vec3::new(0., 52., 15.)));
        let y = 90. + moon.y * focal / moon.z;
        assert!((105.0..154.0).contains(&y));
        assert!(wrist(&f, true, brace).is_none());
    }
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
