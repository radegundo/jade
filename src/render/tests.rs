use super::*;

#[test]
fn shared_frame_survives_either_owner_and_hides_outside_map() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<ViewInfo>()
        .init_resource::<VissEntities>()
        .init_resource::<ObstacleEntities>()
        .add_systems(Update, render);
    let map = save::load_map("test", app.world().resource::<AssetServer>()).unwrap();
    let frame = app.world_mut().spawn(Visibility::Hidden).id();
    let mut walls = WallEntities::default();
    for sector in &map.sectors {
        let wall_index = sector
            .walls
            .iter()
            .position(|w| w.back_side_def.is_some())
            .unwrap();
        walls.by_key.insert(
            WallKey {
                sector_id: sector.id,
                wall_index,
                surface: WallSurface::Lower,
            },
            frame,
        );
    }
    app.insert_resource(map).insert_resource(walls);
    // Face away from the portal, first in the main room, then in the raised room.
    for (x, yaw, expected) in [
        (50.0, std::f32::consts::PI, Visibility::Visible),
        (120.0, 0.0, Visibility::Visible),
        (-10.0, 0.0, Visibility::Hidden),
    ] {
        app.insert_resource(PlayerCameraCache {
            transform: Transform::from_xyz(x, 50.0, 0.0).with_rotation(Quat::from_rotation_z(yaw)),
        });
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(frame).unwrap(),
            expected,
            "x={x}"
        );
    }
}
fn fixture() -> Map {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    save::load_map("test", app.world().resource::<AssetServer>()).unwrap()
}

fn walk(x: f32, y: f32, dx: f32) -> f32 {
    let mut app = App::new();
    let mut keys = ButtonInput::default();
    keys.press(if dx > 0.0 {
        KeyCode::KeyW
    } else {
        KeyCode::KeyS
    });
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs_f32(dx.abs() / 100.0));
    app.insert_resource(fixture())
        .insert_resource(time)
        .insert_resource(keys)
        .init_resource::<course::Course>()
        .add_systems(Update, crate::input::input);
    let id = app
        .world_mut()
        .spawn((Player, Transform::from_xyz(x, y, 0.0)))
        .id();
    app.update();
    app.world().get::<Transform>(id).unwrap().translation.x
}
#[test]
fn solid_wall_blocks_but_portal_allows_both_directions() {
    assert!(walk(99., 20., 2.) < 100.);
    assert_eq!(walk(99., 50., 2.), 101.);
    assert_eq!(walk(101., 50., -2.), 99.);
}
#[test]
fn crossing_a_box_in_one_tick_is_blocked_but_the_high_platform_is_clear() {
    assert!(walk(35., 45., 25.) < 40.);
    assert_eq!(walk(55., 80., 30.), 85.);
}
#[test]
fn minimap_does_not_hit_a_wall_beyond_range() {
    let map = fixture();
    let pose = Transform::from_xyz(50., 50., 0.);
    let mut view = ViewInfo {
        max_distance: 49.,
        ..default()
    };
    assert!(get_hit_sector(&pose, &view, 0, &map, RAY_COUNT / 2).is_none());
    view.max_distance = 51.;
    assert!(get_hit_sector(&pose, &view, 0, &map, RAY_COUNT / 2).is_some());
}
#[test]
fn range_is_shared_across_portals_and_obstacles_survive_a_miss() {
    let map = fixture();
    let trace = |start: Vec2, delta: Vec2| {
        let mut visible = Visible::default();
        Trace {
            start,
            delta,
            map: &map,
            blocks: &[],
            visits: &mut [0; 2],
            stamp: 1,
        }
        .cast(0, &mut visible);
        visible
    };
    let short = trace(Vec2::splat(50.), Vec2::X * 80.);
    assert!(short.floors.contains(&1));
    assert!(!short.walls.contains(&1));
    let long = trace(Vec2::splat(50.), Vec2::X * 91.);
    assert!(long.walls.contains(&1));
    let obstacle = trace(Vec2::new(35., 45.), Vec2::X * 8.);
    assert!(obstacle.walls.is_empty());
    assert!(!obstacle.obstacles.is_empty());
}
#[test]
fn camera_follows_input_above_the_new_floor_in_one_tick() {
    let mut app = App::new();
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyW);
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(20));
    app.insert_resource(fixture())
        .insert_resource(time)
        .insert_resource(keys)
        .init_resource::<ViewInfo>()
        .init_resource::<PlayerCameraCache>()
        .init_resource::<course::Course>()
        .add_systems(Update, crate::input::input)
        .add_systems(
            Update,
            (
                update_player_cache,
                crate::map::update_eye_height,
                sync_camera_to_player,
            )
                .chain()
                .after(crate::input::input),
        );
    app.world_mut()
        .spawn((Player, Transform::from_xyz(99., 50., 0.)));
    let camera = app
        .world_mut()
        .spawn((Camera3d::default(), Transform::default()))
        .id();
    app.update();
    let pos = app.world().get::<Transform>(camera).unwrap().translation;
    assert_eq!(pos.x, 101.);
    assert!(pos.z > 7.0);
    assert_eq!(
        app.world()
            .resource::<PlayerCameraCache>()
            .transform
            .translation
            .x,
        101.
    );
}

fn doorway(east: bool, minimap: bool) {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    for name in ["sample", "test"] {
        let map = save::load_map(name, app.world().resource::<AssetServer>()).unwrap();
        let start = Vec2::new(100., 50.);
        let sector = find_player_sector(start, &map).unwrap();
        let yaw = if east { 0. } else { std::f32::consts::PI };
        let pose =
            Transform::from_translation(start.extend(0.)).with_rotation(Quat::from_rotation_z(yaw));
        let view = ViewInfo::default();
        for i in 0..RAY_COUNT {
            if minimap {
                let hit = get_hit_sector(&pose, &view, sector, &map, i).unwrap();
                assert!(hit.distance(start) >= 9.9, "{name} ray {i} collapsed");
                assert_eq!(hit.x > start.x, east);
            } else {
                let mut visible = Visible::default();
                Trace {
                    start,
                    delta: Vec2::from_angle(get_ray_angle(i, &pose, &view)) * view.max_distance,
                    map: &map,
                    blocks: &[],
                    visits: &mut [0; 3],
                    stamp: 1,
                }
                .cast(sector, &mut visible);
                assert!(visible.walls.contains(&usize::from(east)), "{name} ray {i}");
                assert_eq!(visible.floors.contains(&0), !east, "{name} ray {i}");
                if name == "sample" && i == RAY_COUNT / 2 {
                    assert_eq!(visible.floors.contains(&2), east);
                }
            }
        }
    }
}

#[test]
fn portal_east() {
    doorway(true, false);
}
#[test]
fn portal_west() {
    doorway(false, false);
}
#[test]
fn portal_minimap_east() {
    doorway(true, true);
}
#[test]
fn portal_minimap_west() {
    doorway(false, true);
}

#[test]
fn pause_recapture_sprint_and_reset_drive_the_player() {
    use bevy::input::mouse::AccumulatedMouseMotion;
    use bevy::window::{CursorOptions, PrimaryWindow};
    let mut app = App::new();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(20));
    app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
        .init_asset::<Image>()
        .insert_resource(menu::Menu::new(false))
        .insert_resource(LevelName("test".into()))
        .insert_resource(fixture())
        .insert_resource(time)
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<ViewInfo>()
        .init_resource::<Time<Real>>()
        .add_plugins(OwnInputPlugin);
    let window = app
        .world_mut()
        .spawn((Window::default(), PrimaryWindow, CursorOptions::default()))
        .id();
    let player = app
        .world_mut()
        .spawn((Player, Transform::from_xyz(65., 50., 0.)))
        .id();
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for key in [
        KeyCode::Escape,
        KeyCode::KeyW,
        KeyCode::ShiftLeft,
        KeyCode::KeyM,
        KeyCode::F1,
    ] {
        keys.press(key);
    }
    app.update();
    assert!(app.world().get::<CursorOptions>(window).unwrap().visible);
    let state = app.world().resource::<input::Controls>();
    assert!(state.minimap && state.hud);
    assert_eq!(
        app.world().get::<Transform>(player).unwrap().translation.x,
        65.
    );
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(!app.world().get::<CursorOptions>(window).unwrap().visible);
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    keys.press(KeyCode::KeyW);
    keys.press(KeyCode::ShiftLeft);
    keys.press(KeyCode::KeyM);
    keys.press(KeyCode::F1);
    app.update();
    let state = app.world().resource::<input::Controls>();
    assert!(!state.minimap && !state.hud);
    assert!((app.world().get::<Transform>(player).unwrap().translation.x - 68.3).abs() < 0.001);
    app.world_mut().resource_mut::<ViewInfo>().pitch = 1.;
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyR);
    app.update();
    assert_eq!(
        app.world().get::<Transform>(player).unwrap().translation,
        SPAWN.extend(0.)
    );
    assert_eq!(app.world().resource::<ViewInfo>().pitch, 0.);
    // Repeatedly switch via the same systems used by the live pause menu.
    for (steps, name, count) in [(3, "foundry", 8), (4, "tidal", 10), (2, "atrium", 9)] {
        let mut tap = |key| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
        };
        tap(KeyCode::Escape);
        for _ in 0..steps {
            tap(KeyCode::ArrowDown);
        }
        tap(KeyCode::Enter);
        assert_eq!(app.world().resource::<LevelName>().0, name);
        assert_eq!(app.world().resource::<Map>().sectors.len(), count);
        assert!(app.world().resource::<menu::Menu>().playing());
    }
}

#[test]
fn idle_frames_reuse_visibility_but_view_changes_recast() {
    #[derive(Resource, Default)]
    struct Writes(usize);
    let mut app = App::new();
    app.init_resource::<ViewInfo>()
        .init_resource::<PlayerCameraCache>()
        .init_resource::<VissEntities>()
        .init_resource::<ObstacleEntities>()
        .init_resource::<Writes>()
        .add_systems(Update, render)
        .add_systems(
            Update,
            (|changed: Query<(), Changed<Visibility>>, mut writes: ResMut<Writes>| {
                writes.0 += changed.iter().count()
            })
            .after(render),
        );
    let id = app.world_mut().spawn(Visibility::Hidden).id();
    let mut walls = WallEntities::default();
    walls.by_key.insert(
        WallKey {
            sector_id: 0,
            wall_index: 0,
            surface: WallSurface::Lower,
        },
        id,
    );
    app.insert_resource(fixture()).insert_resource(walls);
    app.world_mut()
        .resource_mut::<PlayerCameraCache>()
        .transform = Transform::from_xyz(50., 50., 0.);
    app.update();
    app.update();
    assert_eq!(app.world().resource::<Writes>().0, 1);
    app.world_mut().resource_mut::<ViewInfo>().pitch = 0.25;
    app.update();
    app.world_mut()
        .resource_mut::<PlayerCameraCache>()
        .transform
        .translation
        .x = -20.;
    app.update();
    assert_eq!(app.world().resource::<Writes>().0, 3);
    assert_eq!(
        *app.world().get::<Visibility>(id).unwrap(),
        Visibility::Hidden
    );
    app.insert_resource(fixture());
    app.update();
    assert_eq!(app.world().resource::<Writes>().0, 4);
}
