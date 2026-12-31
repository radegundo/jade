//! Left glove, in millimetres. Each finger has two driven sections and a
//! fixed last bend. All joints are local to the same wrist as the sleeve.
use super::{geo::*, *};

// Open, the back of the hand faces the player. The thumb reaches to the
// right. Axes are arranged from the thumb tip to the little finger tip.
struct Digit {
    root: [f32; 3],
    lengths: [f32; 2],
    radius: f32,
    angles: [f32; 2],
}
const DIGITS: [Digit; 5] = [
    Digit {
        root: [32., 19., -3.],
        lengths: [32., 31.],
        radius: 14.,
        angles: [28., -7.],
    },
    Digit {
        root: [36., 62., -1.],
        lengths: [36., 37.],
        radius: 11.6,
        angles: [68., 74.],
    },
    Digit {
        root: [11., 68., 1.],
        lengths: [39., 44.],
        radius: 12.,
        angles: [85., 91.],
    },
    Digit {
        root: [-15., 65., 0.],
        lengths: [36., 39.],
        radius: 11.5,
        angles: [101., 108.],
    },
    Digit {
        root: [-38., 56., -4.],
        lengths: [29., 30.],
        radius: 10.1,
        angles: [119., 127.],
    },
];
pub(super) const N: usize = DIGITS.len() * 2;

// A six-sided section viewed along -Y. The wide upper face carries the
// principal value. Cut the other five planes into light and shadow.
fn section(x: f32, y: f32, z: f32, w: f32, d: f32) -> [Vec3; 6] {
    [
        [-0.62, 1.],
        [0.46, 1.],
        [1., 0.28],
        [0.86, -0.79],
        [-0.57, -1.],
        [-1., -0.13],
    ]
    .map(|[a, b]| Vec3::new(x + a * w, y, z + b * d))
}

fn skin(g: &mut Geo, rings: &[[Vec3; 6]], tones: &[[Ink; 6]], cap: Ink) {
    debug_assert_eq!(rings.len(), tones.len() + 1);
    let mut bottom = rings[0];
    bottom.reverse();
    g.face(&bottom, BLACK);
    for (pair, band) in rings.windows(2).zip(tones) {
        for (i, &ink) in band.iter().enumerate() {
            let j = (i + 1) % 6;
            g.face(&[pair[0][i], pair[0][j], pair[1][j], pair[1][i]], ink);
        }
    }
    g.face(rings.last().unwrap(), cap);
}

const LEATHER: [Ink; 6] = [BLACK, SHADE, BLACK, BLACK, BLACK, DECK];

pub(super) fn gauntlet() -> Geo {
    let mut g = Geo::default();
    // A broad, tapered bone strip faces the sky. The underside stays dark.
    // The wrist swells briefly at the binding, then narrows into the heel.
    skin(
        &mut g,
        &[
            section(-157., -134., 77., 86., 50.),
            section(-23., -29., 11., 52., 34.),
            section(-21., -25., 10., 55., 38.),
            section(-9., -9., 4., 49., 33.),
            section(-4., -5., 2., 41., 25.),
            section(0., 8., 0., 37., 20.),
            section(1., 36., -1., 51., 20.),
            section(0., 57., -2., 52., 15.),
            section(4., 68., -3., 37., 12.),
        ],
        &[
            [BONE, WINE, BLACK, BLACK, BLACK, MOON],
            [BLACK, DUSK, BLACK, BLACK, BLACK, SHADE],
            [WINE, BLACK, BLACK, BLACK, WINE, LIVERY],
            [LIVERY, WINE, BLACK, BLACK, WINE, WINE],
            LEATHER,
            [BLACK, SHADE, BLACK, BLACK, DUSK, DUSK],
            LEATHER,
            [DUSK, BLACK, BLACK, BLACK, BLACK, DECK],
        ],
        BLACK,
    );
    g
}

/// A single low ridge over the metacarpals. The leather folds against the
/// back of the hand as the wrist turns in on a dash.
pub(super) fn knuckles() -> Geo {
    let mut g = Geo::default();
    skin(
        &mut g,
        &[
            section(-8., -35., 2., 10., 6.),
            section(0., -6., 4., 42., 8.),
            section(1., 5., 2., 41., 7.),
            section(4., 10., -4., 33., 5.),
        ],
        &[
            [DUSK, BLACK, BLACK, BLACK, BLACK, BLACK],
            [BLACK, BLACK, BLACK, BLACK, BLACK, DUSK],
            [DECK, SHADE, BLACK, BLACK, BLACK, SHADE],
        ],
        BLACK,
    );
    g
}

pub(super) fn clench(brace: f32) -> Transform {
    Transform::from_xyz(0., 51., 12.).with_rotation(Quat::from_rotation_x(0.16 * brace))
}

// The rig calls these children leaves. The thumb's distal axis points
// below its proximal axis. All four other fingertips point above theirs.
fn joint(i: usize) -> (&'static Digit, bool) {
    (&DIGITS[i / 2], if i < 2 { i == 0 } else { i % 2 == 1 })
}

pub(super) fn leaf(i: usize) -> Geo {
    let mut g = Geo::default();
    let (digit, tip) = joint(i);
    let r = digit.radius;
    let [base, end] = digit.lengths;
    if tip {
        // A blunt, downturned end with a narrow crest of reflected red.
        skin(
            &mut g,
            &[
                section(0., -0.43 * r, -0.5, 0.76 * r, 0.69 * r),
                section(0., 0.31 * r, 0., r, r),
                section(0., 0.57 * end, -0.07 * r, 0.92 * r, 0.95 * r),
                section(0., end, -0.44 * r, 0.83 * r, 0.54 * r),
            ],
            &[
                [BLACK; 6],
                [WINE, BLACK, BLACK, BLACK, BLACK, SHADE],
                [LIVERY, WINE, BLACK, BLACK, BLACK, WINE],
            ],
            BLACK,
        );
    } else {
        skin(
            &mut g,
            &[
                section(0., -0.7 * r, 0., 0.89 * r, 0.89 * r),
                section(0., 0.23 * base, 0., r, 1.08 * r),
                section(0., base - 0.18 * r, 0., 0.91 * r, r),
                section(0., base + 0.42 * r, 0., 0.76 * r, 0.65 * r),
            ],
            &[
                [DUSK, BLACK, BLACK, BLACK, BLACK, DECK],
                LEATHER,
                [BLACK; 6],
            ],
            BLACK,
        );
    }
    // Local +X always points down a bone, including during the curl.
    g.rotate(Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2));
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
    // held image must already show the entire palm open. Take up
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
    // Lead with the heel. The hand comes up partly curled, flattens against
    // the bolt, yields towards the eye and follows the return into depth.
    let lift = ease((a + 0.012) / 0.075) * tail((a - 0.192).max(0.), 0.216);
    let wind = ease(a / 0.019) * tail((a - 0.019).max(0.), 0.047);
    let snap = ease(t / 0.035) * tail((t - 0.035).max(0.), 0.083);
    let push = ease((t - 0.061) / 0.045) * tail((t - 0.112).max(0.), 0.126);
    let roll = -0.43 + 0.31 * lift + 0.37 * brace + 0.21 * snap - 0.09 * push;
    let pos = Vec3::new(
        -250. + 59. * brace + 93. * lift - 16. * wind - 17. * snap + 19. * push,
        -266. + 104. * brace + 201. * lift + 36. * wind - 11. * snap + 12. * push,
        -370. - 38. * brace - 18. * lift + 47. * wind + 29. * snap - 51. * push,
    );
    let pitch = 0.06 - 0.43 * lift - 0.34 * brace - 0.13 * snap - 0.11 * push;
    let yaw = 0.2 - 0.12 * lift - 0.52 * brace + 0.23 * wind + 0.15 * push;
    Some(
        Transform::from_translation(pos * 0.00018)
            .with_scale(Vec3::splat(0.00018))
            .with_rotation(Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll)),
    )
}

pub(super) fn spread(f: &Fight, i: usize, brace: f32) -> Transform {
    let (a, t) = travel(f);
    let (digit, tip) = joint(i);
    let finger = i / 2;
    // The middle finger leads the block. The little finger starts the
    // recovery. Keep the two sections on one hinge throughout both arcs.
    let lag = (finger as f32 - 2.).abs() * 0.005;
    let close_at = 0.213 - 0.011 * finger as f32;
    let open = ease((a + 0.004 - lag) / 0.066) * tail(a - close_at, 0.119) * (1. - brace);
    let shock = ease((t - lag) / 0.04) * tail((t - 0.04).max(0.), 0.092);
    let fold = 1. - open;
    // The thumb opposes the four knuckles, closing across the index
    // instead of hooking down and leaving a gap under the fist.
    let closed = if finger == 0 { [68., 109.] } else { [90.; 2] };
    let angles = [0, 1].map(|j| {
        let start = digit.angles[j];
        (start + (closed[j] - start) * fold).to_radians()
    });
    let curl = if finger == 0 {
        1.16
    } else {
        0.98 + finger as f32 * 0.052
    };
    let bend = 0.035 + curl * fold + 0.13 * shock;
    let base = Quat::from_rotation_z(angles[0]) * Quat::from_rotation_y(bend);
    let root = Vec3::from_array(digit.root);
    if tip {
        let joint = root + base * (Vec3::X * digit.lengths[0]);
        let hook = if finger == 0 { -0.42 } else { 0.99 };
        let turn = Quat::from_rotation_z(angles[1])
            * Quat::from_rotation_y(bend + 0.29 + hook * fold + 0.14 * shock);
        Transform::from_translation(joint).with_rotation(turn)
    } else {
        Transform::from_translation(root).with_rotation(base)
    }
}

#[cfg(test)]
mod glove_tests {
    use super::*;

    #[test]
    fn both_halves_share_one_joint_through_the_whole_counter() {
        let mut f = Fight::default();
        f.guard.raised_at = Some(0.);
        for tick in 0..50 {
            f.age = tick as f32 * DT;
            for brace in [0., 0.5, 1.] {
                for (finger, digit) in DIGITS.iter().enumerate() {
                    let i = finger * 2;
                    let j = if finger == 0 { i + 1 } else { i };
                    let base = spread(&f, j, brace);
                    let tip = spread(&f, j ^ 1, brace);
                    let end = base.transform_point(Vec3::X * digit.lengths[0]);
                    assert!(end.distance(tip.translation) < 0.001);
                }
            }
        }
    }

    #[test]
    fn open_glove_has_four_separate_fingers_and_an_opposing_thumb() {
        let mut f = Fight::default();
        f.guard.raised_at = Some(0.);
        // At 120 Hz the hand is already spread by the ninth tick.
        // Project each tip in pixels relative to the 320 x 180 sight.
        let focal = 90. / (PerspectiveProjection::default().fov * 0.5).tan();
        for tick in 9..counter::OPEN {
            f.age = f32::from(tick) * DT;
            let grip = wrist(&f, false, 0.).unwrap();
            let tip = |i: usize| {
                let t = spread(&f, i, 0.);
                let end = Vec3::X * DIGITS[i / 2].lengths[1];
                let p = grip.transform_point(t.transform_point(end));
                p.xy() * (focal / -p.z)
            };
            let [index, middle, ring, little] = [3, 5, 7, 9].map(tip);
            let thumb = tip(0);
            assert!(thumb.x < -24. && thumb.x > index.x);
            assert!(thumb.y < index.y - 20.);
            assert!(index.x > middle.x + 12.);
            assert!(middle.x > ring.x + 12.);
            assert!(ring.x > little.x + 12.);
            assert!(middle.y > index.y && middle.y > ring.y && ring.y > little.y);
        }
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
