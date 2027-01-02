use super::*;
fn map() -> Map {
    let mut a = App::new();
    a.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    crate::map::save::load_map("nightfall", a.world().resource::<AssetServer>()).unwrap()
}
fn at_rate(hz: u32, fire: bool, dash: bool) -> (Vec2, Fight, usize) {
    let map = map();
    let mut f = Fight {
        jump: dash,
        ..default()
    };
    let mut p = SPAWN;
    let mut shots = 0;
    for _ in 0..hz {
        f.cues.clear();
        f.advance(
            1. / hz as f64,
            &map,
            &mut p,
            Control {
                front: Vec2::X,
                eye: 1.6,
                pitch: 0.62,
                hold: fire,
                ..default()
            },
        );
        shots += f.cues.iter().filter(|x| **x == Cue::Shot).count();
    }
    (p, f, shots)
}
#[test]
fn dash_and_automatic_fire_match_at_multiple_display_rates() {
    for hz in [30, 60, 120, 165, 240] {
        let (p, f, shots) = at_rate(hz, true, true);
        assert!(p.distance(SPAWN + 11.5 * Vec2::X) < 0.0001, "{hz} {p}");
        assert_eq!(f.dash, 0.);
        // Half a cylinder in the first second, at ticks 0, 40 and 80.
        assert_eq!(shots, 3);
        assert_eq!(f.supply.loading, 0);
        assert_eq!(f.supply.mag[0], 3);
        assert_eq!(f.hp, trio([3; 3]));
        assert!((f.elapsed - 1.).abs() < 0.0001);
    }
}
#[test]
fn faster_stride_crosses_thirty_units_and_the_dash_rearms_at_tick_105() {
    let m = map();
    for hz in [30u32, 60, 120, 165, 240] {
        let mut f = Fight::default();
        // Measure the stride on a clear parallel lane. Iris now blocks y=50.
        let mut p = Vec2::new(50., 55.);
        let c = Control {
            front: Vec2::X,
            motion: Vec2::X,
            eye: 1.6,
            ..default()
        };
        for _ in 0..hz {
            f.advance(1. / hz as f64, &m, &mut p, c);
        }
        assert!(p.distance(Vec2::new(80., 55.)) < 0.0001, "{hz} {p}");
        assert_eq!(f.stage(), Stage::Scout);
    }
    let mut f = Fight {
        jump: true,
        ..default()
    };
    let c = Control {
        front: Vec2::X,
        eye: 1.6,
        ..default()
    };
    let mut p = SPAWN;
    for t in 0..=105 {
        f.cues.clear();
        f.jump = true;
        f.tick(&m, &mut p, c);
        assert_eq!(
            f.cues.contains(&Cue::Dash),
            matches!(t, 0 | 105),
            "tick {t}"
        );
        if t == 14 || t == 104 {
            assert!(p.distance(SPAWN + Vec2::X * 11.5) < 0.0001);
        }
    }
}
#[test]
fn armed_clock_never_runs_during_scout_or_pause() {
    let m = map();
    let mut f = Fight::default();
    let mut pos = SPAWN;
    for _ in 0..40 {
        f.advance(0.25, &m, &mut pos, Control::default())
    }
    assert_eq!(f.timers, trio([2.2, 3.3, 4.4]));
    assert!(f.shots.is_empty());
    f.paused = true;
    let t = f.age;
    f.advance(
        0.25,
        &m,
        &mut pos,
        Control {
            hold: true,
            ..default()
        },
    );
    assert_eq!(f.age, t);
    assert_eq!(f.stage(), Stage::Scout);
}
#[test]
fn sprint_has_a_smooth_stop_and_stays_inside_cover() {
    let m = map();
    let mut p = Vec2::new(52., 29.);
    let mut f = Fight {
        jump: true,
        ..default()
    };
    for _ in 0..18 {
        f.advance(
            1. / 120.,
            &m,
            &mut p,
            Control {
                front: Vec2::X,
                eye: 1.6,
                ..default()
            },
        );
    }
    assert!(p.x > 55. && p.x < 56.);
    assert!(dash_distance(DT) > dash_distance(BURST) - dash_distance(BURST - DT));
}
#[test]
fn partial_repair_reports_actual_gain_and_distance_is_strict() {
    for (d, hp, want) in [
        (14.99, 89, 11),
        (15., 55, 0),
        (15.1, 10, 0),
        (14., 100, 0),
        (10., 33, 20),
    ] {
        let mut f = Fight {
            hull: hp,
            hp: trio([1, 3, 3]),
            ..default()
        };
        f.strike(0, d);
        assert_eq!(f.repairs, want);
        assert_eq!(f.hull, hp + want);
        assert_eq!(f.cues.contains(&Cue::Repair), want > 0);
    }
}
#[test]
fn paused_and_retried_collapse_never_replays_a_kill() {
    let m = map();
    let mut pos = SPAWN;
    let mut f = Fight {
        hp: trio([1, 0, 0]),
        ..default()
    };
    let c = Control {
        front: Vec2::X,
        eye: 1.6,
        hold: true,
        ..default()
    };
    f.advance(1. / 60., &m, &mut pos, c);
    assert_eq!(f.stage(), Stage::Cleared);
    assert_eq!(f.cues.iter().filter(|e| **e == Cue::Clear).count(), 1);
    f.cues.clear();
    let t = f.elapsed;
    for _ in 0..60 {
        f.advance(1. / 60., &m, &mut pos, c);
    }
    assert_eq!(f.elapsed, t);
    assert!(f.ending > 0.95);
    assert!(f.cues.is_empty());
    assert!(f.fx.row.iter().all(|s| s.age >= s.life));
    let age = Fight::default().busted;
    assert_eq!(age[..LEADS], [0.; LEADS]);
    assert!(age[LEADS..].iter().all(|&t| t >= 10.));
}
#[test]
fn dropped_frame_keeps_ordered_ticks() {
    let map = map();
    let mut f = Fight::default();
    let mut p = SPAWN;
    let c = Control {
        front: Vec2::X,
        eye: 1.6,
        pitch: 0.62,
        hold: true,
        ..default()
    };
    f.advance(0.25, &map, &mut p, c);
    assert_eq!(f.serial, 1);
    assert!((f.elapsed - 0.25).abs() < 0.0001);
    f.advance(0.25, &map, &mut p, c);
    assert_eq!(f.serial, 2);
    assert!((f.elapsed - 0.50).abs() < 0.0001);
}
#[test]
fn last_strike_wins_before_incoming_bolt() {
    let mut f = Fight {
        hp: trio([1, 0, 0]),
        hull: 20,
        started: true,
        ..default()
    };
    let mut p = SPAWN;
    f.shots.push(Bolt {
        passed: false,
        start: p.extend(1.6),
        pos: p.extend(1.6),
        dir: Vec3::X,
    });
    f.tick(
        &map(),
        &mut p,
        Control {
            front: Vec2::X,
            eye: 1.6,
            hold: true,
            ..default()
        },
    );
    assert_eq!(f.stage(), Stage::Cleared);
    assert_eq!(f.hull, 20);
    assert!(f.shots.is_empty());
}

/// A tool can supply the ordinary keyboard and mouse tape to this unit test.
/// It never writes to the live game or bypasses the encounter's collision code.
#[test]
fn replay_private_inputs_when_supplied() {
    let Some(path) = std::env::var_os("JADE_TEST_TAPE") else {
        return;
    };
    #[derive(serde::Deserialize)]
    struct Frame {
        keys: String,
        trigger: bool,
        dx: f32,
        dy: f32,
    }
    let inputs: Vec<Frame> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let name = std::env::var("JADE_TEST_START").unwrap_or("nightfall".into());
    let (mut world, mut f) = episode::level(&name, 0.).unwrap();
    let mut view = ViewInfo::default();
    let mut rot = Transform::from_translation(f.route.sheet.spawn.extend(0.));
    let mut p = f.route.sheet.spawn;
    for (i, key) in inputs.iter().enumerate() {
        f.cues.clear();
        if key.keys.contains('r') {
            f = Fight::load_sheet(f.route.sheet.clone(), &world, f.route.prior);
            p = f.route.sheet.spawn;
            rot = Transform::from_translation(p.extend(0.));
            view.pitch = 0.;
            f.locked = true;
            continue;
        }
        if key.keys.contains('e') && f.stage() == Stage::Cleared {
            f.route.travel_to = f.route.sheet.ordinal().map(|j| (j + 1) % 3)
        }
        if f.route.travel_to.is_some() {
            if episode::travel(&mut f, &mut rot, &mut view, &mut world, 1. / 60.)
                && f.route.travel_to.is_none()
            {
                p = rot.translation.xy();
                println!("{i} NEXT {}  {:.3} s", f.route.sheet.map, f.route.prior);
            }
            continue;
        }
        if key.keys.contains('p') && !f.ended() {
            f.paused = !f.paused;
            f.locked = true;
            continue;
        }
        if f.paused {
            continue;
        }
        if !key.trigger {
            f.locked = false;
        }
        if key.keys.contains('q') {
            f.equip(!f.want);
        }
        if key.keys.contains('1') {
            f.equip(false);
        }
        if key.keys.contains('2') {
            f.equip(true);
        }
        if !f.ended() {
            rot.rotate_z(-key.dx * 0.002);
            view.pitch = (view.pitch - key.dy * 0.002).clamp(-1.6, 1.6);
        }
        let front = (rot.rotation * Vec3::X).xy();
        let axis =
            |a: char, b: char| f32::from(key.keys.contains(a)) - f32::from(key.keys.contains(b));
        let motion = (front * axis('w', 's') + front.perp() * axis('a', 'd')).normalize_or_zero();
        f.jump = key.keys.contains('j');
        let eye = trace::ground(&world, p) + crate::EYE_OFFSET;
        f.advance(
            0.016666667,
            &world,
            &mut p,
            Control {
                front,
                motion,
                eye,
                pitch: view.pitch,
                hold: key.trigger && !f.locked,
            },
        );
        rot.translation = p.extend(0.);
        if !f.cues.is_empty() || i % 60 == 0 {
            println!(
                "{i:4} at {:.2},{:.2} yaw {:.3}  life {} nests {:?} lane {:.2} {:?}  {:?}",
                p.x,
                p.y,
                front.to_angle(),
                f.hull,
                f.hp,
                f.centers[1].y,
                f.cues,
                f.stage()
            );
        }
    }
    println!(
        "END {} {:?}  {:.3} s aggregate {:.3} s",
        f.route.sheet.map,
        f.stage(),
        f.elapsed,
        f.route.prior + f.elapsed
    );
}

#[path = "foundation_cases.rs"]
mod foundations;
