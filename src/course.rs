//! Translate the collision sweep into ordered room entries, not proximity
//! triggers. Starting/restarting, menu resets and teleports never call sweep.
use crate::{
    SPAWN,
    collision::{passage, walk_observed},
    map::{LineDef, Map, find_player_sector, inside_loop64},
    relay::{Phase, Relay},
};
use bevy::{math::DVec2, prelude::*};

pub const HOME_RADIUS: f32 = 5.;

#[derive(Default, Resource)]
pub struct Course {
    pub run: Relay,
    room: usize,
}

pub struct Target {
    pub point: Vec2,
    /// Unit vector through the doorway. Zero denotes the finish.
    pub through: Vec2,
    pub label: String,
}

// The loader requires the exact reversed vertex pair in the peer. Use the
// lower room's first opening both ways, even if the peer lists another first.
fn marked(map: &Map, from: usize, to: usize) -> Option<&LineDef> {
    let owner = &map.sectors[from.min(to)];
    owner
        .walls
        .iter()
        .find(|w| passage(map, owner, w) == Some(from.max(to)))
}

// Intersect the actual accepted endpoints, not a rounded f32 displacement.
// Include departure from the seam but not arrival, waiting or sliding along it.
pub(crate) fn crossing(a: DVec2, b: DVec2, u: DVec2, v: DVec2) -> Option<f64> {
    let start = (v - u).perp_dot(a - u);
    let end = (v - u).perp_dot(b - u);
    if end == 0. || start * end > 0. || (b - a).perp_dot(u - a) * (b - a).perp_dot(v - a) > 0. {
        return None;
    }
    Some(start / (start - end))
}

impl Course {
    pub fn start(&mut self, map: &Map, name: &str) {
        let home = find_player_sector(SPAWN, map);
        let graph = map
            .sectors
            .iter()
            .map(|s| {
                s.walls
                    .iter()
                    .filter_map(|wall| passage(map, s, wall))
                    .collect()
            })
            .collect();
        self.room = home.unwrap_or_default();
        self.run.start(name, graph, home);
    }

    pub fn target(&self, map: &Map) -> Option<Target> {
        if self.run.phase != Phase::Running {
            return None;
        }
        let Some((to, rejoin)) = self.run.guide(self.room) else {
            return Some(Target {
                point: SPAWN,
                through: Vec2::ZERO,
                label: "Finish at spawn".into(),
            });
        };
        let wall = marked(map, self.room, to)?;
        let a = *wall.start(&map.vertices);
        let b = *wall.end(&map.vertices);
        let point = a.midpoint(b);
        let mut through = (b - a).perp().normalize_or_zero();
        // The left normal points inside a counterclockwise loop.
        let owner = &map.sectors[wall.id.sector];
        let area: f64 = owner
            .walls
            .iter()
            .map(|w| {
                w.start(&map.vertices)
                    .as_dvec2()
                    .perp_dot(w.end(&map.vertices).as_dvec2())
            })
            .sum();
        if (area > 0.) != (to == owner.id) {
            through = -through;
        }
        let action = if rejoin { "Rejoin via" } else { "Cross into" };
        Some(Target {
            point,
            through,
            label: format!("{action} room {}", to + 1),
        })
    }

    pub fn walk(&mut self, map: &Map, pos: Vec2, motion: Vec2) -> Vec2 {
        walk_observed(map, pos, motion, |a, b| {
            if self.run.phase == Phase::Running && a != b {
                self.sweep(map, a, b);
            }
        })
    }

    fn sweep(&mut self, map: &Map, a: Vec2, b: Vec2) {
        let (a, b) = (a.as_dvec2(), b.as_dvec2());
        // A fast frame can traverse several rooms. Intersect each shared
        // portal once. Landing on a seam doesn't commit until we leave it.
        let mut hits = vec![];
        for s in &map.sectors {
            for w in &s.walls {
                if let Some(to) = passage(map, s, w)
                    && s.id < to
                    && let Some(t) = crossing(
                        a,
                        b,
                        w.start(&map.vertices).as_dvec2(),
                        w.end(&map.vertices).as_dvec2(),
                    )
                {
                    hits.push((t, w.id, to));
                }
            }
        }
        hits.sort_by(|x, y| x.0.total_cmp(&y.0));
        let mut begin = a.as_vec2();
        let mut groups = hits.chunk_by(|x, y| x.0 == y.0).peekable();
        while let Some(group) = groups.next() {
            let t = group[0].0;
            let point = a.lerp(b, t).as_vec2();
            self.check_home(begin, point);
            begin = point;
            let end = groups.peek().map_or(1., |g| g[0].0);
            let probe = a.lerp(b, t.midpoint(end));
            for &(_, id, right) in group {
                let to = if self.room == id.sector {
                    right
                } else if self.room == right {
                    id.sector
                } else {
                    continue;
                };
                if inside_loop64(probe, &map.sectors[to].walls, &map.vertices) {
                    // A shared vertex can identify a room, not a unique door.
                    if group.len() == 1 && marked(map, self.room, to).is_some_and(|w| w.id == id) {
                        self.run.cross(self.room, to);
                    }
                    self.room = to;
                    break;
                }
            }
        }
        self.check_home(begin, b.as_vec2());
    }

    fn check_home(&mut self, a: Vec2, b: Vec2) {
        if self.run.step == self.run.gates() {
            let delta = b - a;
            let t = (SPAWN - a).dot(delta) / delta.length_squared().max(f32::EPSILON);
            if (a + delta * t.clamp(0., 1.)).distance(SPAWN) <= HOME_RADIUS {
                self.run.touch_spawn(self.room);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn load(name: &str) -> Map {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        crate::map::save::load_map(name, app.world().resource::<AssetServer>()).unwrap()
    }

    fn center(map: &Map, i: usize) -> Vec2 {
        let mut low = Vec2::splat(f32::INFINITY);
        let mut high = -low;
        for wall in &map.sectors[i].walls {
            let p = map.vertices[wall.start_idx];
            low = low.min(p);
            high = high.max(p);
        }
        low.midpoint(high)
    }

    #[test]
    fn walk_every_bundled_relay_with_real_collision() {
        for (name, rooms) in [
            ("atrium", 9),
            ("foundry", 8),
            ("tidal", 10),
            ("test", 2),
            ("sample", 3),
        ] {
            let map = load(name);
            let mut course = Course::default();
            course.start(&map, name);
            let mut visited = vec![course.room];
            let mut pos = SPAWN;
            for step in 0..course.run.gates() {
                let (from, to) = course.run.next_gate().unwrap();
                assert_eq!(from, course.room);
                let gate = course.target(&map).unwrap();
                assert!(gate.label.starts_with("Cross"));
                let dest = center(&map, to);
                assert!((dest - gate.point).dot(gate.through) > 0.);
                // Walk the two halves separately to exercise exact portal seams.
                for point in [gate.point, dest] {
                    let motion = (point - pos) / 8.;
                    for _ in 0..8 {
                        course.run.tick(Duration::from_millis(32));
                        pos = course.walk(&map, pos, motion);
                    }
                    assert!(
                        pos.abs_diff_eq(point, 0.01),
                        "{name} {step}: {pos} != {point}"
                    );
                }
                visited.push(course.room);
                assert_eq!(course.run.step, step + 1, "{name}");
                assert_eq!(course.room, to);
            }
            println!("{name}: {visited:?}");
            assert_eq!(visited.first(), visited.last());
            visited.sort_unstable();
            visited.dedup();
            assert_eq!(visited.len(), rooms);
            assert!(pos.distance(SPAWN) < 0.002);
            assert_eq!(course.run.phase, Phase::Finished);
            assert!(course.run.best(name).is_some());
            assert!(course.target(&map).is_none());
        }
    }

    #[test]
    fn adjacent_positions_and_seam_reversals_work_both_ways() {
        let map = load("test");
        let mut c = Course::default();
        c.start(&map, "test");
        let mut p = Vec2::new(99., 50.);
        for (x, step, room) in [
            (100., 0, 0),
            (100_f32.next_down(), 0, 0),
            (100_f32.next_up(), 1, 1),
            (100., 1, 1),
            (100_f32.next_up(), 1, 1),
            (100., 1, 1),
            (100_f32.next_down(), 2, 0),
        ] {
            p = c.walk(&map, p, Vec2::X * (x - p.x));
            assert_eq!((p.x, c.run.step, c.room), (x, step, room));
        }
    }

    #[test]
    fn mirrored_small_coordinate_door_waits_for_one_ulp_departure() {
        let mut map = load("test");
        for v in &mut map.vertices {
            *v = Vec2::new(v.y, v.x - 84.);
        }
        let mut c = Course::default();
        c.start(&map, "mirror");
        assert_eq!(c.target(&map).unwrap().through, -Vec2::Y);
        let mut p = SPAWN;
        for (y, step) in [
            (16., 0),
            (16_f32.next_down(), 1),
            (16., 1),
            (16_f32.next_up(), 2),
        ] {
            p = c.walk(&map, p, Vec2::Y * (y - p.y));
            assert_eq!((p.y, c.run.step), (y, step));
        }
    }

    #[test]
    fn two_openings_keep_the_same_marker_from_either_side() {
        let mut map = load("test");
        // Split both records in loop order: the peer lists the other half first.
        let mid = map.vertices.len();
        map.vertices.push(Vec2::new(100., 50.));
        for s in &mut map.sectors {
            let i = s
                .walls
                .iter()
                .position(|w| w.back_side_def.is_some())
                .unwrap();
            let mut tail = s.walls[i].clone();
            s.walls[i].end_idx = mid;
            tail.start_idx = mid;
            s.walls.insert(i + 1, tail);
            for (index, w) in s.walls.iter_mut().enumerate() {
                w.id.index = index;
            }
        }
        let mut c = Course::default();
        c.start(&map, "two");
        c.walk(&map, Vec2::new(95., 50.), Vec2::X * 10.);
        assert_eq!((c.room, c.run.step), (1, 0)); // shared vertex, no unique gate
        c.start(&map, "two");
        let mut pos = Vec2::new(95., 55.);
        for (y, dx, step, room) in [
            (55., 10., 0, 1),
            (55., -10., 0, 0),
            (45., 10., 1, 1),
            (55., -10., 1, 0),
            (55., 10., 1, 1),
            (45., -10., 2, 0),
        ] {
            let guide = c.target(&map).unwrap();
            assert_eq!(guide.point, Vec2::new(100., 45.));
            assert_eq!(guide.through, Vec2::X * f32::signum(dx));
            assert_eq!(guide.label.starts_with("Rejoin"), c.room != c.run.step);
            pos = c.walk(&map, pos, Vec2::Y * (y - pos.y));
            pos = c.walk(&map, pos, Vec2::X * dx);
            assert_eq!((c.run.step, c.room), (step, room));
        }
    }

    #[test]
    fn shared_eye_must_fit_both_ways() {
        let mut map = load("test");
        let eye = map.sectors[1].floor_height + crate::EYE_OFFSET;
        for (ceiling, open) in [(eye, false), (eye.next_up(), true)] {
            map.sectors[0].ceiling_height = ceiling;
            for (x, dx) in [(99., 2.), (101., -2.)] {
                let p = crate::collision::walk(&map, Vec2::new(x, 50.), Vec2::X * dx);
                assert_eq!(p.x == x + dx, open);
            }
            if !open {
                for x in [100_f32.next_down(), 100_f32.next_up()] {
                    let p = Vec2::new(x, 50.);
                    let motion = Vec2::X * ((100. - x) * 0.75);
                    assert_eq!((p + motion).x, 100.);
                    assert_eq!(crate::collision::walk(&map, p, motion), p);
                }
            }
            let mut c = Course::default();
            c.start(&map, "low");
            assert_eq!(c.run.phase == Phase::Running, open);
        }
    }

    #[test]
    fn walls_seams_and_spawn_shortcuts_do_not_score() {
        let map = load("test");
        let mut c = Course::default();
        c.start(&map, "test");
        c.run.tick(Duration::from_secs(2));
        let p = c.walk(&map, Vec2::new(95., 20.), Vec2::X * 20.);
        assert!(p.x < 100.);
        assert_eq!(c.run.step, 0);
        let seam = c.walk(&map, SPAWN, Vec2::X * 50.);
        assert_eq!(c.run.step, 0);
        assert!(c.walk(&map, seam, -Vec2::X * 50.).distance(SPAWN) < 0.002);
        assert_eq!(c.run.step, 0);
        let p = c.walk(&map, SPAWN, Vec2::X * 60.);
        assert_eq!(c.run.step, 1);
        let p = c.walk(&map, p, -Vec2::X * 40.);
        assert_eq!(c.run.step, 2);
        assert_eq!(c.run.phase, Phase::Running);
        assert_eq!(c.target(&map).unwrap().point, SPAWN);
        c.walk(&map, p, -Vec2::X * 30.);
        assert_eq!(c.run.phase, Phase::Finished);
    }

    #[test]
    fn fast_frame_counts_both_gates_in_order() {
        let map = load("sample");
        let mut c = Course::default();
        c.start(&map, "sample");
        let p = c.walk(&map, SPAWN, Vec2::X * 100.);
        assert_eq!(c.run.step, 2);
        c.walk(&map, p, -Vec2::X * 90.);
        assert_eq!(c.run.step, 4);
        assert_eq!(c.run.phase, Phase::Running);
    }

    #[test]
    fn wrong_turn_gives_a_rejoin_door_without_advancing() {
        let map = load("atrium");
        let mut c = Course::default();
        c.start(&map, "atrium");
        let first = c.target(&map).unwrap().point;
        let pos = c.walk(&map, SPAWN, Vec2::X * 40.);
        let back = c.target(&map).unwrap();
        assert!(back.label.starts_with("Rejoin"));
        assert_eq!(back.through, -Vec2::X);
        assert_eq!(back.point, Vec2::new(70., 50.));
        c.walk(&map, pos, -Vec2::X * 40.);
        assert_eq!(c.run.step, 0);
        assert_eq!(c.target(&map).unwrap().point, first);
    }

    #[test]
    fn insufficient_shared_headroom_blocks_both_walk_and_route() {
        let mut map = load("test");
        map.sectors[1].floor_height = 19.;
        let mut c = Course::default();
        c.start(&map, "test");
        assert_eq!(c.run.phase, Phase::Unavailable);
        assert!(c.walk(&map, SPAWN, Vec2::X * 60.).x < 100.);
    }
}
