//! Enamel marks for the siding. The printed boundary follows the exact trigger.
//! A square sits at the cold end. The opposite end carries a split feather.
//! Every shape is cut from the same press inks as the station and the gun.
use super::{geo::*, *};
use std::f32::consts::FRAC_PI_2;

pub(super) fn turn(v: vent::Vent) -> Quat {
    Quat::from_rotation_z(f32::from(v.quarter) * FRAC_PI_2)
}

pub(super) fn plate() -> Geo {
    let mut g = Geo::default();
    let mut slab = |x, y, w, h, z, c| g.slab([x, y, z], [w, h, 0.008], 0., c);
    slab(0., 0., 6., 3., 0.046, BLACK);
    for side in [-1., 1.] {
        slab(0., 1.43 * side, 5.98, 0.12, 0.060, MOON);
        slab(2.94 * side, 0., 0.12, 2.7, 0.060, MOON);
        for x in [-2.7, -1.7, -0.65, 0.65, 1.7, 2.7] {
            slab(x, 1.27 * side, 0.11, 0.09, 0.073, LIGHT);
        }
    }
    for i in -6..=6 {
        let x = i as f32 * 0.405;
        slab(x, 0., 0.245, 1.87, 0.061, SHADE);
        slab(x - 0.09, 0., 0.05, 1.85, 0.073, EDGE);
    }
    slab(-2.73, 0., 0.19, 0.22, 0.084, LIGHT);
    for s in [-1., 1.] {
        for j in -5..=5 {
            let x = j as f32 * 0.46;
            g.poly(
                &[
                    [x - 0.22, 1.02 * s],
                    [x - 0.010, 1.02 * s],
                    [x + 0.20, 1.27 * s],
                    [x - 0.01, 1.27 * s],
                ],
                0.084,
                if j % 2 == 0 { SIGNAL } else { LIVERY },
            );
        }
        g.poly(
            &[[2.50, s * 0.61], [2.50, s * 0.30], [2.75, 0.], [2.92, 0.]],
            0.096,
            BONE,
        );
    }
    // A warning diamond and three vapor strokes are legible from either side.
    g.poly(
        &[[-0.93, 0.], [0., -0.88], [0.93, 0.], [0., 0.88]],
        0.099,
        SUN,
    );
    g.poly(
        &[[-0.82, 0.], [0., -0.77], [0.82, 0.], [0., 0.77]],
        0.106,
        BLACK,
    );
    for k in -1..=1 {
        let x = k as f32 * 0.234;
        g.poly(
            &[
                [x - 0.10, -0.34],
                [x + 0.06, -0.04],
                [x + 0.10, 0.08],
                [x - 0.16, -0.15],
            ],
            0.118,
            MOON,
        );
        g.poly(
            &[
                [x + 0.10, 0.37],
                [x - 0.08, 0.17],
                [x - 0.10, -0.05],
                [x + 0.13, 0.18],
            ],
            0.120,
            BONE,
        );
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn enamel_corners_agree_with_the_editor_for_all_quarter_turns() {
        let g = plate();
        g.verify();
        let mut v = vent::Vent {
            at: Vec2::new(58., 47.),
            quarter: 0,
            idle: 180,
            warning: 108,
            blast: 54,
            cooldown: 120,
        };
        for i in 0..4 {
            v.quarter = i;
            let extent = g
                .pos
                .iter()
                .map(|p| (turn(v) * Vec3::from(*p)).xy().abs())
                .fold(Vec2::ZERO, Vec2::max);
            assert!((extent - v.half()).length() < 0.00001);
            assert!(g.pos.iter().all(|p| p[2] > 0.03 && p[2] < 0.16));
        }
    }
}
