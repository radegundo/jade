//! Relay rules. No engine, save system or wall clock: only accepted movement
//! and active play time can change a run.
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

pub type Graph = Vec<Vec<usize>>;

#[derive(Default, Debug, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Free,
    Unavailable,
    Running,
    Finished,
}

#[derive(Default)]
pub struct Relay {
    pub phase: Phase,
    pub elapsed: Duration,
    pub step: usize,
    rooms: Vec<usize>,
    graph: Graph,
    map: String,
    best: HashMap<String, Duration>,
}

// Breadth-first search with room number as a stable tie break. Return only
// the steps AFTER the start, so consecutive paths can be joined directly.
fn path(graph: &Graph, start: usize, goal: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut parent = vec![usize::MAX; graph.len()];
    let mut queue = VecDeque::from([start]);
    parent[start] = start;
    while let Some(room) = queue.pop_front() {
        if goal(room) {
            let mut steps = vec![];
            let mut at = room;
            while at != start {
                steps.push(at);
                at = parent[at];
            }
            steps.reverse();
            return steps;
        }
        for &next in &graph[room] {
            if parent[next] == usize::MAX {
                parent[next] = room;
                queue.push_back(next);
            }
        }
    }
    vec![]
}

impl Relay {
    pub fn clear(&mut self) {
        *self = Self {
            best: std::mem::take(&mut self.best),
            ..Self::default()
        };
    }

    pub fn start(&mut self, map: &str, mut graph: Graph, spawn: Option<usize>) {
        self.clear();
        self.phase = Phase::Unavailable;
        let Some(home) = spawn.filter(|&s| s < graph.len()) else {
            return;
        };
        // The loader validates reciprocal portals. Only use edges with
        // clearance in both directions, including on custom maps.
        for edges in &mut graph {
            edges.sort_unstable();
            edges.dedup();
        }
        let mut visited = vec![false; graph.len()];
        let mut rooms = vec![home];
        let mut at = home;
        loop {
            visited[at] = true;
            let steps = path(&graph, at, |i| !visited[i]);
            let Some(&next) = steps.last() else { break };
            rooms.extend(steps);
            at = next;
        }
        rooms.extend(path(&graph, at, |i| i == home));
        if rooms.len() > 1 && rooms.last() == Some(&home) {
            self.graph = graph;
            self.rooms = rooms;
            self.map = map.into();
            self.phase = Phase::Running;
        }
    }

    pub fn best(&self, map: &str) -> Option<Duration> {
        self.best.get(map).copied()
    }

    pub fn gates(&self) -> usize {
        self.rooms.len().saturating_sub(1)
    }

    pub fn tick(&mut self, delta: Duration) {
        if self.phase == Phase::Running {
            self.elapsed += delta;
        }
    }

    pub fn next_gate(&self) -> Option<(usize, usize)> {
        if self.phase != Phase::Running || self.step >= self.gates() {
            return None;
        }
        Some((self.rooms[self.step], self.rooms[self.step + 1]))
    }

    /// The next doorway from here, and whether it's a detour back to the line.
    /// None while running in the final room means aim for the spawn point.
    pub fn guide(&self, here: usize) -> Option<(usize, bool)> {
        if self.phase != Phase::Running || here >= self.graph.len() {
            return None;
        }
        let required = self.rooms[self.step];
        if here == required {
            return self.next_gate().map(|(_, to)| (to, false));
        }
        path(&self.graph, here, |i| i == required)
            .first()
            .map(|&to| (to, true))
    }

    pub fn cross(&mut self, from: usize, to: usize) {
        if self.next_gate() == Some((from, to)) {
            self.step += 1;
        }
    }

    pub fn touch_spawn(&mut self, room: usize) {
        if self.phase == Phase::Running
            && self.step == self.gates()
            && self.rooms[0] == room
            && !self.elapsed.is_zero()
        {
            self.phase = Phase::Finished;
            let best = self.best.entry(self.map.clone()).or_insert(self.elapsed);
            *best = (*best).min(self.elapsed);
        }
    }
}

pub fn clock(time: Duration) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        time.as_secs() / 60,
        time.as_secs() % 60,
        time.subsec_millis() / 10
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    const SECOND: Duration = Duration::from_secs(1);

    fn start(r: &mut Relay, name: &str) {
        r.start(name, vec![vec![1], vec![0]], Some(0));
    }

    #[test]
    fn stable_branches_and_unreachable_island() {
        let mut r = Relay::default();
        for neighbors in [vec![2, 1, 1], vec![1, 2]] {
            r.start("fork", vec![neighbors, vec![0], vec![0], vec![]], Some(0));
            assert_eq!(r.rooms, [0, 1, 0, 2, 0]);
            assert_eq!(r.guide(0), Some((1, false)));
            assert_eq!(r.guide(2), Some((0, true)));
            assert_eq!(r.guide(3), None);
        }
    }

    #[test]
    fn no_portal_or_spawn_does_not_award_a_run() {
        let mut r = Relay::default();
        for home in [None, Some(0), Some(7)] {
            r.start("solo", vec![vec![]], home);
            r.tick(SECOND);
            r.touch_spawn(0);
            assert_eq!(r.phase, Phase::Unavailable);
            assert!(r.best("solo").is_none());
            assert!(r.elapsed.is_zero());
        }
    }

    #[test]
    fn waiting_wrong_direction_skips_and_early_returns_do_not_count() {
        let mut r = Relay::default();
        start(&mut r, "a");
        r.tick(SECOND);
        r.cross(1, 0);
        r.cross(0, 2);
        r.touch_spawn(0);
        assert_eq!(r.step, 0);
        r.cross(0, 1);
        r.cross(0, 1);
        r.touch_spawn(0);
        assert_eq!(r.step, 1);
        r.cross(1, 0);
        assert_eq!(r.guide(0), None);
        assert_eq!(r.guide(1), Some((0, true)));
        r.touch_spawn(1);
        assert_eq!(r.phase, Phase::Running);
        assert_eq!(r.best("a"), None);
        r.touch_spawn(0);
        r.tick(SECOND);
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.elapsed, SECOND);
    }

    #[test]
    fn restart_cancel_and_zero_time_never_bank_partial_progress() {
        let mut r = Relay::default();
        start(&mut r, "a");
        r.tick(SECOND);
        r.cross(0, 1);
        start(&mut r, "a");
        assert_eq!(r.step, 0);
        assert!(r.elapsed.is_zero());
        r.cross(0, 1);
        r.cross(1, 0);
        r.touch_spawn(0);
        r.clear();
        r.tick(SECOND);
        r.touch_spawn(0);
        assert_eq!(r.phase, Phase::Free);
        assert_eq!(r.gates(), 0);
        assert_eq!(r.best("a"), None);
    }

    #[test]
    fn only_faster_finishes_persist_and_only_in_this_session_per_map() {
        let mut r = Relay::default();
        for (map, secs) in [("a", 9), ("b", 7), ("a", 12), ("b", 5)] {
            start(&mut r, map);
            r.tick(SECOND * secs);
            r.cross(0, 1);
            r.cross(1, 0);
            r.touch_spawn(0);
            r.clear();
        }
        assert_eq!(r.best("a"), Some(SECOND * 9));
        assert_eq!(r.best("b"), Some(SECOND * 5));
        assert_eq!(Relay::default().best("a"), None);
        assert_eq!(clock(Duration::from_millis(61509)), "01:01.50");
    }
}
