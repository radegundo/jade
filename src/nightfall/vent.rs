//! Optional version-two steam plate. Its clock only advances on live game
//! ticks after the first shot. The guard reacts to projectiles, never steam.
use super::*;
use crate::map::{LineDef, find_player_sector, inside_loop};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Vent {
    pub at: Vec2,
    pub quarter: u8,
    pub idle: u16,
    pub warning: u16,
    pub blast: u16,
    pub cooldown: u16,
}

pub(super) fn read_present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vent>, D::Error> {
    Vent::deserialize(d).map(Some)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Idle,
    Warning,
    Blast,
    Cooling,
}
#[derive(Default, Debug)]
pub(super) struct Cycle {
    pub armed: bool,
    pub clock: u16,
    pub floor: f32,
    pub frame_tick: u8,
    // The last two kinds alternate, at most one onset per 30-tick input frame.
    pub onset: Option<(u8, sound::Sound)>,
    spent: bool,
    crossed: bool,
    pub fatal: bool,
}

impl Vent {
    pub fn half(self) -> Vec2 {
        if self.quarter.is_multiple_of(2) {
            Vec2::new(3., 1.5)
        } else {
            Vec2::new(1.5, 3.)
        }
    }
    pub fn gap(self, at: Vec2) -> Vec2 {
        ((at - self.at).abs() - self.half()).max(Vec2::ZERO)
    }
    pub fn proximity(self, listener: Vec2) -> f32 {
        (1. - self.gap(listener).length() / 12.).clamp(0., 1.)
    }
    fn length(self) -> u16 {
        self.idle + self.warning + self.blast + self.cooldown
    }
    pub fn phase(self, tick: u16) -> Phase {
        let t = tick % self.length();
        if t < self.idle {
            Phase::Idle
        } else if t < self.idle + self.warning {
            Phase::Warning
        } else if t < self.idle + self.warning + self.blast {
            Phase::Blast
        } else {
            Phase::Cooling
        }
    }
    pub fn validate(self, s: &episode::Sheet, m: &Map) -> Result<(), String> {
        if !self.at.is_finite()
            || self.quarter >= 4
            || !(60..=600).contains(&self.idle)
            || !(72..=240).contains(&self.warning)
            || !(24..=120).contains(&self.blast)
            || !(36..=360).contains(&self.cooldown)
        {
            return Err("Check vent position, quarter-turn and four phase lengths".into());
        }
        let Some(i) = find_player_sector(self.at, m) else {
            return Err("Place the vent on the floor".into());
        };
        let sector = &m.sectors[i];
        // Clip each segment against the expanded footprint. A corner-only or
        // sampled test would miss a thin wall or a pillar inside the grille.
        let edge = |e: &LineDef| {
            let a = *e.start(&m.vertices) - self.at;
            let d = *e.end(&m.vertices) - self.at - a;
            let half = self.half() + Vec2::splat(0.1);
            let (mut enter, mut leave) = (0f32, 1f32);
            for k in 0..2 {
                if d[k].abs() < 1e-6 {
                    if a[k].abs() > half[k] {
                        return false;
                    }
                } else {
                    let u = (-half[k] - a[k]) / d[k];
                    let v = (half[k] - a[k]) / d[k];
                    enter = enter.max(u.min(v));
                    leave = leave.min(u.max(v));
                }
            }
            enter <= leave
        };
        let z = sector.floor_height;
        if sector.ceiling_height - z < 3.2
            || sector.walls.iter().any(edge)
            || sector.obstacles.iter().any(|o| {
                o.bottom < z + 3.2
                    && o.top > z
                    && (inside_loop(self.at, &o.edges, &m.vertices) || o.edges.iter().any(edge))
            })
        {
            return Err(
                "Vent needs 6 by 3 clear units inside one sector with free space above".into(),
            );
        }
        let dist = |p: Vec2| self.gap(p).length();
        let lane = |x: f32, y0: f32, y1: f32| dist(Vec2::new(x, self.at.y.clamp(y0, y1)));
        if dist(s.spawn) < 1.2
            || s.exit.is_some_and(|p| dist(p) < episode::BOARD_RADIUS)
            || s.actors
                .iter()
                .any(|a| lane(a.at.x, a.at.y - a.lane, a.at.y + a.lane) < 1.52)
            || s.gates.iter().any(|g| lane(g.x, g.from_y, g.to_y) < 0.5)
        {
            return Err(
                "Keep the vent clear of the spawn, machine lanes, gates and boarding pad".into(),
            );
        }
        Ok(())
    }
}

impl Cycle {
    /// The collision walker accepts one axis at a time. Test each real
    /// segment rather than the diagonal between the two frame endpoints.
    pub fn observe(&mut self, vent: Vent, a: Vec2, b: Vec2) {
        debug_assert!(a.x == b.x || a.y == b.y);
        let half = vent.half();
        self.crossed |=
            a.min(b).cmple(vent.at + half).all() && a.max(b).cmpge(vent.at - half).all();
    }

    pub fn step(&mut self, vent: Vent, p: Vec2) -> bool {
        // A safe crossing cannot carry into the next tick's discharge.
        let crossed = std::mem::take(&mut self.crossed);
        if !self.armed {
            return false;
        }
        self.clock = (self.clock + 1) % vent.length();
        if self.clock == vent.idle {
            self.onset = Some((self.frame_tick, sound::Sound::Valve));
        } else if self.clock == vent.idle + vent.warning {
            self.onset = Some((self.frame_tick, sound::Sound::Steam));
        }
        if vent.phase(self.clock) != Phase::Blast {
            self.spent = false;
            return false;
        }
        if !self.spent && (crossed || vent.gap(p) == Vec2::ZERO) {
            self.spent = true;
            return true;
        }
        false
    }
}
