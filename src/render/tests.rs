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
        .register_asset_loader(bevy::image::ImageLoader::new(
            bevy::image::CompressedImageFormats::empty(),
        ))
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
        menu::wait_for_selection(&mut app);
        assert_eq!(app.world().resource::<LevelName>().0, name);
        assert_eq!(app.world().resource::<Map>().sectors.len(), count);
        let map = app.world().resource::<Map>();
        let at_spawn = crate::map::find_player_sector(SPAWN, map).unwrap();
        assert_eq!(
            app.world().resource::<ViewInfo>().eye_height,
            map.sectors[at_spawn].floor_height + crate::EYE_OFFSET,
            "new map should open at walking height: {name}"
        );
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

#[test]
fn atrium_partition_exposes_one_material_from_each_room() {
    use bevy::render::render_resource::Face;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<MaterialCache>()
        .init_resource::<WallEntities>()
        .add_systems(Update, spawn_wall_entities);
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    app.update();
    let w = app.world();
    let map = w.resource::<Map>();
    let mut hits = [0, 0];
    for (key, &id) in &w.resource::<WallEntities>().by_key {
        let mat = w
            .resource::<Assets<StandardMaterial>>()
            .get(&w.get::<MeshMaterial3d<StandardMaterial>>(id).unwrap().0)
            .unwrap();
        if !matches!(key.surface, WallSurface::Solid) {
            assert_eq!(
                mat.cull_mode, None,
                "steps must remain visible from both rooms"
            );
            continue;
        }
        let room = &map.sectors[key.sector_id];
        let wall = &room.walls[key.wall_index];
        let a = *wall.start(&map.vertices);
        let b = *wall.end(&map.vertices);
        // Sample an interior point beside the north portal of room zero.
        if a.y != 30. || b.y != 30. || a.x.min(b.x) >= 20. || a.x.max(b.x) <= 20. {
            continue;
        }
        let mesh = w
            .resource::<Assets<Mesh>>()
            .get(&w.get::<Mesh3d>(id).unwrap().0)
            .unwrap();
        let pos = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut tri = mesh
            .indices()
            .unwrap()
            .iter()
            .map(|i| Vec3::from_array(pos[i]));
        let p = tri.next().unwrap();
        let front = (tri.next().unwrap() - p).cross(tri.next().unwrap() - p);
        for (i, eye) in [Vec3::new(10., 15., 5.6), Vec3::new(10., 45., 5.6)]
            .iter()
            .enumerate()
        {
            let side = if (*eye - p).dot(front) > 0. {
                Face::Front
            } else {
                Face::Back
            };
            if mat.cull_mode != Some(side) {
                hits[i] += 1;
                assert_eq!(key.sector_id, [0, 3][i], "opposite room bleeds through");
                assert_eq!(mat.base_color_texture, wall.front_side_def.textures.middle);
            }
        }
    }
    assert_eq!(hits, [1, 1]);
}
#[test]
fn pitched_view_keeps_tidal_pillar_in_the_upper_corner() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<VissEntities>()
        .init_resource::<WallEntities>()
        .init_resource::<PlayerCameraCache>()
        .add_systems(Update, render);
    let map = save::load_map("tidal", app.world().resource::<AssetServer>()).unwrap();
    let column = &map.sectors[0].obstacles[0];
    assert!(column.top >= 11.6);
    let id = app.world_mut().spawn(Visibility::Hidden).id();
    let mut entries = ObstacleEntities::default();
    entries.edges.insert(
        ObstacleEdgeKey {
            sector_id: 0,
            obstacle_id: column.id,
            surface: ObstacleSurface::Side(1),
        },
        id,
    );
    app.insert_resource(entries)
        .insert_resource(map)
        .insert_resource(ViewInfo {
            pitch: 2.,
            eye_height: 1.6,
            ..default()
        });
    for degrees in (80..=90).rev() {
        // The east face at (40,63.8,11.6) projects onto the 16:9 screen throughout.
        let yaw = (degrees as f32).to_radians();
        let forward = Vec2::from_angle(yaw).extend(2.).normalize();
        let v = Vec3::new(-4., 1.8, 10.);
        let right = forward.cross(Vec3::Z).normalize();
        let up = right.cross(forward);
        let bound = v.dot(forward) * (PerspectiveProjection::default().fov * 0.5).tan();
        assert!(v.dot(up).abs() < bound && v.dot(right).abs() < bound * 16. / 9.);
        app.world_mut()
            .resource_mut::<PlayerCameraCache>()
            .transform =
            Transform::from_xyz(44., 62., 0.).with_rotation(Quat::from_rotation_z(yaw));
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(id).unwrap(),
            Visibility::Visible,
            "pillar vanished at {degrees} degrees"
        );
    }
}
#[test]
fn camera_clearance_survives_fast_and_fractional_wall_approaches() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let foundry = save::load_map("foundry", app.world().resource::<AssetServer>()).unwrap();
    let near = PerspectiveProjection::default().near;
    for (from, dx) in [(50., 60.), (91., 0.99), (91., 1.)] {
        let p = crate::collision::walk(&foundry, Vec2::new(from, 50.), Vec2::X * dx);
        assert!(
            p.x > 90. && 92. - p.x > near * 1.5,
            "camera clipped Foundry wall at {p}"
        );
        let slide = crate::collision::walk(&foundry, p, Vec2::new(1., 1.));
        assert!((slide.y - 51.).abs() < 1e-4 && 92. - slide.x > near * 1.5);
        assert!(crate::collision::walk(&foundry, p, -Vec2::X).x < p.x);
    }
    let map = fixture();
    let corner = crate::collision::walk(&map, Vec2::new(35., 39.97), Vec2::X * 5.01);
    assert!(
        corner.distance(Vec2::splat(40.)) > near * 1.5,
        "camera cuts the crate corner"
    );
}
#[test]
fn prism_caps_only_cover_exposed_faces() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<MaterialCache>()
        .init_resource::<ObstacleEntities>()
        .add_systems(Update, spawn_obstacle_entities);
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    app.update();
    let entries = app.world().resource::<ObstacleEntities>();
    for sector in &app.world().resource::<Map>().sectors {
        for o in &sector.obstacles {
            let exists = |surface| {
                entries.edges.contains_key(&ObstacleEdgeKey {
                    sector_id: sector.id,
                    obstacle_id: o.id,
                    surface,
                })
            };
            assert_eq!(
                exists(ObstacleSurface::Bottom),
                o.bottom > sector.floor_height,
                "bottom cap coincides with floor"
            );
            assert_eq!(
                exists(ObstacleSurface::Top),
                o.top < sector.ceiling_height,
                "top cap coincides with ceiling"
            );
            assert!(exists(ObstacleSurface::Side(0)));
        }
    }
}
#[test]
fn entering_a_ramp_sideways_does_not_snap_the_eye_up_at_the_jamb() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<PlayerCameraCache>()
        .init_resource::<ViewInfo>()
        .add_systems(Update, crate::map::update_eye_height);
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    let mut eye = |x, y| {
        app.world_mut()
            .resource_mut::<PlayerCameraCache>()
            .transform = Transform::from_xyz(x, y, 0.);
        app.world_mut().resource_mut::<ViewInfo>().eye_height = 1.6;
        app.update();
        app.world().resource::<ViewInfo>().eye_height
    };
    assert!((eye(69.25, 35.) - 1.6).abs() < 0.001);
    assert!((eye(69.999, 44.) - 3.6).abs() < 0.001);
    for (a, b) in [(42.999, 43.001), (57.001, 56.999)] {
        let (before, after) = (eye(69.25, a), eye(69.25, b));
        assert!(
            (after - before).abs() < 0.01,
            "sideways eye jump: {before} to {after}"
        );
    }
}

#[test]
fn tidal_pillar_visible_through_a_pixel_wide_gap_does_not_blink() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<VissEntities>()
        .init_resource::<WallEntities>()
        .init_resource::<ViewInfo>()
        .init_resource::<PlayerCameraCache>()
        .add_systems(Update, render);
    let map = save::load_map("tidal", app.world().resource::<AssetServer>()).unwrap();
    let pillar = &map.sectors[1].obstacles[0];
    let mut entries = ObstacleEntities::default();
    let mut sides = Vec::new();
    for i in 0..pillar.edges.len() {
        let id = app.world_mut().spawn(Visibility::Hidden).id();
        entries.edges.insert(
            ObstacleEdgeKey {
                sector_id: 1,
                obstacle_id: pillar.id,
                surface: ObstacleSurface::Side(i),
            },
            id,
        );
        sides.push(id);
    }
    app.insert_resource(entries).insert_resource(map);
    for yaw in [-0.370, -0.366, -0.368] {
        app.world_mut()
            .resource_mut::<PlayerCameraCache>()
            .transform =
            Transform::from_xyz(50., 53.46, 0.).with_rotation(Quat::from_rotation_z(yaw));
        app.update();
        assert!(
            sides
                .iter()
                .any(|&e| app.world().get::<Visibility>(e) == Some(&Visibility::Visible)),
            "pillar passed between rays at {yaw}"
        );
    }
}

#[test]
fn camera_clears_the_riser_before_crossing_an_open_door() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_resource::<PlayerCameraCache>()
        .init_resource::<ViewInfo>()
        .add_systems(Update, crate::map::update_eye_height);
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    for (x, y, z, required) in [
        (10., 30.0017, 3.6045, 5.6),
        (92.651, 69.997, 3.6, 5.6),
        (10., 41., 3.6, 3.6),
        (22., 30.0017, 3.6, 3.6),
    ] {
        app.world_mut()
            .resource_mut::<PlayerCameraCache>()
            .transform = Transform::from_xyz(x, y, 0.);
        app.world_mut().resource_mut::<ViewInfo>().eye_height = z;
        app.update();
        let actual = app.world().resource::<ViewInfo>().eye_height;
        assert!(
            (actual - required).abs() < 0.001,
            "at {x}, {y} the camera is at {actual}, expected {required}"
        );
    }
}
#[test]
fn floor_tiles_register_in_world_space_and_walls_finish_on_panels() {
    use bevy::mesh::VertexAttributeValues::Float32x2;
    let map = fixture();
    let sector = &map.sectors[0];
    let wall = build_obstacle_edge_mesh(&sector.walls[0], 0., 20., &map.vertices);
    let Some(Float32x2(uv)) = wall.attribute(Mesh::ATTRIBUTE_UV_0) else {
        panic!("missing wall UVs")
    };
    assert_eq!(uv, &[[0., 2.], [8., 2.], [8., 0.], [0., 0.]]);
    for s in &map.sectors {
        let floor = build_viss_mesh(s, s.floor_height, true, &map.vertices);
        let Some(Float32x2(uv)) = floor.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("missing floor UVs")
        };
        for (i, w) in s.walls.iter().enumerate() {
            assert_eq!(uv[i], (*w.start(&map.vertices) / 16.).to_array());
        }
    }
}

#[test]
fn atrium_columns_cast_contact_shade_without_a_second_floor() {
    use bevy::mesh::VertexAttributeValues::Float32x4;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<MaterialCache>()
        .init_resource::<VissEntities>()
        .add_systems(Update, spawn_viss_entities);
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    app.update();
    let w = app.world();
    let id = w.resource::<VissEntities>().by_key[&VissKey {
        sector_id: 4,
        surface: VissSurface::Floor,
    }];
    let mesh = w
        .resource::<Assets<Mesh>>()
        .get(&w.get::<Mesh3d>(id).unwrap().0)
        .unwrap();
    let pos = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let Some(Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else {
        panic!("floor is flat under the pillars")
    };
    let nearest = |point: Vec2| {
        let (i, d) = pos
            .iter()
            .enumerate()
            .map(|(i, p)| (i, point.distance(Vec2::new(p[0], p[1]))))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(d < 1.5);
        assert_eq!(colors[i][3], 1.);
        colors[i][1]
    };
    assert!(nearest(Vec2::new(40., 38.)) < nearest(Vec2::new(50., 50.)) * 0.72);
    let idx: Vec<_> = mesh.indices().unwrap().iter().collect();
    let area: f64 = idx
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let p = |i: usize| Vec3::from_array(pos[t[i]]).as_dvec3();
            let a = (p(1) - p(0)).cross(p(2) - p(0)).z / 2.;
            assert!(a > 0.);
            a
        })
        .sum();
    assert!((area - 1600.).abs() < 0.01, "{area}");
}
#[test]
fn lit_floor_and_ceiling_share_each_sample_on_the_atrium_jamb() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let map = save::load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    let room = &map.sectors[0];
    let light = crate::lighting::LightField::new(room, &map.vertices, false);

    let w = &room.walls[4];
    let wall = light.bake(
        build_obstacle_edge_mesh(w, room.floor_height, room.ceiling_height, &map.vertices),
        w.front_side_def.textures.middle.as_ref(),
    );
    for (h, up, image) in [
        (room.floor_height, true, &room.floor_texture),
        (room.ceiling_height, false, &room.ceiling_texture),
    ] {
        let plane = light.bake(build_viss_mesh(room, h, up, &map.vertices), Some(image));

        // Missing midpoints here let individual MSAA samples leak the background.
        let join = |mesh: &Mesh| {
            let mut xs: Vec<_> = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .filter(|p| p[2] == h && p[1] == 30. && p[0] >= 17. && p[0] <= 30.)
                .map(|p| p[0])
                .collect();
            xs.sort_by(f32::total_cmp);
            xs.dedup();
            xs
        };
        let border = join(&plane);
        assert!(border.len() > 2);
        assert_eq!(join(&wall), border, "nonconforming shared edge at {h}");
    }
}

#[test]
fn foundry_riser_meets_both_lit_jambs_without_a_t_junction() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<MaterialCache>()
        .init_resource::<WallEntities>()
        .add_systems(Update, spawn_wall_entities);
    let map = save::load_map("foundry", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    app.update();
    let w = app.world_mut();
    let mut query = w.query::<&Mesh3d>();
    let meshes = w.resource::<Assets<Mesh>>();
    // The sill, lintel and two wall finishes share one line. The corners
    // of the steps must be vertices on the long wall, not just lie on it.
    let mut sides = Vec::new();
    for id in query.iter(w) {
        let mesh = meshes.get(&id.0).unwrap();
        let mut heights: Vec<_> = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .filter(|p| p[0] == 92. && p[1] == 83.)
            .map(|p| p[2])
            .collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup();
        if heights.len() > 1 {
            sides.push(heights);
        }
    }
    assert_eq!(sides.len(), 4);
    for line in &sides {
        for other in &sides {
            for z in other {
                if *z > line[0] && z < line.last().unwrap() {
                    assert!(line.contains(z), "missing height {z} on jamb {line:?}");
                }
            }
        }
    }
}

#[test]
fn cloister_basin_keeps_interior_light_samples() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let map = save::load_map("cloister", app.world().resource::<AssetServer>()).unwrap();
    for i in [5, 6] {
        let room = &map.sectors[i];
        let floor = crate::lighting::LightField::new(room, &map.vertices, false).bake(
            build_viss_mesh(room, room.floor_height, true, &map.vertices),
            Some(&room.floor_texture),
        );
        let points = floor
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let middle = if i == 5 {
            Vec2::new(178., 145.)
        } else {
            Vec2::new(114., 274.)
        };
        assert!(
            points
                .iter()
                .any(|v| Vec2::new(v[0], v[1]).distance(middle) < 1.86),
            "court {i} lost the interior bake: {} points",
            points.len()
        );
    }
}

#[test]
fn east_wall_sign_reads_left_to_right_from_the_room() {
    use bevy::mesh::VertexAttributeValues::Float32x2;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_asset::<StandardMaterial>()
        .init_resource::<MaterialCache>()
        .init_resource::<WallEntities>()
        .add_systems(Update, spawn_wall_entities);
    let map = save::load_map("foundry", app.world().resource::<AssetServer>()).unwrap();
    app.insert_resource(map);
    app.update();
    let w = app.world();
    let id = w.resource::<WallEntities>().by_key[&WallKey {
        sector_id: 0,
        wall_index: 1,
        surface: WallSurface::Solid,
    }];
    let mesh = w
        .resource::<Assets<Mesh>>()
        .get(&w.get::<Mesh3d>(id).unwrap().0)
        .unwrap();
    let p = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let Some(Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
        panic!("missing UVs")
    };
    // Looking +X with Z up, the left end is the one at larger map Y.
    let u = |y| {
        uv[p.iter()
            .position(|v| v[0] == 64. && v[1] == y && v[2] == 0.)
            .unwrap()][0]
    };
    assert!(
        u(45.) < u(36.),
        "east sign mirrored: left U={} right U={}",
        u(45.),
        u(36.)
    );
}

#[test]
fn a_framed_poster_is_not_a_two_storey_wallpaper() {
    use bevy::mesh::VertexAttributeValues::Float32x2;
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let server = app.world().resource::<AssetServer>();
    let map = save::load_map("test", server).unwrap();
    let hall = &map.sectors[0];
    let field = crate::lighting::LightField::new(hall, &map.vertices, false);
    let jambs = crate::lighting::Jambs::new(&map);
    let extent = |image: Handle<Image>| {
        let quad = build_obstacle_edge_mesh(&hall.walls[0], 0., 20., &map.vertices);
        let mesh = field.bake_wall(quad, Some(&image), &jambs);
        let Some(Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
            panic!("missing artwork")
        };
        uv.iter()
            .fold(Vec2::ZERO, |m, v| m.max(Vec2::from_array(*v)))
    };
    assert_eq!(extent(server.load("jade/rail_ribs.png")), Vec2::new(8., 2.));
    assert_eq!(
        extent(server.load("jade/panel_rail_alps.png")),
        Vec2::ONE,
        "frame the whole mural once"
    );
}

#[test]
fn every_bundled_room_keeps_its_floor_lighting() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let server = app.world().resource::<AssetServer>();
    let mut skipped = Vec::new();
    for name in [
        "sample",
        "test",
        "atrium",
        "foundry",
        "tidal",
        "observatory",
        "cloister",
    ] {
        let map = save::load_map(name, server).unwrap();
        for room in &map.sectors {
            let floor = crate::lighting::LightField::new(room, &map.vertices, false).bake(
                build_viss_mesh(room, room.floor_height, true, &map.vertices),
                Some(&room.floor_texture),
            );
            // A designer can cross either bake budget without making the map invalid.
            if floor.count_vertices() <= room.walls.len()
                || !floor.contains_attribute(Mesh::ATTRIBUTE_COLOR)
            {
                skipped.push((name, room.id));
            }
        }
    }
    assert!(skipped.is_empty(), "missing floor samples: {skipped:?}");
}

#[test]
fn tall_landings_have_walkable_treads_instead_of_one_wall() {
    for (name, owner, x, dir, rise) in [
        ("test", 0, 100., -1., 7.),
        ("sample", 0, 100., -1., 10.),
        ("sample", 1, 140., 1., 10.),
    ] {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_resource::<MaterialCache>()
            .init_resource::<WallEntities>()
            .add_systems(Update, spawn_wall_entities);
        let map = save::load_map(name, app.world().resource::<AssetServer>()).unwrap();
        let wall_index = map.sectors[owner]
            .walls
            .iter()
            .position(|w| w.back_side_def.is_some() && w.start(&map.vertices).x == x)
            .unwrap();
        app.insert_resource(map);
        app.update();
        let w = app.world();
        let id = w.resource::<WallEntities>().by_key[&WallKey {
            sector_id: owner,
            wall_index,
            surface: WallSurface::Lower,
        }];
        let mesh = w
            .resource::<Assets<Mesh>>()
            .get(&w.get::<Mesh3d>(id).unwrap().0)
            .unwrap();
        let attr = |k| mesh.attribute(k).unwrap().as_float3().unwrap();
        let (p, normals) = (attr(Mesh::ATTRIBUTE_POSITION), attr(Mesh::ATTRIBUTE_NORMAL));
        assert!(
            p.iter().any(|q| (q[0] - x) * dir >= rise * 2.),
            "a wall instead of a flight at {name} {x}"
        );
        for step in 1..=(rise * 2.) as usize {
            assert!(
                p.iter()
                    .zip(normals)
                    .any(|(q, n)| n[2] > 0.99 && q[2] == step as f32 * 0.5),
                "missing tread {step}"
            );
        }
        assert!(
            p.iter()
                .zip(normals)
                .all(|(q, n)| q[0] != x || n[0].abs() < 0.1),
            "old riser was left under the stairs"
        );
        assert!(mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some());
    }
}

#[test]
fn a_flight_has_solid_cheeks_and_a_clear_center() {
    let map = fixture();
    let travel = |from: [f32; 2], distance: [f32; 2]| {
        crate::collision::walk(&map, Vec2::from_array(from), Vec2::from_array(distance))
    };
    assert_eq!(travel([50., 50.], [70., 0.]), Vec2::new(120., 50.));
    assert_eq!(travel([120., 58.], [-70., 0.]), Vec2::new(50., 58.));
    assert_eq!(travel([84., 65.], [0., -15.]), Vec2::new(84., 50.));
    let outside = travel([96., 65.], [0., -15.]);
    assert!(
        (60.6..60.7).contains(&outside.y),
        "can walk into the underside: {outside}"
    );
    let inside = travel([96., 50.], [0., -15.]);
    assert!(
        (40.6..40.7).contains(&inside.y),
        "walked off a high side: {inside}"
    );
    let escape = travel(outside.to_array(), [-14., 0.]);
    assert!(escape.x < 84. && escape.y == outside.y);
}

#[test]
fn camera_follows_the_visible_staircase_in_both_directions() {
    let mut app = App::new();
    let mut loader = App::new();
    loader
        .add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(10));
    app.insert_resource(time)
        .init_resource::<ViewInfo>()
        .init_resource::<PlayerCameraCache>()
        .add_systems(Update, crate::map::update_eye_height);
    for (name, landing, dir, rise) in [
        ("test", 100., -1., 7),
        ("sample", 100., -1., 10),
        ("sample", 140., 1., 10),
    ] {
        let map = save::load_map(name, loader.world().resource::<AssetServer>()).unwrap();
        app.insert_resource(map);
        let run = rise * 2;
        for half in (0..=run * 2 + 2).rev().chain(0..=run * 2 + 2) {
            let distance = half as f32 * 0.5;
            let x = landing + dir * distance;
            app.world_mut()
                .resource_mut::<PlayerCameraCache>()
                .transform = Transform::from_xyz(x, 50., 0.);
            app.update();
            let z = app.world().resource::<ViewInfo>().eye_height;
            let slope = ((run as f32 - distance) * 0.5).max(0.);
            assert!(
                (z - crate::EYE_OFFSET - slope).abs() < 0.45,
                "{name} x={x}: eye={z} vs rise {slope}"
            );
        }
    }
}
