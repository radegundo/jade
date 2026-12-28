//! Sweep a point player across each axis separately so diagonal movement slides along walls.
use crate::{
    EYE_OFFSET,
    map::{LineDef, Map, find_player_sector},
    ray::edge_hit,
};
use bevy::prelude::*;

pub fn walk(map: &Map, mut pos: Vec2, motion: Vec2) -> Vec2 {
    for delta in [Vec2::X * motion.x, Vec2::Y * motion.y] {
        if delta.length_squared() < 1e-12 {
            continue;
        }
        let mut limit = 1.0_f32;
        let mut clip = |edge: &LineDef| {
            if let Some(t) = edge_hit(pos, delta, edge, map)
                && t > 0.0
            {
                limit = limit.min((t - 0.001 / delta.length()).max(0.0));
            }
        };
        for sector in &map.sectors {
            for wall in &sector.walls {
                if wall.back_side_def.as_ref().is_none_or(|side| {
                    let other = &map.sectors[side.facing];
                    sector.ceiling_height.min(other.ceiling_height)
                        - sector.floor_height.max(other.floor_height)
                        <= EYE_OFFSET
                }) {
                    clip(wall);
                }
            }
            for obstacle in &sector.obstacles {
                if obstacle.top > sector.floor_height
                    && obstacle.bottom < sector.floor_height + EYE_OFFSET
                {
                    for edge in &obstacle.edges {
                        clip(edge);
                    }
                }
            }
        }
        let next = pos + delta * limit;
        if let Some(index) = find_player_sector(next, map) {
            let sector = &map.sectors[index];
            if !sector.obstacles.iter().any(|o| {
                o.top > sector.floor_height
                    && o.bottom < sector.floor_height + EYE_OFFSET
                    && crate::map::inside_loop(next, &o.edges, &map.vertices)
            }) {
                pos = next;
            }
        }
    }
    pos
}
