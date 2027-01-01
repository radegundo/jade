//! Encore. Six furnace eyes share one sealed casting. The cleats between them
//! catch the light when the wreck throws the core edge-on to the player.
use super::{geo::*, *};

// Consecutive contours use the same winding. Alternate the flats and
// chamfers to bake contrast into the station's unlit palette.
fn bevel<const N: usize>(m: &mut Geo, outer: &[Vec3; N], inner: &[Vec3; N], flat: Ink, cut: Ink) {
    for j in 0..N {
        let k = (j + 1) % N;
        m.face(
            &[outer[j], outer[k], inner[k], inner[j]],
            if j % 2 == 0 { flat } else { cut },
        );
    }
}

pub(super) fn core() -> Geo {
    let mut m = Geo::default();
    let axes = [Vec3::X, Vec3::Y, Vec3::Z];
    for i in 0..3 {
        let x = axes[i];
        let y = axes[(i + 1) % 3];
        let z = axes[(i + 2) % 3];
        for a in [-1., 1.] {
            // Swaged red mouth, inset brass throat and a white-hot slit.
            let ring = |r: f32, w: f32, h: f32| {
                [
                    [r, -w],
                    [r, w],
                    [w, r],
                    [-w, r],
                    [-r, w],
                    [-r, -w],
                    [-w, -r],
                    [w, -r],
                ]
                .map(|[u, v]| x * u + y * (v * a) + z * (h * a))
            };
            let mut rim = ring(0.35, 0.15, 0.48);
            for (r, w, h, body, cut) in [
                (0.33, 0.14, 0.53, LIVERY, WINE),
                (0.29, 0.12, 0.58, SUN, SUN),
                (0.22, 0.09, 0.58, SUN, LIVERY),
                (0.20, 0.08, 0.55, WINE, PATINA),
                (0.17, 0.07, 0.60, SIGNAL, SIGNAL),
            ] {
                let next = ring(r, w, h);
                bevel(&mut m, &rim, &next, body, cut);
                rim = next;
            }
            m.face(&[rim[0], rim[1], rim[4], rim[5]], BONE);
            m.face(&[rim[1], rim[2], rim[3], rim[4]], SIGNAL);
            m.face(&[rim[5], rim[6], rim[7], rim[0]], SIGNAL);

            for b in [-1., 1.] {
                // Twelve raised rail shoes between adjacent eyes.
                let at = |s: f32, t: f32| (x * a + y * b) * s + (x * a - y * b) * t;
                let end = |p: Vec3| [p - z * (a * b * 0.15), p + z * (a * b * 0.15)];
                let [p, q] = end(at(0.415, 0.065));
                let [l, r] = end(at(0.415, -0.065));
                let [u, v] = end(at(0.469, 0.043));
                let [s, t] = end(at(0.469, -0.043));
                m.face(&[p, u, v, q], DECK);
                // Bone witness stripe inset in the steel shoe.
                let cap = [u, s, t, v];
                let mid = at(0.469, 0.);
                let paint = cap.map(|p| mid + (p - mid) * 0.68);
                bevel(&mut m, &cap, &paint, MIST, EDGE);
                m.face(&paint, LIGHT);
                m.face(&[s, l, r, t], DUSK);
                m.face(&[p, l, s, u], SHADE);
                m.face(&[q, v, t, r], SHADE);
            }
        }
    }
    // Eight recessed corner nuts, with the three adjoining flats in shadow.
    for a in [-1., 1.] {
        for b in [-1., 1.] {
            for c in [-1., 1.] {
                let mut rim = [
                    [0.48, 0.35, 0.15],
                    [0.35, 0.48, 0.15],
                    [0.15, 0.48, 0.35],
                    [0.15, 0.35, 0.48],
                    [0.35, 0.15, 0.48],
                    [0.48, 0.15, 0.35],
                ]
                .map(|[x, y, z]| Vec3::new(x * a, y * b, z * c));
                if a * b * c < 0. {
                    rim.reverse();
                }
                let nut = rim.map(|p| p * 0.54 + Vec3::new(a, b, c) * 0.193);
                bevel(&mut m, &rim, &nut, BLACK, SHADE);
                let hole = nut.map(|p| p * 0.52 + Vec3::new(a, b, c) * 0.156);
                bevel(&mut m, &nut, &hole, HONEY, BRONZE);
                m.face(&hole, PATINA);
            }
        }
    }
    m
}

pub(super) fn pose(pos: Vec3, age: f32, calm: bool) -> Transform {
    let t = if calm { 0. } else { age };
    Transform::from_translation(pos).with_rotation(Quat::from_euler(
        EulerRot::ZYX,
        0.35 + t * 2.7,
        0.21 + t * 3.4,
        0.53,
    ))
}
