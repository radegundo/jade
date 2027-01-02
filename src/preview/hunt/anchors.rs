//! Exercise the real 120 Hz motor and rendered parts, including deployment
//! through a workshop lineup, a practice run and a High Line crew change.
use super::*;

fn forward() -> Control {
    Control {
        front: Vec2::X,
        eye: crate::EYE_OFFSET,
        ..default()
    }
}

#[test]
fn every_workshop_slot_holds_its_spawn_while_repeatedly_painting_and_firing() {
    let (map, original) = episode::level("nightfall", 0.).unwrap();
    let mut sheet = original.route.sheet;
    sheet.version = 4;
    sheet.lineup = Some([9; 3]);
    sheet.validate("nightfall", &map).unwrap();
    let mut f = Fight::load_sheet(sheet, &map, 0.);
    let origin = f.centers;
    let mut p = SPAWN;
    let mut warnings = [0; 3];
    let mut locks = [false; 3];
    let mut turned = [false; 3];
    for tick in 0..960 {
        f.hull = 100;
        f.cues.clear();
        f.started = tick >= 60;
        let side = if (tick / 60) % 2 == 0 { 1. } else { -1. };
        f.tick(
            &map,
            &mut p,
            Control {
                motion: Vec2::Y * side,
                ..forward()
            },
        );
        assert_eq!(f.centers, origin, "tick {tick}");
        for (i, q) in origin[..f.crew_size()].iter().enumerate() {
            let a = f.hunt.actors[i];
            assert_eq!(a.velocity, Vec2::ZERO);
            assert_eq!(a.walk_velocity, Vec2::ZERO);
            assert_eq!(a.stride, 0.);
            assert_eq!(a.goal, q.xy());
            turned[i] |= (f.facing[i] - a.turret).abs() > 0.1;
            warnings[i] += usize::from(f.cues.contains(&Cue::Tell(i)));
            locks[i] |= a.locked;
            if let Some([from, _]) = a.ray {
                assert_eq!(from, *q);
            }
        }
    }
    for i in 0..3 {
        assert!(turned[i] && locks[i] && warnings[i] >= 2, "slot {i}");
        assert!(f.hunt.actors[i].rounds >= 2, "slot {i}");
    }
    f.retry(&map, default());
    assert_eq!(f.centers, origin);
    assert_eq!(f.hunt.id, trio([9; LEADS]));
}

#[test]
fn surveyor_is_solid_through_a_grapple_a_hit_and_a_neighboring_impact() {
    let (map, mut f) = episode::level("nightfall", 0.).unwrap();
    f.set_hunt(&map, 10);
    f.timers.fill(20.);
    f.hp[1..].fill(0);
    let at = f.centers[0];
    let mut p = SPAWN;
    f.rack.hook_requested = true;
    for _ in 0..100 {
        f.tick(&map, &mut p, forward());
        assert_eq!(f.centers[0], at);
    }
    assert!(f.cues.contains(&Cue::CatchLine));
    assert!((at.xy().distance(p) - 4.3).abs() < 0.02);
    f.strike(0, 4.3);
    f.supply.pin[0] = 0.4;
    f.hunt.actors[0].recoil = Some(Vec2::X * 36.);
    f.hp[1] = 3;
    f.centers[1] = at + Vec3::X * 3.3;
    f.hunt.actors[1].recoil = Some(Vec2::NEG_X * 36.);
    let stop = f.walk(&map, p, Vec2::X * 12.);
    let gap = 1.31 + collision::CLEARANCE;
    assert!((at.xy().distance(stop) - gap).abs() < 0.001);
    for _ in 0..90 {
        f.hunt_move(&map, stop.extend(crate::EYE_OFFSET), Vec2::X);
        assert_eq!(f.centers[0], at);
        assert!(f.hunt.actors[0].recoil.is_none());
        assert!(f.centers[1].xy().distance(at.xy()) >= 3.2);
    }
}

#[test]
fn each_relay_installs_a_new_mount_at_the_new_crew_position() {
    let (map, mut f) = episode::level("nf_viaduct", 0.).unwrap();
    assert!(f.board_line(&map, Some(10)));
    f.started = true;
    let mut previous = None;
    for crew in 0..3 {
        let q = f.centers[0];
        assert_eq!(f.hunt.id[0], 9);
        assert_eq!(q.xy(), f.route.sheet.actors[0].at);
        assert_ne!(previous, Some(q));
        previous = Some(q);
        f.hp[1..].fill(0);
        let eye = f.route.sheet.spawn.extend(crate::EYE_OFFSET);
        for _ in 0..180 {
            f.hunt_move(&map, eye, Vec2::X);
            assert_eq!(f.centers[0], q);
        }
        if crew < 2 {
            f.hp.fill(0);
            f.trip_relay(&map, f.route.sheet.exit.unwrap());
        }
    }
}

#[test]
fn anchored_optic_acquires_an_airborne_target_and_holds_its_elevation() {
    let (map, mut f) = episode::level("nightfall", 0.).unwrap();
    f.set_hunt(&map, 10);
    f.hp[1..].fill(0);
    f.started = true;
    f.timers[0] = 0.60 + DT;
    let q = f.centers[0];
    let high = SPAWN.extend(crate::EYE_OFFSET + 3.);
    let mut hits = 0;
    for _ in 0..80 {
        f.hunt_move(&map, high, Vec2::X);
        hits += f.hunt_attack(0, &map, high, Vec2::X);
        assert_eq!(f.centers[0], q);
    }
    let a = f.hunt.actors[0];
    assert!(a.aim.z > 0. && a.aim.dot((high - q).normalize()) > 0.999);
    assert_eq!((a.rounds, hits), (1, 1));
}

#[test]
fn only_the_yoke_and_optics_turn_and_the_three_shoes_stay_on_the_floor() {
    let (map, mut f) = episode::level("nightfall", 0.).unwrap();
    f.set_hunt(&map, 10);
    let at = f.centers[0];
    let floor = trace::ground(&map, at.xy());
    let groups: Vec<_> = specimens::GROUPS.iter().filter(|g| g.id == 9).collect();
    assert_eq!(groups.len(), 11);
    let sample = |f: &Fight, j: usize, calm| rig::quarry_pose(f, 0, j, groups[j], calm);
    let start: Vec<_> = (0..groups.len()).map(|j| sample(&f, j, false)).collect();
    f.started = true;
    for calm in [false, true] {
        for tick in 0..240 {
            f.age = tick as f32 * DT;
            f.facing[0] = f.hunt.actors[0].turret + 3. * f.age;
            f.timers[0] = 1. - f.age;
            f.sent[0] = if tick < 120 { 10. } else { f.age - 1. };
            f.hurt[0] = f.age % 0.5;
            for (j, group) in groups.iter().enumerate() {
                let pose = sample(&f, j, calm);
                if (2..=4).contains(&j) {
                    let forward = (pose.rotation * Vec3::Z).xy().normalize();
                    assert!(forward.dot(Vec2::from_angle(f.facing[0])) > 0.999);
                    continue;
                }
                assert_eq!(pose, start[j], "part {j} at tick {tick}");
                if tick == 0 && matches!(j, 6 | 8 | 10) {
                    let sole = group
                        .triangles()
                        .flat_map(|(_, tri)| tri)
                        .map(|v| pose.transform_point(v).z)
                        .fold(f32::INFINITY, f32::min);
                    assert!((sole - floor).abs() < 1e-4);
                }
            }
        }
    }
}
