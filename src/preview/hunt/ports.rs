//! Physical openings on the named machines. Predicates here have access to
//! actual locks, steering, repair and volley state. A timer at spawn is never
//! evidence of a discharge.
use super::*;
#[cfg(test)]
mod tests;

impl Fight {
    pub(in crate::nightfall) fn joint_open(&self, i: usize) -> bool {
        if !self.active(i) || !self.started || self.ended() || self.supply.pin[i] > 0. {
            return false;
        }
        let a = &self.hunt.actors[i];
        let id = self.hunt.id[i];
        let age = self.sent[i];
        let winding = self.timers[i] <= 0.60 && (a.seen || a.locked);
        let fired = a.rounds != 0;
        match id {
            1 => fired && (STEP_IN..1.12).contains(&age),
            2 => a.locked || fired && age < 0.85,
            3 => fired && (0.072..1.15).contains(&age),
            4 => winding || fired && age < 0.54,
            5 => winding || matches!(a.report, Some(Report::Bolt(_))) && age < 0.80,
            6 => fired && (0.30..1.16).contains(&age),
            7 => {
                fired
                    && !a.hit
                    && a.ash.iter().enumerate().any(|(j, cell)| {
                        let t = age - ASH_STAGGER * j as f32;
                        cell.is_some() && (0.0..1.55).contains(&t)
                    })
            }
            8 => winding || a.salvo > 0,
            9 => a.locked && a.ray.is_some() && self.timers[i] <= BEAM_LOCK,
            10 => fired && (0.10..1.46).contains(&age),
            11 => a.ray.is_some() && (a.locked || fired && age < 0.33),
            12 => a.drop.is_some() && (winding || fired && age < 0.77),
            13 => self.live_cable(i).is_some(),
            14 => self.shutters(i) || fired && age < 0.84,
            15 => a.stolen,
            16 => a.locked || a.salvo > 0 || fired && age < 1.24,
            _ => false,
        }
    }

    pub(in crate::nightfall) fn live_cable(&self, i: usize) -> Option<[Vec3; 2]> {
        let a = &self.hunt.actors[i];
        if self.hunt.id[i] == 13 && a.link.is_some_and(|j| self.active(j)) {
            a.ray
        } else {
            None
        }
    }

    pub(in crate::nightfall) fn throw_clutch(&mut self, i: usize) {
        let id = self.hunt.id[i];
        let a = &mut self.hunt.actors[i];
        // Never recall free-flying bolts. Interrupt only the equipment
        // still connected to this body, including a queued second note.
        a.locked = false;
        a.dash_origin = None;
        a.hit = true;
        a.ray = None;
        a.next = 0;
        match id {
            1 | 2 | 4 | 6 => {
                a.lead = Vec2::ZERO;
                a.recoil = Some(-a.aim.xy().normalize_or_zero() * 24.);
            }
            7 => a.ash.fill(None),
            8 | 16 => a.salvo = 0,
            11 => a.tug = 0.,
            12 => a.drop = None,
            13 => {
                a.link = None;
                a.elapsed = 0.;
                a.rest = 2.4;
            }
            15 => a.stolen = false,
            _ => {}
        }
        self.sent[i] = 10.;
        self.timers[i] = self.timers[i].max(1.05);
        self.supply.pin[i] = self.supply.pin[i].max(match id {
            2 | 6 | 11 => 0.83,
            9 | 14 | 16 => 1.05,
            _ => 0.62,
        });
    }
}

impl Agent {
    pub(in crate::nightfall) fn rated(&self) -> u8 {
        self.full
    }
}
