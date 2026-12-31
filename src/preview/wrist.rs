//! Left-hand cable winch. All six meshes are siblings of the weapon, in
//! camera space. The casting is drawn in millimetres, the poses in metres.
//! Apply the weapon's near-camera factor once, after evaluating each pose.
use super::{geo::*, *};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) const N: usize = 6;
const WRIST: Vec3 = Vec3::new(0., -53., 151.);
const AXLE: Vec3 = Vec3::new(-4., 23., 148.);
const SLIDE: Vec3 = Vec3::new(0., 18., 49.);

fn hinge(side: f32) -> Vec3 {
    Vec3::new(side * 29., 4., 61.)
}

/// The cable starts on the forward rim of the fairlead. The lift is shared
/// with collision, even when the optional wind-up and rocking are disabled.
pub(super) fn port(age: f32) -> Vec3 {
    let lift = ease(age / 0.097);
    let load = ease(age / 0.027) * tail((age - 0.027).max(0.), 0.089);
    Vec3::new(
        -0.170 + 0.016 * lift,
        -0.126 + 0.049 * lift,
        -0.686 - 0.007 * lift + 0.016 * load,
    )
}

pub(super) fn pose(index: usize, age: f32, calm: bool) -> Transform {
    let action = if calm { 0. } else { 1. };
    let kick = action * ease(age / 0.035) * tail((age - 0.035).max(0.), 0.1);
    let tug = action * ease((age - 0.092) / 0.066) * tail((age - 0.158).max(0.), 0.118);
    let grip = Transform::from_translation(port(age))
        .with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            -0.245 - 0.042 * kick,
            0.128 + 0.042 * kick - 0.032 * tug,
            -0.09 - 0.15 * kick + 0.043 * tug,
        ))
        .with_scale(Vec3::splat(0.001));
    let local = match index {
        0 => return grip,
        // The elbow drops down and out, hinged on the wrist bearing.
        1 => Transform::from_translation(WRIST).with_rotation(Quat::from_euler(
            EulerRot::YXZ,
            -0.044,
            0.31 - 0.08 * kick + 0.052 * tug,
            0.08 + 0.13 * kick,
        )),
        2 => {
            // Pay out quickly, then take up the slack in the opposite direction.
            let turns = 0.78 * ease(age / 0.16)
                - 0.22 * ease((age - 0.16) / 0.12)
                - 0.94 * (age - 0.28).max(0.);
            Transform::from_translation(AXLE)
                .with_rotation(Quat::from_rotation_z(action * TAU * turns))
        }
        3 | 4 => {
            let side = if index == 3 { -1. } else { 1. };
            let spread = 0.045 + 0.34 * kick + 0.077 * tug;
            Transform::from_translation(hinge(side)).with_rotation(
                Quat::from_rotation_x(-FRAC_PI_2) * Quat::from_rotation_z(-side * spread),
            )
        }
        5 => Transform::from_translation(SLIDE + Vec3::Z * (17. * kick + 4. * tug)),
        _ => unreachable!(),
    };
    grip.mul_transform(local)
}

pub(super) fn shape(index: usize) -> Geo {
    match index {
        0 => glove(),
        1 => sleeve(),
        2 => drum(),
        3 => jaw(-1.),
        4 => jaw(1.),
        5 => shuttle(),
        _ => unreachable!(),
    }
}

// Cross-sections run from the fingertips back to the elbow. Separately
// coloured flats keep the silhouette readable under the game's ink shader.
fn taper(g: &mut Geo, a: [f32; 6], b: [f32; 6], inks: [Ink; 8]) {
    let rim = |[x, y, z, w, h, cut]: [f32; 6]| {
        [
            [w - cut, h],
            [cut - w, h],
            [-w, h - cut],
            [-w, cut - h],
            [cut - w, -h],
            [w - cut, -h],
            [w, cut - h],
            [w, h - cut],
        ]
        .map(|[dx, dy]| Vec3::new(x + dx, y + dy, z))
    };
    let mut front = rim(a);
    let rear = rim(b);
    for (i, ink) in inks.into_iter().enumerate() {
        let j = (i + 1) % 8;
        g.face(&[front[i], front[j], rear[j], rear[i]], ink);
    }
    front.reverse();
    g.face(&front, BLACK);
    g.face(&rear, DUSK);
}

const LEATHER: [Ink; 8] = [SHADE, DECK, DUSK, BLACK, BLACK, BLACK, DUSK, SHADE];
const IRON: [Ink; 8] = [DECK, MIST, SHADE, DUSK, BLACK, DUSK, SHADE, EDGE];

fn glove() -> Geo {
    let mut g = Geo::default();
    // Closed hand under the rail. The thumb curls across the four fingers
    // on the player's right, opposite the firing hand.
    taper(
        &mut g,
        [-2., -39., 30., 27., 20., 8.],
        [0., -46., 152., 37., 31., 13.],
        LEATHER,
    );
    for (i, x) in [21., 27., 29., 28.].into_iter().enumerate() {
        let z = 44. + 17. * i as f32;
        let y = -40. + 2. * i as f32;
        g.slab([x, y, z], [27., 38., 16.], 5., DUSK);
        g.slab([x + 9., y + 5., z], [13., 27., 14.], 4., DECK);
        g.slab([x + 13., y + 11., z], [7., 8., 12.], 2., MIST);
    }
    taper(
        &mut g,
        [37., -18., 80., 10., 10., 4.],
        [36., -24., 118., 14., 14., 5.],
        LEATHER,
    );
    taper(
        &mut g,
        [36., -24., 117., 14., 14., 5.],
        [17., -43., 149., 16., 17., 7.],
        LEATHER,
    );
    g.slab([0., -46., 147.], [84., 66., 33.], 13., BLACK);
    // Steel rail, throat and upper guide. The last ring has an actual
    // opening through it, centred on the physical cable exit at (0,0,0).
    taper(
        &mut g,
        [0., -6., 28., 21., 17., 6.],
        [-3., -7., 128., 35., 25., 9.],
        IRON,
    );
    g.wheel([0., 0., 20.], 17., 12., 31., 12, DUSK);
    g.wheel([0., 0., 7.], 20., 12., 10., 12, BRONZE);
    g.wheel([0., 0., 2.], 19., 12., 4., 12, MOON);
    g.slab([0., -11., 61.], [75., 17., 23.], 4., BLACK);
    for sign in [-1., 1.] {
        let at = hinge(sign);
        let mut pin = Geo::default();
        pin.wheel([0., 0., -4.], 7.5, 0., 34., 10, BRONZE);
        pin.wheel([0., 0., 12.], 10., 0., 5., 10, BLACK);
        pin.wheel([0., 0., 15.], 7., 0., 3., 8, HONEY);
        pin.slab([0., 0., 17.], [8., 2., 1.5], 0., PATINA);
        g.mount(pin, at, Quat::from_rotation_x(-FRAC_PI_2), 1.);
        g.slab([sign * 19., 17., 82.], [7., 9., 76.], 2., DUSK);
        g.slab([sign * 19., 22., 79.], [4., 2., 58.], 0., MIST);
    }
    // Rear bearing carries the revolving capstan. The steel outer ring
    // stays stationary so the moving teeth have a fixed reference.
    g.wheel([AXLE.x, AXLE.y, 130.], 35., 0., 15., 12, DUSK);
    g.wheel([AXLE.x, AXLE.y, 143.], 35., 31., 15., 12, MIST);
    g.wheel([AXLE.x, AXLE.y, 151.], 34., 31., 3., 12, EDGE);
    g.wheel([AXLE.x, AXLE.y, 146.], 6., 0., 24., 10, BRONZE);
    g.wheel([AXLE.x, AXLE.y, 159.], 7., 0., 5., 6, HONEY);
    g
}

fn sleeve() -> Geo {
    let mut g = Geo::default();
    // Rigid tapered cuff and folded undersleeve. The last section continues
    // off the bottom of even the widest dash view.
    taper(
        &mut g,
        [0., 0., -14., 33., 27., 10.],
        [0., 0., 288., 59., 52., 19.],
        LEATHER,
    );
    taper(
        &mut g,
        [0., 0., 8., 41., 35., 14.],
        [0., 0., 31., 45., 39., 15.],
        IRON,
    );
    taper(
        &mut g,
        [0., 0., 30., 44., 38., 15.],
        [0., 0., 43., 46., 40., 15.],
        [PATINA, BRONZE, DUSK, BLACK, BLACK, DUSK, PATINA, HONEY],
    );
    taper(
        &mut g,
        [0., 0., 42., 47., 42., 16.],
        [0., 0., 164., 57., 48., 18.],
        IRON,
    );
    taper(
        &mut g,
        [0., 0., 163., 59., 50., 19.],
        [0., 0., 181., 60., 51., 19.],
        LEATHER,
    );
    // The pair of diagonal enamel marks sit on the sloped back of the cuff.
    let mut panel = Geo::default();
    panel.slab([0., 0., 0.], [56., 112., 6.], 7., DUSK);
    for y in [10., 34.] {
        panel.plate(
            &[
                [-23., y - 17.],
                [23., y + 1.],
                [23., y + 16.],
                [-23., y - 2.],
            ],
            3.5,
            2.,
            LIVERY,
        );
        panel.poly(&[[12., y + 10.], [23., y + 14.], [23., y + 16.]], 4.8, MOON);
    }
    for x in [-22., 22.] {
        panel.slab([x, -26., 3.], [4., 35., 3.], 1., MIST);
    }
    g.mount(
        panel,
        Vec3::new(0., 45., 103.),
        Quat::from_rotation_x(-FRAC_PI_2 - 0.049),
        1.,
    );
    g
}

fn drum() -> Geo {
    let mut g = Geo::default();
    g.wheel([0., 0., -2.], 29.5, 7., 14., 16, BLACK);
    g.wheel([0., 0., 5.], 29., 24., 3., 16, PATINA);
    g.wheel([0., 0., 6.], 24., 20., 3., 16, BRONZE);
    g.wheel([0., 0., 7.], 12., 8., 6., 12, MIST);
    // One light spoke breaks the rotational symmetry at speed.
    for i in 0..3 {
        let mut pawl = Geo::default();
        pawl.plate(
            &[[-3., 10.], [4., 10.], [8., 24.], [-1., 23.]],
            7.,
            3.,
            if i == 0 { MOON } else { BRONZE },
        );
        pawl.wheel([3., 20., 9.], 2.7, 0., 2., 6, BLACK);
        pawl.slab([5., 26., 7.], [6., 4., 3.], 1., EDGE);
        g.mount(
            pawl,
            Vec3::ZERO,
            Quat::from_rotation_z(i as f32 * TAU / 3.),
            1.,
        );
    }
    g
}

fn jaw(side: f32) -> Geo {
    let mut g = Geo::default();
    g.wheel([0., 0., 0.], 13., 8., 18., 10, SHADE);
    g.wheel([0., 0., 9.], 12., 9., 2., 10, MIST);
    // Raked claws turn about vertical pins. The dark heel and two bright
    // cutting planes leave a deep notch behind each inward-facing barb.
    let mut claw = Geo::default();
    let mirror = |path: [[f32; 2]; 4]| path.map(|[x, y]| [x * side, y]);
    claw.plate(
        &mirror([[-7., 12.], [6., 12.], [22., 54.], [9., 52.]]),
        0.,
        14.,
        DECK,
    );
    claw.plate(
        &mirror([[9., 52.], [22., 54.], [18., 73.], [7., 67.]]),
        0.,
        13.,
        MIST,
    );
    claw.plate(
        &mirror([[7., 67.], [18., 73.], [-16., 88.], [-6., 74.]]),
        0.,
        11.,
        EDGE,
    );
    claw.poly(
        &mirror([[-3., 16.], [6., 17.], [17., 50.], [11., 48.]]),
        7.3,
        DUSK,
    );
    claw.poly(
        &mirror([[6., 15.], [9., 22.], [21., 53.], [18., 50.]]),
        7.5,
        MOON,
    );
    claw.poly(
        &mirror([[8., 68.], [13., 71.], [-14., 86.], [-5., 74.]]),
        5.9,
        BONE,
    );
    g.mount(claw, Vec3::ZERO, Quat::from_rotation_x(0.41), 1.);
    g
}

fn shuttle() -> Geo {
    let mut g = Geo::default();
    g.slab([0., 0., 23.], [29., 13., 49.], 4., SHADE);
    g.slab([0., 6., 18.], [24., 5., 32.], 3., MIST);
    g.slab([0., 8., 18.], [12., 4., 27.], 2., BLACK);
    g.slab([0., 9., 14.], [7., 4., 15.], 2., HONEY);
    g.slab([0., 7., 37.], [22., 6., 5.], 1., EDGE);
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_jaws_the_drum_and_the_sleeve_remain_on_their_bearings() {
        let cuff = shape(1);
        for tick in 0..=102 {
            let age = tick as f32 * DT;
            for calm in [false, true] {
                let grip = pose(0, age, calm);
                assert_eq!(grip.translation, port(age));
                for (i, pin) in [(1, WRIST), (2, AXLE), (3, hinge(-1.)), (4, hinge(1.))] {
                    let part = pose(i, age, calm);
                    assert!(part.translation.distance(grip.transform_point(pin)) < 1e-6);
                    assert!(part.rotation.is_normalized());
                }
                // The whole cuff, including the enamel, must stay below
                // the 35 mm outer race as the elbow changes angle.
                let arm = pose(1, age, calm);
                let center = grip.transform_point(AXLE);
                let up = grip.rotation * Vec3::Y;
                for &p in &cuff.pos {
                    let gap = (center - arm.transform_point(Vec3::from(p))).dot(up);
                    assert!(gap > 0.035, "cuff against reel at {age}");
                }
                let slide = grip.rotation.inverse()
                    * (pose(5, age, calm).translation - grip.translation)
                    * 1000.;
                assert!(slide.xy().distance(SLIDE.xy()) < 0.001);
                assert!((SLIDE.z - 0.001..=SLIDE.z + 21.001).contains(&slide.z));
            }
        }
        // Low motion keeps the guide post in the exact same place but
        // does not wind the drum or kick the wrist.
        for i in 0..N {
            assert_eq!(pose(i, 0., true).rotation, pose(i, 0.06, true).rotation);
        }
        assert_ne!(pose(2, 0., false).rotation, pose(2, 0.06, false).rotation);
    }

    #[test]
    fn wrist_stays_left_of_the_sight_and_continues_below_the_frame() {
        let meshes: [Geo; N] = std::array::from_fn(shape);
        for mesh in &meshes {
            mesh.verify();
        }
        // Exercise both the narrower brace and the largest dash plus muzzle pulse.
        let fov = PerspectiveProjection::default().fov;
        let wide = ((fov + 0.114) * 0.5).tan();
        let narrow = ((fov - 0.20) * 0.5).tan();
        for tick in 0..=102 {
            let age = tick as f32 * DT;
            for calm in [false, true] {
                let p = port(age);
                assert!(p.y.abs() < -p.z * narrow && p.x.abs() < -p.z * narrow * 16. / 9.);
                let mut below = false;
                for (index, mesh) in meshes.iter().enumerate() {
                    let t = pose(index, age, calm);
                    for &vertex in &mesh.pos {
                        let at = t.transform_point(Vec3::from(vertex));
                        assert!(-at.z * 0.18 > 0.012, "near plane {index} at {age}");
                        // At least 20 logical pixels left of centre at 320 x 180.
                        assert!(90. * at.x / (-at.z * wide) < -20., "sight {index} at {age}");
                        below |= index == 1 && at.y < at.z * wide;
                    }
                }
                assert!(below, "floating sleeve at {age}");
            }
        }
    }
}
