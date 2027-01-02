//! Overhead traction wires. A shot between them is sky, even though
//! the map has a collision ceiling. Clip each span to its actual court.
use super::*;

const STEP: f32 = 8.;
const ORIGIN: f32 = 3.;

pub(super) fn suspension(p: Vec2) -> Vec2 {
    Vec2::new(ORIGIN + ((p.x - ORIGIN) / STEP).round() * STEP, p.y)
}

fn spans(v: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let (lo, hi) = v
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p.x), hi.max(p.x))
        });
    let first = ((lo + 0.3 - ORIGIN) / STEP).ceil() as i32;
    let last = ((hi - 0.3 - ORIGIN) / STEP).floor() as i32;
    (first..=last).filter_map(|j| yards::cuts(v, Vec2::Y, -(ORIGIN + STEP * j as f32)))
}

pub(super) fn build(g: &mut Geo, v: &[Vec2], z: f32, yard: bool) {
    for (a, b) in spans(v) {
        let c = (a + b) * 0.5;
        let len = a.distance(b);
        // Dark messenger, copper contact strip and staggered ceramic clips.
        g.slab([c.x, c.y, z + 0.20], [0.12, len + 0.4, 0.12], 0., BLACK);
        g.slab([c.x, c.y, z + 0.03], [0.10, len + 0.4, 0.06], 0., BRONZE);
        // Longer hanger spacing suits the enlarged High Line gantries.
        // Leave the continuous contact strip and hook acquisition unchanged.
        let span = if yard { 24. } else { 15. };
        let n = (len / span).ceil() as usize;
        for i in 0..n {
            let at = a.lerp(b, (i as f32 + 0.5) / n as f32);
            g.slab([at.x, at.y, z + 0.08], [0.33, 1.05, 0.25], 0., BLACK);
            for offset in [-0.29, 0.29] {
                g.slab(
                    [at.x, at.y + offset, z + 0.09],
                    [0.39, 0.12, 0.32],
                    0.,
                    EDGE,
                );
            }
        }
    }
}

// Only assist a shot that actually reaches the open ceiling. The catch
// point must be on the visible line, in range and clear of real cover.
pub(in super::super) fn nearest(map: &Map, eye: Vec3, end: Vec3, reach: f32) -> Option<Vec3> {
    if end.z <= eye.z {
        return None;
    }
    let room = dressing(map)?;
    let limit = (eye.distance(end) * 0.073).clamp(0.18, 2.1);
    let mut best = None;
    let mut gap = limit;
    for s in &map.sectors {
        if (s.ceiling_height - end.z).abs() > 0.001
            || !crate::map::inside_loop(end.xy(), &s.walls, &map.vertices)
        {
            continue;
        }
        let v = plan(map, &s.walls);
        let top = v.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
        let bottom = v.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        if has_roof(Some(room), top - bottom) {
            continue;
        }
        for (a, b) in spans(&v) {
            let mark = Vec3::new(a.x, end.y.clamp(a.y, b.y), s.ceiling_height);
            if mark.distance(end) < gap
                && mark.distance(eye) <= reach
                && trace::surface(map, eye, mark.lerp(eye, 0.0005)).is_none()
            {
                gap = mark.distance(end);
                best = Some(mark);
            }
        }
    }
    best
}
