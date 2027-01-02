//! Sight authorizes weapons. Sound only steers a search, even for the mortar.
use super::*;
mod alert;
pub(super) use alert::relay;

const RECALL: f32 = 3.15;
const STICK: f32 = 0.30;

#[derive(Clone, Copy)]
pub(super) struct Echo {
    at: Vec3,
    left: f32,
    hold: f32,
    strength: f32,
    ally: bool,
}

impl Agent {
    pub(super) fn perceive(
        &mut self,
        f: &Fight,
        map: &Map,
        i: usize,
        eye: Vec3,
        shot: bool,
    ) -> Option<Vec3> {
        let q = f.centers[i];
        let to = eye.xy() - q.xy();
        let d = to.length();
        let id = f.hunt.id[i];
        // The large mount can watch the player while its tracks turn away.
        let yaw = if id == 16 { self.turret } else { f.facing[i] };
        let looking = d < 5.5 || Vec2::from_angle(yaw).dot(to.normalize_or_zero()) > -0.15;
        let limit = match id {
            9 => 94.,
            2 | 4 | 15 => 58.,
            _ => 76.,
        };
        // One footfall every few units. A stationary or paused player has no
        // periodic location signal. No sample-and-hold of hidden coordinates.
        let walking = f.run > 0.24 && f.dash_age >= BURST;
        self.footfalls = if walking {
            self.footfalls + DT * f.run
        } else {
            0.
        };
        let step = self.footfalls >= 0.22;
        if step {
            self.footfalls -= 0.22;
        }
        let sound = shot || step;
        let clear =
            (looking && d <= limit || sound && d <= 70.) && trace::surface(map, q, eye).is_none();
        self.seen = clear && looking && d <= limit;
        self.sight_ticks = if self.seen && f.started && f.supply.pin[i] <= 0. {
            self.sight_ticks.saturating_add(1)
        } else {
            0
        };
        if self.seen {
            self.last = eye;
            self.memory = RECALL;
            self.echo = None;
            return Some(eye);
        }
        let recalled = self.memory > 0.;
        self.memory = (self.memory - DT).max(0.);
        if let Some(e) = &mut self.echo {
            e.left -= DT;
            e.hold = (e.hold - DT).max(0.);
            e.strength *= 0.995;
            if e.left <= 0. {
                self.echo = None;
                self.next = 0;
            }
        }
        if recalled && self.memory == 0. {
            self.next = 0;
        }
        let range = if shot {
            70.
        } else if id == 12 {
            36.
        } else {
            23.
        };
        let reach = range * if clear { 1. } else { 0.74 };
        if sound && d < reach {
            // Four distance bands. The grid widens with distance. Nearby
            // shots beat stale footsteps. Rapid bursts cannot steer every tick.
            let band = (d / reach * 4.).floor();
            let strength = (1. - band * 0.19) * if shot { 1.5 } else { 1. };
            let accept = self.echo.is_none_or(|e| {
                (e.hold <= 0. && strength >= e.strength) || (shot && strength >= e.strength + 0.65)
            });
            let size = (if shot { 4.5 } else { 6. }) + band * 1.75;
            let cell = ((eye.xy() / size).floor() + Vec2::splat(0.5)) * size;
            if accept && let Some(at) = f.hunt.paths.as_ref().and_then(|p| p.listen_at(cell)) {
                let ground = trace::ground(map, at);
                let next = at.extend(ground + crate::EYE_OFFSET);
                if self.echo.is_none_or(|e| e.at != next) {
                    self.next = 0;
                }
                self.echo = Some(Echo {
                    at: next,
                    left: 0.75 + 1.05 * strength,
                    hold: STICK,
                    strength,
                    ally: false,
                });
            }
        }
        // A report may steer a search. It cannot change the remembered sightline,
        // lock a shot, or let a second machine pass the report on.
        // Compare once, at reception. An inferior report must not erase a
        // route or occupy the hold window while a better fix is in use.
        if let Some(call) = f.hunt.calls[i]
            && self.memory <= RECALL - STICK
            && call.strength > self.memory / RECALL
            && self
                .echo
                .is_none_or(|old| old.hold <= 0. && call.strength > old.strength + 0.12)
        {
            self.echo = Some(call);
            self.next = 0;
        }
        // Keep the visual fix separate for aiming. A new search can outlive
        // the most recent sound, then the agent resumes its home route.
        if self.memory > RECALL - STICK {
            return Some(self.last);
        }
        self.echo
            .map(|e| e.at)
            .or_else(|| (self.memory > 0.).then_some(self.last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn alone(id: u8, map: &str) -> (Map, Fight) {
        let (m, mut f) = episode::level(map, 0.).unwrap();
        f.set_hunt(&m, id + 1);
        f.hp[1..].fill(0);
        f.started = true;
        f.timers = [5.; MAX_FOES];
        f.dash_age = 10.;
        (m, f)
    }
    #[test]
    fn a_noisy_target_in_cover_leaves_a_search_area_but_no_mortar_fix() {
        let (map, mut f) = alone(12, "nf_gallery");
        let p = Vec3::new(97., 34., crate::EYE_OFFSET);
        assert!(trace::surface(&map, f.centers[0], p).is_some());
        f.facing[0] = (p - f.centers[0]).xy().to_angle();
        f.timers[0] = 0.60 + DT;
        let mut a = f.hunt.actors[0];
        assert_eq!(a.perceive(&f, &map, 0, p, false), None);
        let guess = a.perceive(&f, &map, 0, p, true).expect("gunshot");
        assert_ne!(guess.xy(), p.xy());
        assert_eq!(a.last, Vec3::ZERO);
        assert_eq!(a.memory, 0.);
        for k in 0..24 {
            let at = p - Vec3::X * (k as f32 * 0.03);
            assert_eq!(a.perceive(&f, &map, 0, at, true), Some(guess));
            assert!(!a.seen);
        }
        f.hunt.actors[0] = a;
        for _ in 0..140 {
            f.hunt_attack(0, &map, p, Vec2::Y);
        }
        assert_eq!(f.hunt.actors[0].rounds, 0);
        assert!(f.hunt.actors[0].drop.is_none());
        for _ in 0..360 {
            a.perceive(&f, &map, 0, p, false);
        }
        assert!(a.echo.is_none() && !a.seen);
        assert_eq!(a.perceive(&f, &map, 0, p, false), None);
    }
    #[test]
    fn a_hidden_turn_does_not_change_visual_memory_even_after_another_shot() {
        let (m, mut f) = alone(12, "nf_gallery");
        let visual = Vec3::new(109., 45., crate::EYE_OFFSET);
        f.facing[0] = (visual - f.centers[0]).xy().to_angle();
        let hidden = Vec3::new(97., 34., crate::EYE_OFFSET);
        let mut a = f.hunt.actors[0];
        assert_eq!(a.perceive(&f, &m, 0, visual, false), Some(visual));
        assert!(a.seen);
        for k in 1..=85 {
            let sample = a.perceive(&f, &m, 0, hidden, k == 1);
            assert_eq!(a.last, visual);
            assert!(a.memory > 0. && !a.seen);
            if k < 34 {
                assert_eq!(sample, Some(visual));
            }
            if k > 40 {
                assert!(sample.is_some() && sample != Some(visual) && sample != Some(hidden));
            }
        }
        for _ in 0..420 {
            a.perceive(&f, &m, 0, hidden, false);
        }
        assert_eq!(a.memory, 0.);
        assert!(a.echo.is_none());
    }
    #[test]
    fn footsteps_are_discrete_and_weaker_than_gunfire() {
        let (m, mut f) = alone(12, "nightfall");
        let p = SPAWN.extend(crate::EYE_OFFSET);
        f.centers[0] = p + Vec3::X * 12.;
        f.facing[0] = 0.;
        let mut a = f.hunt.actors[0];
        for _ in 0..120 {
            assert_eq!(a.perceive(&f, &m, 0, p, false), None);
        }
        f.run = 1.;
        for _ in 0..25 {
            assert_eq!(a.perceive(&f, &m, 0, p, false), None);
        }
        a.perceive(&f, &m, 0, p, false);
        a.perceive(&f, &m, 0, p, false);
        let step = a.echo.unwrap();
        assert_ne!(step.at, p);
        let shot = a.perceive(&f, &m, 0, p, true).unwrap();
        assert_ne!(shot, p);
        assert!(a.echo.unwrap().strength > step.strength);
        assert!(!a.seen && a.memory == 0.);
        f.run = 0.;
        f.facing[0] = std::f32::consts::PI;
        assert_eq!(a.perceive(&f, &m, 0, p, false), Some(p));
        assert!(a.echo.is_none() && a.seen);
    }
    #[test]
    fn sound_falls_off_and_does_not_trigger_a_backward_shot() {
        let (m, mut f) = alone(5, "nightfall");
        let p = SPAWN.extend(crate::EYE_OFFSET);
        f.facing[0] = 0.;
        f.centers[0] = p + Vec3::X * 12.;
        let mut a = f.hunt.actors[0];
        assert!(a.perceive(&f, &m, 0, p, true).is_some());
        assert!(!a.seen);
        let close = a.echo.unwrap().strength;
        f.hunt.actors[0] = a;
        f.timers[0] = 0.60 + DT;
        for _ in 0..90 {
            f.hunt_attack(0, &m, p, Vec2::X);
        }
        assert_eq!(f.hunt.actors[0].rounds, 0);
        f.centers[0] = p + Vec3::X * 42.;
        let mut b = Agent::default();
        assert!(b.perceive(&f, &m, 0, p, true).is_some());
        assert!(b.echo.unwrap().strength < close);
        f.centers[0] = p + Vec3::X * 71.;
        assert!(Agent::default().perceive(&f, &m, 0, p, true).is_none());
    }
    #[test]
    fn the_turret_can_see_while_the_treads_face_away() {
        let (m, mut f) = alone(16, "nightfall");
        let p = SPAWN.extend(crate::EYE_OFFSET);
        f.centers[0] = p + Vec3::X * 12.;
        f.facing[0] = 0.;
        let mut a = f.hunt.actors[0];
        a.turret = std::f32::consts::PI;
        assert_eq!(a.perceive(&f, &m, 0, p, false), Some(p));
        assert!(a.seen);
        a.turret = 0.;
        f.facing[0] = std::f32::consts::PI;
        assert_eq!(a.perceive(&f, &m, 0, p, false), Some(p));
        assert!(!a.seen);
    }
}
