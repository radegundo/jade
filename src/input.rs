use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::{Player, ViewInfo, menu};

const YAW_SENSITIVITY: f32 = 0.002;
const PITCH_SENSITIVITY: f32 = 0.002;

pub struct OwnInputPlugin;

impl Plugin for OwnInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Controls>().add_systems(
            Update,
            (
                menu::navigate,
                controls,
                (mouse_look, input).chain().run_if(playing),
            )
                .chain(),
        );
    }
}

pub fn input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<&mut Transform, With<Player>>,
    time: Res<Time>,
    map: Res<crate::map::Map>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyR) {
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
            transform.translation = crate::collision::walk(&map, pos, movement).extend(0.0);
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
    next.reset = if next.resuming {
        0.
    } else if next.captured && keys.just_pressed(KeyCode::KeyR) {
        0.8
    } else {
        (state.reset - time.delta_secs()).max(0.)
    };
    if next != *state {
        *state = next;
    }
}

fn mouse_look(
    keys: Res<ButtonInput<KeyCode>>,
    mut player_query: Query<&mut Transform, With<Player>>,
    accumulated: Res<AccumulatedMouseMotion>,
    mut view_info: ResMut<ViewInfo>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        if let Ok(mut transform) = player_query.single_mut() {
            *transform = Transform::from_translation(crate::SPAWN.extend(0.));
        }
        view_info.pitch = 0.;
        return;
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
