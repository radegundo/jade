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
            (
                draw_walls,
                draw_rays,
                draw_player,
                draw_target
                    .after(draw_rays)
                    .after(draw_player)
                    .after(draw_walls),
            )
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
                Color::srgb(0.35, 0.35, 0.35)
            } else {
                Color::WHITE
            };
            gizmos.line_2d(start, end, color);
        }
        for obstacle in &sector.obstacles {
            for edge in &obstacle.edges {
                let start = get_relative_coords(transform, *edge.start(&map.vertices));
                let end = get_relative_coords(transform, *edge.end(&map.vertices));
                gizmos.line_2d(start, end, Color::srgb(0.7, 0.5, 0.2));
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
                gizmos.line_2d(Vec2::ZERO, rel_hit_pos, Color::srgb(1.0, 0.0, 0.0));
            }
        }
    }
}

fn draw_player(mut gizmos: Gizmos<MapGizmos>) {
    gizmos.circle_2d(Isometry2d::default(), 5.0, Color::srgb(0.0, 1.0, 0.0));
    gizmos.line_2d(Vec2::ZERO, Vec2::new(0.0, 8.0), Color::srgb(0.0, 1.0, 0.0));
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
