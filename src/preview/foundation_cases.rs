//! Replayable fixtures for portal, cover and contact regressions. Use the same
//! map representation, ordered fixed ticks and weapon queries as play().
use super::*;
use crate::map::{Obstacle, find_player_sector, save};

fn room(name: &str) -> Map {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    save::load_map(name, app.world().resource::<AssetServer>()).unwrap()
}

// Test's two connected sectors meet at x=100, between y=40 and y=60.
// Keep its real reciprocal portal, clear the decoration, and set a measurable
// two-unit riser under a three-unit aperture, far above world Z=0.
fn step_room() -> Map {
    let mut map = room("test");
    for (i, sector) in map.sectors.iter_mut().enumerate() {
        sector.floor_height = [4., 6.][i];
        sector.ceiling_height = [14., 9.][i];
        sector.obstacles.clear();
    }
    map
}

// Geometry only; four vertices and sides on the same saved-map obstacle type.
fn post(map: &mut Map, sector: usize, lo: Vec3, hi: Vec3) {
    let base = map.vertices.len();
    map.vertices.extend([
        lo.xy(),
        Vec2::new(hi.x, lo.y),
        hi.xy(),
        Vec2::new(lo.x, hi.y),
    ]);
    let edges = (0..4)
        .map(|i| {
            let mut edge = map.sectors[sector].walls[0].clone();
            edge.start_idx = base + i;
            edge.end_idx = base + (i + 1) % 4;
            edge.back_side_def = None;
            edge
        })
        .collect();
    let obstacles = &mut map.sectors[sector].obstacles;
    obstacles.push(Obstacle {
        id: obstacles.len(),
        edges,
        bottom: lo.z,
        top: hi.z,
        side_texture: default(),
        top_texture: default(),
        bottom_texture: default(),
    });
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() < 0.0001, "{a} != {b}");
}

#[test]
fn reciprocal_portal_aperture_riser_and_two_remote_caps() {
    let map = step_room();
    let a = Vec2::new(92., 50.);
    let b = Vec2::new(112., 50.);
    assert_eq!(find_player_sector(a, &map), Some(0));
    assert_eq!(find_player_sector(b, &map), Some(1));
    for (p, q, t) in [(a, b, 0.4), (b, a, 0.6)] {
        assert_eq!(trace::surface(&map, p.extend(7.), q.extend(7.)), None);
        // Crossing at the step or header is an impact even when departing
        // exactly in its plane.
        for z in [6., 9.] {
            close(trace::surface(&map, p.extend(z), q.extend(z)).unwrap(), t);
        }
        let closed_y = |v: Vec2| Vec2::new(v.x, 40. + 0.5 * (v.x - 100.)).extend(7.);
        close(trace::surface(&map, closed_y(p), closed_y(q)).unwrap(), t);
    }
    for (p, bottom, top) in [(a, 4., 14.), (b, 6., 9.)] {
        close(
            trace::surface(&map, p.extend(7.), p.extend(1.)).unwrap(),
            (7. - bottom) / 6.,
        );
        close(
            trace::surface(&map, p.extend(7.), p.extend(15.)).unwrap(),
            (top - 7.) / 8.,
        );
    }
}

#[test]
fn origin_inside_cover_stops_before_a_target_or_an_exit_face() {
    let mut m = step_room();
    post(
        &mut m,
        1,
        Vec3::new(106., 45., 6.),
        Vec3::new(110., 55., 8.),
    );
    let inside = Vec3::new(106.5, 50., 7.);
    assert_eq!(trace::surface(&m, inside, inside + Vec3::X * 7.), Some(0.));
    let below = Vec3::new(108., 50., 5.9);
    assert_eq!(trace::surface(&m, below, below + Vec3::Z * 2.), Some(0.));
}

#[test]
fn flanker_stands_on_the_sector_it_moves_into() {
    let mut m = step_room();
    for p in &mut m.vertices {
        *p = Vec2::new(p.y, p.x);
    }
    let mut sheet = episode::Sheet::default();
    sheet.actors[0].kind = episode::Kind::Flanker;
    sheet.actors[0].at = Vec2::new(50., 98.);
    sheet.actors[0].lane = 5.;
    let mut f = Fight::load_sheet(sheet, &m, 0.);
    f.started = true;
    let mut player = Vec2::new(50., 80.);
    for _ in 0..110 {
        f.tick(
            &m,
            &mut player,
            Control {
                eye: 5.6,
                front: Vec2::Y,
                ..default()
            },
        );
    }
    assert_eq!(find_player_sector(f.centers[0].xy(), &m), Some(1));
    close(f.centers[0].z, 7.30);
    f.arm_lane(0);
    for _ in 0..110 {
        f.tick(
            &m,
            &mut player,
            Control {
                eye: 5.6,
                front: Vec2::Y,
                ..default()
            },
        );
    }
    assert_eq!(find_player_sector(f.centers[0].xy(), &m), Some(0));
    close(f.centers[0].z, 5.30);
}

#[test]
fn barrel_caught_on_side_cover_cannot_fire_along_the_clear_sight_line() {
    let eye = Vec3::new(85., 50., 6.2);
    let mut m = step_room();
    // In a settled pose the off-centre muzzle is in the negative-Y half;
    // a thin lip lies between it and the eye while the reticle sees the bot.
    post(
        &mut m,
        0,
        Vec3::new(85.43, 49.60, 5.),
        Vec3::new(85.65, 49.95, 7.),
    );
    assert!(trace::surface(&m, eye, eye + Vec3::X * 15.).is_none());
    for burst in [false, true] {
        let mut f = Fight {
            burst,
            want: burst,
            age: 2.,
            ..default()
        };
        f.centers[0] = eye + Vec3::X * 8.;
        f.shoot(&m, eye, Vec3::X);
        assert_eq!(
            f.hp,
            trio([3; 3]),
            "muzzle {:?}, impact {:?}",
            f.muzzle,
            f.aim_end
        );
        assert!(f.aim_end.x <= 85.65);
    }
}

#[test]
fn post_between_muzzle_and_target_can_clip_one_shot_after_the_barrel_is_clear() {
    let mut m = step_room();
    let eye = Vec3::new(85., 50., 5.6);
    post(
        &mut m,
        0,
        Vec3::new(87., 49.75, 4.),
        Vec3::new(87.04, 49.94, 7.),
    );
    let mut f = Fight {
        age: 2.,
        ..default()
    };
    f.centers[0] = eye + 10. * Vec3::X;
    f.shoot(&m, eye, Vec3::X);
    assert!(trace::surface(&m, eye, f.muzzle).is_none());
    assert!(trace::surface(&m, eye, f.centers[0]).is_none());
    assert_eq!(f.hp[0], 3);
    close(f.aim_end.x, 87.);
}

#[test]
fn exposed_target_in_front_of_a_thin_post_wins_and_a_protruding_target_behind_it_is_safe() {
    let mut m = step_room();
    let eye = Vec3::new(80., 50., 5.6);
    post(
        &mut m,
        0,
        Vec3::new(90., 48., 4.),
        Vec3::new(90.05, 52., 14.),
    );
    let mut f = Fight {
        age: 2.,
        ..default()
    };
    f.centers[0] = Vec3::new(90.8, 50., 5.6);
    f.shoot(&m, eye, Vec3::X);
    assert_eq!(f.hp[0], 3);
    close(f.aim_end.x, 90.);
    f.centers[1] = Vec3::new(85., 50., 5.6);
    f.shoot(&m, eye, Vec3::X);
    assert_eq!(f.hp, trio([3, 2, 3]));
    close(f.aim_end.x, 85. - RADIUS);
}

#[test]
fn dash_ascending_a_portal_fires_from_the_new_floor_in_the_same_tick() {
    let m = step_room();
    let mut p = Vec2::new(99.75, 50.);
    let mut f = Fight {
        jump: true,
        ..default()
    };
    f.centers[0] = Vec3::new(110., 50., 7.6);
    f.tick(
        &m,
        &mut p,
        Control {
            eye: 5.6,
            hold: true,
            front: Vec2::X,
            ..default()
        },
    );
    assert!(p.x > 100.);
    assert_eq!(f.hp[0], 2);
    close(f.aim_end.z, 7.6);
}

#[test]
fn the_same_finite_lintel_clips_pitched_fire_and_allows_lower_and_higher_sight_lines() {
    let mut m = step_room();
    let p = Vec3::new(107., 50., 7.);
    post(
        &mut m,
        1,
        Vec3::new(113., 47., 7.5),
        Vec3::new(113.04, 53., 8.5),
    );
    let y = Vec3::new(121., 50., 7.);
    for sign in [1., -1.] {
        let start = if sign > 0. { p } else { y };
        let end = if sign > 0. { y } else { p };
        for height in [7., 8.7] {
            let at = |v: Vec3| v.xy().extend(height);
            assert!(trace::surface(&m, at(start), at(end)).is_none());
        }
        let at = |v: Vec3| v.xy().extend(8.);
        let t = trace::surface(&m, at(start), at(end)).unwrap();
        close(start.lerp(end, t).x, if sign > 0. { 113. } else { 113.04 });
    }
    let mut f = Fight {
        age: 2.,
        ..default()
    };
    f.centers[0] = Vec3::new(120., 50., 8.8);
    f.shoot(&m, p, (f.centers[0] - p).normalize());
    assert_eq!(f.hp[0], 3);
    close(f.aim_end.x, 113.);
}

#[test]
fn both_weapon_ranges_end_before_distant_armor() {
    let mut m = step_room();
    for xy in &mut m.vertices {
        *xy *= 4.;
    }
    let p = Vec3::new(56., 50., 5.6);
    for (burst, range) in [(false, 220.), (true, 31.)] {
        let mut f = Fight {
            age: 2.,
            burst,
            want: burst,
            ..default()
        };
        f.centers = trio([
            p + Vec3::X * (range + RADIUS + 0.1),
            p - Vec3::X * 5.,
            p - Vec3::X * 9.,
        ]);
        f.shoot(&m, p, Vec3::X);
        assert_eq!(f.hp, trio([3; 3]));
        close(f.aim_end.x, p.x + range);
        f.centers[0].x -= 0.2;
        f.shoot(&m, p, Vec3::X);
        assert_eq!(f.hp, trio([2, 3, 3]));
    }
}

#[test]
fn nearly_level_caps_and_distant_grazes_keep_the_first_contact() {
    let m = step_room();
    let z = 4.0_f32;
    let a = Vec3::new(88., 50., z.next_up());
    let b = Vec3::new(89., 50., z.next_down());
    close(trace::surface(&m, a, b).unwrap(), (z - a.z) / (b.z - a.z));
    for (offset, hit) in [(RADIUS.next_down(), true), (RADIUS.next_up(), false)] {
        assert_eq!(
            trace::sphere(Vec3::ZERO, Vec3::X, Vec3::new(200., offset, 0.), RADIUS).is_some(),
            hit
        );
    }
}

#[test]
fn actual_shot_repair_threshold_is_measured_to_first_contact_and_paid_once() {
    let m = step_room();
    let eye = Vec3::new(60., 50., 5.6);
    for (distance, health, gain) in [
        (14.99, 89, 11),
        (15., 60, 0),
        (15.01, 60, 0),
        (12., 20, 20),
        (10., 100, 0),
    ] {
        let mut f = Fight {
            hull: health,
            age: 2.,
            ..default()
        };
        f.centers[0] = eye + Vec3::X * (distance + RADIUS);
        for shot in 1..=4 {
            f.shoot(&m, eye, Vec3::X);
            assert_eq!(f.hp[0], 3u8.saturating_sub(shot));
            assert_eq!(f.hull, if shot < 3 { health } else { health + gain });
        }
        assert_eq!(f.cues.iter().filter(|e| **e == Cue::Break).count(), 1);
        assert_eq!(
            f.cues.iter().filter(|e| **e == Cue::Repair).count(),
            usize::from(gain > 0)
        );
    }
}

// These input tapes specify display-independent boundaries in the game's
// 120-Hz clock. Shot serial is also the original effects seed source.
#[derive(Clone, Copy, Debug)]
enum Scenario {
    Nearest,
    ThinPost,
    Behind,
    Seam,
    DescendAndReturn,
    LastStrike,
    RepairUnderFire,
    LethalVolley,
}
#[derive(Debug, PartialEq)]
struct Observation {
    tick: u32,
    player: Vec2,
    hull: i32,
    actors: [u8; MAX_FOES],
    gates: [bool; 2],
    stage: Stage,
    serial: u32,
    bolts: usize,
    events: Vec<Cue>,
}
fn replay(case: Scenario, hz: u32) -> Vec<Observation> {
    let mut m = step_room();
    let mut p = Vec2::new(82., 50.);
    let mut f = Fight {
        started: true,
        age: 0.,
        serial: 17,
        timers: [90.; MAX_FOES],
        ..default()
    };
    let mut front = Vec2::X;
    let mut trigger = false;
    let bolt = |pos, dir| Bolt {
        passed: false,
        start: pos,
        pos,
        dir,
    };
    f.centers = trio([
        Vec3::new(80., 68., 5.6),
        Vec3::new(82., 74., 5.6),
        Vec3::new(65., 35., 5.6),
    ]);
    let mut ticks = 24;
    match case {
        Scenario::Nearest => {
            // Tap Fan at the close pair. All three live rays land on the
            // nearer guard before it can peel away from the backstop.
            f.supply.alt = true;
            ticks = 48;
            // Put the nearer sentry after the farther one in data order.
            f.centers[0] = Vec3::new(94., 50., 5.6);
            f.centers[1] = Vec3::new(91., 50., 5.6);
            f.hull = 89;
        }
        Scenario::ThinPost => {
            p.x = 94.78;
            post(
                &mut m,
                0,
                Vec3::new(94., 48., 4.),
                Vec3::new(94.04, 52., 13.),
            );
            f.shots.push(bolt(Vec3::new(93.89, 50., 5.6), Vec3::X));
        }
        Scenario::Behind => {
            f.shots.push(bolt(p.extend(5.6) - Vec3::X * 2.35, Vec3::X));
        }
        Scenario::Seam => {
            p.x = 103.2;
            for z in [5.8, 7.6] {
                f.shots.push(bolt(Vec3::new(99.1, 50., z), Vec3::X));
            }
        }
        Scenario::DescendAndReturn => {
            p.x = 106.;
            front = Vec2::NEG_X;
            f.jump = true;
            f.route.sheet.gates.push(episode::Gate {
                x: 100.,
                from_y: 46.,
                to_y: 54.,
            });
        }
        Scenario::LastStrike => {
            trigger = true;
            front = Vec2::NEG_X;
            f.centers[0] = Vec3::new(58., 50., 5.6);
            f.hp = trio([1, 0, 0]);
            f.hull = 20;
            f.shots.push(bolt(p.extend(5.6), Vec3::X));
        }
        Scenario::RepairUnderFire => {
            trigger = true;
            f.centers[0] = Vec3::new(92., 50., 5.6);
            f.hp[0] = 1;
            f.hull = 20;
            f.shots.push(bolt(p.extend(5.6) - Vec3::X * 0.3, Vec3::X));
        }
        Scenario::LethalVolley => {
            for i in 0..12 {
                let dir = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 12.).extend(0.);
                f.shots.push(bolt(p.extend(5.6) - dir * 1.1, dir));
            }
        }
    }
    let mut observations = Vec::new();
    for (length, look, walk, hold) in [
        (ticks, front, Vec2::ZERO, trigger),
        (
            48,
            Vec2::X,
            if matches!(case, Scenario::DescendAndReturn) {
                Vec2::X
            } else {
                Vec2::ZERO
            },
            false,
        ),
    ] {
        let mut events = Vec::new();
        for _ in 0..length * hz / 120 {
            let c = Control {
                front: look,
                motion: walk,
                hold,
                eye: trace::ground(&m, p) + crate::EYE_OFFSET,
                ..default()
            };
            f.advance(1. / f64::from(hz), &m, &mut p, c);
            events.append(&mut f.cues);
        }
        observations.push(Observation {
            tick: (f.age / DT).round() as u32,
            player: p,
            hull: f.hull,
            actors: f.hp,
            gates: f.route.opened,
            stage: f.stage(),
            serial: f.serial,
            bolts: f.shots.len(),
            events,
        });
    }
    let first = &observations[0];
    let last = &observations[1];
    let count = |cue| first.events.iter().filter(|e| **e == cue).count();
    match case {
        Scenario::Nearest => {
            assert_eq!(first.actors, trio([3, 0, 3]));
            assert_eq!(count(Cue::Shot), 3);
            assert_eq!(first.hull, 100);
            assert_eq!(count(Cue::Hit), 3);
            assert_eq!(count(Cue::Repair), 1);
        }
        Scenario::ThinPost => {
            assert_eq!(first.hull, 100);
            assert_eq!(first.bolts, 0);
            assert_eq!(count(Cue::Pain), 0);
        }
        Scenario::Behind | Scenario::Seam => {
            assert_eq!(first.hull, 80);
            assert_eq!(first.bolts, 0);
            assert_eq!(count(Cue::Pain), 1);
        }
        Scenario::DescendAndReturn => {
            // One westbound dash, then 48 eastbound ticks at 30 units per second.
            close(first.player.x, 94.5);
            close(last.player.x, 106.5);
            assert_eq!(first.gates, [false; 2]);
            assert_eq!(last.gates, [true, false]);
            assert_eq!(last.events.iter().filter(|e| **e == Cue::Gate).count(), 1);
        }
        Scenario::LastStrike => {
            assert_eq!(first.stage, Stage::Cleared);
            assert_eq!(first.hull, 20);
            assert_eq!(count(Cue::Clear), 1);
            assert_eq!(count(Cue::Pain), 0);
        }
        Scenario::RepairUnderFire => {
            assert_eq!(first.hull, 20);
            assert_eq!(first.actors, trio([0, 3, 3]));
            assert_eq!(first.stage, Stage::Fighting);
            assert_eq!(count(Cue::Pain), 1);
            assert_eq!(count(Cue::Repair), 1);
        }
        Scenario::LethalVolley => {
            assert_eq!(first.hull, 0);
            assert_eq!(first.stage, Stage::Lost);
            assert_eq!(first.bolts, 0);
            assert_eq!(count(Cue::Loss), 1);
            assert!(last.events.is_empty());
        }
    }
    observations
}
#[test]
fn eight_ordered_tapes_match_at_30_60_120_and_240_hz() {
    use Scenario::*;
    for case in [
        Nearest,
        ThinPost,
        Behind,
        Seam,
        DescendAndReturn,
        LastStrike,
        RepairUnderFire,
        LethalVolley,
    ] {
        let reference = replay(case, 120);
        for hz in [30, 60, 240] {
            assert_eq!(replay(case, hz), reference, "{case:?} at {hz} Hz");
        }
        eprintln!("{case:?}: {reference:?}");
    }
}

#[test]
fn authored_tread_riser_and_cheek_stop_shots_on_the_unmodified_test_map() {
    let m = room("test");
    let cast = |a: Vec3, b: Vec3, axis: usize, coord: f32| {
        let t = trace::surface(&m, a, b).expect("ray went through the intact staircase");
        close(a.lerp(b, t)[axis], coord);
    };
    cast(Vec3::new(89., 50., 3.25), Vec3::new(95., 50., 3.25), 0, 92.);
    cast(Vec3::new(92.5, 50., 6.), Vec3::new(92.5, 50., 1.), 2, 3.5);
    cast(Vec3::new(95., 38., 2.), Vec3::new(95., 43., 2.), 1, 40.);
    assert_eq!(
        trace::surface(&m, Vec3::new(89., 50., 7.1), Vec3::new(103., 50., 7.1)),
        None
    );
}

fn play_fixture(m: Map, p: Vec2) -> (App, Entity, Entity) {
    use bevy::app::TaskPoolPlugin;
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_nanos(8_333_334));
    let mut app = App::new();
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
        .init_asset::<Image>()
        .insert_resource(m)
        .insert_resource(time)
        .insert_resource(profile::Book::open(false))
        .init_resource::<Options>()
        .init_resource::<Fight>()
        .init_resource::<ViewInfo>()
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .add_systems(Update, play);
    let player = app
        .world_mut()
        .spawn((Player, Transform::from_translation(p.extend(0.))))
        .id();
    let window = app
        .world_mut()
        .spawn((
            Window {
                focused: true,
                ..default()
            },
            PrimaryWindow,
            CursorOptions::default(),
        ))
        .id();
    (app, player, window)
}
fn keys(app: &mut App, pressed: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    for &key in pressed {
        input.press(key);
    }
}
fn frame(app: &mut App) {
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .clear();
}
fn position(app: &App, player: Entity) -> Vec2 {
    app.world()
        .get::<Transform>(player)
        .unwrap()
        .translation
        .xy()
}

#[test]
fn campaign_and_practice_use_the_same_five_weapon_keys() {
    use KeyCode::*;
    for practice in [false, true] {
        let (mut app, _, _) = play_fixture(room("nightfall"), SPAWN);
        app.world_mut().resource_mut::<profile::Book>().practice = practice;
        app.world_mut().resource_mut::<Fight>().ready_blade();
        for (key, slot) in [
            (Digit2, 1),
            (Digit3, 1),
            (Digit4, 3),
            (Digit5, 3),
            (Digit6, 3),
            (Digit7, 6),
            (Digit8, 0),
            (Digit1, SHRIKE),
        ] {
            keys(&mut app, &[key]);
            for _ in 0..45 {
                frame(&mut app);
            }
            let f = app.world().resource::<Fight>();
            assert_eq!((f.weapon_slot(), f.target_slot()), (slot, slot), "{key:?}");
        }
        assert_eq!(app.world().resource::<Fight>().slot_before(), 0);
    }
}

#[test]
fn trestle_hold_is_indefinite_and_loses_the_scope_on_capture() {
    use KeyCode::*;
    for key in [Some(Escape), Some(F2), Some(Digit1), Some(KeyQ), None] {
        let (mut app, _, window) = play_fixture(room("nightfall"), SPAWN);
        keys(&mut app, &[Digit7]);
        for _ in 0..60 {
            frame(&mut app);
        }
        let mag = app.world().resource::<Fight>().supply.mag;
        let click = |app: &mut App| {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.reset_all();
            mouse.press(MouseButton::Right);
        };
        click(&mut app);
        for _ in 0..421 {
            frame(&mut app);
            assert!(app.world().resource::<Fight>().scoped());
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Right);
        frame(&mut app);
        assert!(!app.world().resource::<Fight>().scoped());
        click(&mut app);
        frame(&mut app);
        assert!(app.world().resource::<Fight>().scoped());
        if let Some(key) = key {
            keys(&mut app, &[key]);
        } else {
            app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        }
        frame(&mut app);
        if key == Some(KeyQ) {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_millis(180));
            frame(&mut app);
            assert!(app.world().resource::<profile::Book>().wheel.active());
        }
        let f = app.world().resource::<Fight>();
        assert!(!f.scoped() && f.supply.braced == 0.);
        assert_eq!((f.supply.mag, f.serial), (mag, 0));
    }
}

#[test]
fn keyboard_diagonal_dash_slides_along_a_pillar_and_cannot_exit_a_corner() {
    use KeyCode::*;
    let mut m = step_room();
    post(&mut m, 0, Vec3::new(86., 48., 4.), Vec3::new(89., 54., 12.));
    let start = Vec2::new(84., 50.);
    let (mut app, player, _) = play_fixture(m, start);
    keys(&mut app, &[KeyW, KeyA, ShiftLeft]);
    for _ in 0..30 {
        frame(&mut app);
        let p = position(&app, player);
        let closest = p.clamp(Vec2::new(86., 48.), Vec2::new(89., 54.));
        assert!(p.distance(closest) >= 0.6499, "clipped pillar at {p}");
    }
    let end = position(&app, player);
    assert!(
        end.y > 56. && end.x > 85.35,
        "did not slide past the pillar {end}"
    );
    app.world_mut()
        .get_mut::<Transform>(player)
        .unwrap()
        .translation = Vec3::new(4., 4., 0.);
    app.world_mut().resource_mut::<Fight>().dash = 0.;
    keys(&mut app, &[KeyS, KeyD, ShiftLeft]);
    for _ in 0..32 {
        frame(&mut app);
    }
    let stop = position(&app, player);
    for coordinate in stop.to_array() {
        assert!(
            (0.6499..0.71).contains(&coordinate),
            "corner clearance {stop}"
        );
    }
    keys(&mut app, &[KeyW, KeyA]);
    for _ in 0..12 {
        frame(&mut app);
    }
    close(position(&app, player).distance(stop), 3.);
}

#[test]
fn unfocusing_cancels_pressed_edges_and_restarting_requires_trigger_release() {
    use KeyCode::*;
    let (mut app, player, window) = play_fixture(room("nightfall"), SPAWN);
    keys(&mut app, &[ShiftLeft, KeyW]);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
    for _ in 0..18 {
        frame(&mut app);
    }
    let f = app.world().resource::<Fight>();
    assert!(f.paused && f.locked);
    assert_eq!((f.age, f.serial, f.jump, f.trigger), (0., 0, false, false));
    assert_eq!(position(&app, player), SPAWN);
    app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
    keys(&mut app, &[Escape]);
    for _ in 0..4 {
        frame(&mut app);
    }
    let f = app.world().resource::<Fight>();
    assert!(!f.paused && f.locked);
    assert_eq!(f.serial, 0);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .release(MouseButton::Left);
    frame(&mut app);
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Left);
    frame(&mut app);
    assert_eq!(app.world().resource::<Fight>().serial, 1);
    keys(&mut app, &[Backspace]);
    frame(&mut app);
    for _ in 0..25 {
        frame(&mut app);
    }
    let f = app.world().resource::<Fight>();
    assert_eq!(f.stage(), Stage::Scout);
    assert_eq!((f.serial, f.hp, f.hull), (0, trio([3; 3]), 100));
    assert!(f.locked && f.shots.is_empty());
    assert_eq!(position(&app, player), SPAWN);
}

fn weapon_lane(map: &Map, burst: bool, distance: f32) -> (Fight, Vec2, Control) {
    let pos = Vec2::new(45., 50.);
    let eye = crate::map::combat_eye(pos, map).unwrap();
    let mut fight = Fight {
        burst,
        want: burst,
        timers: [80.; MAX_FOES],
        hp: trio([3, 0, 0]),
        hull: 60,
        ..default()
    };
    fight.centers[0] = (pos + Vec2::X * distance).extend(eye);
    let held = Control {
        front: Vec2::X,
        eye,
        hold: true,
        ..default()
    };
    (fight, pos, held)
}

#[test]
fn weapon_range_and_recovery_bound_the_number_of_ticks_to_kill() {
    let map = step_room();
    for burst in [false, true] {
        let recovery = if burst { 78 } else { 40 };
        for distance in [3., 8., 12., 15., 16., 17., 22., 30., 32., 33., 42.] {
            let (mut f, mut pos, held) = weapon_lane(&map, burst, distance);
            // Isolate weapon falloff and recovery from the bird closing the range.
            f.supply.pin[0] = 3.;
            let mut fired = Vec::new();
            for tick in 0..=240 {
                let serial = f.serial;
                f.advance(1. / 120., &map, &mut pos, held);
                if f.serial != serial {
                    fired.push(tick);
                }
                f.cues.clear();
                if f.ended() {
                    break;
                }
            }
            assert_eq!(fired.first(), Some(&0));
            assert!(fired.windows(2).all(|pair| pair[1] - pair[0] == recovery));
            if burst && distance > 32. {
                assert_eq!((f.hp[0], f.landed, f.hull), (3, 0, 60));
            } else {
                let triggers = if burst && distance <= 15. { 1 } else { 3 };
                assert_eq!(f.hp[0], 0);
                assert_eq!(fired.len(), triggers, "burst={burst}, distance={distance}");
                // Repair checks armour contact rather than the centre of the machine.
                assert_eq!(f.hull, if distance <= 16. { 80 } else { 60 });
            }
        }
    }
}

#[test]
fn a_spread_can_break_three_targets_and_repair_once_for_each() {
    let map = step_room();
    let (mut f, mut pos, held) = weapon_lane(&map, true, 14.5);
    f.hp = trio([1; 3]);
    f.hull = 20;
    // Place the outer targets ahead of the centre target's armour.
    f.centers[1] = Vec3::new(55., 52.25, held.eye);
    f.centers[2] = Vec3::new(55., 47.75, held.eye);
    f.advance(1. / 120., &map, &mut pos, held);
    assert_eq!(f.hp, [0; MAX_FOES]);
    assert_eq!((f.serial, f.landed, f.hull), (1, 1, 80));
    assert_eq!(f.cues.iter().filter(|cue| **cue == Cue::Repair).count(), 3);
}

#[test]
fn held_fire_keeps_the_previous_recovery_across_fast_and_slow_swaps() {
    let map = step_room();
    // Try both sides of the Kiln's 78-tick recovery window. At the faster
    // cadence the next swap can arrive before the rail has a chance to fire.
    for cadence in [58, 86] {
        for initial in [false, true] {
            let (mut f, mut pos, held) = weapon_lane(&map, initial, 39.);
            f.hp[0] = 100;
            let mut shots = Vec::new();
            for tick in 0..cadence * 11 {
                if tick % cadence == 1 {
                    f.equip(!f.want);
                }
                let requested = f.want;
                let serial = f.serial;
                f.advance(1. / 120., &map, &mut pos, held);
                if f.serial != serial {
                    assert_eq!(f.burst, requested);
                    assert!(f.swap_age >= tool::LOCK);
                    if let Some(&(time, was_kiln)) = shots.last() {
                        assert!(tick - time >= if was_kiln { 78 } else { 40 });
                    }
                    shots.push((tick, f.burst));
                }
                f.cues.clear();
            }
            assert!(shots.len() >= 6 && shots.iter().any(|shot| shot.1));
            if cadence > 78 {
                assert!(shots.iter().any(|shot| !shot.1));
            }
        }
    }
}
#[test]
fn an_open_counter_cannot_survive_pause_or_focus_loss_in_practice_or_combat() {
    use KeyCode::*;
    let parry = |app: &mut App, held: bool| {
        let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
        mouse.reset_all();
        if held {
            mouse.press(MouseButton::Right);
        }
    };
    for drill in [false, true] {
        for blur in [false, true] {
            let (mut app, _, window) = play_fixture(room("nightfall"), SPAWN);
            let f = initial("nightfall", app.world().resource::<Map>()).unwrap();
            app.insert_resource(f);
            app.world_mut().resource_mut::<Fight>().set_drill(drill);
            keys(&mut app, &[]);
            parry(&mut app, true);
            frame(&mut app);
            assert_eq!(app.world().resource::<Fight>().guard.open, counter::OPEN);
            if blur {
                app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
            } else {
                keys(&mut app, &[Escape]);
            }
            frame(&mut app);
            let f = app.world().resource::<Fight>();
            assert!(f.paused && f.guard.raised_at.is_none());
            assert_eq!(f.guard.open, 0);
            let cd = f.guard.cooldown;
            for _ in 0..15 {
                frame(&mut app);
            }
            assert_eq!(app.world().resource::<Fight>().guard.cooldown, cd);
            app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
            keys(&mut app, &[Escape]);
            frame(&mut app);
            for _ in 0..100 {
                // Some desktops issue a new press while restoring a held key.
                keys(&mut app, &[]);
                parry(&mut app, true);
                frame(&mut app);
            }
            assert_eq!(app.world().resource::<Fight>().guard.attempts, 1);
            keys(&mut app, &[]);
            parry(&mut app, false);
            frame(&mut app);
            keys(&mut app, &[]);
            parry(&mut app, true);
            frame(&mut app);
            assert_eq!(app.world().resource::<Fight>().guard.attempts, 2);
        }
    }
}

#[test]
fn gun_ability_never_parries_and_both_shortcuts_only_draw() {
    for rear in [true, false] {
        let (mut app, _, _) = play_fixture(room("nightfall"), SPAWN);
        keys(&mut app, &[KeyCode::Digit7]);
        for _ in 0..45 {
            frame(&mut app);
        }
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        frame(&mut app);
        let f = app.world().resource::<Fight>();
        assert!(f.scoped() && f.guard.attempts == 0);
        if rear {
            app.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Back);
        } else {
            keys(&mut app, &[KeyCode::KeyE]);
        }
        for _ in 0..50 {
            frame(&mut app);
        }
        let f = app.world().resource::<Fight>();
        assert!(f.holding_blade() && !f.scoped());
        assert_eq!(f.guard.attempts, 0);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        frame(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Right);
        frame(&mut app);
        let f = app.world().resource::<Fight>();
        assert_eq!((f.guard.attempts, f.guard.open), (1, counter::OPEN));
    }
}

#[test]
fn the_current_dash_key_carries_only_while_held_in_both_view_modes() {
    use KeyCode::*;
    for calm in [false, true] {
        for hold in [false, true] {
            let (mut app, player, _) = play_fixture(room("nightfall"), SPAWN + Vec2::Y * 5.);
            {
                let mut o = app.world_mut().resource_mut::<Options>();
                o.calm = calm;
                let mut prefs = serde_json::to_value(o.prefs).unwrap();
                // Reassign Dash to E through the same format as a saved binding.
                prefs["keys"][settings::Action::Dash as usize] = 12.into();
                o.prefs = serde_json::from_value(prefs).unwrap();
                assert!(o.prefs.valid());
                assert_eq!(o.prefs.label(settings::Action::Dash), "E");
            }
            keys(&mut app, &[KeyW, KeyE]);
            frame(&mut app);
            if !hold {
                // Even keeping ShiftLeft down cannot extend a remapped dash.
                keys(&mut app, &[KeyW, ShiftLeft]);
            }
            for _ in 1..60 {
                frame(&mut app);
            }
            let extra = if hold { 4.5 } else { 0. };
            close(
                position(&app, player).x - SPAWN.x,
                0.5 * RUN_SPEED + DASH_RANGE + extra,
            );
            assert!(app.world().resource::<Fight>().dash > 0.);
        }
    }
}

#[test]
fn pausing_opening_settings_or_losing_focus_breaks_a_slide() {
    use KeyCode::*;
    for menu in [Some(Escape), Some(F2), None] {
        let (mut app, player, window) = play_fixture(room("nightfall"), SPAWN);
        keys(&mut app, &[KeyW, ShiftLeft]);
        for _ in 0..21 {
            frame(&mut app);
        }
        assert!(app.world().resource::<Fight>().slide.weight > 0.9);
        let at = position(&app, player);
        let cd = app.world().resource::<Fight>().dash;
        if let Some(key) = menu {
            keys(&mut app, &[KeyW, ShiftLeft, key]);
        } else {
            app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        }
        frame(&mut app);
        let f = app.world().resource::<Fight>();
        assert!(f.paused && f.slide.weight == 0.);
        assert_eq!(position(&app, player), at);
        assert_eq!(f.dash, cd);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        if menu == Some(F2) {
            keys(&mut app, &[Escape]);
            frame(&mut app);
        }
        keys(&mut app, &[Escape]);
        frame(&mut app);
        assert!(!app.world().resource::<Fight>().paused);
        keys(&mut app, &[KeyW, ShiftLeft]);
        frame(&mut app);
        close(position(&app, player).distance(at), DT * RUN_SPEED);
        assert!(app.world().resource::<Fight>().dash < cd);
    }
}

#[test]
fn trestle_cycles_in_view_and_only_reacquires_a_held_binding() {
    use settings::Action;
    for release in [false, true] {
        let (mut app, _, _) = play_fixture(room("nightfall"), SPAWN);
        app.world_mut()
            .resource_mut::<Options>()
            .prefs
            .swap_keys(Action::Ability as usize, Action::Reload as usize);
        keys(&mut app, &[KeyCode::Digit7]);
        for _ in 0..55 {
            frame(&mut app);
        }
        keys(&mut app, &[KeyCode::KeyR]);
        for _ in 0..20 {
            frame(&mut app);
        }
        assert!(app.world().resource::<Fight>().scoped());
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        frame(&mut app);
        let f = app.world().resource::<Fight>();
        assert!(!f.scoped() && f.supply.aim_held);
        assert_eq!((f.serial, f.supply.mag[6]), (1, 0));
        assert!(f.supply.aim_held, "the aim binding survives the shot");
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        for i in 0..supply::LOAD[6] + 30 {
            if release && i == 19 {
                keys(&mut app, &[]);
            }
            frame(&mut app);
            let f = app.world().resource::<Fight>();
            assert_eq!(f.scoped(), !release && i >= supply::LOAD[6], "tick {i}");
            assert_eq!(f.supply.mag[6], u8::from(i >= supply::LOAD[6]), "tick {i}");
            assert_eq!(f.serial, 1);
        }
        let opt = app.world().resource::<Options>();
        assert_eq!(
            app.world().resource::<Fight>().optic_power(opt),
            if release { 1. } else { 3. }
        );
    }
}
#[test]
fn trestle_drops_on_reload_and_does_not_inherit_aim_from_another_slot() {
    let (mut app, _, _) = play_fixture(room("nightfall"), SPAWN);
    keys(&mut app, &[KeyCode::Digit7]);
    for _ in 0..60 {
        frame(&mut app);
    }
    app.world_mut().resource_mut::<Fight>().supply.mag[6] = 0;
    app.world_mut()
        .resource_mut::<ButtonInput<MouseButton>>()
        .press(MouseButton::Right);
    frame(&mut app);
    assert!(!app.world().resource::<Fight>().scoped());
    assert!(app.world().resource::<Fight>().supply.aim_held);
    for _ in 0..supply::LOAD[6] + 16 {
        frame(&mut app);
    }
    let f = app.world().resource::<Fight>();
    assert!(f.scoped());
    assert_eq!(f.supply.mag[6], 1);
    for key in [KeyCode::Digit1, KeyCode::Digit7] {
        keys(&mut app, &[key]);
        for _ in 0..50 {
            frame(&mut app);
            assert!(!app.world().resource::<Fight>().scoped());
        }
    }
    assert_eq!(app.world().resource::<Fight>().serial, 0);
}
