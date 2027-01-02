//! Welder only. The copper tip moves with the drawing. The far flame follows
//! the collision sweep, including the cut made by a wall. Local +Z is travel.
use super::*;
use std::sync::LazyLock;

const BONE: usize = 8;
const TIP: Vec3 = Vec3::new(1.21, -0.104, 2.508);
static GUN: LazyLock<&specimens::Group> = LazyLock::new(|| {
    specimens::GROUPS
        .iter()
        .filter(|g| g.id == 10)
        .nth(BONE)
        .expect("Welder nozzle")
});

// An asymmetric, four-sided lick. Every point is inside the unit cylinder
// from z=0 to z=1, including the loose scales of burning metal.
fn lick(g: &mut Geo, root: Vec3, bend: Vec3, tip: Vec3, r: f32, hot: Ink, cold: Ink) {
    let rim = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y].map(|v| bend + r * v);
    for j in 0..4 {
        let (a, b) = (rim[j], rim[(j + 1) % 4]);
        g.face(&[b, a, root], hot);
        g.face(&[a, b, tip], cold);
    }
}

pub(super) fn shapes() -> [Geo; 4] {
    let mut pilot = Geo::default();
    let mut fire = Geo::default();
    let mut fork = Geo::default();
    let mut chips = Geo::default();
    let v = Vec3::new;
    // White pressure diamond, cut into the gold at the mouth.
    lick(
        &mut pilot,
        Vec3::ZERO,
        v(0., 0., 0.23),
        v(0., 0.06, 0.82),
        0.61,
        LIGHT,
        LIGHT,
    );
    lick(
        &mut pilot,
        v(0., 0., 0.13),
        v(0., 0.03, 0.70),
        Vec3::Z,
        0.79,
        SIGNAL,
        SIGNAL,
    );
    for s in [-1., 1.] {
        lick(
            &mut pilot,
            v(0., 0., 0.06),
            v(0.39 * s, -0.19, 0.32),
            v(0.81 * s, -0.26, 0.57),
            0.27,
            SIGNAL,
            SUN,
        );
    }
    // A broad, jagged tongue and two split tips. Keep the point on the
    // clipped lane. Shorter red fins leave pockets of air in the silhouette.
    lick(
        &mut fire,
        Vec3::ZERO,
        v(0., -0.04, 0.32),
        Vec3::Z,
        0.57,
        SIGNAL,
        SIGNAL,
    );
    lick(
        &mut fire,
        v(0., 0., 0.02),
        v(0., 0.09, 0.20),
        v(0., 0.12, 0.61),
        0.46,
        LIGHT,
        LIGHT,
    );
    lick(
        &mut fire,
        v(0., 0., 0.28),
        v(-0.15, 0.34, 0.61),
        v(-0.23, 0.65, 0.90),
        0.28,
        SIGNAL,
        SUN,
    );
    lick(
        &mut fire,
        v(0., 0., 0.22),
        v(0.12, -0.31, 0.49),
        v(0.20, -0.47, 0.79),
        0.25,
        SIGNAL,
        SUN,
    );
    for s in [-1., 1.] {
        lick(
            &mut fork,
            v(0., 0., 0.03),
            v(s * 0.41, 0.33, 0.31),
            v(s * 0.56, 0.80, 0.55),
            0.34,
            SUN,
            SUN,
        );
        lick(
            &mut fork,
            v(0., 0., 0.19),
            v(s * 0.58, -0.04, 0.43),
            v(s * 0.91, 0.33, 0.73),
            0.32,
            SIGNAL,
            SUN,
        );
        lick(
            &mut fork,
            v(0., 0., 0.12),
            v(s * 0.33, -0.39, 0.26),
            v(s * 0.49, -0.75, 0.42),
            0.29,
            SUN,
            SUN,
        );
    }
    for (x, y, z) in [
        (0.25, 0.58, 0.11),
        (-0.44, -0.19, 0.18),
        (-0.29, 0.73, 0.40),
        (0.61, 0.25, 0.54),
        (0.20, -0.50, 0.68),
        (-0.35, 0.51, 0.85),
    ] {
        lick(
            &mut chips,
            v(0.8 * x, 0.8 * y, z - 0.07),
            v(x, y, z),
            v(1.1 * x, y + 0.08, z + 0.03),
            0.093,
            SIGNAL,
            LIGHT,
        );
    }
    [pilot, fire, fork, chips]
}

// Cap apparent radius even if the player dashes through a bent section.
// Separate spans let the far flame stay visible when the nozzle is close.
fn span(eye: Vec3, a: Vec3, b: Vec3, radius: f32) -> Option<Transform> {
    let d = b - a;
    let axis = d.try_normalize()?;
    let near = (eye - a).dot(axis).clamp(0., d.length());
    let distance = eye.distance(a + axis * near);
    let r = radius.min(distance * 0.13) * ease((distance - 0.30) / 0.85);
    if r < 0.002 || d.length() < 0.08 {
        return None;
    }
    let right = Vec3::Z.cross(axis).try_normalize().unwrap_or(Vec3::X);
    let frame = Mat3::from_cols(right, axis.cross(right), axis);
    Some(
        Transform::from_translation(a)
            .with_rotation(Quat::from_mat3(&frame))
            .with_scale(Vec3::new(r, r, d.length())),
    )
}

pub(super) fn sample(
    f: &Fight,
    i: usize,
    map: Option<&Map>,
    eye: Vec3,
    calm: bool,
) -> [Option<Transform>; 4] {
    let off = [None; 4];
    if f.hunt.id[i] != 10 || !f.active(i) || f.ended() || f.supply.pin[i] > 0. {
        return off;
    }
    let a = &f.hunt.actors[i];
    let (Some(map), Some([q, end])) = (map, a.ray) else {
        return off;
    };
    let age = f.sent[i];
    // One contact spends the damage, but the arm still finishes its sweep.
    let live = a.rounds != 0 && age < 0.63;
    if !live && f.timers[i] > 0.60 {
        return off;
    }
    let tip = quarry_pose(f, i, BONE, &GUN, calm).transform_point(TIP);
    let length = end.distance(q);
    let axis = (end - q).normalize_or_zero();
    let join = (length * 0.79).min(7.);
    let throat = q + axis * join;
    // The gun is outboard of the simulation origin. Don't draw a backwards
    // flare through a nearby wall or a chord through the corner of cover.
    if join <= (tip - q).dot(axis).max(2.4) + 0.30
        || trace::surface(map, q, tip).is_some()
        || trace::surface(map, tip, throat).is_some()
    {
        return off;
    }
    let start = q + axis * (join * 0.72);
    if !live {
        let heat = windup(f, i);
        let pilot = tip.lerp(throat, 0.14 + 0.34 * heat);
        // Scattered hot scale marks the first edge, without a solid sight.
        return [
            span(eye, tip, pilot, 0.33 + 0.26 * heat),
            None,
            None,
            span(eye, start, end, if a.locked { 1.05 } else { 0.72 }),
        ];
    }
    let surge = if calm { 0. } else { (age * 32.).sin() };
    let width = 1.32 + 0.10 * surge;
    let chips = if calm {
        None
    } else {
        let drift = (age * 4.).fract();
        span(eye, start.lerp(end, drift * 0.21), end, 1.62)
    };
    [
        span(eye, tip, throat, 0.64 - 0.065 * surge),
        span(eye, start, end, width),
        span(
            eye,
            start.lerp(throat, 0.42 * (1. + surge)),
            end,
            1.45 - 0.12 * surge,
        ),
        chips,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pilot_and_flame_follow_the_real_release_and_stop_at_the_cut() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&map, 11);
        f.started = true;
        let target = SPAWN.extend(crate::EYE_OFFSET);
        let q = target + Vec3::new(12., 0., 0.4);
        let eye = q + Vec3::Y * 23.;
        f.centers[0] = q;
        f.facing[0] = PI;
        f.hunt.actors[0].seen = true;
        f.timers[0] = 0.28;
        f.hunt_attack(0, &map, target, Vec2::X);
        let tell = sample(&f, 0, Some(&map), eye, false);
        assert!(tell[0].is_some() && tell[1].is_none() && tell[2].is_none());
        f.timers[0] = DT;
        f.hunt_attack(0, &map, target, Vec2::X);
        assert_eq!(f.sent[0], 0.);
        for tick in 0..76 {
            f.sent[0] = tick as f32 * DT;
            if tick > 0 {
                f.hunt_attack(0, &map, target, Vec2::X);
            }
            let end = f.hunt.actors[0].ray.unwrap()[1];
            for calm in [false, true] {
                let [pilot, fire, fork, chips] = sample(&f, 0, Some(&map), eye, calm);
                let nozzle = quarry_pose(&f, 0, BONE, &GUN, calm).transform_point(TIP);
                assert!(pilot.unwrap().translation.abs_diff_eq(nozzle, 0.0001));
                assert!(
                    fire.unwrap()
                        .transform_point(Vec3::Z)
                        .abs_diff_eq(end, 0.0001)
                );
                assert!(fork.is_some());
                assert_eq!(chips.is_none(), calm);
            }
        }
        let off = [None; 4];
        f.hunt.actors[0].ray = Some([q, q - Vec3::X * 1.8]);
        assert_eq!(sample(&f, 0, Some(&map), eye, false), off);
        f.hunt.actors[0].ray = Some([q, q - Vec3::X * 9.]);
        f.sent[0] = 0.63;
        assert_eq!(sample(&f, 0, Some(&map), eye, false), off);
        f.sent[0] = 0.2;
        f.supply.pin[0] = 0.1;
        assert_eq!(sample(&f, 0, Some(&map), eye, false), off);
    }

    #[test]
    fn every_cut_fits_the_lane_and_tapers_at_the_eye() {
        for g in shapes() {
            for p in g.pos {
                let v = Vec3::from_array(p);
                assert!(v.xy().length() <= 1. && (0.0..=1.).contains(&v.z));
            }
        }
        for axis in [Vec3::Z, Vec3::NEG_Z, Vec3::X] {
            for i in 0..151 {
                let distance = i as f32 * 0.01;
                let eye = axis * 2. + Vec3::Y * distance;
                if let Some(t) = span(eye, Vec3::ZERO, axis * 5., 1.62) {
                    assert!(t.rotation.is_finite() && t.scale.x <= distance * 0.13 + 1e-5);
                } else {
                    assert!(distance < 0.45);
                }
            }
        }
    }
}
