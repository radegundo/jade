//! Enamel, paper and hard shadows. Nothing in this file samples concept art.
//! Weapon coordinates are millimetres. Bench and rolling stock use world units.
use super::geo::*;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};
/// The railway insignia is cut from seven planes. Keep the two open slits.
pub(super) fn badge(ink: Ink) -> Geo {
    let mut g = Geo::default();
    let shapes: [&[[f32; 2]]; 7] = [
        &[[-1.02, 0.31], [-0.31, 0.27], [0.07, 0.09], [-0.84, 0.19]],
        &[[-0.85, 0.10], [-0.24, 0.14], [0.11, 0.01], [-0.65, -0.01]],
        &[[-0.61, -0.12], [-0.13, 0.02], [0.14, -0.06], [-0.43, -0.21]],
        &[[-0.52, -0.48], [-0.10, 0.11], [0.34, -0.026]],
        &[[0.14, -0.10], [0.29, 0.35], [0.39, 0.28], [0.34, -0.025]],
        &[[0.025, 0.22], [0.32, 0.45], [0.49, 0.385], [0.31, 0.30]],
        &[[0.32, 0.45], [0.90, 0.30], [0.37, 0.295]],
    ];
    for p in shapes {
        g.poly(p, 0., ink);
    }
    g
}
pub(super) fn housing() -> Geo {
    let mut g = Geo::default();
    g.slab([0., -4., -56.], [85., 69., 306.], 8., BLACK);
    // Lacquered upper plane and a narrow, uninterrupted sight channel.
    g.slab([0., 11., -56.], [74., 40., 292.], 6., DECK);
    g.slab([0., 31.5, -27.], [16., 2., 190.], 0., BLACK);
    g.slab([0., -4., -211.], [76., 63., 30.], 7., BLACK);
    g.slab([0., 34., -201.], [15., 24., 16.], 1.2, BLACK);
    g.slab([0., 38., -192.], [9., 10., 2.8], 0., LIGHT);
    g.slab([0., -9., 69.], [99., 74., 49.], 7., BLACK);
    // Backplate bevel. Its left lip catches the platform light.
    g.slab([0., -0.8, 94.], [91., 62., 9.], 5., DECK);
    g.slab([0., -2., 99.], [77., 52., 5.], 3., BLACK);
    g.slab([-41., -0.5, 81.], [12., 45., 24.], 3., SHADE);
    g.slab([0., -53., 45.], [60., 82., 49.], 7., BLACK);
    g
}
pub(super) fn rail(s: f32) -> Geo {
    let mut g = Geo::default();
    g.slab([s * 39., -1., -72.], [16., 61., 240.], 4., BLACK);
    g.slab([s * 42., 4., -73.], [13., 50., 224.], 3., DECK);
    for (z, w) in [(-148., 29.), (-53., 136.)] {
        g.slab([s * 48., -4., z], [3.4, 32., w], 0., BLACK);
    }
    g.slab([s * 43., 24., -72.], [12., 9., 208.], 1., LIVERY);
    g.slab([s * 49.2, 20., -72.], [1.5, 6., 209.], 0., LIVERY);
    g.slab([s * 43., -25., 34.], [14., 27., 20.], 3., DECK);
    g.slab([s * 43., -23., 45.], [6., 14., 3.], 1., BLACK);
    g
}
pub(super) fn bolt() -> Geo {
    let mut g = Geo::default();
    g.slab([0., 31., 16.], [62., 6., 123.], 0., DECK);
    g.slab([0., 34., 16.], [18., 1.4, 102.], 0., BLACK);
    g.slab([-15., 34.5, 16.], [6.5, 1.3, 103.], 0., LIVERY);
    g.slab([0., 34.5, -40.], [22., 2., 5.], 0., EDGE);
    g
}
/// Four enamel blades, rooted on a single pivot.
pub(super) fn dial() -> Geo {
    let mut g = Geo::default();
    for (i, (a, b)) in [
        ([-20., 20.], [-11., 20.]),
        ([-2., 20.], [11., 20.]),
        ([25., 19.], [32., 8.]),
        ([33., -2.], [33., -16.]),
    ]
    .into_iter()
    .enumerate()
    {
        let j = i as f32;
        g.poly(&[[-29. + j * 3.1, -8. - j * 2.7], a, b], 0., LIGHT);
    }
    g
}
/// A long double-sided shroud folds over the feed rails for the close weapon.
pub(super) fn jacket(s: f32) -> Geo {
    let mut g = Geo::default();
    g.slab([s * 56., -3., -70.], [46., 91., 306.], 8., BLACK);
    g.slab([s * 57., 7., -74.], [41., 63., 298.], 7., SHADE);
    g.slab([s * 57., 39., -63.], [36., 8., 281.], 2., DECK);
    g.slab([s * 59., 6., 78.], [32., 55., 5.], 3., BLACK);
    for j in 0..3 {
        let y = 21. - j as f32 * 12.;
        g.bar([s * 49., y - 6., 82.], [s * 69., y, 82.], 5., 2., LIGHT);
        g.slab(
            [s * 57., 43., -102. + j as f32 * 39.],
            [42., 5., 12.],
            1.,
            EDGE,
        );
    }
    g.slab([s * 60., 44., -192.], [19., 16., 12.], 2., BLACK);
    g.slab([s * 60., 48., -185.], [12., 6., 2.], 0., LIGHT);
    g
}
pub(super) fn mask() -> Geo {
    let mut g = Geo::default();
    g.slab([0., 0., -20.], [72., 52., 11.], 3., BLACK);
    g.mount(badge(LIGHT), Vec3::new(1., 0., -13.), Quat::IDENTITY, 29.);
    g
}
pub(super) fn hand() -> Geo {
    let mut g = Geo::default();
    // Silhouetted mitten, hooked thumb, two curled knuckles and a short cuff.
    let palm = [
        [-42., -30.],
        [-19., -21.],
        [15., -31.],
        [53., -37.],
        [127., -103.],
        [18., -127.],
        [-31., -94.],
    ];
    g.plate(&palm, 92., 33., BLACK);
    let thumb = [
        [-49., -39.],
        [-42., -28.],
        [-18., -19.],
        [6., -25.],
        [23., -38.],
        [-33., -52.],
        [-46., -48.],
    ];
    g.plate(&thumb, 105., 13., BLACK);
    let rim = [
        [-48., -48.],
        [-51., -40.],
        [-44., -29.],
        [-18., -18.],
        [6., -24.],
        [23., -36.],
        [53., -37.],
        [70., -49.],
    ];
    for p in rim.windows(2) {
        g.bar(
            [p[0][0], p[0][1], 112.],
            [p[1][0], p[1][1], 112.],
            2.14,
            1.3,
            MOON,
        );
    }
    for i in 0..3 {
        let x = -43. + 2.8 * i as f32;
        let y = -51. - i as f32 * 13.;
        g.slab([x + 13., y, 102.], [27., 17., 22.], 5., BLACK);
        g.bar(
            [x + 1., y + 5., 115.],
            [x - 1., y - 3., 115.],
            1.8,
            0.7,
            MOON,
        );
        g.bar([x, y - 3., 115.], [x + 5., y - 8., 115.], 1.8, 0.7, MOON);
    }
    g.bar([-35., -44., 115.], [-28., -45., 115.], 1.4, 0.9, MOON);
    g.bar([-28., -45., 115.], [-20., -66., 115.], 1.5, 0.8, MOON);
    g.bar([-28., -45., 115.], [-23., -38., 115.], 1.5, 0.8, MOON);
    g
}
pub(super) fn flash() -> Geo {
    let mut g = Geo::default();
    for (j, (angle, r)) in [
        (0.23, 148.),
        (0.61, 93.),
        (1.38, 84.),
        (2.07, 102.),
        (2.84, 59.),
        (3.43, 108.),
        (3.88, 72.),
        (4.95, 88.),
        (5.76, 58.),
    ]
    .into_iter()
    .enumerate()
    {
        let u = Vec2::from_angle(angle);
        let edge = u.perp();
        let p = |v: f32, r: f32| (u * v + edge * r).to_array();
        g.poly(
            &[
                p(0., -27.),
                p(r * 0.36, -14.),
                p(r * 1.14, 8.),
                p(r * 0.27, 18.),
            ],
            -2.0,
            if j % 3 == 0 { LIVERY } else { MOON },
        );
        g.poly(&[p(4., -16.), p(r, 5.), p(r * 0.18, 23.)], 0., BONE);
        g.poly(&[p(r, 19.), p(r * 1.31, 23.), p(r * 1.08, 26.)], 1., LIGHT);
    }
    g.wheel([0., 0., 2.], 29., 0., 3., 7, BONE);
    g
}
pub(super) fn casing() -> Geo {
    let mut g = Geo::default();
    g.slab([0., 0., 0.], [8., 19., 8.], 0., LIGHT);
    g.slab([0., -7., 0.], [9., 3., 9.], 0., BLACK);
    g
}

/// Three independently hinged primaries follow the shoulder. The open
/// gaps between their tips keep a banking silhouette legible at distance.
pub(super) fn sentry() -> Geo {
    let mut g = Geo::default();
    // Two deep keels carry both shoulders. The long tail, chest and rising
    // back share a single skin with the widest section around the hit centre.
    heron_fold(
        &mut g,
        [
            [-1.44, -0.46, -0.25],
            [-0.62, 0.26, -0.12],
            [-0.12, 0.30, 0.08],
            [0.40, -0.08, 0.14],
            [0.12, -0.50, 0.08],
            [-0.57, -0.73, -0.09],
        ],
        [-0.19, -0.19, 0.88],
        [-0.20, -0.20, -0.88],
        [DUSK, SHADE, DUSK, BLACK, BLACK, BLACK],
        BLACK,
    );
    g
}

// Splitting a cut around two ridges gives these parts actual volume, even
// when a wing turns edge-on. Mirrored wings have the same outward normals.
fn heron_fold<const N: usize>(
    g: &mut Geo,
    rim: [[f32; 3]; N],
    near: [f32; 3],
    far: [f32; 3],
    inks: [Ink; N],
    reverse: Ink,
) {
    let near = Vec3::from(near);
    let far = Vec3::from(far);
    let rim = rim.map(Vec3::from);
    for (i, &a) in rim.iter().enumerate() {
        let b = rim[(i + 1) % N];
        let (a, b) = if (b - a).cross(near - a).dot(near - far) > 0. {
            (a, b)
        } else {
            (b, a)
        };
        g.face(&[a, b, near], inks[i]);
        g.face(&[b, a, far], reverse);
    }
}

pub(super) fn crown() -> Geo {
    let mut g = Geo::default();
    // The throat folds back towards the breast, then turns sharply forward
    // under the skull. Its lowest corner stays buried through the recoil.
    heron_fold(
        &mut g,
        [
            [-0.62, -0.35, 0.30],
            [-0.38, 0.05, 0.38],
            [-0.09, 0.55, 0.53],
            [0.26, 0.46, 0.66],
            [0.10, 0.14, 0.59],
            [-0.16, -0.37, 0.39],
        ],
        [-0.12, 0.08, 0.77],
        [-0.18, 0.07, 0.04],
        [BLACK, SHADE, DUSK, BLACK, BLACK, DUSK],
        BLACK,
    );
    heron_fold(
        &mut g,
        [
            [-0.27, 0.49, 0.51],
            [0.13, 0.67, 0.53],
            [0.46, 0.53, 0.67],
            [0.58, 0.28, 0.73],
            [0.32, 0.12, 0.64],
            [0.03, 0.21, 0.54],
        ],
        [0.30, 0.34, 0.93],
        [0.22, 0.40, 0.24],
        [SHADE, DUSK, BLACK, BLACK, BLACK, DUSK],
        BLACK,
    );
    // Two ivory facets meet at a short chisel cut. The end retains enough
    // height to keep the last lit pixel joined to the bill at low resolution.
    heron_fold(
        &mut g,
        [
            [0.44, 0.425, 0.65],
            [1.84, -0.095, 1.20],
            [1.95, -0.275, 1.24],
            [0.46, 0.075, 0.70],
            [0.32, 0.26, 0.65],
        ],
        [0.66, 0.19, 0.94],
        [0.61, 0.19, 0.57],
        [BONE, MOON, MOON, SHADE, SHADE],
        LIGHT,
    );
    g
}

pub(super) fn shoulder(s: f32) -> Geo {
    let mut g = Geo::default();
    // From the breast up to the three wrist hinges. A narrow root leaves
    // clear sky between each ascending wing and the sides of the head.
    heron_fold(
        &mut g,
        [
            [-0.27 * s, -0.11, 0.00],
            [0.26 * s, 0.36, -0.10],
            [1.19 * s, 1.12, -0.13],
            [1.27 * s, 0.45, 0.03],
            [0.66 * s, 0.10, 0.09],
            [0.08 * s, -0.17, 0.07],
        ],
        [0.89 * s, 0.55, 0.24],
        [0.76 * s, 0.47, -0.37],
        [DUSK, SHADE, DUSK, BLACK, BLACK, BLACK],
        DUSK,
    );
    g
}

pub(super) fn quill(s: f32, j: usize) -> Geo {
    let mut g = Geo::default();
    // A long leading primary, its shorter neighbour, then a short trailing
    // vane. The wrist hides the roots even at maximum spread.
    // The near wing has the broad triangular flag of the Heron Line mark.
    // The foreshortened far wing tapers into a lower, narrower spear.
    let near_wing = s < 0.;
    let (length, rise, heel, sweep, cap) = if near_wing {
        [
            (1.87, 0.84, -0.36, -0.38, SHADE),
            (1.03, 0.29, -0.24, -0.22, DUSK),
            (0.73, 0.00, -0.20, -0.10, DUSK),
        ][j]
    } else {
        [
            (1.83, 0.35, -0.27, -0.13, SHADE),
            (1.15, 0.11, -0.18, -0.08, DUSK),
            (0.77, -0.04, -0.18, -0.06, DUSK),
        ][j]
    };
    let trailing_corner = if j == 0 { 0.97 } else { 0.54 };
    heron_fold(
        &mut g,
        [
            [-0.27 * s, 0.06, -0.09],
            [0.02 * s, 0.20, -0.09],
            [length * s, rise, sweep],
            [trailing_corner * s, heel + 0.07, 0.075],
            [-0.12 * s, heel, 0.07],
        ],
        [0.22 * s, 0.08, 0.13],
        [0.12 * s, 0.01, -0.20],
        [DUSK, cap, BLACK, BLACK, DUSK],
        BLACK,
    );
    g
}

pub(super) fn talon(s: f32) -> Geo {
    let mut g = Geo::default();
    // Two strokes of the silhouette, a bent hock and a trailing lance of a
    // foot. Stagger the legs in both depth and length at the existing hips.
    let knee = [-0.29 - s * 0.04, -0.41, 0.03 * s];
    let ankle = [-0.50 - s * 0.075, -0.78 + s * 0.035, -0.10 * s];
    let bend = knee[0];
    heron_fold(
        &mut g,
        [
            [-0.12, 0.10, 0.00],
            [0.10, 0.04, 0.00],
            [bend + 0.085, knee[1] - 0.04, knee[2]],
            [bend - 0.088, knee[1] - 0.06, knee[2]],
        ],
        [-0.16, -0.18, 0.11],
        [-0.14, -0.19, -0.13],
        [DUSK, BLACK, BLACK, SHADE],
        BLACK,
    );
    heron_fold(
        &mut g,
        [
            [bend - 0.085, knee[1] + 0.055, knee[2]],
            [bend + 0.087, knee[1] + 0.050, knee[2]],
            [ankle[0] + 0.03, ankle[1], ankle[2]],
            [ankle[0] - 0.25, ankle[1] - 0.15, ankle[2]],
        ],
        [bend - 0.13, -0.60, 0.081 + knee[2]],
        [bend - 0.13, -0.59, -0.086 + knee[2]],
        [DUSK, BLACK, BLACK, DUSK],
        BLACK,
    );
    g
}

pub(super) fn eye() -> Geo {
    let mut g = Geo::default();
    // The flanker banks under its two fixed lenses. Extend the socket
    // backwards into each cheek without moving the lit front plane.
    g.slab([0., 0., -0.047], [0.27, 0.27, 0.33], 0., SIGNAL);
    g
}

pub(super) fn warning() -> Geo {
    let mut g = Geo::default();
    g.poly(
        &[[-0.53, -0.041], [0.61, 0.64], [0.014, -0.13]],
        -0.028,
        BLACK,
    );
    g.poly(
        &[[-0.04, 0.12], [0.48, 0.096], [-0.62, -0.68]],
        -0.028,
        BLACK,
    );
    g.poly(&[[-0.37, 0.00], [0.45, 0.50], [0.03, -0.032]], 0., SIGNAL);
    g.poly(&[[-0.01, 0.06], [0.35, 0.062], [-0.49, -0.55]], 0., SIGNAL);
    g
}

pub(super) fn runner() -> Geo {
    let mut g = Geo::default();
    // In plan the runner is a triangular sled. The two black cheeks sit
    // directly under the rig's independent lenses and bracket a short plow.
    heron_fold(
        &mut g,
        [
            [-1.22, 0.21, -0.22],
            [-0.62, 0.49, -0.48],
            [0.62, 0.49, -0.48],
            [1.22, 0.21, -0.22],
            [0.69, -0.43, -0.08],
            [0.0, -0.59, 0.10],
            [-0.69, -0.43, -0.08],
        ],
        [0., 0.03, 0.84],
        [0., -0.04, -1.05],
        [DUSK, SHADE, DUSK, BLACK, BLACK, BLACK, BLACK],
        BLACK,
    );
    for s in [-1., 1.] {
        heron_fold(
            &mut g,
            [
                [0.10 * s, 0.25, 0.32],
                [1.09 * s, 0.43, 0.02],
                [0.94 * s, 0.04, 0.40],
                [0.55 * s, -0.28, 0.53],
                [0.16 * s, -0.11, 0.59],
            ],
            [0.50 * s, 0.09, 0.96],
            [0.57 * s, 0.05, 0.04],
            [SHADE, DUSK, BLACK, BLACK, DUSK],
            BLACK,
        );
    }
    heron_fold(
        &mut g,
        [
            [0., 0.13, 0.80],
            [0.21, -0.15, 0.68],
            [0., -0.36, 0.66],
            [-0.21, -0.15, 0.68],
        ],
        [0., -0.57, 1.15],
        [0., -0.14, 0.48],
        [BONE, SHADE, DUSK, MOON],
        BLACK,
    );
    g
}

pub(super) fn runner_skid(s: f32) -> Geo {
    let mut g = Geo::default();
    // The wedge sweeps back from one knife toe. On a bank the long outer
    // plane and the open space below the belly show which way it will slide.
    // Its long inboard point stays embedded even at the full 0.39 rad splay.
    heron_fold(
        &mut g,
        [
            [-1.18 * s, 0.66, 0.18],
            [0.20 * s, 0.53, -0.55],
            [0.77 * s, 0.48, -0.76],
            [0.39 * s, -0.37, -0.17],
            [0.19 * s, -0.67, 0.73],
            [-0.49 * s, -0.10, 0.38],
        ],
        [0.17 * s, -0.02, 0.35],
        [0.19 * s, -0.03, -0.47],
        [DUSK, DECK, DUSK, SHADE, BLACK, BLACK],
        BLACK,
    );
    g
}

pub(super) fn shade() -> Geo {
    let mut g = Geo::default();
    g.poly(
        &[
            [-1., -0.03],
            [-0.49, 0.42],
            [0.63, 0.33],
            [1., 0.],
            [0.54, -0.35],
            [-0.43, -0.39],
        ],
        0.,
        DUSK,
    );
    g
}
pub(super) fn plasma() -> Geo {
    let mut g = Geo::default();
    // A long dart with four freestanding fins. The rim stays dark against
    // both the moon and the illuminated parts of the platform.
    for j in 0..4 {
        let axis = Vec2::from_angle(FRAC_PI_2 * j as f32);
        let u = axis.extend(0.);
        let v = axis.perp().extend(0.);
        let p = u * 0.26;
        let q = v * 0.26;
        g.face(&[p * 1.27, q * 1.27, Vec3::new(0., 0., -0.09)], BLACK);
        g.face(
            &[p, q, Vec3::new(0., 0., 0.31)],
            if j % 2 == 0 { SIGNAL } else { LIGHT },
        );
        g.face(&[p, q, Vec3::new(0., 0., -1.42)], SIGNAL);
        g.face(
            &[
                u * 0.39 - v * 0.032,
                u * 0.56,
                u * 0.39 + v * 0.032,
                Vec3::new(0., 0., -0.82) + u * 0.34,
            ],
            SIGNAL,
        );
    }
    g
}
// The point travels along +Z. The long tail folds over two cooler faces,
// so even an end-on fragment reads as a cut flake rather than a square.
pub(super) fn splinter(repair: bool) -> Geo {
    let mut g = Geo::default();
    let nose = Vec3::Z * 0.5;
    let tail = -Vec3::Z * 0.5;
    let keel = [
        Vec3::new(0.52, 0., 0.22),
        Vec3::new(0., 0.28, 0.12),
        Vec3::new(-0.45, 0., 0.22),
        Vec3::new(0., -0.28, 0.12),
    ];
    for i in 0..4 {
        let a = keel[i];
        let b = keel[(i + 1) % 4];
        g.face(&[a, b, nose], LIGHT);
        let shade = if repair {
            BONE
        } else if i.is_multiple_of(2) {
            MOON
        } else {
            SUN
        };
        g.face(&[b, a, tail], shade);
    }
    g
}

pub(super) fn ember(repair: bool) -> Geo {
    let mut g = Geo::default();
    let c = if repair { BONE } else { LIGHT };
    g.slab([0., 0., 0.], [1., 1., 1.], 0., c);
    g
}
pub(super) fn band(ink: Ink) -> Geo {
    let mut g = Geo::default();
    for j in 0..8 {
        let point = |k: f32| Vec2::from_angle((k + j as f32) * TAU / 8.);
        g.poly(
            &[
                point(0.).to_array(),
                point(0.44).to_array(),
                (point(0.44) * 0.92).to_array(),
            ],
            0.,
            ink,
        )
    }
    g
}
pub(super) fn flywheel() -> Geo {
    let mut g = Geo::default();
    g.wheel([0., 0., 0.], 1.90, 1.68, 0.12, 16, BLACK);
    for k in 0..6 {
        let axis = Vec2::from_angle(k as f32 * TAU / 6.);
        g.poly(
            &[
                (axis * 0.21).to_array(),
                (axis * 1.82).to_array(),
                (axis * 1.36 + axis.perp() * 0.63).to_array(),
            ],
            0.,
            BLACK,
        );
    }
    g.wheel([0., 0., 0.], 0.46, 0., 0.2, 12, EDGE);
    g.rotate(Quat::from_rotation_x(FRAC_PI_2));
    g
}

pub(super) fn gate() -> Geo {
    let mut g = Geo::default();
    for s in [-1., 1.] {
        g.slab([5.11 * s, 3.18, 0.], [0.61, 6.35, 0.63], 0., BLACK);
        g.slab([5.11 * s, 2.52, 0.34], [0.34, 4.76, 0.09], 0., DECK);
        g.slab([4.90 * s, 2.51, 0.42], [0.072, 4.68, 0.05], 0., LIGHT);
        g.plate(
            &[
                [s * 5.45, 4.85],
                [s * 4.74, 4.85],
                [s * 3.47, 6.16],
                [s * 5.45, 6.16],
            ],
            0.04,
            0.78,
            BLACK,
        );
        for j in 0..3 {
            let x = 5.1 - 0.44 * j as f32;
            g.poly(
                &[
                    [s * (5.10 - 0.13 * j as f32), 4.97],
                    [s * (x - 0.26), 6.12],
                    [s * x, 6.12],
                ],
                0.45,
                LIGHT,
            );
        }
    }
    g.slab([0., 6.36, 0.], [10.95, 0.68, 0.78], 0., BLACK);
    // Blank casing and the dark reverse stay put when the sign turns over.
    g.slab([0., 6.10, 0.42], [5.28, 1.30, 0.12], 0.13, BLACK);
    g.slab([0., 6.10, 0.49], [4.99, 0.95, 0.03], 0.08, SHADE);
    for s in [-1., 1.] {
        g.slab([s * 4.86, 2.44, 0.49], [0.29, 1.36, 0.09], 0.05, BLACK);
        for j in 0..3 {
            g.slab(
                [s * 4.86, 2.04 + 0.38 * j as f32, 0.55],
                [0.20, 0.22, 0.02],
                0.,
                SHADE,
            );
        }
    }
    g
}
/// Folded feather and a split iris. The pair is legible even with the red ink removed.
pub(super) fn signal_eye() -> Geo {
    let mut g = Geo::default();
    g.poly(
        &[
            [-0.87, 0.],
            [-0.21, 0.44],
            [0.22, 0.44],
            [0.87, 0.],
            [0.22, -0.44],
            [-0.21, -0.44],
        ],
        0.,
        BLACK,
    );
    for s in [-1., 1.] {
        for h in [-1., 1.] {
            g.poly(
                &[
                    [h * 0.70, 0.],
                    [h * 0.15, s * 0.34],
                    [0., s * 0.34],
                    [0., s * 0.23],
                    [h * 0.45, 0.],
                ],
                0.02,
                SIGNAL,
            );
        }
    }
    g.poly(
        &[[-0.18, 0.], [0., 0.22], [0.18, 0.], [0., -0.22]],
        0.04,
        BONE,
    );
    g
}
pub(super) fn relay_plate(wakes: bool) -> Geo {
    let mut g = Geo::default();
    g.slab([0., 6.1, 0.536], [5.11, 1.12, 0.034], 0.08, DUSK);
    for s in [-1., 1.] {
        g.slab([0., 6.1 + 0.54 * s, 0.575], [4.97, 0.058, 0.025], 0., MOON);
        for j in 0..3 {
            g.slab(
                [s * 4.86, 2.04 + 0.38 * j as f32, 0.59],
                [0.20, 0.22, 0.028],
                0.,
                if j == 2 && wakes { SIGNAL } else { LIGHT },
            );
        }
    }
    for i in 0..2 {
        let x = (if wakes { -1.79 } else { -0.57 }) + i as f32 * 0.53;
        g.poly(
            &[
                [x - 0.16, 5.75],
                [x - 0.23, 6.12],
                [x + 0.21, 6.47],
                [x + 0.25, 6.15],
            ],
            0.58,
            BONE,
        );
        g.bar(
            [x - 0.23, 5.69, 0.60],
            [x + 0.13, 6.30, 0.60],
            0.063,
            0.016,
            BONE,
        );
    }
    let plus = if wakes { -0.17 } else { 0.52 };
    g.slab([plus, 6.12, 0.58], [0.56, 0.13, 0.012], 0., MOON);
    g.slab([plus, 6.12, 0.606], [0.13, 0.56, 0.012], 0., MOON);
    if wakes {
        g.mount(
            signal_eye(),
            Vec3::new(1.25, 6.10, 0.63),
            Quat::IDENTITY,
            1.12,
        );
    }
    for k in -6..=6 {
        g.slab(
            [k as f32 * 0.68, 0.035, 0.],
            [0.46, 0.052, 0.43],
            0.,
            if wakes && k % 4 == 0 { SIGNAL } else { LIGHT },
        );
    }
    g
}
pub(super) fn portal_leaf(s: f32) -> Geo {
    let mut g = Geo::default();
    g.slab([s * 1.63, 2.36, 0.], [3.28, 4.72, 0.28], 0., DUSK);
    g.slab([s * 1.66, 3.16, 0.16], [2.46, 2., 0.08], 0.13, BLACK);
    g.slab([s * 1.66, 3.16, 0.21], [2.23, 1.79, 0.08], 0.11, MOON);
    g.slab([s * 0.145, 2.36, 0.19], [0.075, 4.72, 0.07], 0., LIGHT);
    g.slab([s * 0.56, 1.63, 0.19], [0.15, 0.55, 0.14], 0., EDGE);
    g.slab([s * 1.64, 0.58, 0.19], [3.24, 0.13, 0.08], 0., MOON);
    g
}
/// One carriage side. The same relief is used on the live departure train.
pub(super) fn coach() -> Geo {
    let mut g = Geo::default();
    g.slab([0., 2.55, -1.34], [29., 6.6, 2.68], 0.47, BLACK);
    g.slab([0., 5.88, -1.33], [28.21, 0.14, 2.3], 0., DECK);
    for k in -5..=5 {
        let x = k as f32 * 2.52;
        g.slab(
            [x, 3.90, 0.042],
            [1.84, 1.92, 0.062],
            0.08,
            if k == -4 || k == 3 { MOON } else { LIGHT },
        );
    }
    for x in [-12.6, -1.26, 10.1] {
        g.mount(badge(MOON), Vec3::new(x, 1.65, 0.11), Quat::IDENTITY, 1.82);
    }
    g.slab([0., 2.74, 0.07], [28.45, 0.30, 0.08], 0., LIVERY);
    g.slab([0., 0.47, 0.03], [28.4, 0.143, 0.14], 0., MOON);
    g.slab([14.35, 2.78, 0.062], [0.089, 4.39, 0.084], 0., MOON);
    g
}
/// Lamps share one pair of lenses on either side of the enamel bird.
pub(super) fn platform_lamps(row: usize, lit: bool) -> Geo {
    let mut g = Geo::default();
    for s in [-1., 1.] {
        let x = s * (1.56 + 0.57 * row as f32);
        if lit {
            g.slab([x, 5.26, 0.369], [0.34, 0.39, 0.058], 0.047, LIGHT);
        } else {
            g.slab([x, 5.26, 0.292], [0.46, 0.57, 0.082], 0.058, SHADE);
        }
    }
    g
}
/// Shallow relief between the outside wall and the back of the sliding leaves.
/// The pale glazing frames the aisle, with dark overhead hand straps and a bench.
fn compartment(g: &mut Geo) {
    g.slab([0., 2.4, -0.39], [6.82, 4.9, 0.18], 0., SHADE);
    for s in [-1., 1.] {
        g.slab([s * 1.64, 3.19, -0.255], [3.05, 2.39, 0.05], 0.11, BLACK);
        g.slab([s * 1.64, 3.19, -0.19], [2.83, 2.19, 0.04], 0.11, LIGHT);
        g.slab([s * 1.64, 2.35, -0.14], [2.82, 0.14, 0.03], 0., MOON);
        g.slab([s * 2.74, 2.31, 0.24], [0.10, 4.44, 0.08], 0., EDGE);
        g.slab([s * 2.71, 2.37, 0.30], [0.048, 4.39, 0.03], 0., LIGHT);
        for x in [s * 0.74, s * 2.07] {
            g.slab([x, 4.04, 0.088], [0.088, 0.58, 0.07], 0., BLACK);
            for t in [-1., 1.] {
                g.bar(
                    [x, 3.81, 0.09],
                    [x + t * 0.21, 3.46, 0.09],
                    0.081,
                    0.055,
                    BLACK,
                );
            }
            g.slab([x, 3.445, 0.09], [0.47, 0.087, 0.058], 0., DUSK);
        }
    }
    g.slab([0., 4.35, 0.12], [6.65, 0.128, 0.113], 0., BLACK);
    g.slab([0., 1.38, -0.198], [6.02, 1.05, 0.14], 0.14, BLACK);
    for x in [-1.66, 0., 1.66] {
        g.slab([x, 1.43, -0.055], [1.59, 0.79, 0.09], 0.088, LIVERY);
    }
    g.mount(
        badge(LIGHT),
        Vec3::new(0., 1.43, 0.018),
        Quat::IDENTITY,
        0.71,
    );
    g.slab([0., 0.951, 0.01], [5.36, 0.19, 0.36], 0.041, SIGNAL);
    g.slab([0., 0.76, 0.03], [5.43, 0.19, 0.38], 0., BLACK);
    g.slab([0., 0.606, 0.03], [5.26, 0.062, 0.27], 0., EDGE);
}
pub(super) fn platform() -> Geo {
    let mut g = Geo::default();
    for s in [-1., 1.] {
        g.mount(coach(), Vec3::new(s * 17.82, 0., 0.), Quat::IDENTITY, 1.);
        g.slab([s * 3.45, 2.37, 0.17], [0.21, 4.83, 0.39], 0., EDGE);
    }
    g.slab([0., 5.26, -0.46], [7.38, 1.27, 1.44], 0.01, BLACK);
    g.mount(
        badge(LIGHT),
        Vec3::new(0., 5.29, 0.30),
        Quat::IDENTITY,
        1.12,
    );
    for i in 0..3 {
        g.mount(platform_lamps(i, false), Vec3::ZERO, Quat::IDENTITY, 1.);
    }
    compartment(&mut g);
    g.slab([0., 0.09, 0.73], [7.3, 0.16, 2.08], 0., BLACK);
    g.slab([0., 0.18, 1.54], [7.2, 0.03, 0.12], 0., LIGHT);
    g
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_enamel_part_has_valid_print_coordinates() {
        for part in [
            badge(BONE),
            housing(),
            rail(1.),
            bolt(),
            dial(),
            jacket(-1.),
            mask(),
            hand(),
            flash(),
            casing(),
            sentry(),
            crown(),
            quill(1., 2),
            shoulder(-1.),
            eye(),
            warning(),
            talon(1.),
            runner(),
            runner_skid(-1.),
            shade(),
            plasma(),
            ember(true),
            splinter(false),
            splinter(true),
            band(SIGNAL),
            flywheel(),
            gate(),
            portal_leaf(-1.),
            coach(),
            platform(),
        ] {
            part.verify();
        }
    }
}
