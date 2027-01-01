//! Shrike. Both groups are direct camera children. The pivot at the origin
//! sits inside the closed fist. Local Y points to the beak, -X to the edge.
use super::{geo::Geo, *};
use bevy::math::Mat3;

const MM: f32 = 0.00018;
const WRIST: Vec3 = Vec3::new(67., -8., 10.);
const POINT: Vec3 = Vec3::new(-74., 1302., 0.);

// Two fixed groups from the Sculta bench, in works' little-endian JNF1
// format. The film timing lives below so we need no sampled action track.
fn cast(wanted: &str) -> Geo {
    let mut p: &[u8] = include_bytes!("models/works/shrike.jnf");
    fn read<const N: usize>(p: &mut &[u8]) -> [u8; N] {
        let (a, b) = p.split_at(N);
        *p = b;
        a.try_into().unwrap()
    }
    let count = |p: &mut &[u8]| u16::from_le_bytes(read(p)) as usize;
    let point =
        |p: &mut &[u8]| Vec3::from_array(std::array::from_fn(|_| f32::from_le_bytes(read(p))));
    assert_eq!(read::<8>(&mut p), *b"JNF1\0\x02\0\0");
    assert_eq!(point(&mut p), POINT);
    for _ in 0..2 {
        let (nv, nf) = (count(&mut p), count(&mut p));
        let [frames, n] = read(&mut p);
        assert_eq!(frames, 1);
        let (name, rest) = p.split_at(n as usize);
        p = rest;
        if name == wanted.as_bytes() {
            let v: Vec<_> = (0..nv).map(|_| point(&mut p)).collect();
            let mut g = Geo::default();
            for _ in 0..nf {
                let [ink] = read(&mut p);
                let face: [Vec3; 3] = std::array::from_fn(|_| v[count(&mut p)]);
                g.face(&face, ink as usize);
            }
            return g;
        }
        p = &p[12 * nv + 7 * nf + 28..];
    }
    panic!("missing Shrike casting {wanted}")
}
pub(super) fn shape() -> Geo {
    cast("frame")
}
pub(super) fn sleeve() -> Geo {
    cast("arm")
}

/// Camera-space endpoints for the swept edge. The final 242 mm taper
/// slightly toward the spine. The physical strike stays on the aim ray.
pub(super) fn edge(hand: Transform) -> [Vec3; 2] {
    [Vec3::new(-106., 126., 0.), POINT].map(|p| hand.transform_point(p))
}

/// Milliseconds, fist in millimetres, direction slopes (toward -Z) and
/// wrist turn in degrees. The hilt leads the point in both directions.
#[derive(Clone, Copy)]
struct Key(f32, [f32; 3], [f32; 3]);
const READY: Key = Key(0., [226., -179., -518.], [0.335, 0.49, 8.]);
const DOWN: &[Key] = &[
    READY,
    Key(37., [265., -143., -514.], [0.58, 0.59, 2.]),
    Key(65., [252., -128., -544.], [0.31, 0.69, -9.]),
    Key(95., [165., -143., -585.], [-0.48, 0.55, -20.]),
    Key(126., [86., -210., -574.], [-1.43, -0.31, -8.]),
    Key(162., [77., -251., -529.], [-1.42, -0.67, 6.]),
    Key(220., [152., -228., -507.], [-0.50, -0.35, 18.]),
    Key(273., [225., -198., -504.], [0.29, 0.22, 14.]),
    Key(324., [229., -176., -513.], [0.35, 0.52, 6.]),
    Key(380., READY.1, READY.2),
];
const UP: &[Key] = &[
    READY,
    Key(27., [188., -235., -524.], [-0.26, -0.34, 24.]),
    Key(54., [110., -251., -558.], [-1.42, -0.70, 53.]),
    Key(74., [157., -224., -582.], [-1.21, -0.21, 73.]),
    Key(95., [163., -146., -592.], [-0.76, 0.36, 99.]),
    Key(122., [266., -90., -564.], [0.24, 0.86, 106.]),
    Key(153., [302., -104., -518.], [0.61, 0.88, 87.]),
    Key(213., [270., -160., -492.], [0.52, 0.39, 38.]),
    Key(281., [229., -187., -520.], [0.31, 0.41, 5.]),
    Key(337., [225., -177., -517.], [0.34, 0.50, 8.]),
    Key(380., READY.1, READY.2),
];
const BLOCK: &[Key] = &[
    READY,
    Key(25., [253., -135., -545.], [-0.40, 0.45, 54.]),
    Key(55., [263., -78., -590.], [-1.95, 0.48, 101.]),
    Key(83., [261., -103., -579.], [-1.75, 0.30, 95.]),
    Key(131., [244., -159., -564.], [-1.21, 0.12, 86.]),
    Key(212., [229., -190., -539.], [-0.16, -0.035, 57.]),
    Key(284., [224., -175., -510.], [0.36, 0.51, 4.]),
    Key(340., READY.1, READY.2),
];
/// Cubic Hermite with time-weighted chord slopes. Carry velocity through
/// contact. The two end knots are parked for a seamless return to breathing.
fn sample(keys: &[Key], ms: f32) -> (Vec3, Vec3) {
    let i = keys.partition_point(|k| k.0 < ms).clamp(1, keys.len() - 1);
    let [a, b] = [keys[i - 1], keys[i]];
    let dt = b.0 - a.0;
    let t = sat((ms - a.0) / dt);
    let value = |axis: fn(Key) -> [f32; 3]| {
        let at = |j| Vec3::from_array(axis(keys[j]));
        let rate = |j: usize| {
            if j == 0 || j + 1 == keys.len() {
                Vec3::ZERO
            } else {
                (at(j + 1) - at(j - 1)) / (keys[j + 1].0 - keys[j - 1].0)
            }
        };
        at(i - 1).lerp(at(i), ease(t))
            + (rate(i - 1) * (1. - t) - rate(i) * t) * (dt * t * (1. - t))
    };
    (value(|k| k.1), value(|k| k.2))
}

pub(super) fn pose(
    age: f32,
    rising: bool,
    parry: Option<f32>,
    lower: f32,
    step: f32,
    run: f32,
    calm: bool,
) -> Transform {
    let (mut h, mut angle) = sample(if rising { UP } else { DOWN }, age * 1000.);
    if let Some(t) = parry {
        let (p, a) = sample(BLOCK, t * 1000.);
        let w = ease(t / 0.042) * tail((t - 0.18).max(0.), 0.16);
        h = h.lerp(p, w);
        angle = angle.lerp(a, w);
    }
    if calm {
        // Keep the edge readable on the right, with a much smaller stroke.
        h = Vec3::from(READY.1).lerp(h, 0.24);
        angle = Vec3::from(READY.2).lerp(angle, 0.145);
    } else {
        let (s, c) = step.sin_cos();
        h += Vec3::new(8. * s, 5. * (0.45 - c.abs()), 4. * c) * run;
        angle += Vec3::new(0.011 * s, 0.008 * c, 1.8 * s) * run;
    }
    let down = sat(lower);
    h = h.lerp(Vec3::new(251., -494., -527.), down);
    angle = angle.lerp(Vec3::new(0.21, -0.79, 19.), down);
    let y = Vec3::new(angle.x, angle.y, -1.).normalize();
    let x = y.cross(Vec3::Y).normalize();
    let frame = Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)));
    Transform::from_translation(h * MM)
        .with_rotation(frame * Quat::from_rotation_y(angle.z.to_radians()))
        .with_scale(Vec3::splat(MM))
}

/// Keep the sleeve a rigid 278 mm link. Aim down the right side of the
/// screen, with a minimum drop so even a high block hides the elbow seam.
pub(super) fn arm(hand: Transform) -> Transform {
    let pin = hand.transform_point(WRIST);
    let p = pin / MM;
    let z = Vec3::new((410. - p.x).clamp(48., 225.), -(p.y + 442.).max(177.), 137.).normalize();
    let off = hand.rotation * Vec3::X;
    let z = (z + off * (0.20 - z.dot(off)).max(0.)).normalize();
    Transform::from_translation(pin)
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, z))
        .with_scale(hand.scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_cuts_and_the_block_pass_over_the_sight_at_contact() {
        let ready = pose(1., false, None, 0., 0., 0., false);
        for (rising, guard) in [(false, None), (true, None), (false, Some(0.055))] {
            let hand = pose(0.095, rising, guard, 0., 0., 0., false);
            // Intersect the actual sight line with the blade midplane.
            let inv = hand.rotation.inverse();
            let origin = inv * (-hand.translation / MM);
            let dir = inv * Vec3::NEG_Z;
            let at = origin - dir * (origin.z / dir.z);
            assert!(at.x.abs() < 95. && (150.0..989.).contains(&at.y));
            let [heel, point] = edge(hand);
            assert!(heel.x > 0. && point.x < 0.);
            let end = pose(0.38, rising, guard.map(|_| 0.34), 0., 0., 0., false);
            assert!(end.translation.distance(ready.translation) < 1e-6);
            assert!(end.rotation.dot(ready.rotation).abs() > 0.99999);
        }
    }

    #[test]
    fn bearings_track_and_both_castings_clear_the_camera_and_stow_below_view() {
        let groups = [shape(), sleeve()];
        for g in &groups {
            g.verify();
        }
        for tick in 0..=48 {
            let time = tick as f32 / 120.;
            for (rising, guard, low, calm) in [
                (false, None, 0., false),
                (true, None, 0., false),
                (false, Some(time), 0., false),
                (true, Some(time), 0., true),
                (true, None, 1., false),
            ] {
                let hand = pose(time, rising, guard, low, 7. * time, 1., calm);
                let link = arm(hand);
                assert!(hand.transform_point(WRIST).distance(link.translation) < 1e-6);
                for (g, group) in groups.iter().zip([hand, link]) {
                    for p in &g.pos {
                        let v = group.transform_point(Vec3::from_array(*p));
                        assert!(v.is_finite() && v.z < -0.012);
                        if low == 1. {
                            assert!(v.y < 0.49 * v.z);
                        }
                    }
                }
            }
        }
    }
}
