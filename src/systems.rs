use bevy::prelude::*;

#[test]
fn minimap_keeps_forward_up_and_right_to_the_right() {
    for yaw in [0.0, std::f32::consts::FRAC_PI_2, std::f32::consts::PI] {
        let player = Transform::from_xyz(3.0, 4.0, 0.0).with_rotation(Quat::from_rotation_z(yaw));
        let origin = player.translation.truncate();
        let ahead = Vec2::from_angle(yaw);
        assert!(get_relative_coords(&player, origin + ahead).abs_diff_eq(Vec2::Y, 1e-5));
        assert!(get_relative_coords(&player, origin - ahead.perp()).abs_diff_eq(Vec2::X, 1e-5));
    }
}

pub fn get_relative_coords(transform: &Transform, coords: Vec2) -> Vec2 {
    // Player-local +X is forward and +Y is left. The minimap faces up.
    let delta = coords - transform.translation.truncate();
    let local = transform.rotation.inverse() * delta.extend(0.0);
    Vec2::new(-local.y, local.x)
}
