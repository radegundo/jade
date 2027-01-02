//! Immutable station graph for Hunt. Connections test the complete swept body.
//! The player alone owns gates and checkpoints. Planning never moves the player.
use super::*;
use crate::map::{find_player_sector, inside_loop};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

mod boarding;

const ROOM: f32 = 1.36;
type Edge = (Vec2, Vec2);
struct Node {
    p: Vec2,
    free: bool,
    exits: Vec<(usize, u32, usize)>, // destination, distance, heading
}
pub(super) struct Paths {
    walls: Vec<Edge>,
    nodes: Vec<Node>,
    step: f32,
}

fn near(p: Vec2, (a, b): Edge) -> bool {
    let v = b - a;
    let foot = a + v * sat(v.dot(p - a) / v.length_squared().max(1e-8));
    p.distance_squared(foot) < ROOM * ROOM
}
fn clips((a, b): Edge, (p, q): Edge) -> bool {
    let v = b - a;
    let w = q - p;
    (v.perp_dot(p - a) * v.perp_dot(q - a) < 0. && w.perp_dot(a - p) * w.perp_dot(b - p) < 0.)
        || near(a, (p, q))
        || near(b, (p, q))
        || near(p, (a, b))
        || near(q, (a, b))
}

// Integer costs in thousandths of a grid step. A heading change costs about
// half a map unit on a station. A straight continuation has no turn cost.
const BEND: u32 = 340;
const ENTRY: usize = 8; // connector from the actor, outside the eight grid headings
fn bend(incoming: Vec2, outgoing: Vec2) -> u32 {
    if incoming == Vec2::ZERO
        || outgoing == Vec2::ZERO
        || incoming.dot(outgoing) > 0. && incoming.perp_dot(outgoing).abs() < 1e-4
    {
        0
    } else {
        BEND
    }
}
fn price(distance: u32, start: u32, end: u32) -> u32 {
    distance + distance * (start + end) / 2000
}

// Take one snapshot per decision. Only the remembered position informs sight.
// The player's current position, view and input never enter a route search.
struct Risk<'a> {
    map: &'a Map,
    last: Vec3,
    height: f32,
    exposure: u32,
    steam: Option<vent::Vent>,
    allies: [Option<Vec2>; MAX_FOES],
}
impl Risk<'_> {
    fn at(&self, p: Vec2) -> u32 {
        let center = p.extend(trace::ground(self.map, p) + self.height);
        let mut rate = if trace::surface(self.map, self.last, center).is_none() {
            self.exposure
        } else {
            0
        };
        if self
            .steam
            .is_some_and(|v| v.gap(p).length_squared() <= ROOM * ROOM)
        {
            rate += 3000;
        }
        // Keep enough space to pass; local collision still enforces separation.
        for ally in self.allies.iter().flatten() {
            let d = p.distance_squared(*ally);
            rate += if d < 3.2 * 3.2 {
                2200
            } else if d < 5. * 5. {
                420
            } else {
                0
            };
        }
        rate
    }
}
impl Paths {
    pub(super) fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let low = a.min(b) - Vec2::splat(ROOM);
        let high = a.max(b) + Vec2::splat(ROOM);
        !self.walls.iter().any(|&(p, q)| {
            !p.max(q).cmplt(low).any() && !p.min(q).cmpgt(high).any() && clips((a, b), (p, q))
        })
    }
    pub(super) fn new(map: &Map) -> Self {
        let segment =
            |wall: &crate::map::LineDef| (*wall.start(&map.vertices), *wall.end(&map.vertices));
        let mut walls = Vec::new();
        for sector in &map.sectors {
            for wall in &sector.walls {
                if collision::passage(map, sector, wall).is_none() {
                    walls.push(segment(wall));
                }
                if let Some(f) = crate::stairs::Flight::from_below(map, sector, wall) {
                    walls.extend(f.sides());
                }
            }
            for o in &sector.obstacles {
                if o.bottom < sector.floor_height + 3.45 && o.top > sector.floor_height {
                    walls.extend(o.edges.iter().map(segment));
                }
            }
        }
        let mut paths = Self {
            walls,
            nodes: Vec::new(),
            step: 1.48,
        };
        let Some(&first) = map.vertices.first() else {
            return paths;
        };
        let lo = map.vertices.iter().copied().fold(first, Vec2::min);
        let hi = map.vertices.iter().copied().fold(first, Vec2::max);
        // Keep even unusually large editor maps bounded by 81 x 81 samples.
        let step = ((hi - lo).max_element() / 80.).max(paths.step);
        paths.step = step;
        let bounds = ((hi - lo) / step).ceil().as_ivec2().min(IVec2::splat(81));
        for y in 0..bounds.y {
            for x in 0..bounds.x {
                let p = lo + (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * step;
                let free = find_player_sector(p, map).is_some_and(|k| {
                    let s = &map.sectors[k];
                    s.ceiling_height - s.floor_height > 2.2
                        && !s.obstacles.iter().any(|o| {
                            o.bottom < s.floor_height + 3.45
                                && o.top > s.floor_height
                                && inside_loop(p, &o.edges, &map.vertices)
                        })
                }) && paths.clear(p, p);
                let mut node = Node {
                    p,
                    free,
                    exits: Vec::new(),
                };
                if free {
                    for (heading, (dx, dy, cost)) in
                        [(-1, 0, 1000), (-1, -1, 1415), (0, -1, 1000), (1, -1, 1415)]
                            .into_iter()
                            .enumerate()
                    {
                        if x + dx < 0 || x + dx >= bounds.x || y + dy < 0 {
                            continue;
                        }
                        let i = ((y + dy) * bounds.x + x + dx) as usize;
                        let n = paths.nodes.len();
                        if paths.nodes[i].free && paths.clear(p, paths.nodes[i].p) {
                            node.exits.push((i, cost, heading));
                            paths.nodes[i].exits.push((n, cost, heading + 4));
                        }
                    }
                }
                paths.nodes.push(node);
            }
        }
        paths
    }
    fn nearest(&self, p: Vec2, connect: bool) -> Option<usize> {
        let mut answer = None;
        let mut best = f32::INFINITY;
        for (i, node) in self.nodes.iter().enumerate() {
            if !node.free {
                continue;
            }
            let d = p.distance_squared(node.p);
            if d < best && (!connect || self.clear(p, node.p)) {
                best = d;
                answer = Some(i);
            }
        }
        answer
    }
    // Select a reachable floor sample for an uncertain sound. The input is
    // already a coarse cell centre. Never search around the actual player.
    pub(super) fn listen_at(&self, estimate: Vec2) -> Option<Vec2> {
        self.nearest(estimate, false)
            .map(|k| self.nodes[k].p)
            .filter(|p| p.distance_squared(estimate) <= 64.)
    }

    /// Return the furthest reachable turn on an A* route. If a desired flank
    /// is in a sealed area, use the closest point in the actor's component.
    pub(super) fn turn(&self, p: Vec2, goal: Vec2) -> Vec2 {
        if self.clear(p, goal) {
            return goal;
        }
        let (Some(a), Some(b)) = (self.nearest(p, true), self.nearest(goal, false)) else {
            return p;
        };
        let dist = |i: usize| self.nodes[i].p.distance(self.nodes[b].p);
        let stride = self.nodes[a]
            .exits
            .first()
            .map(|&(i, cost, _)| self.nodes[a].p.distance(self.nodes[i].p) / cost as f32)
            .unwrap_or(1.)
            .max(1e-6);
        let mut link = vec![usize::MAX; self.nodes.len()];
        let mut travel = vec![u32::MAX; self.nodes.len()];
        let mut open = BinaryHeap::from([Reverse((0_u32, 0_u32, a))]);
        let mut best = a;
        travel[a] = 0;
        while let Some(Reverse((_, cost, k))) = open.pop() {
            if travel[k] != cost {
                continue;
            }
            if dist(k) < dist(best) {
                best = k
            }
            if k == b {
                break;
            }
            for &(j, d, _) in &self.nodes[k].exits {
                let g = cost + d;
                if g < travel[j] {
                    travel[j] = g;
                    link[j] = k;
                    open.push(Reverse((g + (dist(j) / stride * 0.999) as u32, g, j)));
                }
            }
        }
        while best != a && !self.clear(p, self.nodes[best].p) {
            best = link[best]
        }
        self.nodes[best].p
    }

    pub(super) fn hunt_turn(
        &self,
        map: &Map,
        fight: &Fight,
        i: usize,
        goal: Vec2,
        known: Option<Vec3>,
        speed: f32,
    ) -> Vec2 {
        let p = fight.centers[i].xy();
        let Some(last) = known else {
            return self.turn(p, goal);
        };
        let risk = Risk {
            map,
            last,
            height: fight.hunt.actors[i].base,
            // Six equivalent distance units per second in the open.
            exposure: (6000. / speed.max(1.)).round() as u32,
            steam: fight.route.sheet.vent.filter(|v| {
                fight.steam.armed
                    && matches!(
                        v.phase(fight.steam.clock),
                        vent::Phase::Warning | vent::Phase::Blast
                    )
            }),
            allies: std::array::from_fn(|j| {
                (j != i && fight.active(j)).then(|| fight.centers[j].xy())
            }),
        };
        self.weighted(p, goal, |at| risk.at(at)).0
    }

    // Score off-grid connectors and the direct lane at grid resolution. Only
    // use this for swept-clear segments. Bound sampling even on custom maps.
    fn lane(&self, from: Vec2, to: Vec2, risk: &impl Fn(Vec2) -> u32) -> u32 {
        let cells = from.distance(to) / self.step;
        if cells == 0. {
            return 0;
        }
        let n = (cells.ceil() as u32).clamp(1, 128);
        let mut sum = risk(from) + risk(to);
        for i in 1..n {
            sum += 2 * risk(from.lerp(to, i as f32 / n as f32));
        }
        // Cap cost arithmetic for requests beyond editor bounds.
        let length = ((cells * 1000.).round() as u32).clamp(1, 200_000);
        length + (u64::from(length) * u64::from(sum) / (2000 * u64::from(n))) as u32
    }

    /// Return the first safe waypoint and total price. Skipping a bend after
    /// planning could cross the exact hazard that justified a detour.
    fn weighted(&self, p: Vec2, goal: Vec2, risk: impl Fn(Vec2) -> u32) -> (Vec2, u32) {
        let direct = if self.clear(p, goal) {
            self.lane(p, goal, &risk)
        } else {
            u32::MAX
        };
        if direct != u32::MAX && p.distance(goal) <= self.step {
            return (goal, direct);
        }
        let fallback = if direct == u32::MAX {
            (p, 0)
        } else {
            (goal, direct)
        };
        let Some(a) = self
            .nearest(p, false)
            .filter(|&i| self.clear(p, self.nodes[i].p))
            .or_else(|| self.nearest(p, true))
        else {
            return fallback;
        };
        let Some(b) = self.nearest(goal, false) else {
            return fallback;
        };
        let at = |k: usize| self.nodes[k].p;
        if a == b {
            return if direct == u32::MAX {
                (at(a), self.lane(p, at(a), &risk))
            } else {
                fallback
            };
        }
        let end = if self.clear(at(b), goal) {
            goal
        } else if direct != u32::MAX {
            return fallback;
        } else {
            at(b)
        };
        let tail = self.lane(at(b), end, &risk);
        let dist = |k| at(k).distance(at(b));
        let estimate = |k| (dist(k) * 999. / self.step) as u32 + tail;

        // Cache at most one sight trace per visited grid point. A cheaper
        // arrival may still lose if it has to turn; retain incoming headings.
        let mut rates = vec![None; self.nodes.len()];
        let mut rate = |k: usize| *rates[k].get_or_insert_with(|| risk(at(k)));
        let mut travel = vec![[u32::MAX; 9]; self.nodes.len()];
        let mut cheapest = vec![u32::MAX; self.nodes.len()];
        let mut open = BinaryHeap::new();
        // Connect directly to the nearest point and its legal neighbours.
        // Pulling back to the nearest sample each replan can cause dithering.
        for k in std::iter::once(a).chain(self.nodes[a].exits.iter().map(|e| e.0)) {
            if k != a && !self.clear(p, at(k)) {
                continue;
            }
            let cost = self.lane(p, at(k), &risk);
            travel[k][ENTRY] = cost;
            cheapest[k] = cost;
            open.push(Reverse((cost + estimate(k), cost, k, ENTRY, k)));
        }
        let mut winner = (goal, direct);
        let mut near = (a, a, cheapest[a]);
        while let Some(Reverse((bound, cost, k, heading, first))) = open.pop() {
            if bound >= winner.1 {
                break;
            }
            if travel[k][heading] != cost || cost >= cheapest[k] + BEND {
                continue;
            }
            if dist(k) < dist(near.0) {
                near = (k, first, cost);
            }
            if k == b {
                let incoming = if heading == ENTRY {
                    at(k) - p
                } else {
                    let &(prev, _, _) = self.nodes[k]
                        .exits
                        .iter()
                        .find(|e| e.2 == (heading ^ 4))
                        .unwrap();
                    at(k) - at(prev)
                };
                let total = cost + tail + bend(incoming, end - at(k));
                if total < winner.1 {
                    winner = (at(first), total);
                }
                continue;
            }
            let base = rate(k);
            for &(j, d, out) in &self.nodes[k].exits {
                // A waypoint inside Hunt's 0.42 arrival radius would trigger
                // another search every tick. Use the already-priced connector
                // to j whenever it can replace that nearly finished first leg.
                if heading == ENTRY && k == a && p.distance(at(k)) < 0.42 && self.clear(p, at(j)) {
                    continue;
                }
                let turn = if heading == ENTRY {
                    bend(at(k) - p, at(j) - at(k))
                } else if heading != out {
                    BEND
                } else {
                    0
                };
                let g = cost + turn + price(d, base, rate(j));
                // No heading can save more than one turn at this junction.
                if g >= travel[j][out] || g >= cheapest[j].saturating_add(BEND) {
                    continue;
                }
                let f = g + estimate(j);
                if f >= winner.1 {
                    continue;
                }
                cheapest[j] = cheapest[j].min(g);
                travel[j][out] = g;
                let step = if at(first) == p { j } else { first };
                open.push(Reverse((f, g, j, out, step)));
            }
        }
        if winner.1 < u32::MAX {
            winner
        } else {
            (at(near.1), near.2)
        } // sealed flank, stay in the reachable component
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn swept_disc_cannot_slice_a_thin_wall_or_the_rounded_edge_of_a_corner() {
        let wall = (Vec2::new(0., -5.), Vec2::new(0., 5.));
        assert!(clips((Vec2::X * -20., Vec2::X * 30.), wall));
        assert!(clips((Vec2::new(-4., 6.), Vec2::new(4., 6.)), wall));
        assert!(!clips((Vec2::new(-4., 7.), Vec2::new(4., 7.)), wall));
    }
    #[test]
    fn route_around_cover_enters_every_live_station_without_moving_gates() {
        for name in ["nightfall", "nf_gallery", "nf_platform", "nf_siding"] {
            let (m, f) = episode::level(name, 0.).unwrap();
            let paths = Paths::new(&m);
            assert!(paths.nodes.len() <= 81 * 81);
            let goal = f.route.sheet.spawn;
            for center in &f.centers[..f.crew_size()] {
                let mut p = center.xy();
                for _ in 0..48 {
                    let q = paths.turn(p, goal);
                    assert!(paths.clear(p, q), "{name} {p} -> {q}");
                    p = q;
                    if p.distance(goal) < 1. {
                        break;
                    }
                }
                assert!(p.distance(goal) < 1., "{name} blocked from {center} at {p}");
            }
            assert!(f.route.opened.iter().all(|v| !v));
        }
    }

    fn sample(paths: &Paths, x: f32, y: f32) -> Vec2 {
        paths.nodes[paths.nearest(Vec2::new(x, y), false).unwrap()].p
    }

    #[test]
    fn longer_route_behind_boiler_press_beats_short_exposed_lane() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let paths = Paths::new(&map);
        let start = sample(&paths, 53., 30.);
        let goal = sample(&paths, 64., 30.);
        assert!(!paths.clear(start, goal));
        let risk = Risk {
            map: &map,
            last: Vec3::new(58.5, 44., 1.8),
            height: 2.,
            exposure: 1132,
            steam: None,
            allies: [None; MAX_FOES],
        };
        let open = sample(&paths, 58., 35.);
        let shade = sample(&paths, 58., 24.);
        assert!(risk.at(open) > risk.at(shade));

        let follow = |covered: bool| {
            let mut p = start;
            let mut length = 0.;
            let mut cost = 0;
            let mut crossing = None;
            for step in 0..24 {
                let (q, total) =
                    paths.weighted(p, goal, |at| if covered { risk.at(at) } else { 0 });
                if step == 0 {
                    cost = total;
                }
                assert!(paths.clear(p, q) && p != q);
                if p.x < 58.5 && q.x >= 58.5 {
                    crossing = Some(q.y);
                }
                length += p.distance(q);
                p = q;
                if p == goal {
                    break;
                }
            }
            assert_eq!(p, goal);
            (crossing.unwrap(), length, cost)
        };
        let short = follow(false);
        let covered = follow(true);
        // Keep exposure on, close the sheltered side, and price the best
        // remaining lane using precisely the same sight and length costs.
        let exposed = paths.weighted(start, goal, |at| {
            risk.at(at) + if at.y < 26. { 10_000 } else { 0 }
        });
        assert!(covered.2 < exposed.1);
        eprintln!(
            "AB03 Boiler press (crossing y, length, winning cost) shortest={short:?} sheltered={covered:?} exposed_cost={}",
            exposed.1
        );
        assert!(short.0 > 32. && covered.0 < 26. && short.1 < covered.1);
        assert!(covered.2 > short.2);
    }

    #[test]
    fn clear_shortcut_is_priced_and_symmetric_tie_is_repeatable() {
        let (m, _) = episode::level("nightfall", 0.).unwrap();
        let paths = Paths::new(&m);
        let p = sample(&paths, 48., 49.);
        let goal = sample(&paths, 72., 49.);
        assert_eq!(paths.turn(p, goal), goal);
        let risk = |at: Vec2| {
            if (54.0..66.0).contains(&at.x) && (p.y - at.y).abs() < 0.6 {
                3200
            } else {
                0
            }
        };
        let straight = paths.lane(p, goal, &risk);
        let winner = paths.weighted(p, goal, risk);
        assert!(winner.1 < straight && winner.0.y != p.y);
        assert!(paths.clear(p, winner.0));
        for _ in 0..8 {
            assert_eq!(paths.weighted(p, goal, risk), winner);
        }
        // Independently force each mirrored detour and compare their totals.
        for sign in [-1., 1.] {
            let one = paths.weighted(p, goal, |at| {
                risk(at) + if (at.y - p.y) * sign > 0.5 { 5000 } else { 0 }
            });
            assert_eq!(one.1, winner.1);
            assert!((one.0.y - p.y) * sign < 0.);
        }
        eprintln!(
            "AB03 equal detours first={} cost={} direct={straight}",
            winner.0, winner.1
        );
    }

    #[test]
    fn live_steam_and_an_ally_can_each_divert_a_clear_route() {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        let (_, siding) = episode::level("nf_siding", 0.).unwrap();
        let paths = Paths::new(&m);
        let p = sample(&paths, 48., 49.);
        let goal = sample(&paths, 72., 49.);
        f.centers[0] = p.extend(2.);
        f.hunt.actors[0].base = 2.;
        f.hp = trio([4, 0, 0]);
        let mut vent = siding.route.sheet.vent.unwrap();
        vent.at = p.midpoint(goal);
        f.route.sheet.vent = Some(vent);
        let pick = |f: &Fight| paths.hunt_turn(&m, f, 0, goal, Some(goal.extend(2.)), 12.);
        assert_eq!(pick(&f), goal);
        f.steam.armed = true;
        f.steam.clock = vent.idle;
        assert_ne!(pick(&f), goal);
        f.steam.clock += vent.warning;
        assert_ne!(pick(&f), goal);
        assert_eq!(paths.hunt_turn(&m, &f, 0, goal, None, 12.), goal);
        f.steam.clock += vent.blast;
        assert_eq!(pick(&f), goal);
        f.hp[1] = 3;
        f.route.opened.fill(true);
        f.centers[1] = vent.at.extend(2.);
        assert_ne!(pick(&f), goal);
        f.hp[1] = 0;
        assert_eq!(pick(&f), goal);
    }

    #[test]
    fn sealed_component_never_steers_through_a_wall_and_bends_have_cost() {
        let a = Vec2::new(-3., 0.);
        let b = Vec2::new(3., 0.);
        let paths = Paths {
            walls: vec![(Vec2::new(0., -9.), Vec2::new(0., 9.))],
            nodes: [a, b]
                .map(|p| Node {
                    p,
                    free: true,
                    exits: vec![],
                })
                .into(),
            step: 1.48,
        };
        assert_eq!(paths.weighted(a, b, |_| 0), (a, 0));
        assert_eq!(paths.weighted(Vec2::ZERO, b, |_| 0), (Vec2::ZERO, 0));
        assert_eq!(bend(Vec2::X, Vec2::X), 0);
        assert!(bend(Vec2::X, Vec2::Y) > 0 && bend(Vec2::X, -Vec2::X) > 0);
        assert!(price(1000, 0, 0) > 0 && price(1000, 0, 100) > price(1000, 0, 0));
    }

    #[test]
    fn approach_platform_door_without_replanning_at_an_arrived_waypoint() {
        let (map, mut f) = episode::level("nf_platform", 0.).unwrap();
        let paths = Paths::new(&map);
        let goal = f.route.sheet.spawn;
        f.hp = trio([4, 0, 0]);
        let mut p = f.centers[2].xy();
        let mut step = p;
        f.hunt.actors[0].base = 2.;
        let mut next = 0;
        let mut plans = 0;
        for tick in 0..1800 {
            if tick >= next || p.distance(step) < 0.42 {
                f.centers[0] = p.extend(2.);
                step = paths.hunt_turn(&map, &f, 0, goal, Some(goal.extend(1.6)), 9.);
                assert!(paths.clear(p, step));
                next = tick + 32;
                plans += 1;
            }
            p += (step - p).clamp_length_max(1.) * 9. * DT;
            if p.distance(goal) < 1. {
                break;
            }
        }
        eprintln!("AB03 Platform doorway end={p} plans={plans}");
        assert!(p.distance(goal) < 1. && plans < 80);
    }
}
