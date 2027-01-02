//! One fight can occupy both sides of the same steel. The XY graph still
//! owns the yard. A machine on a bridge keeps its own support until the
//! last foot clears the edge, then falls or glides into the lower lane.
use super::*;

#[derive(Default, Clone, Copy)]
pub(super) struct Elevation {
    top: Option<f32>,
    down: f32,
}
impl Elevation {
    pub(super) fn on_deck(top: f32) -> Self {
        Self {
            top: Some(top),
            down: 0.,
        }
    }
    pub(super) fn raised(self) -> bool {
        self.top.is_some()
    }

    pub(super) fn descend(&mut self, map: &Map, p: Vec2, flies: bool) -> f32 {
        let ground = trace::ground(map, p);
        let Some(z) = self.top else {
            return ground;
        };
        let support = flight::Flight::support(map, p, z).max(ground);
        self.down = (self.down + 48. * DT).min(if flies { 9. } else { 30. });
        let feet = (z - self.down * DT).max(support);
        if feet <= ground + 0.001 {
            *self = default();
            return ground;
        }
        if feet <= support + 0.001 {
            self.down = 0.;
        }
        self.top = Some(feet);
        feet
    }
}

// Bounds cover the small mitres at both ends of a deck. Look far enough
// ahead to fold a wing before reaching a low fascia, even during a dive.
#[derive(Clone, Copy)]
pub(super) struct Span {
    lo: Vec2,
    hi: Vec2,
    bottom: f32,
    top: f32,
}

impl Span {
    pub(super) fn plan(map: &Map) -> Vec<Self> {
        let mut spans = Vec::new();
        for room in &map.sectors {
            for o in &room.obstacles {
                if o.bottom < room.floor_height + 3.45 {
                    continue;
                }
                let (lo, hi) = o
                    .edges
                    .iter()
                    .map(|e| *e.start(&map.vertices))
                    .fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
                spans.push(Self {
                    lo,
                    hi,
                    bottom: o.bottom,
                    top: o.top,
                });
            }
        }
        spans
    }
    fn near(&self, p: Vec2, gap: f32) -> bool {
        p.x >= self.lo.x - gap
            && p.y >= self.lo.y - gap
            && p.x <= self.hi.x + gap
            && p.y <= self.hi.y + gap
    }
}

impl Fight {
    pub(super) fn same_level(&self, i: usize, j: usize) -> bool {
        let z = |k: usize| self.centers[k].z - self.hunt.actors[k].base;
        (z(i) - z(j)).abs() < 3.45
    }

    pub(super) fn underpass(&self, i: usize, pos: Vec2, floor: f32, ceiling: f32) -> f32 {
        let ahead = if self.hunt.id[i] == 6 { 10.5 } else { 4. };
        self.hunt
            .spans
            .iter()
            .filter(|s| s.top > floor + 0.001 && s.bottom > floor && s.near(pos, ahead))
            .fold(ceiling, |h, s| h.min(s.bottom))
    }

    pub(super) fn clears_span(&self, i: usize, at: Vec2) -> bool {
        let q = self.centers[i];
        let feet = q.z - self.hunt.actors[i].base;
        let head = q.z
            + match self.hunt.id[i] {
                5 => 1.,
                6 => 0.83,
                7 => 0.70,
                8 => 1.34,
                14 => 1.62,
                _ => 1.68,
            };
        // At a step down the centre can be lower than the next deck but
        // higher than its underside. Slide along it until there is room.
        self.hunt.spans.iter().all(|s| {
            feet + 0.001 >= s.top
                || head < s.bottom
                || !s.near(at, 0.65)
                || s.near(q.xy(), 0.65) && !s.near(at, 0.)
        })
    }
}

/// A mortar or a row of cinders lands on the surface beneath its marked
/// point. Taking cover below the mark does not move it through the floor.
pub(super) fn strike_plane(map: &Map, p: Vec2, eye_z: f32) -> f32 {
    flight::Flight::support(map, p, eye_z - 0.18)
}
