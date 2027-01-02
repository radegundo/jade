use super::*;
use tests::{crew, iron};

#[test]
fn the_ring_passes_under_a_jump_but_not_a_crouch() {
    for height in [0., 0.22, 0.65, 2.4] {
        let (m, mut f, mut eye) = crew(3);
        let q = f.centers[0];
        let floor = crate::map::combat_eye(q.xy(), &m).unwrap() - crate::EYE_OFFSET;
        f.centers[0].z = floor + f.hunt.actors[0].base;
        f.sent[0] = 0.072 + 12. / 24.;
        f.hunt.actors[0].rounds = 1;
        f.dash_age = 3.;
        f.flight.height = height;
        // A slide lowers the camera, not the sole.
        eye.z += if height == 0. { -0.64 } else { height };
        assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), i32::from(height < 0.52));
    }
}

#[test]
fn a_severed_chain_cannot_pull_the_player_or_emit_another_shot() {
    let (m, mut f, eye) = iron(11);
    f.sent[0] = machinery::CHAIN_START + 0.01;
    f.hull = 35;
    f.guard.open = 2;
    f.timers[0] = DT * 0.25;
    let fired = f.hunt.actors[0].rounds;
    assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
    assert_eq!((f.hp[0], f.hull, f.guard.caught), (0, 55, 1));
    let a = &f.hunt.actors[0];
    assert!(a.hit && !a.locked && a.ray.is_none());
    assert_eq!(a.rounds, fired);
    assert_eq!(a.tug, 0.);
}

#[test]
fn a_live_cable_can_be_cut_but_neither_tethered_nor_cut_through_its_owner() {
    let (m, mut f, eye) = crew(13);
    f.hp[1] = 1;
    let q = f.centers[0];
    f.centers[1] = q + Vec3::Y * 10.;
    f.hunt_attack(0, &m, eye, Vec2::X);
    let [a, b] = f.live_cable(0).expect("live mend");
    let source = eye.with_z(q.z);
    let aim = ((a + b) * 0.5 - source).normalize();
    assert!(f.joint_contact(0, source, Vec3::X).is_none());
    assert_eq!(f.trace_hull(&m, source, aim, 23.).1, None);
    let (point, victim, _) = f.trace_round(&m, source, aim, 23.);
    assert_eq!(victim.unwrap().0, 0);
    assert!(point.distance(a) > 3. && point.distance(b) > 3.);
    assert!(f.counter_hit(
        0,
        source,
        point,
        breach::Impact::Shot,
        1,
        point.distance(source)
    ));
    assert_eq!(f.hp[0], 0);
    assert!(f.live_cable(0).is_none());
    assert_eq!(f.hp[1], 1);
}

#[test]
fn the_back_plate_is_screened_by_the_wings_at_a_grazing_angle() {
    let (_, mut f, _) = crew(14);
    f.facing[0] = 0.;
    f.age = std::f32::consts::PI / 2.75;
    f.sent[0] = 0.70;
    f.timers[0] = 1.85;
    f.hunt.actors[0].rounds = 1;
    let at = f.breach_cue(0).point;
    assert!(f.joint_open(0));
    for (x, y, open) in [
        (-6.84, 18.794, false),
        (-6.84, -18.794, false),
        (-20., 0., true),
    ] {
        let from = f.centers[0] + Vec3::new(x, y, -1.);
        assert_eq!(
            f.joint_contact(0, from, (at - from).normalize()).is_some(),
            open
        );
    }
}

#[test]
fn a_recess_beyond_max_range_does_not_remove_the_near_hit() {
    let (m, mut f, _) = crew(8);
    f.facing[0] = 0.;
    f.age = std::f32::consts::PI / 2.35;
    f.sent[0] = 0.51;
    f.hunt.actors[0].rounds = 1;
    f.hunt.actors[0].salvo = 1;
    f.centers[0] = Vec3::new(39., 50., 2.);
    let from = f.centers[0] + Vec3::new(32.1, 0., 0.02);
    let aim = Vec3::NEG_X;
    let front = f.trace_hull(&m, from, aim, 31.).1.unwrap();
    let part = f.joint_contact(0, from, aim).unwrap();
    assert!(front.1 < 31. && part > 31.);
    assert_eq!(f.trace_round(&m, from, aim, 31.).1, Some(front));
    assert_eq!(f.trace_round(&m, from, aim, 33.).1, Some((0, part)));
}

#[test]
fn spent_ash_and_empty_cells_cannot_be_purged() {
    let (_, mut f, _) = crew(7);
    let a = &mut f.hunt.actors[0];
    a.rounds = 1;
    a.ash = [None; 5];
    a.ash[0] = Some(f.centers[0]);
    f.sent[0] = 1.56;
    assert!(!f.joint_open(0));
    f.hunt.actors[0].ash[4] = Some(f.centers[0]);
    assert!(f.joint_open(0));
    f.hunt.actors[0].hit = true;
    assert!(!f.joint_open(0));
}

#[test]
fn spare_force_preserves_the_true_order_of_a_fatal_pattern() {
    for count in [1, 9] {
        let (m, mut f, eye) = crew(9);
        f.timers[0] = 0.08;
        let a = &mut f.hunt.actors[0];
        a.locked = true;
        a.ray = Some([f.centers[0], eye]);
        let lens = f.breach_cue(0).point;
        let mut sites = [Vec3::ZERO; 9];
        let hits = std::array::from_fn(|j| {
            if j >= count {
                return None;
            }
            let aim = (lens + Vec3::Y * (0.035 * (j as f32 - 4.)) - eye).normalize();
            let (at, v, _) = f.trace_round(&m, eye, aim, 50.);
            let (i, d) = v.unwrap();
            assert_eq!(i, 0);
            sites[j] = at;
            Some((i, d, at, j as u32))
        });
        assert!(f.impacts_from(hits, eye, breach::Impact::Shot));
        assert!(f.recent_breach().is_some() && f.hp[0] == 0);
        if count == 1 {
            assert!(f.wreck.stills[0].is_none());
        } else {
            let frame = f.wreck.stills[0].unwrap();
            assert_eq!(frame.count, 9);
            assert_eq!(frame.sites, sites);
        }
    }
}

#[test]
fn live_high_line_uses_the_volley_spacing_even_on_the_original_desk() {
    let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
    assert!(f.board_line(&m, None));
    f.hunt.id = trio([6, 3, 8]);
    f.timers = [1.2; MAX_FOES];
    let eye = f.player_eye(&m, SPAWN, 1.6);
    assert!(!f.defer_tell(0, &m, eye));
    f.hunt.actors[2].salvo = 1;
    assert!(f.defer_tell(0, &m, eye));
}
