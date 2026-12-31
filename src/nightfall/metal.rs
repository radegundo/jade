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
// An octagon cut through two stations along the barrel. In each section
// specify centre, half width, half height and the size of the chamfer.
// Winding starts on the top flat and turns toward the player's left.
fn section([x, y, z, w, h, e]: [f32; 6]) -> [Vec3; 8] {
    debug_assert!(e > 0. && w > e && h > e);
    [
        [w - e, h],
        [-w + e, h],
        [-w, h - e],
        [-w, -h + e],
        [-w + e, -h],
        [w - e, -h],
        [w, -h + e],
        [w, h - e],
    ]
    .map(|[dx, dy]| Vec3::new(x + dx, y + dy, z))
}
fn flats(g: &mut Geo, fore: [Vec3; 8], aft: [Vec3; 8], sides: [Ink; 8], end: Ink) {
    for (i, col) in sides.into_iter().enumerate() {
        let j = (i + 1) % 8;
        g.face(&[fore[i], fore[j], aft[j], aft[i]], col);
    }
    g.face(&aft, end);
}
fn forging(g: &mut Geo, a: [f32; 6], b: [f32; 6], sides: [Ink; 8], end: Ink) {
    let mut fore = section(a);
    flats(g, fore, section(b), sides, end);
    fore.reverse();
    g.face(&fore, BLACK);
}

// The end of the barrel is a hollow lip with a deep, blind recess. A black
// disc on a solid octagon would disappear against the barrel in profile.
fn barrel(g: &mut Geo, a: [f32; 6], b: [f32; 6], sides: [Ink; 8], r: f32) {
    let face = section(a);
    flats(g, face, section(b), sides, DUSK);
    let [x, y, z, ..] = a;
    let rim = section([x, y, z, r, r, 0.59 * r]);
    let mut throat = section([x, y, z + 12., r - 1., r - 1., 0.55 * r]);
    for i in 0..8 {
        let j = (i + 1) % 8;
        g.face(
            &[face[i], rim[i], rim[j], face[j]],
            [MIST, DECK, SHADE, DUSK, SHADE, DUSK, SHADE, DECK][i],
        );
        g.face(
            &[rim[j], rim[i], throat[i], throat[j]],
            if (3..=4).contains(&i) { DUSK } else { BLACK },
        );
    }
    throat.reverse();
    g.face(&throat, BLACK);
}

const STEEL: [Ink; 8] = [MIST, EDGE, SHADE, DUSK, BLACK, BLACK, DUSK, DECK];
const IRON: [Ink; 8] = [DECK, SHADE, DUSK, BLACK, BLACK, BLACK, DUSK, SHADE];
const GOLD: [Ink; 8] = [BRONZE, HONEY, BRONZE, PATINA, BLACK, PATINA, PATINA, BRONZE];

pub(super) fn housing() -> Geo {
    let mut g = Geo::default();
    // The slot at the top of the drum meets the bore. Keep the muzzle on
    // the same point used for aiming and for the start of the flash.
    barrel(
        &mut g,
        [0., 0., -241., 20., 20., 5.],
        [0., 0., -68., 26., 24., 6.],
        STEEL,
        12.,
    );
    forging(
        &mut g,
        [0., 0., -228., 22., 22., 5.],
        [0., 0., -217., 23., 23., 6.],
        IRON,
        BLACK,
    );
    g.slab([0., 28., -227.], [9., 17., 12.], 0., BLACK);
    g.slab([0., 29., -220.], [5., 7., 3.], 0., HONEY);
    // Two cheeks, top strap and bottom strap form the rectangular window.
    // The two bearing faces stop at -61 and +32. Nothing on the extractor
    // travels through the brass when the hammer moves.
    forging(
        &mut g,
        [0., -9., -88., 25., 32., 7.],
        [0., -18., -61., 34., 40., 11.],
        IRON,
        DUSK,
    );
    forging(
        &mut g,
        [0., -18., 32., 35., 40., 11.],
        [0., -7., 80., 21., 28., 6.],
        [DECK, SHADE, PATINA, DUSK, BLACK, BLACK, DUSK, SHADE],
        DUSK,
    );
    forging(
        &mut g,
        [0., 19., -71., 12., 6., 2.],
        [0., 19., 46., 16., 6., 2.],
        IRON,
        DUSK,
    );
    forging(
        &mut g,
        [0., -56., -75., 17., 5., 2.],
        [0., -56., 50., 19., 5., 2.],
        IRON,
        BLACK,
    );
    // The axle and both ends of the stock are solid even from below.
    g.wheel([0., -19., -11.], 7., 0., 109., 8, DUSK);
    forging(
        &mut g,
        [0., -37., 32., 22., 23., 8.],
        [1., -82., 87., 23., 27., 9.],
        IRON,
        BLACK,
    );
    let mut stock = Geo::default();
    stock.plate(
        &[[35., -46.], [73., -35.], [111., -124.], [65., -128.]],
        0.,
        40.,
        DUSK,
    );
    stock.plate(
        &[[40., -51.], [70., -44.], [102., -115.], [68., -118.]],
        0.,
        43.,
        WINE,
    );
    stock.plate(
        &[[61., -120.], [108., -118.], [112., -132.], [65., -134.]],
        0.,
        46.,
        BLACK,
    );
    // Three sides leave a real opening at the trigger guard.
    stock.bar([-31., -55., 0.], [-17., -86., 0.], 9., 18., SHADE);
    stock.bar([-19., -84., 0.], [55., -84., 0.], 8., 19., DUSK);
    stock.bar([24., -57., 0.], [15., -75., 0.], 8., 13., PATINA);
    stock.wheel([59., -25., 0.], 5.5, 0., 57., 7, BRONZE);
    g.mount(stock, Vec3::ZERO, Quat::from_rotation_y(-FRAC_PI_2), 1.);
    g
}

pub(super) fn rail(s: f32) -> Geo {
    let mut g = Geo::default();
    // The two slides run into the front cheek. Even the longer throw
    // finishes 2 mm in front of the window.
    forging(
        &mut g,
        [s * 16., -13., -201., 5., 8., 2.],
        [s * 19., -13., -93., 7., 13., 3.],
        IRON,
        BLACK,
    );
    forging(
        &mut g,
        [s * 19., -6., -115., 8., 17., 5.],
        [s * 19., -7., -88., 10., 21., 6.],
        STEEL,
        PATINA,
    );
    g
}

pub(super) fn bolt() -> Geo {
    let mut g = Geo::default();
    forging(
        &mut g,
        [0., 29., -75., 10., 5., 2.],
        [0., 26., 55., 14., 6., 2.],
        IRON,
        BLACK,
    );
    // A short spur with a visible thumb shelf above the recoil shield.
    forging(
        &mut g,
        [0., 17., 41., 9., 10., 3.],
        [0., 40., 77., 8., 10., 3.],
        STEEL,
        DECK,
    );
    forging(
        &mut g,
        [0., 43., 70., 10., 6., 2.],
        [0., 39., 96., 11., 6., 2.],
        STEEL,
        SHADE,
    );
    g
}

pub(super) fn dial() -> Geo {
    let mut g = Geo::default();
    // Eight flats and eight mouths on a 19 mm pitch circle. The rotation
    // axis is one pitch radius below the sight line. Leave daylight along
    // the sides of the frame as the cylinder indexes to the next chamber.
    forging(
        &mut g,
        [0., 0., -59., 28., 28., 16.5],
        [0., 0., 23., 28., 28., 16.5],
        [BRONZE, HONEY, BRONZE, PATINA, BLACK, PATINA, BRONZE, BRONZE],
        PATINA,
    );
    forging(
        &mut g,
        [0., 0., 19., 29., 29., 17.],
        [0., 0., 28., 29., 29., 17.],
        IRON,
        BRONZE,
    );
    for i in 0..8 {
        let q = Quat::from_rotation_z(i as f32 * TAU / 8.);
        let mut cut = Geo::default();
        cut.plate(
            &[[-4., -48.], [4., -48.], [4., -18.], [0., -13.], [-4., -18.]],
            0.,
            1.4,
            PATINA,
        );
        g.mount(
            cut,
            q * Vec3::Y * 28.,
            q * Quat::from_rotation_x(FRAC_PI_2),
            1.,
        );
        let pin = q * (Vec3::Y * 19.);
        g.wheel([pin.x, pin.y, 29.], 4.6, 0., 3., 5, HONEY);
        g.wheel([pin.x, pin.y, -59.4], 6.1, 0., 1.4, 6, BLACK);
    }
    g
}

/// The Kiln's two mantles hinge away from the receiver to reload.
pub(super) fn jacket(s: f32) -> Geo {
    let mut g = Geo::default();
    let x = s * 50.;
    barrel(
        &mut g,
        [x, 0., -242., 23., 25., 14.],
        [x, 1., 56., 29., 31., 15.],
        IRON,
        14.,
    );
    forging(
        &mut g,
        [x, 0., -228., 25., 27., 14.],
        [x, 0., -213., 26., 28., 15.],
        STEEL,
        SHADE,
    );
    forging(
        &mut g,
        [x, 0., -107., 30., 33., 16.],
        [x, 1., 54., 32., 35., 18.],
        GOLD,
        PATINA,
    );
    forging(
        &mut g,
        [x, 1., 35., 34., 38., 18.],
        [x, 0., 75., 33., 36., 17.],
        IRON,
        DUSK,
    );
    forging(
        &mut g,
        [x, 0., 72., 24., 26., 13.],
        [x, 0., 80., 21., 23., 11.],
        STEEL,
        BLACK,
    );
    g.slab([x, 32., -199.], [9., 14., 14.], 0., BLACK);
    g.slab([x, 36., -191.], [6., 5., 3.], 0., HONEY);
    g
}

pub(super) fn mask() -> Geo {
    let mut g = Geo::default();
    // The Kiln replaces the drum with a travelling saddle for both wings.
    forging(
        &mut g,
        [0., -23., -187., 35., 31., 9.],
        [0., -20., -100., 37., 33., 10.],
        IRON,
        BLACK,
    );
    forging(
        &mut g,
        [0., -4., -101., 31., 37., 10.],
        [0., -5., -39., 30., 31., 12.],
        STEEL,
        DUSK,
    );
    g.plate(
        &[[-10., 6.], [0., 15.], [10., 6.], [0., -11.]],
        -37.,
        5.,
        WINE,
    );
    g.poly(&[[-10., 6.], [0., 15.], [0., -11.]], -34., SUN);
    g
}

pub(super) fn hand() -> Geo {
    let mut g = Geo::default();
    let leather = [SHADE, DECK, DUSK, BLACK, BLACK, BLACK, BLACK, DUSK];
    // Palm cupped around the grip, with the knuckle line falling away
    // from the barrel. The thumb cuts diagonally across the recoil shield.
    forging(
        &mut g,
        [-3., -52., 27., 37., 24., 10.],
        [5., -61., 120., 46., 32., 16.],
        leather,
        BLACK,
    );
    for i in 0..3 {
        let y = -44. - i as f32 * 14.;
        forging(
            &mut g,
            [-19., y + 6., 20., 19., 9., 5.],
            [-27., y, 75., 17., 10., 6.],
            leather,
            DUSK,
        );
    }
    forging(
        &mut g,
        [-39., -20., 47., 11., 13., 6.],
        [-32., -25., 90., 15., 12., 6.],
        leather,
        DUSK,
    );
    forging(
        &mut g,
        [-32., -25., 83., 14., 11., 6.],
        [8., -48., 121., 18., 20., 8.],
        leather,
        BLACK,
    );
    // Splayed cuff and coat. The shaft continues below the camera so the
    // wrist cannot come loose from the edge during recoil and recovery.
    forging(
        &mut g,
        [10., -62., 88., 41., 31., 14.],
        [36., -78., 136., 50., 43., 17.],
        IRON,
        BLACK,
    );
    forging(
        &mut g,
        [20., -72., 110., 49., 39., 13.],
        [36., -80., 141., 54., 43., 14.],
        [LIVERY, WINE, WINE, BLACK, BLACK, BLACK, WINE, LIVERY],
        WINE,
    );
    forging(
        &mut g,
        [35., -80., 138., 51., 40., 15.],
        [121., -163., 224., 74., 51., 19.],
        [DUSK, WINE, DUSK, BLACK, BLACK, BLACK, BLACK, DUSK],
        BLACK,
    );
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
    // Two keels run to a long triangular stern. Its upper face catches
    // moonlight from either side. The belly stays dark against the legs.
    heron_fold(
        &mut g,
        [
            [-1.52, -0.49, -0.29],
            [-0.62, 0.18, -0.15],
            [-0.18, 0.24, 0.07],
            [0.46, -0.12, 0.14],
            [0.07, -0.53, 0.08],
            [-0.57, -0.68, -0.10],
        ],
        [-0.22, -0.18, 0.84],
        [-0.26, -0.16, -0.84],
        [SHADE, SHADE, DUSK, BLACK, BLACK, DUSK],
        [DUSK, SHADE, SHADE, DUSK, BLACK, BLACK],
    );
    g
}

// Each pair of coloured cuts meets at the outline. The two ridges below
// that outline give the blades thickness, even when banked past edge-on.
fn heron_fold<const N: usize>(
    g: &mut Geo,
    rim: [[f32; 3]; N],
    near: [f32; 3],
    far: [f32; 3],
    face: [Ink; N],
    back: [Ink; N],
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
        g.face(&[a, b, near], face[i]);
        g.face(&[b, a, far], back[i]);
    }
}

pub(super) fn crown() -> Geo {
    let mut g = Geo::default();
    // Tuck the throat into the keel, pinch it at the bend, then send a
    // high nape into the brow. The opening above the breast reads in flight.
    heron_fold(
        &mut g,
        [
            [-0.54, -0.31, 0.12],
            [-0.40, 0.14, 0.32],
            [-0.11, 0.59, 0.49],
            [0.22, 0.45, 0.62],
            [0.00, 0.12, 0.50],
            [-0.13, -0.30, 0.19],
        ],
        [-0.21, 0.13, 0.65],
        [-0.20, 0.09, 0.04],
        [DUSK, SHADE, SHADE, DUSK, BLACK, BLACK],
        [DUSK, DECK, SHADE, BLACK, BLACK, DUSK],
    );
    heron_fold(
        &mut g,
        [
            [-0.34, 0.46, 0.47],
            [0.19, 0.73, 0.55],
            [0.55, 0.53, 0.67],
            [0.71, 0.25, 0.75],
            [0.38, 0.08, 0.66],
            [0.01, 0.21, 0.54],
        ],
        [0.32, 0.34, 0.94],
        [0.29, 0.36, 0.21],
        [SHADE, DUSK, BLACK, BLACK, BLACK, DUSK],
        [SHADE, DUSK, BLACK, BLACK, BLACK, DUSK],
    );
    // The opposite cheek has one inset lens. It rides on the enamel
    // plate so a sleeping bird has no amber glint on either side.
    heron_fold(
        &mut g,
        [
            [0.17, 0.44, 0.205],
            [0.37, 0.45, 0.216],
            [0.39, 0.29, 0.225],
            [0.18, 0.28, 0.220],
        ],
        [0.28, 0.36, 0.42],
        [0.28, 0.36, 0.18],
        [BLACK; 4],
        [SIGNAL; 4],
    );
    // Leave a black bridge between the animated lens and the short,
    // oblique root of the bill. A chisel cut stops the last pixel floating.
    heron_fold(
        &mut g,
        [
            [0.59, 0.38, 0.70],
            [1.95, -0.135, 1.26],
            [2.05, -0.34, 1.30],
            [0.57, 0.06, 0.73],
            [0.44, 0.23, 0.66],
        ],
        [0.76, 0.19, 0.98],
        [0.74, 0.19, 0.55],
        [BONE, MOON, MOON, DUSK, DUSK],
        [LIGHT, LIGHT, MOON, BLACK, BLACK],
    );
    g
}

pub(super) fn shoulder(s: f32) -> Geo {
    let mut g = Geo::default();
    // A pinched root opens into a broad knuckle. Both faces of the
    // leading edge carry the same pale ridge over the wrist.
    heron_fold(
        &mut g,
        [
            [-0.27 * s, -0.10, 0.00],
            [0.30 * s, 0.28, -0.10],
            [1.17 * s, 1.10, -0.12],
            [1.28 * s, 0.45, 0.05],
            [0.70 * s, 0.14, 0.16],
            [0.09 * s, -0.15, 0.05],
        ],
        [0.91 * s, 0.48, 0.34],
        [0.81 * s, 0.49, -0.41],
        [DUSK, DECK, SHADE, BLACK, BLACK, BLACK],
        [DUSK, SHADE, DUSK, DUSK, BLACK, BLACK],
    );
    g
}

pub(super) fn quill(s: f32, j: usize) -> Geo {
    let mut g = Geo::default();
    // One long pennant and a cleft in the trailing edge. The far wing
    // sweeps towards us so both tips clear the head on the upstroke.
    let (length, rise, heel, sweep, cap) = if s < 0. {
        [
            (2.03, 0.60, -0.36, -0.24, SHADE),
            (1.07, 0.21, -0.24, -0.12, DUSK),
            (0.72, -0.03, -0.19, 0.07, BLACK),
        ][j]
    } else {
        [
            (2.02, 0.19, -0.31, 0.27, SHADE),
            (1.18, 0.07, -0.21, 0.15, DUSK),
            (0.73, -0.07, -0.18, 0.08, BLACK),
        ][j]
    };
    let trailing_corner = if j == 0 { 1.28 } else { 0.53 };
    let rim = if j == 0 {
        [
            [-0.28 * s, 0.17, -0.09],
            [(length - 0.09) * s, rise + 0.07, sweep - 0.03],
            [length * s, rise - 0.045, sweep + 0.03],
            [trailing_corner * s, heel + 0.06, 0.10],
            [-0.12 * s, heel, 0.07],
        ]
    } else {
        [
            [-0.27 * s, 0.06, -0.09],
            [0.02 * s, 0.20, -0.09],
            [length * s, rise, sweep],
            [trailing_corner * s, heel + 0.06, 0.10],
            [-0.12 * s, heel, 0.07],
        ]
    };
    heron_fold(
        &mut g,
        rim,
        [0.32 * s, 0.06, 0.20],
        [0.14 * s, 0.02, -0.25],
        [cap, cap, DUSK, BLACK, BLACK],
        [cap, cap, BLACK, BLACK, DUSK],
    );
    g
}

pub(super) fn talon(s: f32) -> Geo {
    let mut g = Geo::default();
    // Opposed hocks open a triangular gap. The near foot extends lower,
    // while the far one reaches back and turns out of the side silhouette.
    let bend = -0.30 + s * 0.06;
    let heel = -0.46 + s * 0.06;
    let toe = -0.69 + s * 0.10;
    let down = -0.92 - s * 0.075;
    heron_fold(
        &mut g,
        [
            [-0.13, 0.12, 0.00],
            [0.10, 0.04, 0.00],
            [bend + 0.09, -0.44, 0.05 * s],
            [bend - 0.10, -0.46, 0.05 * s],
        ],
        [0.5 * bend, -0.21, 0.13],
        [0.5 * bend, -0.20, -0.13],
        [DUSK, BLACK, BLACK, SHADE],
        [DUSK, DUSK, BLACK, SHADE],
    );
    heron_fold(
        &mut g,
        [
            [bend - 0.115, -0.35, 0.05 * s],
            [bend + 0.092, -0.36, 0.05 * s],
            [heel + 0.06, down + 0.13, 0.12 * s],
            [toe, down, 0.17 * s],
        ],
        [bend - 0.145, -0.62, 0.14 + 0.07 * s],
        [bend - 0.145, -0.62, -0.14 + 0.07 * s],
        [DUSK, BLACK, BLACK, DUSK],
        [BLACK, BLACK, DUSK, SHADE],
    );
    g
}

pub(super) fn eye() -> Geo {
    let mut g = Geo::default();
    // A square signal over a dark tapered socket. The rear stays sunk
    // in the cheek as the runner banks under the two level lenses.
    let face = [
        [-0.165, -0.176, 0.10],
        [0.165, -0.176, 0.10],
        [0.17, 0.176, 0.10],
        [-0.17, 0.176, 0.10],
    ]
    .map(Vec3::from);
    let base = [
        [-0.10, -0.135, -0.31],
        [0.10, -0.135, -0.31],
        [0.10, 0.135, -0.31],
        [-0.10, 0.135, -0.31],
    ]
    .map(Vec3::from);
    g.face(&face, SIGNAL);
    g.face(&[base[3], base[2], base[1], base[0]], BLACK);
    for i in 0..4 {
        let j = (i + 1) % 4;
        g.face(&[base[i], base[j], face[j]], BLACK);
        g.face(
            &[base[i], face[j], face[i]],
            if i == 0 { BLACK } else { SIGNAL },
        );
    }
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
    // A low swept sled. From behind a raised centre seam descends to
    // two dark haunches. The centre of mass still rolls between the skids.
    heron_fold(
        &mut g,
        [
            [-1.23, 0.18, -0.19],
            [-0.59, 0.55, -0.41],
            [0.59, 0.55, -0.41],
            [1.23, 0.18, -0.19],
            [0.69, -0.40, -0.05],
            [0.0, -0.52, 0.10],
            [-0.69, -0.40, -0.05],
        ],
        [0., -0.02, 0.82],
        [0., 0.12, -1.32],
        [DUSK, SHADE, DUSK, BLACK, BLACK, BLACK, BLACK],
        [DUSK, DECK, DUSK, BLACK, DUSK, BLACK, BLACK],
    );
    for s in [-1., 1.] {
        heron_fold(
            &mut g,
            [
                [0.11 * s, 0.22, 0.31],
                [1.15 * s, 0.49, -0.08],
                [0.92 * s, 0.04, 0.43],
                [0.53 * s, -0.31, 0.55],
                [0.14 * s, -0.11, 0.57],
            ],
            [0.50 * s, 0.07, 0.95],
            [0.56 * s, 0.06, 0.03],
            [DECK, DUSK, BLACK, BLACK, SHADE],
            [DUSK, SHADE, BLACK, BLACK, BLACK],
        );
    }
    // A short, downturned ram leaves the two level lights well apart.
    heron_fold(
        &mut g,
        [
            [0., 0.12, 0.80],
            [0.23, -0.08, 0.67],
            [0., -0.39, 0.64],
            [-0.23, -0.08, 0.67],
        ],
        [0., -0.74, 1.48],
        [0., -0.13, 0.45],
        [BONE, SHADE, DUSK, MOON],
        [DUSK, BLACK, BLACK, DUSK],
    );
    g
}

pub(super) fn runner_skid(s: f32) -> Geo {
    let mut g = Geo::default();
    // From above, a folded delta. From below, two thin forward toes.
    // Keep the high inboard spur deep in the chassis at full splay.
    heron_fold(
        &mut g,
        [
            [-1.18 * s, 0.66, 0.18],
            [0.15 * s, 0.57, -0.61],
            [0.90 * s, 0.56, -0.93],
            [0.46 * s, -0.29, -0.21],
            [0.26 * s, -0.72, 0.84],
            [-0.43 * s, -0.07, 0.35],
        ],
        [0.18 * s, 0.01, 0.43],
        [0.14 * s, -0.06, -0.55],
        [DUSK, DECK, DUSK, SHADE, BLACK, BLACK],
        [SHADE, SHADE, DUSK, BLACK, DUSK, BLACK],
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
    // The local negative Z face looks out from the boiler. Keep the rim
    // unbroken, with a bright edge and a dark return into the six vents.
    let rim = |k: usize, r: f32, z: f32| {
        let v = Vec2::from_angle(TAU * (k % 12) as f32 / 12.);
        (v * r).extend(z)
    };
    for k in 0..12 {
        let ring = |i| {
            [
                rim(i, 1.90, 0.088),
                rim(i, 1.90, -0.096),
                rim(i, 1.68, -0.096),
                rim(i, 1.68, 0.088),
            ]
        };
        let a = ring(k);
        let b = ring(k + 1);
        for (i, c) in [DUSK, DECK, BLACK, SHADE].into_iter().enumerate() {
            let j = (i + 1) % 4;
            g.face(&[a[i], a[j], b[j], b[i]], c);
        }
    }
    for k in 0..6 {
        let axis = Vec2::from_angle(k as f32 * TAU / 6.);
        // Pitch the paddles across their chord. Both tips bite the rim
        // and the broad heel continues behind the hub.
        let paddle = |u: f32, v: f32, z: f32| (axis * u + axis.perp() * v).extend(z + v * 0.14);
        let a = paddle(0.26, -0.085, -0.07);
        let b = paddle(1.76, -0.13, -0.07);
        let c = paddle(1.59, 0.62, -0.07);
        let d = paddle(0.33, 0.16, -0.07);
        let h = Vec3::Z * 0.065;
        g.face(&[d, c, b, a], SHADE);
        g.face(&[a + h, b + h, c + h, d + h], DUSK);
        g.face(&[a, b, b + h, a + h], DECK);
        g.face(&[b, c, c + h, b + h], BLACK);
        g.face(&[c, d, d + h, c + h], BLACK);
        g.face(&[d, a, a + h, d + h], DUSK);
    }
    // Local +Z points into the wall after the quarter turn. The spindle
    // reaches past its face at Y 16.06 throughout the spin.
    g.wheel([0., 0., 0.17], 0.235, 0., 0.38, 8, BLACK);
    g.wheel([0., 0., -0.01], 0.48, 0., 0.28, 8, DUSK);
    g.wheel([0., 0., -0.17], 0.34, 0., 0.09, 6, EDGE);
    g.wheel([0., 0., -0.215], 0.17, 0., 0.088, 6, PATINA);
    g.rotate(Quat::from_rotation_x(FRAC_PI_2));
    g
}

// A convex casting with separate face, edge and back inks. Reflecting a
// bracket also reverses its cut, so put the front vertices back in order.
fn relay_cast<const N: usize>(g: &mut Geo, xy: [[f32; 2]; N], z: [f32; 2], ink: [Ink; 3]) {
    let mut face = xy.map(|[x, y]| Vec3::new(x, y, z[1]));
    if (face[1] - face[0]).cross(face[2] - face[0]).z < 0. {
        face.reverse();
    }
    let mut back = face.map(|v| Vec3::new(v.x, v.y, z[0]));
    for i in 0..N {
        let j = (i + 1) % N;
        g.face(&[back[i], back[j], face[j], face[i]], ink[1]);
    }
    g.face(&face, ink[0]);
    back.reverse();
    g.face(&back, ink[2]);
}

pub(super) fn gate() -> Geo {
    let mut g = Geo::default();
    // The columns have a heavy foot and a thinner recessed web. All of
    // the side lights sit in this ironwork, clear of the crossing.
    for s in [-1., 1.] {
        relay_cast(
            &mut g,
            [
                [4.91 * s, 0.005],
                [5.385 * s, 0.005],
                [5.385 * s, 6.32],
                [4.955 * s, 6.32],
            ],
            [-0.315, 0.315],
            [BLACK, DUSK, SHADE],
        );
        relay_cast(
            &mut g,
            [
                [4.81 * s, 0.008],
                [5.41 * s, 0.008],
                [5.41 * s, 1.20],
                [4.85 * s, 0.89],
            ],
            [-0.365, 0.37],
            [SHADE, BLACK, DUSK],
        );
        g.slab([5.13 * s, 2.77, 0.328], [0.32, 4.35, 0.111], 0., DECK);
        g.slab([4.99 * s, 2.60, 0.39], [0.108, 4.53, 0.094], 0., MOON);
        g.slab([5.18 * s, 2.90, -0.32], [0.145, 4.60, 0.081], 0., DUSK);
        // Swing the shoulder diagonally from the column into the girder.
        relay_cast(
            &mut g,
            [
                [s * 5.45, 4.85],
                [s * 4.74, 4.85],
                [s * 3.47, 6.16],
                [s * 5.45, 6.16],
            ],
            [-0.355, 0.43],
            [BLACK, SHADE, DUSK],
        );
        for j in 0..3 {
            let x = 5.24 - 0.38 * j as f32;
            relay_cast(
                &mut g,
                [
                    [s * (5.17 - 0.155 * j as f32), 5.00],
                    [s * (x - 0.22), 6.08],
                    [s * x, 6.08],
                ],
                [0.39, 0.46],
                [LIGHT, DECK, BLACK],
            );
        }
        // The narrow reverse brace belongs to the stationary structure.
        relay_cast(
            &mut g,
            [
                [5.26 * s, 5.02],
                [4.98 * s, 5.02],
                [3.96 * s, 6.07],
                [4.62 * s, 6.07],
            ],
            [-0.392, -0.31],
            [DUSK, BLACK, SHADE],
        );
    }
    relay_cast(
        &mut g,
        [
            [-5.475, 6.02],
            [5.475, 6.02],
            [5.475, 6.56],
            [5.27, 6.70],
            [-5.27, 6.70],
            [-5.475, 6.56],
        ],
        [-0.39, 0.39],
        [DUSK, SHADE, BLACK],
    );
    // The fixed socket remains after the active face folds away. The
    // short reverse stripe shows the back of the relay, never a live cue.
    relay_cast(
        &mut g,
        [
            [-2.49, 5.45],
            [2.49, 5.45],
            [2.65, 5.61],
            [2.65, 6.72],
            [-2.65, 6.72],
            [-2.65, 5.61],
        ],
        [-0.36, 0.47],
        [BLACK, BLACK, DUSK],
    );
    g.slab([0., 6.10, 0.466], [4.88, 0.90, 0.06], 0., SHADE);
    g.slab([0., 6.20, -0.394], [4.08, 0.145, 0.052], 0., SHADE);
    // A flush channel under the illuminated threshold. Its crown stays
    // below the existing floor lights, even on a narrow editor gate.
    g.slab([0., 0.018, 0.], [10.05, 0.060, 0.38], 0., DUSK);
    g
}

/// Split lids flank a raised ivory lens. Both the suspended wake mark
/// and the miniature on the board use this same shield-shaped casting.
pub(super) fn signal_eye() -> Geo {
    let mut g = Geo::default();
    let face = [
        [-0.87, 0.],
        [-0.21, -0.44],
        [0.22, -0.44],
        [0.87, 0.],
        [0.22, 0.44],
        [-0.21, 0.44],
    ]
    .map(|[x, y]| Vec3::new(x, y, 0.018));
    g.face(&face, BLACK);
    let rim = face.map(|v| Vec3::new(v.x, v.y, -0.064));
    let boss = Vec3::new(0., -0.04, -0.135);
    for (i, ink) in [DUSK, BLACK, DUSK, SHADE, DECK, SHADE]
        .into_iter()
        .enumerate()
    {
        let j = (i + 1) % 6;
        g.face(&[rim[i], rim[j], face[j], face[i]], SHADE);
        g.face(&[rim[j], rim[i], boss], ink);
    }
    for s in [-1., 1.] {
        for h in [-1., 1.] {
            relay_cast(
                &mut g,
                [
                    [h * 0.72, s * 0.029],
                    [h * 0.17, s * 0.354],
                    [h * 0.018, s * 0.354],
                    [h * 0.018, s * 0.239],
                    [h * 0.422, s * 0.029],
                ],
                [0.008, 0.056],
                [SIGNAL, BRONZE, BLACK],
            );
        }
    }
    relay_cast(
        &mut g,
        [[-0.19, 0.], [0., 0.22], [0.19, 0.], [0., -0.22]],
        [0.006, 0.078],
        [BONE, MOON, DUSK],
    );
    g
}

pub(super) fn relay_plate(wakes: bool) -> Geo {
    let mut g = Geo::default();
    // The sign retracts across its own socket. Keep the tell-tales on
    // the sign itself so nothing slides through the opening at eye height.
    relay_cast(
        &mut g,
        [
            [-2.44, 5.54],
            [2.44, 5.54],
            [2.55, 5.65],
            [2.55, 6.55],
            [2.44, 6.66],
            [-2.44, 6.66],
            [-2.55, 6.55],
            [-2.55, 5.65],
        ],
        [0.29, 0.568],
        [DUSK, DECK, BLACK],
    );
    for s in [-1., 1.] {
        g.slab(
            [0., 6.10 + s * 0.504, 0.576],
            [4.89, 0.079, 0.044],
            0.,
            MOON,
        );
        for j in 0..3 {
            g.slab(
                [s * 2.365, 5.86 + j as f32 * 0.24, 0.575],
                [0.137, 0.142, 0.039],
                0.,
                if j == 2 && wakes { SIGNAL } else { EDGE },
            );
        }
    }
    // Two folded feather cuts and a single addition mark read as a
    // dash refill. Leave room on the right for the guard warning.
    for i in 0..2 {
        let x = (if wakes { -1.75 } else { -0.83 }) + i as f32 * 0.61;
        relay_cast(
            &mut g,
            [
                [x - 0.25, 5.735],
                [x - 0.24, 6.08],
                [x + 0.245, 6.47],
                [x + 0.235, 6.12],
            ],
            [0.56, 0.618],
            [BONE, DECK, BLACK],
        );
    }
    let plus = if wakes { -0.23 } else { 0.70 };
    g.slab([plus, 6.10, 0.575], [0.615, 0.148, 0.062], 0., MOON);
    g.slab([plus, 6.10, 0.58], [0.148, 0.615, 0.076], 0., MOON);
    if wakes {
        g.mount(
            signal_eye(),
            Vec3::new(1.13, 6.10, 0.623),
            Quat::IDENTITY,
            1.,
        );
    }
    // These thirteen inserts retract along the ground in the permanent
    // channel. Preserve the three amber wake bars and the original height.
    g.slab([0., 0.044, 0.], [8.79, 0.020, 0.402], 0., BLACK);
    for k in -6..=6 {
        g.slab(
            [k as f32 * 0.68, 0.035, 0.],
            [0.47, 0.052, 0.76],
            0.,
            if wakes && k % 4 == 0 { SIGNAL } else { LIGHT },
        );
    }
    g
}
pub(super) fn portal_leaf(s: f32) -> Geo {
    let mut g = Geo::default();
    let x = s * 1.63;
    // Keep a dark break between the sliding pair, even during a fast turn.
    g.slab([x, 2.36, 0.], [3.24, 4.72, 0.28], 0., DUSK);
    g.slab([x, 3.18, 0.16], [2.36, 2.18, 0.08], 0., BLACK);
    g.slab([x, 3.21, 0.22], [1.84, 1.71, 0.08], 0., BRONZE);
    g.plate(
        &[
            [x - 0.92, 4.06],
            [x + 0.92, 4.06],
            [x + 0.92, 3.74],
            [x - 0.92, 3.03],
        ],
        0.276,
        0.02,
        HONEY,
    );
    g.slab([s * 0.24, 2.37, 0.19], [0.20, 4.55, 0.08], 0., BLACK);
    g.slab([s * 0.55, 1.57, 0.19], [0.18, 0.59, 0.14], 0., HONEY);
    g.slab([x, 0.63, 0.18], [2.98, 0.36, 0.06], 0., WINE);
    g
}
// Keep the boarding edge at z = 0. The roof crown, rear window band
// and axle boxes carry the section through the whole width of the car.
const CAR_DEPTH: f32 = 10.96;

fn roof(g: &mut Geo, length: f32) {
    let mut arc = Geo::default();
    arc.plate(
        &[
            [-5.58, 5.48],
            [5.58, 5.48],
            [5.58, 5.77],
            [4.63, 6.19],
            [3.23, 6.37],
            [-3.23, 6.37],
            [-4.63, 6.19],
            [-5.58, 5.77],
        ],
        0.,
        length,
        SHADE,
    );
    for side in [-1., 1.] {
        arc.slab(
            [side * 5.49, 5.65, 0.],
            [0.31, 0.12, length - 0.18],
            0.,
            DECK,
        );
        arc.slab(
            [side * 3.1, 6.34, 0.],
            [0.31, 0.12, length - 0.22],
            0.,
            DUSK,
        );
    }
    g.mount(
        arc,
        Vec3::new(0., 0., -CAR_DEPTH * 0.5),
        Quat::from_rotation_y(FRAC_PI_2),
        1.,
    );
}

fn carriage_end(g: &mut Geo, end: f32) {
    let mut wall = Geo::default();
    wall.slab([0., 2.05, 0.04], [4.16, 5.94, 0.32], 0.42, DUSK);
    wall.slab([0., 2.08, 0.21], [3.3, 5.04, 0.15], 0., BLACK);
    wall.slab([0., 3.05, 0.3], [2.25, 1.56, 0.09], 0., PATINA);
    wall.slab([0., -0.59, 0.17], [7.34, 0.50, 0.43], 0., SHADE);
    for side in [-1., 1.] {
        let at = side * 3.74;
        wall.slab([at, 3.55, 0.06], [1.84, 2.1, 0.23], 0., DUSK);
        wall.slab([at, 3.64, 0.18], [1.37, 1.47, 0.13], 0., BRONZE);
        wall.wheel([at, 1.45, 0.09], 0.44, 0., 0.35, 8, SHADE);
        wall.wheel([at, 1.45, 0.28], 0.29, 0., 0.13, 8, LIVERY);
    }
    g.mount(
        wall,
        Vec3::new(end * 14.43, 0., -CAR_DEPTH * 0.5),
        Quat::from_rotation_y(end * FRAC_PI_2),
        1.,
    );
}

fn bogie(g: &mut Geo, x: f32) {
    g.slab([x, -0.83, -CAR_DEPTH * 0.5], [6.26, 1.21, 8.48], 0., DUSK);
    for side in [-1., 1.] {
        let z = -CAR_DEPTH * 0.5 + side * 4.18;
        for offset in [-1.77, 1.77] {
            g.wheel([x + offset, -1.34, z], 1.22, 0., 0.84, 10, BLACK);
            g.wheel(
                [x + offset, -1.34, z + side * 0.44],
                0.61,
                0.,
                0.19,
                8,
                SHADE,
            );
        }
        g.slab([x, -1.37, z + side * 0.54], [4.39, 0.43, 0.27], 0., DUSK);
    }
}

fn carriage(end: f32) -> Geo {
    let mut g = Geo::default();
    let z = -CAR_DEPTH * 0.5;
    g.slab([0., 2.55, z], [29., 6.6, CAR_DEPTH], 0.44, BLACK);
    if end == 0. {
        roof(&mut g, 28.96);
    }
    g.slab([0., -0.52, z], [28.73, 0.97, 10.48], 0., BLACK);
    g.slab([0., -1.11, z], [10.3, 1.05, 7.77], 0., SHADE);
    for side in [-1., 1.] {
        if end == 0. || side == end {
            carriage_end(&mut g, side);
        }
        bogie(&mut g, side * 9.39);
        let edge = |offset| z + side * (CAR_DEPTH * 0.5 + offset);
        g.slab([0., 2.32, edge(0.03)], [28.43, 0.49, 0.12], 0., WINE);
        g.slab([0., 2.46, edge(0.10)], [28.4, 0.12, 0.05], 0., LIVERY);
        g.slab([0., 0.46, edge(0.06)], [28.5, 0.32, 0.20], 0., SHADE);
        for bay in -2..=2 {
            let centre = bay as f32 * 5.57;
            for hand in [-1., 1.] {
                let at = centre + hand * 1.05;
                let col = match (bay, hand < 0.) {
                    (-2, false) | (1, true) => PATINA,
                    (0, true) | (2, false) if side > 0. => LIGHT,
                    _ if side < 0. => BRONZE,
                    _ => HONEY,
                };
                g.slab([at, 3.86, edge(0.045)], [1.76, 1.75, 0.15], 0., col);
                if bay == -1 || bay == 2 {
                    g.slab([at, 3.06, edge(0.129)], [1.75, 0.34, 0.06], 0., PATINA);
                }
            }
            g.slab(
                [centre - 2.37, 2.95, edge(0.05)],
                [0.32, 4.45, 0.16],
                0.,
                DUSK,
            );
        }
    }
    for x in [-12.1, 12.1] {
        g.mount(
            badge(BRONZE),
            Vec3::new(x, 1.45, 0.024),
            Quat::IDENTITY,
            1.33,
        );
    }
    g
}

pub(super) fn coach() -> Geo {
    carriage(0.)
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
/// A short aisle behind the working doors. The dark bars of the window
/// frames and the deep seat backs stay visible between the ceiling lights.
fn compartment(g: &mut Geo) {
    // All depth is behind the threshold. Neither a chair nor the platform
    // furniture can intersect the travel of the pair of sliding doors.
    g.slab([0., 0.07, -5.24], [6.79, 0.23, 11.02], 0., PATINA);
    g.slab([0., 4.68, -5.24], [6.8, 0.24, 10.96], 0., PATINA);
    g.slab([0., 2.31, -10.65], [6.8, 4.68, 0.22], 0., BLACK);
    g.slab([0., 2.04, -10.44], [2.3, 3.77, 0.21], 0., PATINA);
    g.slab([0., 2.55, -10.28], [1.67, 1.71, 0.09], 0., BLACK);
    g.slab([0., 3.23, -10.19], [1.34, 0.12, 0.05], 0., BRONZE);
    for s in [-1., 1.] {
        g.slab([s * 3.31, 2.28, -5.22], [0.21, 4.56, 10.61], 0., PATINA);
        g.slab([s * 3.135, 3.01, -5.27], [0.16, 1.76, 10.19], 0., BLACK);
        g.slab([s * 2.78, 4.14, -5.19], [1.19, 0.39, 10.41], 0., BLACK);
        g.slab([s * 2.41, 3.98, -5.19], [0.31, 0.19, 10.38], 0., BRONZE);
        g.slab([s * 3.09, 2.34, 0.13], [0.34, 4.56, 0.27], 0., BLACK);
        g.slab([s * 2.86, 2.36, 0.21], [0.12, 4.32, 0.10], 0., HONEY);
    }
    for row in 0..3 {
        let z = -2.35 - 3.25 * row as f32;
        // An ivory diffuser overhead, a broken wash along the floor.
        g.slab([0., 4.52, z], [2.13, 0.13, 1.44], 0., BLACK);
        g.slab([0., 4.43, z], [1.62, 0.08, 1.16], 0., LIGHT);
        g.facet(
            [
                [-1.28, 0.192, z - 1.42],
                [1.31, 0.192, z - 0.72],
                [0.92, 0.192, z + 1.23],
                [-1.09, 0.192, z + 1.17],
            ],
            BRONZE,
        );
        for s in [-1., 1.] {
            let x = s * 2.17;
            g.slab([s * 3.01, 2.95, z + 1.18], [0.23, 1.92, 0.34], 0., PATINA);
            g.slab([x, 0.58, z], [1.88, 0.84, 1.96], 0., BLACK);
            g.slab([x, 1.05, z + 0.09], [1.95, 0.32, 1.81], 0.1, WINE);
            g.slab([x, 1.176, z + 0.12], [1.88, 0.09, 1.65], 0., LIVERY);
            // The sloped back has one worn corner facing the lamp.
            let mut seat = Geo::default();
            seat.slab([0., 0., 0.], [1.9, 1.61, 0.39], 0.16, WINE);
            seat.slab([-s * 0.74, 0., 0.21], [0.23, 1.39, 0.06], 0.04, LIVERY);
            seat.slab([0., 0.76, 0.06], [1.71, 0.12, 0.41], 0., LIVERY);
            g.mount(
                seat,
                Vec3::new(x, 1.86, z - 0.76),
                Quat::from_rotation_x(-0.2),
                1.,
            );
        }
    }
}
pub(super) fn platform() -> Geo {
    let mut g = Geo::default();
    for s in [-1., 1.] {
        g.mount(
            carriage(s),
            Vec3::new(s * 17.82, 0., 0.),
            Quat::IDENTITY,
            1.,
        );
        g.slab([s * 3.45, 2.37, 0.17], [0.21, 4.79, 0.39], 0., EDGE);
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
    roof(&mut g, 64.60);
    g.slab([0., 5.11, -5.51], [6.85, 0.91, 10.85], 0., BLACK);
    g.slab([0., -0.44, -5.47], [6.94, 0.88, 10.72], 0., DUSK);
    g.slab([0., 2.32, -10.88], [6.92, 6.61, 0.47], 0., BLACK);
    g.slab([0., 2.42, -11.15], [6.91, 0.37, 0.15], 0., WINE);
    g.slab([0., 3.73, -11.16], [3.52, 1.88, 0.17], 0., PATINA);
    g.slab([0., 3.77, -11.27], [0.21, 2.07, 0.13], 0., BLACK);
    compartment(&mut g);
    g.slab([0., 0.09, 0.73], [7.3, 0.16, 2.08], 0., BLACK);
    g.slab([0., 0.18, 1.54], [7.2, 0.03, 0.12], 0., LIGHT);
    g
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bore_and_cartridge_stay_aligned_with_the_gameplay_muzzle() {
        let barrel = housing();
        let muzzle = barrel
            .pos
            .iter()
            .filter(|v| v[2] == -241.)
            .collect::<Vec<_>>();
        assert!(muzzle.len() >= 8);
        for axis in 0..2 {
            let at = |v: &&[f32; 3]| v[axis];
            assert_eq!(muzzle.iter().map(at).fold(f32::INFINITY, f32::min), -20.);
            assert_eq!(muzzle.iter().map(at).fold(f32::NEG_INFINITY, f32::max), 20.);
        }
        let drum = dial();
        assert!(
            drum.pos
                .iter()
                .all(|v| v[2] >= -61. && v[2] <= 36.1 && Vec2::new(v[0], v[1]).length() < 48.)
        );
        for s in [-1., 1.] {
            assert!(jacket(s).pos.iter().all(|v| v[0] * s >= 14.));
        }
    }

    #[test]
    fn loaded_chamber_and_bore_share_an_axis_at_every_detent() {
        let drum = dial();
        let muzzle = Vec3::new(0., 0., -241.);
        for detent in 0..8 {
            let turn = Quat::from_rotation_z(detent as f32 * TAU / 8.);
            let mut radius = 0_f32;
            let mut near = 100_f32;
            for &v in &drum.pos {
                let p = turn * Vec3::from(v);
                radius = radius.max(p.xy().length());
                if p.z < -59.8 {
                    near = near.min((p - Vec3::Y * 19.).xy().distance(muzzle.xy()));
                }
                assert!(p.z > -61. && p.z < 32.);
            }
            assert!(near < 0.0001 && radius < 32.);
        }
        let gun = housing();
        for v in gun.pos.iter().filter(|v| v[2] < -229.) {
            assert!(Vec2::new(v[0], v[1]).length() >= 11.);
        }
    }

    #[test]
    fn carriage_section_meets_the_aisle_at_both_ends() {
        let single = coach();
        let both = platform();
        assert!(single.pos.iter().all(|v| v[0].abs() < 14.9));
        for shell in [&single, &both] {
            shell.verify();
            let roof = shell.pos.iter().filter(|v| v[1] > 6.2).collect::<Vec<_>>();
            assert!(roof.iter().any(|v| v[2] < -8.5));
            assert!(roof.iter().any(|v| v[2] > -2.5));
            assert!(shell.pos.iter().any(|v| v[1] < -2.4));
            assert!(shell.pos.iter().any(|v| v[2] < -CAR_DEPTH && v[1] > 2.));
        }
        // The two wings of the express have end markers only on the outside.
        for side in [-1., 1.] {
            let car = carriage(side);
            assert!(car.pos.iter().all(|v| v[0] * side >= -14.51));
            assert!(car.pos.iter().any(|v| v[0] * side > 14.68));
        }
    }

    #[test]
    fn carriage_has_a_clear_threshold_and_recessed_seats() {
        let mut cabin = Geo::default();
        compartment(&mut cabin);
        cabin.verify();
        assert!(cabin.pos.iter().any(|v| v[2] < -10.));
        assert!(cabin.pos.iter().all(|v| v[2] < 0.46));
        assert!(
            cabin
                .pos
                .iter()
                .all(|v| v[0].abs() >= 1.13 || v[1] <= 0.22 || v[1] > 3.8 || v[2] < -10.)
        );
        // Door leaves ride 0.64 units forward of the coach fascia.
        for side in [-1., 1.] {
            assert!(portal_leaf(side).pos.iter().all(|v| v[2] + 0.64 >= 0.5));
        }
    }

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
