use super::*;

// Use the stock Practice deployments and a clear lane on Boiler Floor.
fn deployed(map: &Map, id: u8) -> Fight {
    let mut f = Fight {
        started: true,
        hull: 50,
        age: 2.,
        ..default()
    };
    f.set_hunt(map, id + 1);
    f
}

fn commit(f: &mut Fight, map: &Map) {
    let q = f.centers[0];
    let eye = (q.xy() - Vec2::X * 10.).extend(crate::EYE_OFFSET);
    let id = f.hunt.id[0];
    match id {
        13 => {
            f.hp[1] -= 1;
            f.centers[1] = q + Vec3::Y * 9.;
        }
        15 => {
            assert!(f.intercept(map, eye, q));
            return;
        }
        _ => {
            let a = &mut f.hunt.actors[0];
            a.seen = true;
            a.last = eye;
            a.memory = 1.;
            // Sample committed weapons before release, the rest after it.
            f.timers[0] = if matches!(id, 2 | 9 | 11 | 12 | 14) {
                0.15
            } else {
                DT
            };
        }
    }
    f.hunt_attack(0, map, eye, Vec2::X);
    if f.hunt.actors[0].rounds > 0 {
        f.sent[0] = 0.35;
        f.hunt_attack(0, map, eye - Vec3::X * 4., Vec2::X);
    }
}

#[test]
fn each_working_face_requires_a_live_opening_and_an_outward_approach() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    for id in 1..=COUNT {
        let mut f = deployed(&map, id);
        let closed = |f: &Fight| {
            let cue = f.breach_cue(0);
            let n = rig::weak_parts::normal(f, 0, f.sensor_calm);
            assert!(!cue.armed, "{id}");
            assert!(f.joint_contact(0, cue.point + n * 5., -n).is_none(), "{id}");
        };
        closed(&f);
        commit(&mut f, &map);
        let cue = f.breach_cue(0);
        let n = rig::weak_parts::normal(&f, 0, f.sensor_calm);
        assert!(cue.armed, "{id}");
        assert!(f.joint_contact(0, cue.point + n * 5., -n).is_some(), "{id}");
        assert!(f.joint_contact(0, cue.point - n * 5., n).is_none(), "{id}");

        if id == 14 {
            // Rays grazing either Lattice shutter cannot reach the rear ribs.
            for side in [-3., 3.] {
                let oblique = (n + n.cross(Vec3::Z) * side).normalize();
                assert!(
                    f.joint_contact(0, cue.point + oblique * 5., -oblique)
                        .is_none()
                );
            }
        }

        f.route.sheet.actors[0].wake = Some(0);
        assert!(f.sleeping(0));
        closed(&f);
        f.route.sheet.actors[0].wake = None;
        f.supply.pin[0] = DT;
        closed(&f);
        f.supply.pin[0] = 0.;
        f.hp[0] = 0;
        closed(&f);
    }
}

#[test]
fn kestrel_stalls_six_plates_and_trestle_finishes_all_sixteen_once() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    for id in 1..=COUNT {
        for slot in [0, 6] {
            let mut f = deployed(&map, id);
            f.rack.mounted = slot;
            f.rack.draw = slot;
            commit(&mut f, &map);
            let point = f.breach_cue(0).point;
            let n = rig::weak_parts::normal(&f, 0, f.sensor_calm);
            let mut eye = point + 5. * n;
            if n.z.abs() > 0.9 {
                eye.x -= 3.;
            }
            // Keep the eye above the floor under Needle and on foot for Toll.
            eye.z = if id == 3 {
                crate::EYE_OFFSET
            } else {
                eye.z.max(1.2)
            };
            let aim = (point - eye).normalize();
            let (at, hit, _) = f.trace_round(&map, eye, aim, 220.);
            let (target, d) = hit.unwrap_or_else(|| panic!("no trace for {id}"));
            assert_eq!(target, 0);
            let bolts = f.shots.len();
            f.shoot(&map, eye, aim);
            let stalled = slot == 0 && matches!(id, 2 | 3 | 4 | 7 | 11 | 12);
            assert_eq!(f.last_breach, Some((id, f.age, 0)), "{id}, slot {slot}");
            assert_eq!(f.stalled_breach(), stalled);
            assert!(f.recent_breach().is_some());
            assert_eq!(f.hp[0], if stalled { 2 } else { 0 }, "{id}, slot {slot}");
            assert_eq!(f.repair_total, if stalled { 0 } else { 20 });
            assert!(f.supply.pin[0] > 0. && !f.breach_cue(0).armed);
            let a = &f.hunt.actors[0];
            assert!(!a.locked && a.ray.is_none() && a.drop.is_none());
            assert!(a.ash.iter().all(Option::is_none) && a.link.is_none() && !a.stolen);
            assert_eq!(a.salvo, 0);
            assert_eq!(f.shots.len(), bolts);

            // A second impact cannot pay again, even after a dead machine's pin expires.
            if !stalled {
                f.supply.pin[0] = 0.;
            }
            let prior = (f.hp, f.hull, f.cues.len());
            f.age += DT;
            assert!(!f.counter_hit(0, eye, at, breach::Impact::Shot, 3, d));
            assert_eq!(prior, (f.hp, f.hull, f.cues.len()));
            f.age += 1.;
            assert!(f.recent_breach().is_none());
        }
    }
}

#[test]
fn losing_the_beam_the_patient_or_the_last_ash_cell_closes_the_part() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    for id in [7, 9, 13] {
        let mut f = deployed(&map, id);
        commit(&mut f, &map);
        assert!(f.joint_open(0));
        match id {
            7 => {
                f.hunt.actors[0].hit = true;
                assert!(!f.joint_open(0));
                f.hunt.actors[0].hit = false;
                f.sent[0] = 2.;
            }
            9 => {
                assert!(f.hunt.actors[0].locked);
                f.hunt.actors[0].ray = None;
            }
            _ => {
                assert_eq!(f.hunt.actors[0].link, Some(1));
                f.hp[1] = 0;
            }
        }
        assert!(!f.joint_open(0), "{id}");
    }
}

#[test]
fn shrike_needs_air_for_toll_and_a_downward_cut_for_the_piston() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    for (id, height, finish) in [
        (3, 0., false),
        (3, 1., true),
        (12, 0.1, false),
        (12, 2., true),
    ] {
        let mut f = deployed(&map, id);
        commit(&mut f, &map);
        f.ready_blade();
        f.flight.height = height;
        let p = f.centers[0].xy() - Vec2::X * 6.;
        let eye = f.player_eye(&map, p, crate::EYE_OFFSET);
        let cut = Control {
            hold: true,
            front: Vec2::X,
            ..default()
        };
        for _ in 0..15 {
            f.sweep(&map, eye, cut);
        }
        assert_eq!(f.sword.cuts, 1);
        assert_eq!(f.hp[0] == 0, finish);
        assert_eq!(f.recent_breach().is_some(), finish);
    }
}

#[test]
fn a_frontal_furnace_round_breaks_lattice_only_with_raised_shutters() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    for shutters in [false, true] {
        let mut f = deployed(&map, 14);
        if shutters {
            commit(&mut f, &map);
        }
        assert_eq!(f.shutters(0), shutters);
        f.rack.mounted = 3;
        f.rack.draw = 3;
        let eye = f.centers[0] - Vec3::X * 12.;
        f.shoot(&map, eye, Vec3::X);
        for _ in 0..20 {
            f.ordnance(&map, eye);
        }
        assert!(f.cues.contains(&Cue::Blast));
        assert_eq!(f.hp[0] == 0, shutters);
        assert_eq!(f.recent_breach().is_some(), shutters);
    }
}

#[test]
fn the_finish_prompt_belongs_only_to_the_live_stalled_machine() {
    let (map, _) = episode::level("nightfall", 0.).unwrap();
    let mut f = deployed(&map, 2);
    f.supply.pin[1] = 3.;
    f.last_breach = Some((2, f.age, 0));
    assert!(!f.stalled_breach());
    assert!(f.recent_breach().is_none());
    f.supply.pin[0] = 0.7;
    assert!(f.stalled_breach());
    assert!(f.recent_breach().is_some());
    f.age += 0.3;
    f.hp[0] = 0;
    assert!(!f.stalled_breach());
    assert!(f.recent_breach().is_some());
    f.crew_hunt(&map, None, [2, 1, 3]);
    assert!(f.recent_breach().is_none());
}
