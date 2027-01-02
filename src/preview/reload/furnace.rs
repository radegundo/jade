//! Furnace. The receiver opens from the back. A spent four-cell cassette
//! clears the collar before it can tumble. Its replacement keeps the same
//! contact point on the glove until the seat cue, sixteen ticks from ready.
use super::*;

pub(super) const SEAT: Vec3 = Vec3::new(0., 4., 70.);
pub(super) const LIFT: f32 = 0.39;
const CLEAR: f32 = 0.38;
const RELEASE: f32 = 0.24;
const TRAVEL: f32 = 239.;
const THUMB: Vec3 = Vec3::new(-42., 21.5, 20.);
const PAD: Vec3 = Vec3::new(11., -32., 24.);

/// The flare is farther forward than the revolver's sight. Pivot on the
/// actual launch point so the extra shoulder width never moves the ray.
pub(in super::super) fn frame(gun: &mut Transform) {
    let tip = rack::TIPS[3];
    let fixed = gun.transform_point(tip);
    gun.rotation *= Quat::from_euler(EulerRot::YXZ, 0.069, 0.017, -0.145);
    gun.translation += fixed - gun.transform_point(tip);
}

pub(super) fn wrist(gun: &mut Transform, u: f32) {
    let show = ease(u / 0.265) * tail(u - 0.745, 0.255);
    if show == 0. {
        return;
    }
    let dip = ease(u / 0.115) * tail(u - 0.115, 0.17);
    let throw = ease((u - 0.23) / 0.11) * tail(u - 0.34, 0.18);
    let seat = ease((u - 0.65) / 0.07) * tail(u - 0.72, 0.125);
    let snap = ease((u - 0.79) / 0.12) * tail(u - 0.91, 0.09);
    // Present broadside on the right, with a second smaller kick as the
    // extractor hits its stop. The last snap pulls the weight back up.
    let target = Vec3::new(
        0.142 + 0.029 * throw + 0.026 * seat,
        -0.081 - 0.065 * dip - 0.038 * throw - 0.005 * seat,
        -0.475 + 0.017 * throw - 0.035 * seat,
    );
    let turn = Quat::from_euler(
        EulerRot::YXZ,
        -1.02 - 0.10 * throw + 0.09 * seat,
        -0.055 - 0.16 * dip - 0.058 * throw + 0.06 * seat,
        0.18 - 0.48 * dip - 0.24 * throw + 0.14 * seat,
    );
    let drop = ease((u - 0.765) / 0.065) * tail(u - 0.87, 0.094);
    gun.translation = gun.translation.lerp(target, show) + Vec3::new(0.01, -0.036, 0.014) * snap
        - Vec3::Y * (0.022 * drop);
    gun.rotation = gun.rotation.slerp(turn, show) * Quat::from_rotation_z(-0.15 * snap);
}

pub(super) fn part(name: &str, u: f32) -> Transform {
    let latch = ease((u - 0.015) / 0.08) * tail(u - 0.931, 0.064);
    let open = ease((u - 0.095) / 0.145) * tail(u - 0.805, 0.126);
    let spread = ease((u - 0.025) / 0.155) * tail(u - 0.81, 0.165);
    let turn = |axis: Vec3, q: Quat| Transform::from_translation(axis - q * axis).with_rotation(q);
    match name {
        "latch" => turn(Vec3::new(83., 4., 58.), Quat::from_rotation_y(1.37 * latch)),
        "seal" => turn(
            Vec3::new(-82., 4., 102.),
            Quat::from_rotation_y(-2.39 * open),
        ),
        "collar" => turn(SEAT, Quat::from_rotation_z(-1.28 * spread)),
        "port" | "starboard" => {
            let side = if name == "port" { -1. } else { 1. };
            Transform::from_translation(Vec3::new(17. * side, 0., -38.) * spread)
        }
        "tube" => Transform::from_xyz(0., 0., -18. * spread),
        _ => Transform::IDENTITY,
    }
}

/// Keep the cassette straight until its 183 mm nose has passed the door.
/// In free flight, gravity and the lateral kick are in camera coordinates.
fn ejected(u: f32, gun: Transform) -> Option<Transform> {
    if u >= 0.56 {
        return None;
    }
    let slide = ((u - RELEASE) / (CLEAR - RELEASE)).clamp(0., 1.);
    let t = ((u - CLEAR) / 0.18).max(0.);
    let flight = Vec3::new(-532. * t, 61. * t - 421. * t * t, -51. * t);
    let at = SEAT + Vec3::Z * (TRAVEL * slide * slide) + gun.rotation.inverse() * flight;
    Some(
        Transform::from_translation(at).with_rotation(Quat::from_euler(
            EulerRot::XYZ,
            -2.3 * t,
            3.2 * t,
            2.5 * t,
        )),
    )
}

pub(super) fn feed(u: f32, gun: Transform) -> Transform {
    let bank = tail(u - LIFT, 0.167);
    let slide = tail(u - 0.575, 0.145);
    let axis = SEAT + Vec3::Z * (TRAVEL * slide);
    // Lift from below the lens. Line up, hold for two beats, then drive
    // straight through the open ring and index the bayonet on the stop.
    let low = Vec3::new(-0.264, -0.399, -0.344);
    let arc = Vec3::new(-0.079, 0.011, -0.012) * (4. * bank * (1. - bank));
    let offset = (low - gun.transform_point(axis)) * bank + arc;
    let at = axis + gun.rotation.inverse() * offset / gun.scale;
    let twist = -0.57 * bank + 0.61 * tail(u - 0.625, 0.095);
    Transform::from_translation(at).with_rotation(Quat::from_euler(
        EulerRot::YXZ,
        -0.56 * bank,
        0.32 * bank,
        twist,
    ))
}

pub(super) fn grip(u: f32, gun: Transform) -> Transform {
    let carrier = feed(u, gun);
    let away = ease((u - 0.72) / 0.078);
    let lower = ease((u - 0.776) / 0.151);
    // Drive the pad with the leading knuckle, keeping the wrist outside the flange.
    let palm =
        carrier.rotation * Quat::from_rotation_z(0.27 - 0.6 * away) * Quat::from_rotation_x(-1.02);
    let contact = carrier.transform_point(PAD) + Vec3::Z * (136. * away);
    let retreat = Vec3::new(-0.226, -0.382, -0.431);
    let offset = (retreat - gun.transform_point(contact)) * lower;
    let at = contact + gun.rotation.inverse() * offset / gun.scale;
    Transform::from_translation(at - palm * THUMB).with_rotation(palm)
}

/// Supply changes only on the last tick. Derive both loads from the same
/// snapshot so a pickup, interrupt or a partial refill cannot leave two pods.
pub(in super::super) fn cassette_pose(
    supply: &supply::Supply,
    stroke: Option<Stroke>,
    gun: Transform,
    rounds: u8,
) -> Option<Transform> {
    let count = supply.mag[3].min(supply::CLIP[3]);
    let add = supply.refill(3);
    let Some(s) = stroke.filter(|s| s.slot == 3 && add > 0) else {
        return (rounds == count).then(|| Transform::from_translation(SEAT));
    };
    if rounds == count {
        return ejected(s.u, gun);
    }
    (rounds == count + add && s.u >= LIFT).then(|| feed(s.u, gun))
}

/// Four separate exhaust bells. A spent liner is hollow and has no red
/// nose or primer. The split cage leaves the individual rockets in view.
pub(in super::super) fn cassette(rounds: u8) -> Geo {
    let mut m = Geo::default();
    m.wheel([0., 0., -57.], 10., 0., 121., 8, DUSK);
    for z in [-91., -39.] {
        m.wheel([0., 0., z], 52., 43., 15., 12, SHADE);
        m.wheel([0., 0., z + 4.], 53., 49., 5., 12, BRONZE);
    }
    m.wheel([0., 0., -4.], 53., 43., 19., 12, DUSK);
    m.wheel([0., 0., 5.], 54., 45., 6., 12, BRONZE);
    for side in [-1., 1.] {
        m.slab([side * 47., 0., -56.], [8., 21., 109.], 2., DECK);
        m.slab([side * 51., 0., -67.], [3., 12., 39.], 1., WINE);
    }
    for (i, [x, y]) in [[-20., 20.], [20., 20.], [20., -20.], [-20., -20.]]
        .into_iter()
        .enumerate()
    {
        let live = i < usize::from(rounds);
        m.wheel([x, y, -53.], 19., 15., 111., 10, DECK);
        m.wheel([x, y, -102.4], 20., 16., 9., 10, BRONZE);
        m.wheel(
            [x, y, 4.],
            19.7,
            12.,
            7.,
            10,
            if live { HONEY } else { SHADE },
        );
        m.wheel([x, y, 0.], 12.5, 0., 3., 10, BLACK);
        if !live {
            continue;
        }
        m.wheel([x, y, -111.], 16.4, 0., 21., 10, BRONZE);
        m.wheel([x, y, -130.], 17., 0., 30., 10, WINE);
        m.wheel([x, y, -124.], 18., 0., 6., 10, HONEY);
        let rim = |j: usize| {
            let v = Vec2::from_angle(TAU * j as f32 / 10.);
            Vec3::new(x + 17. * v.x, y + 17. * v.y, -144.)
        };
        for j in 0..10 {
            let ink = match j {
                1 | 2 => SUN,
                0 | 3 | 4 => LIVERY,
                _ => WINE,
            };
            m.face(&[rim(j + 1), rim(j), Vec3::new(x, y, -183.)], ink);
        }
        m.wheel([x, y, 6.], 8., 0., 10., 8, LIVERY);
        m.wheel([x, y, 12.], 4., 0., 3., 8, SIGNAL);
    }
    m.slab([0., -32., 15.], [32., 12., 18.], 2., SHADE);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn posed(left: u16) -> Transform {
        let mut f = Fight {
            age: 2.,
            ..default()
        };
        f.rack.mounted = 3;
        f.supply.loading = left;
        rig::display_pose(&f, &Options::default(), Vec2::X).transform
    }

    #[test]
    fn bell_lip_and_aim_share_the_registered_muzzle() {
        let tip = rack::TIPS[3];
        let tube = works::GROUPS
            .iter()
            .find(|g| g.slot == 3 && g.name == "tube")
            .unwrap()
            .shape();
        let mut lips = 0;
        for v in tube.pos {
            assert!(v[2] >= tip.z);
            if v[2] == tip.z {
                let r = Vec3::from(v).xy().distance(tip.xy());
                assert!((55.9..84.1).contains(&r));
                lips += 1;
            }
        }
        assert!(lips >= 24 && tip.z < -500.);
        let mut gun = Transform::from_xyz(0.1, -0.07, -0.45)
            .with_scale(Vec3::splat(0.001))
            .with_rotation(Quat::from_rotation_x(0.12));
        let fixed = gun.transform_point(tip);
        frame(&mut gun);
        assert!(fixed.distance(gun.transform_point(tip)) < 1e-6);
    }

    #[test]
    fn ejection_and_seating_keep_the_real_load_even_with_limited_supply_or_overflow() {
        let gun = posed(16);
        let mut supply = supply::Supply::default();
        supply.limited = true;
        for held in [0, 1, 2, 3, 4, 5, u8::MAX] {
            for reserve in [0, 1, 2, 4, u8::MAX] {
                supply.mag[3] = held;
                supply.reserve[3] = reserve;
                let old = held.min(4);
                let new = held.saturating_add(reserve).min(4);
                for u in [0., RELEASE, CLEAR, LIFT, 0.55, 0.56, 0.72, 0.99] {
                    let stroke = Some(Stroke::new(3, u));
                    for rounds in 0..=4 {
                        let p = cassette_pose(&supply, stroke, gun, rounds);
                        let outgoing = rounds == old && (old == new || u < 0.56);
                        let incoming = rounds == new && new > old && u >= LIFT;
                        assert_eq!(p.is_some(), outgoing || incoming);
                        if u >= 0.72 && rounds == new {
                            let loaded = p.unwrap();
                            assert!(loaded.translation.distance(SEAT) < 0.001);
                            assert!(loaded.rotation.angle_between(Quat::IDENTITY) < 0.001);
                        }
                        assert_eq!(
                            cassette_pose(&supply, None, gun, rounds).is_some(),
                            rounds == old
                        );
                    }
                }
            }
        }
        let mut previous = 0;
        for rounds in 0..=4 {
            let pod = cassette(rounds);
            pod.verify();
            assert!(pod.pos.len() > previous);
            assert!(pod.pos.iter().all(|v| Vec3::from(*v).xy().length() < 55.));
            assert_eq!(pod.pos.iter().any(|v| v[2] < -180.), rounds > 0);
            previous = pod.pos.len();
        }
    }

    #[test]
    fn hinged_door_and_latch_clear_the_cassette_before_the_extractor_moves() {
        let axis = Vec3::new(-82., 4., 102.);
        for u in [0., 0.07, 0.16, RELEASE, 0.72, 0.89, 0.95, 1.] {
            assert!(part("seal", u).transform_point(axis).distance(axis) < 1e-4);
        }
        let gun = posed(16);
        let clear = ejected(CLEAR, gun).unwrap();
        assert_eq!(clear.rotation, Quat::IDENTITY);
        assert!(clear.translation.z - 183. > 95.);
        assert_eq!(ejected(RELEASE, gun).unwrap().translation, SEAT);
        for g in works::GROUPS.iter().filter(|g| g.slot == 3) {
            let open = part(g.name, RELEASE);
            assert_eq!(part(g.name, 1.), Transform::IDENTITY);
            if matches!(g.name, "seal" | "latch") {
                assert!(g.shape().pos.into_iter().all(|v| {
                    let p = open.transform_point(v.into());
                    p.xy().distance(SEAT.xy()) > 55.
                }));
            }
        }
    }

    #[test]
    fn knuckle_stays_on_the_pad_and_the_reload_clears_the_camera() {
        let hand = works::palm();
        let pod = cassette(4);
        let mut contact = 0;
        for left in 1..=supply::LOAD[3] {
            let gun = posed(left);
            let s = Stroke::at(3, left);
            let check = |mesh: &Geo, pose: Transform| {
                let world = gun.mul_transform(pose);
                // The view weapon scales by 0.18 at a 12 mm near plane.
                assert!(
                    mesh.pos
                        .iter()
                        .all(|v| world.transform_point((*v).into()).z * 0.18 < -0.012)
                );
            };
            if let Some(old) = ejected(s.u, gun) {
                check(&pod, old);
            }
            if s.holding() {
                let palm = s.grip(gun);
                let fresh = s.feed(gun);
                check(&hand, palm);
                check(&pod, fresh);
                if s.u <= 0.72 {
                    contact += 1;
                    assert!(
                        palm.transform_point(THUMB)
                            .distance(fresh.transform_point(PAD))
                            < 0.001
                    );
                    for v in &hand.pos {
                        let q = palm.transform_point((*v).into());
                        assert!(q.z > 95. || q.xy().distance(SEAT.xy()) < 55.);
                    }
                }
            }
        }
        assert!(contact >= 32);
    }
}
