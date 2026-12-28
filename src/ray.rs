use crate::{
    RAY_COUNT, ViewInfo,
    map::{LineDef, Map},
};
use bevy::prelude::*;

// Safety cap so the raycast never widens beyond a sane angle.
const MAX_RAYCAST_FOV: f32 = 150.0;

// The 3D camera pitches freely, and a pitched perspective camera shows a wider
// horizontal angle at the screen's left/right edges. Widen the raycast FOV by
// the same amount (view_info.pitch is the look-target Z offset for a forward
// offset of 1, so the pitch angle is atan(pitch)), otherwise the outermost
// walls fall off the screen. Returns the base fov at zero pitch.
pub fn effective_fov(view_info: &ViewInfo) -> f32 {
    let half_tan = (view_info.fov.to_radians() / 2.0).tan();
    let pitch = view_info.pitch.atan();
    (2.0 * (half_tan / pitch.cos()).atan())
        .to_degrees()
        .clamp(view_info.fov, MAX_RAYCAST_FOV)
}

// Returns the absolute world-space angle for ray at index.
pub fn get_ray_angle(ray_index: usize, transform: &Transform, view_info: &ViewInfo) -> f32 {
    let player_angle = transform.rotation.to_euler(EulerRot::XYZ).2;
    let fov_rad = effective_fov(view_info).to_radians();
    let half_fov = fov_rad / 2.0;
    let angle_step = fov_rad / ((RAY_COUNT as f32) - 1.0).max(1.0);
    player_angle - half_fov + angle_step * (ray_index as f32)
}

/// Parameter on the finite segment `start + t * delta`, including endpoints.
pub fn intersection(start: Vec2, delta: Vec2, a: Vec2, b: Vec2) -> Option<f32> {
    let edge = b - a;
    let det = delta.perp_dot(edge);
    if det == 0. {
        return None;
    }
    let t = (a - start).perp_dot(edge) / det;
    let u = (a - start).perp_dot(delta) / det;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

pub fn edge_hit(start: Vec2, delta: Vec2, edge: &LineDef, map: &Map) -> Option<f32> {
    intersection(
        start,
        delta,
        *edge.start(&map.vertices),
        *edge.end(&map.vertices),
    )
}

// Only a portal at the origin makes the starting sector direction-dependent.
// The probe selects a side; it never moves the finite ray itself.
pub(crate) fn portal_start_sector(
    start: Vec2,
    delta: Vec2,
    map: &Map,
    nearest: Option<(f32, &LineDef)>,
) -> Option<usize> {
    let (t, edge) = nearest?;
    if t != 0.0 {
        return None;
    }
    let back = edge.back_side_def.as_ref()?;
    let probe = start + delta.normalize_or_zero() * 0.01;
    let forward = if crate::map::find_player_sector(probe, map) == Some(back.facing) {
        back.facing
    } else {
        edge.id.sector
    };
    Some(forward)
}

pub fn get_hit_sector(
    transform: &Transform,
    view: &ViewInfo,
    sector: usize,
    map: &Map,
    index: usize,
) -> Option<Vec2> {
    let start = transform.translation.truncate();
    let delta = Vec2::from_angle(get_ray_angle(index, transform, view)) * view.max_distance;
    let nearest = |index: usize, skip_origin: bool| {
        map.sectors[index]
            .walls
            .iter()
            .filter_map(|edge| edge_hit(start, delta, edge, map).map(|t| (t, edge)))
            .filter(|&(t, edge)| !skip_origin || t > 0.0 || edge.back_side_def.is_none())
            .min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let mut hit = nearest(sector, false);
    if let Some(forward) = portal_start_sector(start, delta, map, hit) {
        hit = nearest(forward, true);
    }
    hit.map(|(t, _)| start + delta * t)
}

#[test]
fn finite_segment_includes_endpoints_but_not_distant_or_parallel_walls() {
    let cast = |x| {
        intersection(
            Vec2::ZERO,
            Vec2::X * 300.,
            Vec2::new(x, -1.),
            Vec2::new(x, 1.),
        )
    };
    assert_eq!(cast(300.), Some(1.));
    assert!(cast(299.).is_some());
    assert!(cast(301.).is_none());
    assert!(cast(-1.).is_none());
    assert!(intersection(Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE).is_none());
}
