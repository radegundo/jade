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
    // A half dial on either side keeps the local pressure readable from
    // both mouths of the loop. Neither pointer can extend past the trigger.
    for sign in [-1., 1.] {
        let c = Vec3::new(1.69 * sign, 0., 0.105);
        g.slab(c.to_array(), [1.36, 1.52, 0.022], 0.35, BLACK);
        for j in -5..=5 {
            let d = Vec2::from_angle(j as f32 * 0.378).extend(0.) * sign;
            let tick = c + Vec3::Z * 0.026;
            g.bar(
                (tick + d * 0.425).to_array(),
                (tick + d * 0.617).to_array(),
                0.066,
                0.008,
                if j >= 3 { SIGNAL } else { LIGHT },
            );
        }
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

#[derive(Clone, Copy)]
pub(super) enum Piece {
    Dial(f32),
    Fin(f32),
    Steam(usize),
}

pub(super) fn needle() -> Geo {
    let mut g = Geo::default();
    g.facet(
        [[-0.13, -0.05, 0.], [0.59, 0., 0.], [-0.13, 0.05, 0.]],
        BONE,
    );
    g.slab([0., 0., 0.012], [0.19, 0.19, 0.033], 0.06, SIGNAL);
    g
}
pub(super) fn fin() -> Geo {
    let mut g = Geo::default();
    // Five paired shutter teeth tilt upright as the plate comes under load.
    for j in -2..=2 {
        let x = j as f32;
        let face = |x: f32, z: f32| [x, 0., z];
        g.facet(
            [face(x - 0.44, 0.), face(x + 0.38, 0.), face(x, 0.69)],
            BLACK,
        );
        g.facet(
            [
                [x - 0.32, -0.01, 0.075],
                [x + 0.29, -0.01, 0.075],
                [x, -0.01, 0.56],
            ],
            MOON,
        );
        g.facet(
            [
                [x - 0.32, 0.01, 0.075],
                [x + 0.29, 0.01, 0.075],
                [x, 0.01, 0.56],
            ],
            MOON,
        );
        for s in [-1., 1.] {
            g.facet(
                [
                    [x - 0.068, s * 0.02, 0.35],
                    [x + 0.068, s * 0.02, 0.35],
                    [x, s * 0.02, 0.14],
                ],
                BLACK,
            );
        }
    }
    g
}

pub(super) fn jet() -> Geo {
    let mut g = Geo::default();
    // Three intersecting sheets with broken edges, no full-screen fog.
    for j in 0..3 {
        let r = Quat::from_rotation_z(j as f32 * std::f32::consts::PI / 3.);
        let at = |x, z| (r * Vec3::new(x, 0., z)).to_array();
        let ink = [BONE, LIGHT, MOON][j as usize];
        g.facet(
            [at(-0.09, 0.), at(0.13, 0.), at(0.26, 1.12), at(-0.20, 0.87)],
            ink,
        );
        g.facet(
            [
                at(-0.21, 0.98),
                at(0.11, 1.10),
                at(-0.09, 1.78),
                at(-0.35, 1.31),
            ],
            ink,
        );
        g.facet(
            [
                at(0.15, 1.27),
                at(0.28, 1.18),
                at(0.43, 1.79),
                at(0.25, 1.97),
            ],
            MIST,
        );
        g.facet([at(-0.08, 1.91), at(0.055, 1.96), at(-0.02, 2.38)], LIGHT);
    }
    g
}

pub(super) fn pose(piece: Piece, f: &Fight, eye: Vec3, calm: bool) -> Option<Transform> {
    use vent::Phase::*;
    let v = f.route.sheet.vent?;
    let t = f.steam.clock;
    let phase = v.phase(t);
    let z = f.steam.floor;
    let rot = turn(v);
    let base = |x, y, d| v.at.extend(z) + rot * Vec3::new(x, y, d);
    let warning = sat(f32::from(t.saturating_sub(v.idle)) / f32::from(v.warning));
    let blast = sat(f32::from(t.saturating_sub(v.idle + v.warning)) / f32::from(v.blast));
    match piece {
        Piece::Dial(s) => {
            let pressure = match phase {
                Idle => 0.,
                Warning if calm => 0.62,
                Warning => 0.14 + 0.83 * ease(warning),
                Blast => 1.,
                Cooling if calm => 0.17,
                Cooling => {
                    1. - ease(f32::from(t - v.idle - v.warning - v.blast) / f32::from(v.cooldown))
                }
            };
            let theta =
                (2. * pressure - 1.) * 1.89 + if s > 0. { 0. } else { std::f32::consts::PI };
            Some(
                Transform::from_translation(base(1.69 * s, 0., 0.151))
                    .with_rotation(rot * Quat::from_rotation_z(theta)),
            )
        }
        Piece::Fin(s) if matches!(phase, Warning | Blast) => {
            let lift = if phase == Blast || calm {
                1.
            } else {
                0.40 + 0.60 * ease(warning)
            };
            Some(
                Transform::from_translation(base(0., 1.24 * s, 0.11))
                    .with_rotation(rot * Quat::from_rotation_x(s * (1. - lift) * 1.15)),
            )
        }
        Piece::Steam(j) if phase == Blast => {
            let x = (j % 5) as f32 * 1.11 - 2.22;
            let y = if j < 5 { -0.62 } else { 0.62 };
            let at = base(x, y, 0.16);
            let skew = j as f32 * 2.39;
            let motion = if calm { 0. } else { (17. * blast + skew).sin() };
            let rise = if calm {
                0.74
            } else {
                (0.57 + 0.41 * ease(sat(blast * 8.)))
                    * (1. - 0.65 * ease(sat((blast - 0.76) / 0.24)))
            };
            let height = rise * (0.89 + 0.15 * skew.cos() + 0.12 * motion);
            // Do not fill the near plane as the player crosses a jet.
            let clear = if at.xy().distance_squared(eye.xy()) < 0.7 {
                0.41
            } else {
                1.
            };
            Some(
                Transform::from_translation(at)
                    .with_rotation(rot * Quat::from_rotation_z(skew + motion * 0.34))
                    .with_scale(Vec3::new(1., 1., height * clear)),
            )
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mechanical_readout_and_steam_share_the_damage_window() {
        for g in [plate(), needle(), fin(), jet()] {
            g.verify();
        }
        let mut f = Fight::default();
        let mut v = vent::Vent {
            at: Vec2::new(77., 88.),
            quarter: 1,
            idle: 180,
            warning: 108,
            blast: 54,
            cooldown: 120,
        };
        let eye = Vec3::new(70., 88., 1.6);
        for q in 0..4 {
            v.quarter = q;
            f.route.sheet.vent = Some(v);
            let mut last = None;
            let mut turn = 0.;
            for t in 0..462 {
                f.steam.clock = t;
                let still = pose(Piece::Dial(1.), &f, eye, true).unwrap();
                let moving = pose(Piece::Dial(1.), &f, eye, false).unwrap();
                if let Some((phase, prior, rotation)) = last {
                    if v.phase(t) == phase {
                        assert_eq!(prior, still);
                    } else {
                        assert_ne!(prior, still);
                    }
                    if matches!(v.phase(t), vent::Phase::Warning) {
                        turn += moving.rotation.angle_between(rotation);
                    }
                }
                last = Some((v.phase(t), still, moving.rotation));
                for calm in [false, true] {
                    assert_eq!(
                        pose(Piece::Fin(1.), &f, eye, calm).is_some(),
                        (180..342).contains(&t)
                    );
                    let p = pose(Piece::Steam(1), &f, eye, calm);
                    assert_eq!(p.is_some(), (288..342).contains(&t));
                    if let Some(tr) = p {
                        assert!(tr.scale.z > 0. && tr.scale.z * 2.38 + 0.16 < 3.2);
                        assert_eq!(v.gap(tr.translation.xy()), Vec2::ZERO);
                    }
                }
            }
            assert!(turn > 3.);
        }
    }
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
