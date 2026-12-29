//! Sweep a point player across each axis separately so diagonal movement slides along walls.
use crate::{
    EYE_OFFSET,
    map::{LineDef, Map, Sector, find_player_sector},
    ray::edge_hit,
};
use bevy::prelude::*;

/// Routes and collision must agree about the opening above a step.
pub fn passage(map: &Map, sector: &Sector, wall: &LineDef) -> Option<usize> {
    let to = wall.back_side_def.as_ref()?.facing;
    let other = &map.sectors[to];
    crate::map::headroom(
        sector.floor_height.max(other.floor_height),
        sector.ceiling_height.min(other.ceiling_height),
    )
    .then_some(to)
}

pub fn walk(map: &Map, pos: Vec2, motion: Vec2) -> Vec2 {
    walk_observed(map, pos, motion, |_, _| {})
}

pub fn walk_observed(
    map: &Map,
    mut pos: Vec2,
    motion: Vec2,
    mut accepted: impl FnMut(Vec2, Vec2),
) -> Vec2 {
    for delta in [Vec2::X * motion.x, Vec2::Y * motion.y] {
        // Even a sub-micro-unit step can leave an exact seam. Clip against
        // the rounded destination too, so rounding onto a wall can't skip it.
        let dest = pos + delta;
        if dest == pos {
            continue;
        }
        let delta = dest - pos;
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
                if passage(map, sector, wall).is_none() {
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
        let next = if limit == 1. {
            dest
        } else {
            pos + delta * limit
        };
        if let Some(index) = find_player_sector(next, map) {
            let sector = &map.sectors[index];
            if !sector.obstacles.iter().any(|o| {
                o.top > sector.floor_height
                    && o.bottom < sector.floor_height + EYE_OFFSET
                    && crate::map::inside_loop(next, &o.edges, &map.vertices)
            }) {
                accepted(pos, next);
                pos = next;
            }
        }
    }
    pos
}
