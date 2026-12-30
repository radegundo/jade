use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::{LevelName, Player, ViewInfo, course::Course, map::Map, menu, relay::Phase};

const YAW_SENSITIVITY: f32 = 0.002;
const PITCH_SENSITIVITY: f32 = 0.002;

pub struct OwnInputPlugin;

impl Plugin for OwnInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>()
            .init_resource::<Course>()
            .add_systems(
                Update,
                (
                    menu::navigate,
                    controls,
                    (relay_controls, mouse_look, input).chain().run_if(playing),
                )
                    .chain(),
            );
    }
}

enum Action {
    Cancel,
    Reset,
    Start,
    Walk,
}

// All systems read the same keyboard snapshot. Cancel consumes the whole
// movement frame, including a simultaneous retry or reset.
fn action(keys: &ButtonInput<KeyCode>) -> Action {
    if keys.just_pressed(KeyCode::KeyC) {
        Action::Cancel
    } else if keys.just_pressed(KeyCode::KeyR) {
        Action::Reset
    } else if keys.just_pressed(KeyCode::KeyT) {
        Action::Start
    } else {
        Action::Walk
    }
}

// Same gate as movement: no clock or actions in the picker, on lost focus,
// while paused, or on the recapture frame. Charge real (unclamped) frame time.
fn relay_controls(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time<Real>>,
    level: Res<LevelName>,
    map: Res<Map>,
    mut course: ResMut<Course>,
) {
    match action(&keys) {
        Action::Cancel | Action::Reset => course.run.clear(),
        Action::Start => course.start(&map, &level.0),
        Action::Walk if course.run.phase == Phase::Running => course.run.tick(time.delta()),
        Action::Walk => {}
    }
}

pub fn input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<&mut Transform, With<Player>>,
    time: Res<Time>,
    map: Res<Map>,
    mut course: ResMut<Course>,
) {
    if !matches!(action(&keyboard_input), Action::Walk) {
        return;
    }
    if let Ok(mut transform) = player_query.single_mut() {
        let angle = transform.rotation.to_euler(EulerRot::XYZ).2;
        let forward = Vec2::new(angle.cos(), angle.sin());
        let right = Vec2::new(-forward.y, forward.x);

        let speed = if sprinting(&keyboard_input) {
            165.0
        } else {
            100.0
        };
        let mut movement = Vec2::ZERO;

        if keyboard_input.pressed(KeyCode::KeyW) {
            movement += forward;
        }
        if keyboard_input.pressed(KeyCode::KeyS) {
            movement -= forward;
        }
        if keyboard_input.pressed(KeyCode::KeyD) {
            movement -= right;
        }
        if keyboard_input.pressed(KeyCode::KeyA) {
            movement += right;
        }

        if movement != Vec2::ZERO {
            movement = movement.normalize() * speed * time.delta_secs();
            let pos = transform.translation.truncate();
            transform.translation = if course.run.phase == Phase::Running {
                course.walk(&map, pos, movement)
            } else {
                crate::collision::walk(&map, pos, movement)
            }
            .extend(0.0);
        }
    }
}

#[derive(Resource, PartialEq, Clone, Copy)]
pub(crate) struct Controls {
    pub captured: bool,
    pub minimap: bool,
    pub hud: bool,
    pub sprint: bool,
    pub reset: f32,
    resuming: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            captured: true,
            minimap: true,
            hud: true,
            sprint: false,
            reset: 0.,
            resuming: false,
        }
    }
}

fn sprinting(keys: &ButtonInput<KeyCode>) -> bool {
    keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight)
}

fn playing(state: Res<Controls>) -> bool {
    state.captured && !state.resuming
}

fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<menu::Menu>,
    time: Res<Time>,
    mut state: ResMut<Controls>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let mut next = *state;
    next.captured = menu.playing();
    next.resuming = next.captured && !state.captured;
    if state.is_added() || next.captured != state.captured {
        cursor.visible = !next.captured;
        cursor.grab_mode = if next.captured {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
    }
    next.sprint = sprinting(&keys);
    next.minimap ^= next.captured && keys.just_pressed(KeyCode::KeyM);
    next.hud ^= next.captured && keys.just_pressed(KeyCode::F1);
    next.reset = match action(&keys) {
        _ if next.resuming => 0.,
        Action::Start | Action::Cancel if next.captured => 0.,
        Action::Reset if next.captured => 0.8,
        _ => (state.reset - time.delta_secs()).max(0.),
    };
    if next != *state {
        *state = next;
    }
}

fn mouse_look(
    keys: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<&mut Transform, With<Player>>,
    accumulated: Res<AccumulatedMouseMotion>,
    map: Res<Map>,
    mut view_info: ResMut<ViewInfo>,
) {
    match action(&keys) {
        Action::Cancel => return,
        Action::Reset | Action::Start => {
            if let Ok(mut transform) = player_query.single_mut() {
                *transform = Transform::from_translation(crate::SPAWN.extend(0.));
            }
            // Reset is a teleport, not a descent from the previous room.
            view_info.eye_height = crate::map::spawn_eye(&map);
            view_info.pitch = 0.;
            return;
        }
        Action::Walk => {}
    }
    let delta = accumulated.delta;

    if delta == Vec2::ZERO {
        return;
    }

    if let Ok(mut transform) = player_query.single_mut() {
        let yaw = -delta.x * YAW_SENSITIVITY;
        transform.rotate_z(yaw);
    }

    view_info.pitch += -delta.y * PITCH_SENSITIVITY;
    view_info.pitch = view_info.pitch.clamp(-2.0, 2.0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SPAWN, map::save};
    use std::time::Duration;

    fn frame(app: &mut App, keys: &[KeyCode]) {
        let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        input.reset_all();
        for &key in keys {
            input.press(key);
        }
        let dt = Duration::from_millis(200);
        app.world_mut().resource_mut::<Time>().advance_by(dt);
        app.world_mut().resource_mut::<Time<Real>>().advance_by(dt);
        app.update();
    }

    fn course(app: &App) -> &Course {
        app.world().resource::<Course>()
    }

    #[test]
    fn resetting_from_the_gallery_does_not_fall_through_the_first_frame() {
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<Time>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<crate::PlayerCameraCache>()
            .add_systems(
                Update,
                (
                    mouse_look,
                    crate::update_player_cache,
                    crate::map::update_eye_height,
                )
                    .chain(),
            );
        let map = save::load_map("sample", app.world().resource::<AssetServer>()).unwrap();
        let start = crate::map::find_player_sector(SPAWN, &map).unwrap();
        let gallery = Vec2::new(120., 50.);
        let upper = crate::map::find_player_sector(gallery, &map).unwrap();
        assert_eq!(map.sectors[upper].floor_height, 10.);
        app.insert_resource(map);
        let player = app.world_mut().spawn((Player, Transform::default())).id();
        for (key, floor) in [
            (KeyCode::KeyC, 0.),
            (KeyCode::KeyR, 0.),
            (KeyCode::KeyT, -3.5),
        ] {
            let world = app.world_mut();
            world.resource_mut::<Map>().sectors[start].floor_height = floor;
            world.get_mut::<Transform>(player).unwrap().translation = gallery.extend(0.);
            let mut keys = world.resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            world.insert_resource(ViewInfo {
                eye_height: 10. + crate::EYE_OFFSET,
                pitch: 0.3,
                fov: 84.,
                ..default()
            });
            world
                .resource_mut::<Time>()
                .advance_by(Duration::from_millis(16));
            app.update();
            let pos = app
                .world()
                .get::<Transform>(player)
                .unwrap()
                .translation
                .truncate();
            let view = app.world().resource::<ViewInfo>();
            assert_eq!(view.fov, 84.);
            if key == KeyCode::KeyC {
                assert_eq!(
                    (pos, view.pitch, view.eye_height),
                    (gallery, 0.3, 10. + crate::EYE_OFFSET)
                );
            } else {
                assert_eq!((pos, view.pitch), (SPAWN, 0.));
                assert_eq!(
                    view.eye_height,
                    floor + crate::EYE_OFFSET,
                    "stale gallery height after {key:?}"
                );
            }
        }
    }

    #[test]
    fn relay_pauses_on_focus_loss_and_resets_only_on_committed_actions() {
        use KeyCode::*;
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .register_asset_loader(bevy::image::ImageLoader::new(
                bevy::image::CompressedImageFormats::empty(),
            ))
            .insert_resource(menu::Menu::new(false))
            .insert_resource(LevelName("test".into()))
            .init_resource::<Time>()
            .init_resource::<Time<Real>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<AccumulatedMouseMotion>()
            .init_resource::<ViewInfo>()
            .add_plugins(OwnInputPlugin)
            .init_resource::<crate::PlayerCameraCache>()
            .init_resource::<crate::FpsState>()
            .add_systems(
                Update,
                (crate::update_player_cache, crate::update_hud)
                    .chain()
                    .after(input),
            );
        let hud = app
            .world_mut()
            .spawn((
                Text::default(),
                Visibility::Visible,
                crate::FpsCounterMarker,
            ))
            .id();
        let radar = app.world_mut().spawn(Camera2d).id();
        let message = |app: &App| app.world().get::<Text>(hud).unwrap().0.clone();
        let map = save::load_map("test", app.world().resource::<AssetServer>()).unwrap();
        app.insert_resource(map);
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow, CursorOptions::default()))
            .id();
        let player = app
            .world_mut()
            .spawn((Player, Transform::from_xyz(65., 50., 0.)))
            .id();
        let pos = |app: &App| {
            app.world()
                .get::<Transform>(player)
                .unwrap()
                .translation
                .truncate()
        };
        frame(&mut app, &[KeyT, KeyW]);
        assert_eq!(pos(&app), SPAWN);
        assert!(course(&app).run.elapsed.is_zero());
        assert!(message(&app).contains("Cross into room 2"));
        assert!(message(&app).contains("Straight ahead"));
        for _ in 0..3 {
            frame(&mut app, &[KeyW]);
        }
        assert_eq!(course(&app).run.step, 1);
        assert!(message(&app).contains("Turn around"));
        let before = pos(&app);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = false;
        frame(&mut app, &[KeyS, KeyR]);
        assert_eq!(
            *app.world().get::<Visibility>(hud).unwrap(),
            Visibility::Hidden
        );
        assert!(!app.world().get::<Camera>(radar).unwrap().is_active);
        app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
        frame(&mut app, &[KeyS, KeyC]);
        frame(&mut app, &[Escape, KeyS, KeyT]);
        assert_eq!(pos(&app), before);
        assert_eq!(course(&app).run.step, 1);
        assert_eq!(course(&app).run.elapsed, Duration::from_millis(600));
        for _ in 0..3 {
            frame(&mut app, &[KeyS]);
        }
        let pb = Some(Duration::from_millis(1200));
        assert_eq!(course(&app).run.phase, Phase::Finished);
        assert!(message(&app).contains("RELAY COMPLETE"));
        assert!(message(&app).contains("Best 00:01.20"));
        assert!(app.world().get::<Camera>(radar).unwrap().is_active);
        frame(&mut app, &[F1]);
        assert_eq!(
            *app.world().get::<Visibility>(hud).unwrap(),
            Visibility::Hidden
        );
        assert!(app.world().get::<Camera>(radar).unwrap().is_active);
        frame(&mut app, &[F1, KeyM]);
        assert_eq!(
            *app.world().get::<Visibility>(hud).unwrap(),
            Visibility::Visible
        );
        assert!(!app.world().get::<Camera>(radar).unwrap().is_active);
        assert_eq!(course(&app).run.best("test"), pb);
        frame(&mut app, &[KeyT]);
        assert_eq!(course(&app).run.step, 0);
        frame(&mut app, &[KeyW]);
        frame(&mut app, &[KeyC]);
        assert_eq!(course(&app).run.phase, Phase::Free);
        assert_ne!(pos(&app), SPAWN);
        for other in [KeyT, KeyR] {
            frame(&mut app, &[KeyT]);
            frame(&mut app, &[KeyW]);
            let before = *app.world().get::<Transform>(player).unwrap();
            app.world_mut().resource_mut::<ViewInfo>().pitch = 1.;
            app.world_mut()
                .resource_mut::<AccumulatedMouseMotion>()
                .delta = Vec2::splat(100.);
            frame(&mut app, &[KeyC, other, KeyW]);
            assert_eq!(course(&app).run.phase, Phase::Free);
            assert_eq!(*app.world().get::<Transform>(player).unwrap(), before);
            assert_eq!(app.world().resource::<ViewInfo>().pitch, 1.);
            assert_eq!(app.world().resource::<Controls>().reset, 0.);
            app.world_mut()
                .resource_mut::<AccumulatedMouseMotion>()
                .delta = Vec2::ZERO;
        }
        for action in [
            vec![KeyR],
            vec![Escape, ArrowDown, Enter],
            vec![Escape, ArrowDown, ArrowDown, Enter],
        ] {
            frame(&mut app, &[KeyT]);
            frame(&mut app, &[KeyW]);
            for key in action {
                frame(&mut app, &[key]);
            }
            menu::wait_for_selection(&mut app);
            assert_eq!(pos(&app), SPAWN);
            assert_eq!(course(&app).run.phase, Phase::Free);
            assert_eq!(course(&app).run.gates(), 0);
            assert_eq!(course(&app).run.best("test"), pb);
        }
        assert_eq!(app.world().resource::<LevelName>().0, "atrium");
        assert_eq!(course(&app).run.best("atrium"), None);
        for (up, name, gates, first) in [(1, "cloister", 10, 0), (2, "observatory", 8, 1)] {
            frame(&mut app, &[Escape]);
            for _ in 0..up {
                frame(&mut app, &[ArrowUp]);
            }
            frame(&mut app, &[Enter]);
            menu::wait_for_selection(&mut app);
            assert_eq!(app.world().resource::<LevelName>().0, name);
            assert_eq!(course(&app).run.phase, Phase::Free);
            frame(&mut app, &[KeyT]);
            assert_eq!(course(&app).run.gates(), gates);
            frame(&mut app, &[KeyW]);
            assert_eq!(pos(&app), Vec2::new(70., 50.));
            assert_eq!(course(&app).run.step, first);
            frame(&mut app, &[KeyW]);
            assert_eq!(course(&app).run.step, 1);
        }
    }
}
