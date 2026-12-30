use crate::{
    RAY_COUNT, ViewInfo,
    map::{LineDef, Map},
};
use bevy::prelude::*;

/// Bound the projected *corners* of the 3D camera, not just its horizontal
/// centreline. At high pitch the top or bottom row is much closer in XY,
/// so it can see columns and doors beyond the central row's ray fan.
pub fn effective_fov(view_info: &ViewInfo) -> f32 {
    let (sin, cos) = view_info.pitch.abs().atan().sin_cos();
    let half_height = (PerspectiveProjection::default().fov * 0.5).tan();
    let half_width = half_height * crate::WINDOW_WIDTH as f32 / crate::WINDOW_HEIGHT as f32;
    let padding = (view_info.fov.to_radians() * 0.5).tan();
    let depth = cos - sin * half_height;
    if depth <= 0. {
        return 360.;
    }
    (2. * half_width.max(padding).atan2(depth))
        .to_degrees()
        .max(view_info.fov)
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
