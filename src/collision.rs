//! Sweep the camera footprint on each axis so diagonal movement slides along walls.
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

/// Leave room for the whole near plane, including oblique views. Sweep a disc
/// against the side of the segment and its round ends, not just the centre ray:
/// even a short move ending *before* the boundary can clip a camera into it.
pub(crate) const CLEARANCE: f32 = 0.65;
pub(crate) fn approach(pos: Vec2, delta: Vec2, a: Vec2, b: Vec2) -> f32 {
    let r = CLEARANCE;
    if pos.min(pos + delta).cmpgt(a.max(b) + Vec2::splat(r)).any()
        || pos.max(pos + delta).cmplt(a.min(b) - Vec2::splat(r)).any()
    {
        return 1.;
    }
    let len = delta.length();
    let dir = delta / len;
    let edge = b - a;
    let along = (pos - a).dot(edge) / edge.length_squared();
    // At exact clearance, reconstructing the nearest point on a long wall
    // can round a few microns ahead. Parallel travel along the segment
    // never closes the gap. Outside its span the rounded ends still apply.
    if edge.perp_dot(delta) == 0. && (0.0..=1.0).contains(&along) {
        return 1.;
    }
    let closest = a + edge * along.clamp(0., 1.);
    // Permit a map spawn already inside the margin to move away or slide.
    if (pos - closest).dot(dir) >= 0. {
        return 1.;
    }
    if pos.distance_squared(closest) <= r * r {
        return 0.;
    }
    let normal = edge.perp().normalize_or_zero();
    let mut distance = len;
    let side = (pos - a).dot(normal);
    let rate = dir.dot(normal);
    if side * rate < 0. && side.abs() >= r {
        let t = (side.abs() - r) / rate.abs();
        let along = (pos + dir * t - a).dot(edge);
        if (0.0..=edge.length_squared()).contains(&along) {
            distance = distance.min(t);
        }
    }
    for offset in [a - pos, b - pos] {
        let across = dir.perp_dot(offset);
        let forward = dir.dot(offset);
        if forward > 0. && across.abs() < r {
            distance = distance.min(forward - (r * r - across * across).sqrt());
        }
    }
    (distance / len).clamp(0., 1.)
}

pub fn walk(map: &Map, pos: Vec2, motion: Vec2) -> Vec2 {
    walk_observed(map, pos, motion, |_, _| {})
}

pub fn walk_observed(map: &Map, pos: Vec2, motion: Vec2, accepted: impl FnMut(Vec2, Vec2)) -> Vec2 {
    walk_above(map, pos, motion, f32::NEG_INFINITY, accepted)
}

/// Only a moving body that has cleared a top face can pass over it. Use the
/// same height for both the swept edges and the final containment check.
pub(crate) fn walk_above(
    map: &Map,
    mut pos: Vec2,
    motion: Vec2,
    feet: f32,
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
        // A flight is open across its foot and landing, not through its
        // solid cheeks. Sweep the very same segments used to draw them.
        for room in &map.sectors {
            for wall in &room.walls {
                if let Some(f) = crate::stairs::Flight::from_below(map, room, wall) {
                    for (a, b) in f.sides() {
                        limit = limit.min(approach(pos, delta, a, b));
                    }
                }
            }
        }
        let mut clip = |edge: &LineDef| {
            limit = limit.min(approach(
                pos,
                delta,
                *edge.start(&map.vertices),
                *edge.end(&map.vertices),
            ));
            // Retain the exact centre-segment guard even for a sub-ULP approach.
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
                if obstacle.top > sector.floor_height.max(feet)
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
                o.top > sector.floor_height.max(feet)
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

#[test]
fn tangent_at_minimum_clearance_does_not_consume_a_stride() {
    let p = Vec2::splat(CLEARANCE);
    let tangent = Vec2::Y * 0.17;
    for (a, b) in [(0., 100.), (100., 0.), (0., 60.), (60., 0.)] {
        let a = Vec2::Y * a;
        let b = Vec2::Y * b;
        assert_eq!(approach(p, tangent, a, b), 1.);
        assert_eq!(approach(p, -tangent, a, b), 1.);
        assert_eq!(approach(p, -Vec2::X * 0.17, a, b), 0.);
    }
    let near_tip = Vec2::new(0.55, -0.65);
    let clipped = approach(near_tip, Vec2::Y, Vec2::ZERO, Vec2::Y * 100.);
    assert!(clipped > 0. && clipped < 0.65);
}
