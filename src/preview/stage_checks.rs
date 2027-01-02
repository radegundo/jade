//! Roadmap regressions for the fixed clock, the approach lane and the cost of a refill.
use super::*;
fn station(name: &str) -> (Map, Fight) {
    episode::level(name, 0.).unwrap()
}
fn forward() -> Control {
    Control {
        front: Vec2::X,
        eye: 1.6,
        ..default()
    }
}
#[test]
fn three_rates_share_a_six_tenths_pose_and_a_full_warning() {
    for h in [30usize, 60, 120] {
        let o = Options::default();
        let delta = 1. / h as f32;
        let mut f = Fight {
            age: 3.,
            started: true,
            dash_dir: Vec2::Y,
            ..default()
        };
        let mut first = 1.;
        let mut dip = 1.;
        let mut second = 1.;
        let mut rest = 1.;
        let mut hold = 1.;
        for n in 0..=h {
            let at = n as f32 * delta;
            f.dash_age = at;
            f.timers[0] = 0.60 - at;
            let pose = rig::display_pose(&f, &o, Vec2::X);
            if first > at && pose.tuck > 0.999 {
                first = at;
            }
            if dip > at && pose.tuck < -0.0949 {
                dip = at;
            }
            if second > at && pose.tuck >= 0.0277 && at > 0.35 {
                second = at;
            }
            if rest > at && at > 0.45 && pose.tuck == 0. {
                rest = at;
            }
            if hold > at && rig::windup(&f, 0) == 1. {
                hold = at;
            }
        }
        for (t, want) in [
            (first, 0.050),
            (dip, 0.30),
            (second, 0.433),
            (rest, 0.60),
            (hold, 0.44),
        ] {
            assert!(
                (t - want).abs() <= delta + 0.0001,
                "{h} Hz got {t} wanted {want}"
            );
        }
    }
}

#[test]
fn reverse_during_a_dash_does_not_change_charge_or_physical_aim() {
    let (m, _) = station("nightfall");
    let mut baseline = None;
    for hz in [30usize, 60, 120] {
        let mut f = Fight {
            age: 1.,
            jump: true,
            ..default()
        };
        let mut p = SPAWN;
        let opts = Options::default();
        let calm = Options {
            calm: true,
            ..default()
        };
        let mut peak = 0.0f32;
        for frame in 0..hz {
            let motion = if frame < hz / 15 {
                Vec2::Y
            } else if frame < hz / 3 {
                -Vec2::Y
            } else {
                Vec2::ZERO
            };
            f.cues.clear();
            f.advance(
                1. / hz as f64,
                &m,
                &mut p,
                Control {
                    motion,
                    hold: true,
                    pitch: 0.4,
                    ..forward()
                },
            );
            let physical = rig::weapon_pose(&f, false, Vec2::X);
            let visible = rig::display_pose(&f, &opts, Vec2::X);
            let quiet = rig::display_pose(&f, &calm, Vec2::X);
            peak = peak.max(
                physical
                    .transform
                    .rotation
                    .angle_between(visible.transform.rotation),
            );
            assert_eq!(quiet.tuck, 0.);
            let unchanged = rig::weapon_pose(&f, false, Vec2::X);
            assert_eq!(physical.transform, unchanged.transform);
        }
        assert!(peak > 0.06);
        // The new 105-tick charge is ready before the one-second mark.
        assert_eq!(f.dash, 0.);
        let state = (p, f.hp, f.hull, f.serial, f.dash.to_bits(), f.aim_end);
        assert_eq!(*baseline.get_or_insert(state), state);
    }
}
#[test]
fn relay_bearing_tracks_the_eye_and_is_absent_on_the_covered_path() {
    let (_m, mut f) = station("nf_gallery");
    let mut t = Transform::from_xyz(50., 50., 0.);
    assert_eq!(hud::gate_hint(&f, &t), Some(("AHEAD", true)));
    t.rotate_z(0.55);
    assert_eq!(hud::gate_hint(&f, &t), Some(("RIGHT", true)));
    t.rotate_z(-1.1);
    assert_eq!(hud::gate_hint(&f, &t), Some(("LEFT", true)));
    t.translation.y = 32.;
    assert!(hud::gate_hint(&f, &t).is_none());
    t.translation.y = 50.;
    t.rotation = Quat::from_rotation_z(std::f32::consts::PI);
    assert!(hud::gate_hint(&f, &t).is_none());
    f.crossing(Vec2::new(65., 51.), Vec2::new(68., 51.));
    t.rotation = Quat::IDENTITY;
    assert!(hud::gate_hint(&f, &t).is_none());
}
#[test]
fn walking_or_dashing_through_a_relay_pays_once_and_gives_a_complete_warning() {
    for dash in [false, true] {
        let (m, mut f) = station("nf_gallery");
        let mut p = Vec2::new(62., 50.);
        f.jump = dash;
        f.dash = if dash { 0. } else { 0.62 };
        let (mut paid, mut tell, mut bolt) = (0, None, None);
        for tick in 0..300 {
            f.cues.clear();
            let motion = if p.x < 67. { Vec2::X } else { Vec2::ZERO };
            f.advance(
                1. / 120.,
                &m,
                &mut p,
                Control {
                    motion,
                    ..forward()
                },
            );
            for (j, e) in f.cues.iter().enumerate() {
                match e {
                    Cue::Gate => {
                        paid += 1;
                        assert_eq!(f.dash, 0.);
                        assert_eq!(f.left(), 3);
                    }
                    Cue::Tell(2) => {
                        assert!(tell.replace(tick).is_none());
                    }
                    Cue::Launch if f.emitter[j] == 2 => {
                        bolt = Some(tick);
                    }
                    _ => {}
                }
            }
            if bolt.is_some() {
                break;
            }
        }
        assert_eq!(paid, 1);
        assert!((71..=73).contains(&(bolt.unwrap() - tell.unwrap())));
        f.dash = 0.86;
        let before = Vec2::new(65., 50.);
        let after = Vec2::new(67., 50.);
        f.crossing(after, before);
        f.crossing(before, after);
        assert_eq!(f.dash, 0.86);
        let restored = Fight::load_sheet(f.route.sheet.clone(), &m, 0.);
        assert!(restored.sleeping(2));
        assert_eq!(restored.left(), 2);
        assert!(!restored.started);
        assert!(restored.shots.is_empty());
    }
}

#[test]
fn a_double_crossing_wakes_only_the_correct_guards_and_reloads_after_loss() {
    let (map, mut f) = station("nf_platform");
    let start = Vec2::new(70., 50.);
    let stop = Vec2::new(100., 50.);
    f.crossing(start, stop);
    assert_eq!(f.route.opened, [true, true]);
    assert_eq!(f.cues, vec![Cue::Gate, Cue::Gate]);
    assert_eq!(f.left(), 3);
    f.hull = 0;
    f.cues.clear();
    let mut p = stop;
    f.advance(0.25, &map, &mut p, forward());
    assert_eq!(f.stage(), Stage::Lost);
    assert!(f.cues.is_empty());
    let f = Fight::load_sheet(f.route.sheet, &map, 0.);
    assert_eq!(f.route.opened, [false, false]);
    assert!(!f.started && f.hull == 100);
}

#[test]
fn assisted_modes_change_only_the_tell_and_the_timed_room() {
    for help in [false, true] {
        let (m, mut f) = station("nightfall");
        let mut p = SPAWN;
        f.route.support = settings::Support {
            longer_tells: help,
            extra_time: help,
        };
        f.started = true;
        f.timers[0] = 0.66;
        f.timers[1] = 10.;
        f.timers[2] = 10.;
        assert_eq!(f.deadline(), 0.);
        let mut tell = 0i32;
        for i in 1..=165 {
            f.cues.clear();
            f.advance(1. / 120., &m, &mut p, forward());
            if f.cues.contains(&Cue::Tell(0)) {
                tell = i;
            }
            if f.cues.contains(&Cue::Launch) {
                let target = if help { 144 } else { 72 };
                assert!((i - tell - target).abs() <= 1 && tell > 0);
                break;
            }
        }
        assert!(!f.shots.is_empty());
        let (_, mut g) = station("nf_platform");
        g.route.support.extra_time = help;
        g.started = true;
        g.elapsed = 38.02;
        g.update_route(g.route.sheet.spawn);
        assert_eq!(g.route.timeout, !help);
        g.elapsed = 58.02;
        g.update_route(g.route.sheet.spawn);
        assert!(g.route.timeout);
    }
}
#[test]
fn a_close_projectile_passes_on_one_side_only_once() {
    let (m, mut f) = station("nightfall");
    f.started = true;
    let mut p = SPAWN;
    let point = (p + Vec2::new(0.10, 2.)).extend(1.6);
    f.shots.push(Bolt {
        passed: false,
        start: point,
        pos: point,
        dir: Vec3::NEG_X,
    });
    f.advance(0.1, &m, &mut p, forward());
    assert_eq!(f.cues, [Cue::Pass(-100)]);
    assert_eq!(f.hull, 100);
}

#[test]
fn closing_tick_checks_the_clock_before_boarding_and_allows_the_last_legal_step() {
    let (m, base) = station("nf_platform");
    for hz in [30u32, 60, 120] {
        let mut f = Fight::load_sheet(base.route.sheet.clone(), &m, 0.);
        let mut p = f.route.sheet.spawn;
        let exit = f.route.sheet.exit.unwrap();
        f.started = true;
        f.hp = [0; MAX_FOES];
        let dt = 1. / hz as f64;
        for _ in 0..(hz * 38) {
            f.advance(dt, &m, &mut p, forward());
        }
        assert_eq!(f.elapsed, 38.);
        assert_eq!(f.combat_ticks, 4560);
        f.paused = true;
        f.advance(0.25, &m, &mut p, forward());
        assert!(!f.ended() && f.combat_ticks == 4560);
        f.paused = false;
        p = exit;
        f.advance(dt, &m, &mut p, forward());
        assert!(f.route.timeout && !f.route.extracted);
        assert_eq!(f.cues, [Cue::Loss]);
        f.advance(dt, &m, &mut p, forward());
        assert_eq!(f.cues, [Cue::Loss]);
        let mut f = Fight::load_sheet(base.route.sheet.clone(), &m, 0.);
        f.started = true;
        f.combat_ticks = 4559;
        f.elapsed = 4559. / 120.;
        f.hp = [0; MAX_FOES];
        f.advance(dt, &m, &mut p, forward());
        assert!(f.route.extracted && !f.route.timeout);
        assert_eq!(f.cues, [Cue::Clear]);
    }
}
#[test]
fn boarding_is_disabled_until_armed_guards_are_gone_and_restarting_discards_wake_state() {
    let (m, mut f) = station("nf_platform");
    f.update_route(f.route.sheet.exit.unwrap());
    assert_eq!(f.stage(), Stage::Scout);
    let at = Vec2::new(73., 50.);
    f.crossing(at, at + Vec2::X * 2.);
    assert_eq!(f.route.opened, [true, false]);
    f.hull = 20;
    let mut pos = at + Vec2::X * 2.;
    f.shots.push(Bolt {
        start: pos.extend(1.6),
        pos: pos.extend(1.6),
        dir: Vec3::NEG_X,
        passed: false,
    });
    f.advance(0.1, &m, &mut pos, forward());
    assert!(f.hull == 0 && f.shots.is_empty() && f.stage() == Stage::Lost);
    let f = Fight::load_sheet(f.route.sheet, &m, 0.);
    assert_eq!(
        (f.route.opened, f.taken, f.combat_ticks, f.stage()),
        ([false; 2], 0, 0, Stage::Scout)
    );
}
#[test]
fn actual_pellet_hits_count_as_a_single_connected_trigger() {
    let (m, mut f) = station("nightfall");
    f.burst = true;
    f.want = true;
    f.hull = 91;
    f.centers[0] = Vec3::new(61., 50., 1.8);
    f.shoot(&m, SPAWN.extend(1.6), Vec3::X);
    assert_eq!((f.serial, f.landed, f.repair_total), (1, 1, 9));
    f.shoot(&m, SPAWN.extend(1.6), Vec3::NEG_X);
    assert_eq!((f.serial, f.landed, f.repair_total), (2, 1, 9));
}

#[test]
fn platform_pause_freezes_a_live_bolt_and_resumes_it_once() {
    let (map, mut fight) = station("nf_platform");
    let mut at = Vec2::new(124., 50.);
    fight.crossing(Vec2::new(70., 50.), at);
    fight.hp = trio([0, 0, 3]);
    fight.timers[2] = 0.61;
    fight.cues.clear();
    for _ in 0..80 {
        fight.advance(1. / 120., &map, &mut at, forward());
        if !fight.shots.is_empty() {
            break;
        }
    }
    assert_eq!(fight.cues, [Cue::Tell(2), Cue::Launch]);
    assert_eq!(fight.shots.len(), 1);
    let bolt = fight.shots[0].pos;
    let ticks = fight.combat_ticks;
    let timers = fight.timers;
    let origin = at;
    fight.cues.clear();
    fight.paused = true;
    for _ in 0..8 {
        fight.advance(
            0.25,
            &map,
            &mut at,
            Control {
                motion: Vec2::X,
                hold: true,
                ..forward()
            },
        );
    }
    assert_eq!(
        (at, fight.timers, fight.combat_ticks),
        (origin, timers, ticks)
    );
    assert_eq!(fight.shots[0].pos, bolt);
    assert_eq!((fight.hull, fight.serial), (100, 0));
    assert!(fight.cues.is_empty());
    fight.paused = false;
    for _ in 0..60 {
        fight.advance(1. / 60., &map, &mut at, forward());
    }
    assert_eq!(fight.combat_ticks, ticks + 120);
    assert!(fight.shots.is_empty());
    assert_eq!((fight.hull, fight.taken), (80, 1));
    assert_eq!(fight.cues, [Cue::Pain]);
}

#[test]
fn crossing_the_platform_exit_early_does_not_reserve_a_clear() {
    let (map, mut fight) = station("nf_platform");
    let exit = fight.route.sheet.exit.unwrap();
    fight.crossing(Vec2::new(70., 50.), exit);
    fight.hp = trio([0, 0, 1]);
    let mut at = exit;
    fight.cues.clear();
    fight.advance(1. / 60., &map, &mut at, forward());
    assert!(!fight.route.extracted);
    let back = Control {
        motion: Vec2::NEG_X,
        ..forward()
    };
    fight.advance(0.25, &map, &mut at, back);
    assert!(at.distance(exit) > episode::BOARD_RADIUS);
    fight.strike(2, at.distance(fight.centers[2].xy()));
    fight.cues.clear();
    fight.advance(0.1, &map, &mut at, forward());
    assert!(fight.ready_to_leave());
    assert_eq!(fight.stage(), Stage::Fighting);
    assert!(fight.cues.is_empty());
    let board = Control {
        motion: Vec2::X,
        ..forward()
    };
    fight.advance(0.25, &map, &mut at, board);
    assert!(at.distance(exit) < episode::BOARD_RADIUS);
    assert_eq!(fight.stage(), Stage::Cleared);
    fight.advance(0.25, &map, &mut at, back);
    assert_eq!(fight.cues, [Cue::Clear]);
}

#[test]
fn the_platform_resolves_the_deadline_and_boarding_before_an_incoming_hit() {
    let (map, base) = station("nf_platform");
    for hz in [30., 60., 120.] {
        for (ticks, offset, expected) in [
            (4559, 0., vec![Cue::Clear]),
            (4560, 0., vec![Cue::Loss]),
            (4559, 6., vec![Cue::Pain, Cue::Loss]),
        ] {
            let mut fight = Fight::load_sheet(base.route.sheet.clone(), &map, 0.);
            let mut at = fight.route.sheet.exit.unwrap() - Vec2::X * offset;
            fight.crossing(Vec2::new(70., 50.), at);
            fight.cues.clear();
            fight.hull = 20;
            fight.hp = [0; MAX_FOES];
            fight.combat_ticks = ticks;
            fight.elapsed = ticks as f32 / 120.;
            fight.shots.push(Bolt {
                start: at.extend(1.6) + Vec3::X,
                pos: at.extend(1.6),
                dir: Vec3::NEG_X,
                passed: false,
            });
            fight.advance(1. / hz, &map, &mut at, forward());
            assert!(fight.ended());
            assert_eq!(fight.route.extracted, expected == [Cue::Clear]);
            assert_eq!(fight.route.timeout, ticks == 4560);
            assert_eq!(fight.hull, if offset > 0. { 0 } else { 20 });
            assert!(
                fight.shots.is_empty(),
                "a bolt survived the result at {hz} Hz"
            );
            fight.advance(0.25, &map, &mut at, forward());
            assert_eq!(fight.cues, expected);
        }
    }
}
#[test]
fn the_last_catch_tick_a_miss_and_a_double_arrival_share_one_clock() {
    let (map, base) = station("nightfall");
    for hz in [30_u32, 60, 120, 240] {
        for (range, count, caught, hull) in [(12.28, 1, 1, 100), (12.32, 1, 0, 80), (2.4, 2, 1, 80)]
        {
            let mut f = Fight::load_sheet(base.route.sheet.clone(), &map, 0.);
            let mut p = f.route.sheet.spawn;
            f.dash = DASH;
            f.started = true;
            let at = p.extend(1.6) + Vec3::X * range;
            f.shots = vec![
                Bolt {
                    pos: at,
                    start: at,
                    dir: Vec3::NEG_X,
                    passed: false
                };
                count
            ];
            for i in 0..hz / 2 {
                f.guard.input(i == 0, true);
                f.advance(1. / f64::from(hz), &map, &mut p, forward());
            }
            assert_eq!(f.guard.attempts, 1);
            assert_eq!(
                (f.guard.caught, f.hull, f.dash == 0.),
                (caught, hull, caught == 1)
            );
            assert_eq!(
                f.cues
                    .iter()
                    .filter(|c| matches!(c, Cue::Return(_)))
                    .count(),
                caught as usize
            );
            assert!(f.shots.is_empty());
            assert_eq!(f.combat_ticks, 60);
            eprintln!(
                "Hz {hz} range {range} incoming {count} catches {caught} hull {hull} dash {:.3}",
                f.dash
            );
        }
    }
}

#[test]
fn final_return_arms_boarding_and_the_next_tick_races_the_bell() {
    let (map, base) = station("nf_platform");
    let mut reference = None;
    for hz in [30_u32, 60, 120, 240] {
        let mut f = Fight::load_sheet(base.route.sheet.clone(), &map, 0.);
        let mut p = f.route.sheet.exit.unwrap();
        f.crossing(Vec2::new(70., 50.), p);
        f.hp = trio([0, 0, 3]);
        f.started = true;
        f.cues.clear();
        let eye = p.extend(crate::map::combat_eye(p, &map).unwrap());
        let target = f.centers[2];
        let dir = (eye - target).normalize();
        let c = Control {
            front: -dir.xy().normalize(),
            eye: eye.z,
            ..default()
        };
        f.shots.push(Bolt {
            start: target,
            pos: eye - dir * 2.7,
            dir,
            passed: false,
        });
        assert!(!f.ready_to_leave());
        for i in 0..hz / 2 {
            f.guard.input(i == 0, true);
            f.advance(1. / f64::from(hz), &map, &mut p, c);
        }
        let outcome = (
            f.combat_ticks,
            f.guard.caught,
            f.guard.hits,
            f.stage(),
            f.hull,
            f.route.extracted,
        );
        assert_eq!(outcome, *reference.get_or_insert(outcome));
        assert_eq!((f.guard.caught, f.guard.hits, f.hull), (1, 1, 100));
        assert_eq!((f.stage(), f.route.extracted), (Stage::Cleared, true));
        assert!(f.shots.is_empty() && f.guard.darts.is_empty());
        assert_eq!(f.cues.iter().filter(|c| **c == Cue::Clear).count(), 1);
        eprintln!("Hz {hz} return by platform {outcome:?}");
    }
}

#[test]
fn the_siding_can_be_skipped_or_walked_from_either_throat() {
    for lane in [0., 88., 99.] {
        for reverse in [false, true] {
            let (m, mut f) = station(drill::level(drill::YARD));
            assert_eq!(f.route.sheet.ordinal(), None);
            assert_eq!(f.practice_row(), Some(drill::YARD));
            let mut p = f.route.sheet.spawn;
            let (a, b) = if reverse { (95., 61.) } else { (61., 95.) };
            // Step around Bell while crossing the main hall in either direction.
            let around = [[67., 53.], [78., 53.]];
            let mut points = Vec::new();
            if lane == 0. || reverse {
                points.extend(around);
            }
            if lane > 0. {
                points.extend([[a, 50.], [a, lane], [b, lane], [b, 50.]]);
                if reverse {
                    points.extend(around);
                }
            }
            points.push([108., 50.]);
            for end in points {
                let goal = Vec2::from(end);
                for _ in 0..400 {
                    let step = (goal - p).clamp_length_max(0.25);
                    if step.length() < 0.001 {
                        break;
                    }
                    p = f.walk(&m, p, step);
                    f.update_route(p);
                }
                assert!(p.distance(goal) < 0.001, "{p:?} could not reach {goal:?}");
            }
            // Boarding is locked until the last enemy drops. This spur never
            // advances a campaign room and does not change the episode digest.
            assert!(!f.ended());
            f.hp = [0; MAX_FOES];
            f.update_route(p);
            assert_eq!(f.stage(), Stage::Cleared);
            assert!(f.route.sheet.next().is_none());
        }
    }
}

#[test]
fn steam_uses_the_declared_ticks_and_never_charges_twice_in_one_blast() {
    use vent::Phase::*;
    let (m, mut f) = station(drill::SIDING);
    let v = f.route.sheet.vent.unwrap();
    let mut p = v.at;
    let c = forward();
    f.timers = [100.; MAX_FOES];
    for _ in 0..800 {
        f.tick(&m, &mut p, c);
    }
    assert_eq!((f.steam.clock, f.hull), (0, 100));
    f.trigger = true;
    for i in 1..=826 {
        if i == 292 {
            p.y += 4.;
        } else if i == 294 {
            p = v.at;
        }
        f.tick(&m, &mut p, c);
        assert!(f.started && f.steam.armed);
        let t = i % 462;
        let expected = match t {
            0..180 => Idle,
            180..288 => Warning,
            288..342 => Blast,
            _ => Cooling,
        };
        assert_eq!(f.steam.clock, t);
        assert_eq!(v.phase(f.steam.clock), expected);
        assert_eq!(
            f.hull,
            if i < 288 {
                100
            } else if i < 750 {
                80
            } else {
                60
            }
        );
    }
    assert_eq!(f.taken, 2);
    f.retry(&m, default());
    assert_eq!(f.hull, 100);
    assert!(!f.steam.armed && !f.steam.fatal && f.steam.clock == 0);
}

#[test]
fn entering_a_live_vent_late_costs_one_hit_and_leaves_a_specific_loss_reason() {
    let (m, mut f) = station(drill::SIDING);
    let v = f.route.sheet.vent.unwrap();
    let mut p = v.at + Vec2::X * 2.;
    f.hull = 20;
    f.timers = [100.; MAX_FOES];
    f.trigger = true;
    for _ in 0..340 {
        f.tick(&m, &mut p, forward());
    }
    assert_eq!(f.hull, 20);
    p = v.at + Vec2::Y * 2.99;
    f.tick(&m, &mut p, forward());
    assert_eq!(f.stage(), Stage::Lost);
    assert!(f.steam.fatal);
    assert_eq!(f.taken, 1);
    assert_eq!(f.cues.iter().filter(|x| **x == Cue::Loss).count(), 1);
    for _ in 0..120 {
        f.tick(&m, &mut p, forward());
    }
    assert_eq!(f.steam.clock, 341);
}

#[test]
fn a_dash_tests_each_accepted_axis_against_live_steam() {
    // Movement slides along X and then Y. The NE dash cuts across the
    // top-left corner. Its exact reverse goes around it, outside the paint.
    for (before, northeast, hits) in [
        (286, true, 0),
        (287, true, 1),
        (300, true, 1),
        (340, true, 1),
        (341, true, 0),
        (300, false, 0),
    ] {
        let (m, mut f) = station(drill::SIDING);
        let v = f.route.sheet.vent.unwrap();
        let start = Vec2::new(74.95, 90.15);
        let dir = Vec2::ONE.normalize();
        let end = start + dir * dash_distance(DT);
        let (mut p, goal, front) = if northeast {
            (start, end, dir)
        } else {
            (end, start, -dir)
        };
        assert!(v.gap(p).length() > 0. && v.gap(goal).length() > 0.);
        f.started = true;
        f.steam.armed = true;
        f.steam.clock = before;
        f.jump = true;
        f.tick(&m, &mut p, Control { front, ..forward() });
        assert!(p.distance(goal) < 0.001);
        assert_eq!(f.steam.clock, before + 1);
        assert_eq!(f.taken, hits, "tick {} / NE {northeast}", before + 1);
        assert_eq!(f.hull, 100 - 20 * hits as i32);
        f.tick(&m, &mut p, forward());
        assert_eq!(f.taken, hits, "a crossing must not leak into the next tick");
    }
}

#[test]
fn a_plate_can_never_straddle_a_threshold_solid_or_machine() {
    let (m, f) = station(drill::SIDING);
    let s = &f.route.sheet;
    let v = s.vent.unwrap();
    assert_eq!(v.half(), Vec2::new(1.5, 3.));
    for q in 0..4 {
        let w = vent::Vent { quarter: q, ..v };
        assert!(w.validate(s, &m).is_ok());
    }
    for at in [
        Vec2::new(61., 66.),
        Vec2::new(77., 93.),
        s.spawn,
        s.exit.unwrap(),
        Vec2::new(96., 46.),
        Vec2::new(55., 20.),
        Vec2::new(61., 78.),
        Vec2::new(f32::NAN, 0.),
    ] {
        assert!(vent::Vent { at, ..v }.validate(s, &m).is_err(), "{at:?}");
    }
    for w in [
        vent::Vent { idle: 59, ..v },
        vent::Vent { quarter: 4, ..v },
        vent::Vent { warning: 71, ..v },
        vent::Vent { blast: 121, ..v },
        vent::Vent { cooldown: 361, ..v },
    ] {
        assert!(w.validate(s, &m).is_err());
    }
    let mut changed = s.clone();
    changed.version = 1;
    assert!(changed.validate(drill::SIDING, &m).is_err());
    changed.version = 2;
    changed.vent = None;
    assert!(changed.validate(drill::SIDING, &m).is_err());
    let mut data = serde_json::to_value(s).unwrap();
    data["vent"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<episode::Sheet>(data).is_err());
    let original = serde_json::to_value(episode::Sheet::default()).unwrap();
    assert!(original.get("vent").is_none());
}
