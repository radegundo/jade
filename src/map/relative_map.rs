use crate::{
    map::{Map, MapGizmos, find_player_sector},
    ray::get_hit_sector,
    systems::get_relative_coords,
    *,
};
pub struct RelativeMapPlugin;

impl Plugin for RelativeMapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            // The fan goes behind the plan, never over the obstacles or player.
            (draw_rays, draw_walls, draw_player, draw_target)
                .chain()
                .after(crate::map::update_eye_height)
                .run_if(|controls: Res<input::Controls>| controls.minimap),
        );
    }
}

pub fn draw_walls(
    map: Res<Map>,
    mut gizmos: Gizmos<MapGizmos>,
    player_cache: Res<PlayerCameraCache>,
) {
    let transform = &player_cache.transform;
    for sector in &map.sectors {
        for wall in &sector.walls {
            let start = get_relative_coords(transform, *wall.start(&map.vertices));
            let end = get_relative_coords(transform, *wall.end(&map.vertices));
            let color = if wall.back_side_def.is_some() {
                Color::srgb(0.28, 0.46, 0.51)
            } else {
                Color::WHITE
            };
            gizmos.line_2d(start, end, color);
            if let Some(f) = crate::stairs::Flight::from_below(&map, sector, wall) {
                for (a, b) in f.sides() {
                    gizmos.line_2d(
                        get_relative_coords(transform, a),
                        get_relative_coords(transform, b),
                        Color::srgb(0.25, 0.87, 0.95),
                    );
                }
            }
        }
        for obstacle in &sector.obstacles {
            let color = if obstacle.bottom >= sector.floor_height + EYE_OFFSET {
                Color::srgb(0.34, 0.48, 0.64)
            } else {
                Color::srgb(0.96, 0.70, 0.36)
            };
            for edge in &obstacle.edges {
                let start = get_relative_coords(transform, *edge.start(&map.vertices));
                let end = get_relative_coords(transform, *edge.end(&map.vertices));
                gizmos.line_2d(start, end, color);
            }
        }
    }
}

pub fn draw_rays(
    mut gizmos: Gizmos<MapGizmos>,
    player_cache: Res<PlayerCameraCache>,
    map: Res<Map>,
    view_info: Res<ViewInfo>,
) {
    if let Some(sector) = find_player_sector(player_cache.transform.translation.truncate(), &map) {
        // The 250 px inset doesn't need one ray per full-screen column.
        // Sample both edges of the fan; leave the 3D visibility pass untouched.
        const INTERVALS: usize = 480;
        for sample in 0..=INTERVALS {
            let i = sample * (RAY_COUNT - 1) / INTERVALS;
            if let Some(hit) = get_hit_sector(&player_cache.transform, &view_info, sector, &map, i)
            {
                let rel_hit_pos = get_relative_coords(&player_cache.transform, hit);
                gizmos.line_2d(Vec2::ZERO, rel_hit_pos, Color::srgb(0.66, 0.24, 0.18));
            }
        }
    }
}

fn draw_player(mut gizmos: Gizmos<MapGizmos>) {
    let mint = Color::srgb(0.48, 1., 0.79);
    gizmos.circle_2d(Isometry2d::default(), 5., mint);
    gizmos.line_2d(Vec2::ZERO, Vec2::new(0., 9.), mint);
    for x in [-1., 1.] {
        for y in [-1., 1.] {
            let corner = Vec2::new(x, y) * 119.;
            gizmos.line_2d(corner, corner - Vec2::X * x * 12., mint);
            gizmos.line_2d(corner, corner - Vec2::Y * y * 12., mint);
        }
    }
}

// A hollow diamond stays legible against both the ray fan and wall lines.
// Pin distant goals inside the 250px inset, with a pointer on the outer edge.
fn draw_target(
    mut gizmos: Gizmos<MapGizmos>,
    course: Res<course::Course>,
    map: Res<Map>,
    player: Res<PlayerCameraCache>,
) {
    let Some(goal) = course.target(&map) else {
        return;
    };
    let delta = get_relative_coords(&player.transform, goal.point);
    let center = delta.clamp_length_max(102.);
    let mint = Color::srgb(0.26, 1., 0.96);
    for (radius, color) in [
        (12., Color::BLACK),
        (11., mint),
        (10., Color::WHITE),
        (9., mint),
        (8., Color::BLACK),
    ] {
        let x = Vec2::X * radius;
        let y = Vec2::Y * radius;
        for (a, b) in [(x, y), (y, -x), (-x, -y), (-y, x)] {
            gizmos.line_2d(center + a, center + b, color);
        }
    }
    let dir = if delta.length() > 102. {
        delta.normalize()
    } else {
        get_relative_coords(&player.transform, goal.point + goal.through) - delta
    };
    if dir != Vec2::ZERO {
        let tip = center + dir * 19.;
        for side in [-1., 1.] {
            gizmos.line_2d(tip, center + dir * 12. + dir.perp() * side * 6., mint);
        }
    }
}
