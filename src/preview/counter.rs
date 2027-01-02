//! A short, directional catch. All timing lives in the 120 Hz simulation.
//! A tap survives render frames with no simulation step, never a focus change.
use super::*;

pub(super) const SPEED: f32 = 42.;
const DRILL_SPEED: f32 = 33.;
pub(super) const REACH: f32 = 6.35;
pub(super) const OPEN: u8 = 18;
pub(super) const RECOVER: u8 = 84;
pub(super) const FOLLOW_THROUGH: u8 = 32;
// Remember a fresh tap during just the final 50 ms of recovery. The blade
// still rises on the first legal tick and holding never repeats the action.
const BUFFER: u8 = 6;
const RETURN_STEP: f32 = 82. * DT;
pub(super) const RANGE: f32 = 96.;
// Leave time for the 39-tick draw and a deliberate shot. Only a
// reflected round takes this arc. Incoming attacks keep full velocity.
pub(super) const ARC: f32 = 12.8;
pub(super) const ARC_STEP: f32 = 19.2 * DT;
// At most seven darts can be airborne at once, even with frame-perfect input.
pub(super) const RETURNS: usize = 8;

// A reflected beam crosses the same rigid line but retains its immediate
// snap. A physical bolt has a short hand-off window for Last Stop.
#[derive(Clone, Copy)]
pub(super) struct Dart {
    pub start: Vec3,
    pub pos: Vec3,
    pub dir: Vec3,
    pub beam: bool,
}

/// Sight brackets are advisory. A strafe can still take the bolt off course.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Signal {
    #[default]
    Quiet,
    Track,
    Now,
}

#[derive(Default)]
pub(super) struct Guard {
    queued: bool,
    pad_impact: Option<f32>,
    require_release: bool,
    pub(super) open: u8,
    pub(super) cooldown: u8,
    pub(super) attempts: u32,
    pub(super) signal: Signal,
    pub(super) caught: u32,
    pub(super) hits: u32,
    pub(super) darts: Vec<Dart>,
    pub(super) raised_at: Option<f32>,
    pub(super) contact: Option<(f32, Bolt)>,
}
impl Guard {
    pub(super) fn pad_hit(&mut self, age: f32) {
        self.pad_impact = Some(age);
    }

    pub(super) fn late_on_pad(&self) -> bool {
        // The pad waits well over a second before the next bolt. Attribute a
        // press just after impact to this lane, never to the next telegraph.
        self.cooldown > 0
            && self
                .pad_impact
                .zip(self.raised_at)
                .is_some_and(|(hit, tap)| {
                    tap > hit && tap - hit < 0.62 && self.contact.is_none_or(|(t, _)| t < tap)
                })
    }

    pub(super) fn input(&mut self, edge: bool, held: bool) {
        if self.require_release {
            self.require_release = held;
        } else {
            self.queued |= edge && self.cooldown <= BUFFER;
        }
    }

    pub(super) fn interrupt(&mut self) {
        // A paused projectile is still real on resume. A held press is
        // not permission to catch it. Preserve only the spent cooldown.
        self.queued = false;
        self.require_release = true;
        self.pad_impact = None;
        self.open = 0;
        self.signal = Signal::Quiet;
        self.raised_at = None;
        self.contact = None;
    }

    pub fn busy(&self) -> bool {
        self.queued || self.open != 0
    }

    pub fn stow(&mut self) {
        self.queued = false;
        self.raised_at = None;
        self.open = 0;
        // A returned dart and the flash from its contact outlive the draw.
    }

    fn step(&mut self) {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.open = self.open.saturating_sub(1);
        if self.cooldown == 0 && std::mem::take(&mut self.queued) {
            self.attempts = self.attempts.saturating_add(1);
            self.open = OPEN;
            self.cooldown = RECOVER;
        }
    }
}

impl Fight {
    // The practice pad keeps its own timing. The prompt and flight
    // must use the same speed, even when crossing into a live room.
    pub(super) fn bolt_speed(&self) -> f32 {
        if self.drill { DRILL_SPEED } else { SPEED }
    }

    fn incoming(&self, map: &Map, eye: Vec3, aim: Vec3) -> Option<usize> {
        self.shots
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let at = b.pos - eye;
                let d2 = at.length_squared();
                // The player must see the actual bolt, even if its owner moved.
                (d2 <= REACH * REACH
                    && at.dot(b.dir) < 0.
                    && at.dot(aim) > 0.55 * d2.sqrt()
                    && trace::surface(map, eye, b.pos).is_none())
                .then_some((i, d2))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    fn cue_range(&self, map: &Map, eye: Vec3, aim: Vec3) -> Signal {
        // Predict the next 18 ticks from here. A glancing pass that will
        // never enter the catch volume should not ask for a press.
        let mut signal = Signal::Quiet;
        for bolt in &self.shots {
            let at = bolt.pos - eye;
            let approach = -at.dot(bolt.dir);
            if approach <= 0.
                || at.length_squared() > 13. * 13.
                || at.dot(aim) <= 0.55 * at.length()
                || trace::surface(map, eye, bolt.pos).is_some()
            {
                continue;
            }
            let miss2 = (at.length_squared() - approach * approach).max(0.);
            if miss2 >= REACH * REACH {
                continue;
            }
            let travel = (approach - (REACH * REACH - miss2).sqrt()).max(0.);
            let to = bolt.pos + travel * bolt.dir;
            if (to - eye).dot(aim) <= 0.55 * to.distance(eye)
                || (travel > 0. && trace::surface(map, bolt.pos, to).is_some())
            {
                continue;
            }
            // The first catch test uses the position we just displayed.
            // The remaining tests see at most OPEN - 1 steps of travel.
            if travel <= f32::from(OPEN - 1) * self.bolt_speed() * DT {
                return Signal::Now;
            }
            signal = Signal::Track;
        }
        signal
    }

    pub(super) fn counter(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        // A gun kill resolves before the return, which resolves before a
        // hostile impact. A final strike cannot trade with a bolt in flight.
        if self.ended() {
            return;
        }
        self.advance_returns(map, eye);
        if self.ended() {
            return;
        }
        self.guard.step();
        if self.guard.open == 0 {
            return;
        }
        if self.guard.open == OPEN {
            self.guard.raised_at = Some(self.age);
            // The fast blade turn releases a live cable through its normal cooldown.
            self.sword.stop_cut();
            self.sword.motion.start(blade::Action::Brace);
            self.rack.release();
        }
        let Some(i) = self.incoming(map, eye, aim) else {
            if self.guard.open == OPEN {
                self.cues.push(Cue::Brace);
            }
            return;
        };
        let bolt = self.shots.remove(i);
        self.reflect(bolt, false);
    }

    // Shared by a caught bolt and a beam that reached the blade.
    pub(super) fn reflect(&mut self, bolt: Bolt, beam: bool) {
        self.cues.push(Cue::Return(self.guard.caught as usize));
        self.guard.pad_impact = None;
        self.guard.contact = Some((self.age, bolt));
        self.guard.caught = self.guard.caught.saturating_add(1);
        self.repair(20, bolt.pos);
        self.supply.flash(supply::Flash::Parry, 0);
        self.guard.open = 0;
        self.guard.cooldown = FOLLOW_THROUGH;
        self.sword.motion.start(blade::Action::Deflect);
        self.dash = 0.;
        self.fx.burst(bolt.pos, self.guard.caught, fx::Kind::Hit);
        // Keep the exact contact and reverse the velocity, without tracking.
        // Moving guards can dodge and other machines can take the hit.
        debug_assert!(self.guard.darts.len() < RETURNS);
        self.guard.darts.push(Dart {
            start: bolt.pos,
            pos: bolt.pos,
            dir: -bolt.dir,
            beam,
        });
    }

    fn advance_returns(&mut self, map: &Map, eye: Vec3) {
        let mut i = 0;
        while i < self.guard.darts.len() {
            let b = self.guard.darts[i];
            let distance = b.pos.distance(b.start);
            let left = RANGE - distance;
            let step = if !b.beam && !self.drill && distance < ARC {
                ARC_STEP
            } else {
                RETURN_STEP
            };
            let (at, victim, wall) = self.trace_hull(map, b.pos, b.dir, step.min(left));
            if let Some((target, _)) = victim {
                self.guard.hits = self.guard.hits.saturating_add(1);
                if let Some(slot) = self.emitter.get_mut(self.cues.len()) {
                    *slot = target as u8;
                }
                self.cues.push(Cue::ReturnHit);
                self.contact[target] = at;
                self.fx.burst(at, self.guard.caught, fx::Kind::Hit);
                let kind = if b.beam {
                    breach::Impact::Beam
                } else {
                    breach::Impact::Note
                };
                if !self.counter_hit(target, b.start, at, kind, 3, eye.distance(at)) {
                    self.blows(target, eye.distance(at), 3);
                }
            } else if wall {
                self.fx
                    .burst(at - b.dir * 0.05, self.guard.caught, fx::Kind::Miss);
            } else if left > step {
                self.guard.darts[i].pos = at;
                i += 1;
                continue;
            }
            self.guard.darts.remove(i);
        }
    }

    pub(super) fn repel(&mut self, i: usize, eye: Vec3) {
        let q = self.centers[i];
        let normal = (eye - q).normalize_or_zero();
        let contact = eye - normal * 1.35;
        self.guard.open = 0;
        self.guard.cooldown = FOLLOW_THROUGH;
        self.sword.motion.start(blade::Action::Deflect);
        self.guard.contact = Some((
            self.age,
            Bolt {
                pos: contact,
                start: q,
                dir: normal,
                passed: false,
            },
        ));
        self.cues.push(Cue::Return(self.guard.caught as usize));
        self.guard.caught = self.guard.caught.saturating_add(1);
        self.guard.hits = self.guard.hits.saturating_add(1);
        self.dash = 0.;
        self.repair(20, contact);
        self.supply.flash(supply::Flash::Parry, 0);
        let broke = self.counter_hit(i, eye, contact, breach::Impact::Parry, 2, q.distance(eye));
        self.supply.pin[i] = self.supply.pin[i].max(0.58);
        self.contact[i] = contact;
        self.fx.burst(contact, self.serial, fx::Kind::Hit);
        if !broke {
            self.blows(i, q.distance(eye), 2);
        }
    }
    pub(super) fn sight_signal(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        self.guard.signal = if self.guard.cooldown <= 1 {
            if self.hunt.mode != 0 && self.contact_warning(map, eye, aim) {
                Signal::Now
            } else {
                self.cue_range(map, eye, aim)
            }
        } else {
            Signal::Quiet
        };
    }

    pub(super) fn clear_projectiles(&mut self) {
        self.guard.signal = Signal::Quiet;
        self.shots.clear();
        self.guard.darts.clear();
        self.rack.clear();
        self.guard.open = 0;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn trial() -> (Map, Fight) {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.started = true;
        f.timers = [100.; MAX_FOES];
        (m, f)
    }
    fn dart(p: Vec3, dir: Vec3) -> Dart {
        Dart {
            start: p,
            pos: p,
            dir,
            beam: false,
        }
    }
    fn bolt(p: Vec3, dir: Vec3) -> Bolt {
        Bolt {
            pos: p,
            start: p,
            dir,
            passed: false,
        }
    }
    fn front() -> Control {
        Control {
            front: Vec2::X,
            eye: 1.6,
            ..default()
        }
    }
    #[test]
    fn the_return_flies_back_over_time_and_does_not_count_as_gun_accuracy() {
        let (m, mut f) = trial();
        let mut p = SPAWN;
        let eye = p.extend(1.6);
        f.shots.push(bolt(eye + Vec3::X * 3., Vec3::NEG_X));
        f.guard.input(true, true);
        f.tick(&m, &mut p, front());
        assert_eq!(f.hp, trio([3; 3]));
        assert_eq!(f.guard.darts[0].pos, eye + Vec3::X * 3.);
        f.tick(&m, &mut p, front());
        assert!(f.guard.darts[0].pos.x > 53.);
        f.paused = true;
        let here = f.guard.darts[0].pos;
        f.advance(0.25, &m, &mut p, front());
        assert_eq!(f.guard.darts[0].pos, here);
        f.paused = false;
        for _ in 0..60 {
            f.tick(&m, &mut p, front());
        }
        assert_eq!(f.hp, trio([3; 3]));
        assert!(f.guard.darts[0].pos.x > 62.);
        for _ in 0..40 {
            f.tick(&m, &mut p, front());
        }
        assert_eq!(f.hp, trio([0, 3, 3]));
        assert_eq!(
            (f.guard.caught, f.guard.hits, f.serial, f.landed),
            (1, 1, 0, 0)
        );
        assert!(f.guard.darts.is_empty());
    }
    #[test]
    fn deflected_rounds_stop_on_cover_and_on_the_first_live_target() {
        let (m, mut f) = trial();
        let eye = Vec3::new(52., 29., 1.);
        f.centers[0] = Vec3::new(62., 29., 1.);
        f.guard.darts.push(dart(eye, Vec3::X));
        for _ in 0..40 {
            f.advance_returns(&m, eye);
        }
        assert!(f.guard.darts.is_empty() && f.guard.hits == 0);
        let eye = SPAWN.extend(1.6);
        f.centers[0] = eye + Vec3::X * 20.;
        f.centers[1] = eye + Vec3::X * 8.;
        f.guard.darts.push(dart(eye, Vec3::X));
        for _ in 0..65 {
            f.advance_returns(&m, eye);
        }
        assert_eq!(f.hp, trio([3, 0, 3]));
        assert_eq!(f.guard.hits, 1);
    }
    #[test]
    fn final_return_clears_all_projectiles_before_incoming_damage() {
        let (m, mut f) = trial();
        let mut p = SPAWN;
        let eye = p.extend(1.6);
        f.hull = 20;
        f.hp = trio([3, 0, 0]);
        f.guard
            .darts
            .push(dart(f.centers[0] - Vec3::X * 1.7, Vec3::X));
        f.guard.darts.push(dart(eye + Vec3::X * 4., Vec3::X));
        f.shots.push(bolt(eye + Vec3::X * 1.21, Vec3::NEG_X));
        f.tick(&m, &mut p, front());
        assert_eq!(f.stage(), Stage::Cleared);
        assert!(f.guard.darts.is_empty() && f.shots.is_empty());
        assert_eq!((f.hull, f.taken), (20, 0));
        assert_eq!(f.cues.last(), Some(&Cue::Clear));
    }
    #[test]
    fn one_press_catches_only_the_closest_incoming_bolt_and_refills_dash() {
        let (m, mut f) = trial();
        f.dash = DASH;
        let p = SPAWN.extend(1.6);
        for d in [3.8, 2.1] {
            f.shots.push(bolt(p + Vec3::X * d, Vec3::NEG_X));
        }
        f.guard.input(true, true);
        let mut at = SPAWN;
        f.advance(1. / 120., &m, &mut at, front());
        assert_eq!(
            (f.guard.caught, f.guard.open, f.shots.len(), f.dash),
            (1, 0, 1, 0.)
        );
        assert!(f.shots[0].pos.x > 53.);
        f.guard.input(true, true);
        f.advance(0.20, &m, &mut at, front());
        assert_eq!((f.guard.caught, f.hull), (1, 80));
    }
    #[test]
    fn timing_belongs_to_simulation_including_frames_without_a_tick() {
        let (m, mut f) = trial();
        let mut at = SPAWN;
        f.guard.input(true, true);
        f.advance(1. / 480., &m, &mut at, front());
        assert!(f.guard.queued);
        for _ in 0..OPEN {
            f.advance(1. / 120., &m, &mut at, front());
        }
        assert_eq!(f.guard.open, 1);
        f.shots
            .push(bolt(at.extend(1.6) + Vec3::X * 1.25, Vec3::NEG_X));
        f.advance(1. / 120., &m, &mut at, front());
        assert_eq!((f.guard.open, f.guard.caught, f.hull), (0, 0, 80));
        for _ in 0..RECOVER {
            f.guard.input(false, true);
            f.advance(1. / 120., &m, &mut at, front());
        }
        assert_eq!((f.guard.open, f.guard.cooldown), (0, 0));
    }
    #[test]
    fn a_late_second_tap_waits_for_the_first_legal_tick_at_every_cadence() {
        for rate in [30u32, 60, 90, 120, 144, 240] {
            for ticks in [1u8, 2, BUFFER, BUFFER + 1, FOLLOW_THROUGH] {
                let (map, mut f) = trial();
                let mut pos = SPAWN;
                f.guard.cooldown = ticks;
                f.shots
                    .push(bolt(SPAWN.extend(1.6) + Vec3::X * 5., Vec3::NEG_X));
                for frame in 0..rate {
                    f.guard.input(frame == 0, true);
                    f.advance(1. / f64::from(rate), &map, &mut pos, front());
                    if f.combat_ticks < u32::from(ticks) {
                        assert_eq!(f.guard.attempts, 0);
                    }
                }
                let legal = u32::from(ticks <= BUFFER);
                assert_eq!((f.guard.attempts, f.guard.caught), (legal, legal));
            }
        }
    }
    #[test]
    fn a_buffered_tap_survives_button_up_but_not_an_interruption() {
        for cancel in [false, true] {
            let mut g = Guard {
                cooldown: BUFFER,
                ..default()
            };
            g.input(true, true);
            g.step();
            if cancel {
                g.interrupt();
            }
            g.input(false, false);
            for _ in 1..BUFFER {
                g.step();
            }
            assert_eq!(g.open, if cancel { 0 } else { OPEN });
            assert!(!g.queued);
        }
    }
    #[test]
    fn focus_change_discards_pending_presses_and_requires_a_fresh_edge() {
        let mut g = Guard::default();
        g.input(true, true);
        g.interrupt();
        for _ in 0..100 {
            g.input(true, true);
            g.step();
        }
        assert_eq!(g.open, 0);
        g.input(false, false);
        g.step();
        assert_eq!(g.open, 0);
        g.input(true, true);
        g.step();
        assert_eq!(g.open, OPEN);
    }
    #[test]
    fn warning_waits_for_a_catchable_lane_and_counts_only_accepted_edges() {
        let (m, mut f) = trial();
        let eye = SPAWN.extend(1.6);
        for (x, y, signal) in [
            (12.7, 0., Signal::Track),
            // A live bolt travels 5.95 units over the remaining 17 ticks.
            (12.28, 0., Signal::Now),
            (12.32, 0., Signal::Track),
            (12., 3.2, Signal::Track),
            (11., 6.5, Signal::Quiet),
            (-4., 0., Signal::Quiet),
        ] {
            f.shots = vec![bolt(eye + Vec3::new(x, y, 0.), Vec3::NEG_X)];
            assert_eq!(f.cue_range(&m, eye, Vec3::X), signal);
        }
        f.shots.clear();
        for _ in 0..RECOVER {
            f.guard.input(true, true);
            f.counter(&m, eye, Vec3::X);
        }
        assert_eq!((f.guard.attempts, f.guard.caught), (1, 0));
        f.shots.push(bolt(eye + Vec3::X * 4., Vec3::NEG_X));
        f.guard.input(true, true);
        f.counter(&m, eye, Vec3::X);
        assert_eq!((f.guard.attempts, f.guard.caught), (2, 1));
    }
    #[test]
    fn the_practice_pad_keeps_the_slower_flight_and_prompt() {
        let (m, mut f) = trial();
        let eye = SPAWN.extend(1.6);
        for (pad, velocity, signal) in [(true, 33., Signal::Track), (false, 42., Signal::Now)] {
            f.set_drill(pad);
            f.shots = vec![bolt(eye + Vec3::X * 11.5, Vec3::NEG_X)];
            assert_eq!(f.cue_range(&m, eye, Vec3::X), signal);
            assert_eq!(f.bolt_speed(), velocity);
        }
    }
    #[test]
    fn an_impact_can_only_leave_a_prompt_for_a_different_live_bolt() {
        for second in [false, true] {
            let (m, mut f) = trial();
            f.set_drill(true);
            let mut p = SPAWN;
            let eye = p.extend(crate::map::combat_eye(p, &m).unwrap());
            f.shots.push(bolt(
                eye + Vec3::X * (1.2 + 1.5 * DRILL_SPEED * DT),
                Vec3::NEG_X,
            ));
            if second {
                f.shots.push(bolt(eye + Vec3::X * 6., Vec3::NEG_X));
            }
            f.tick(&m, &mut p, front());
            assert_eq!(f.guard.signal, Signal::Now);
            f.tick(&m, &mut p, front());
            assert_eq!(f.taken, 1);
            assert_eq!(f.shots.len(), usize::from(second));
            assert_eq!(
                f.guard.signal,
                if second { Signal::Now } else { Signal::Quiet }
            );
        }
    }

    #[test]
    fn only_a_visible_inbound_bolt_in_the_facing_cone_can_be_caught() {
        let (m, mut f) = trial();
        let eye = SPAWN.extend(1.6);
        for (dir, travel) in [
            (Vec3::NEG_X, Vec3::X),
            (Vec3::Y, Vec3::NEG_Y),
            (Vec3::X, Vec3::X),
            (Vec3::Z, Vec3::NEG_Z),
        ] {
            f.shots = vec![bolt(eye + dir * 2., travel)];
            assert_eq!(f.incoming(&m, eye, Vec3::X), None);
        }
        f.shots = vec![bolt(eye + Vec3::X * (REACH + 0.01), Vec3::NEG_X)];
        assert_eq!(f.incoming(&m, eye, Vec3::X), None);
        let start = Vec3::new(52., 29., 1.);
        let wall = start.lerp(
            start + Vec3::X * 11.,
            trace::surface(&m, start, start + Vec3::X * 11.).unwrap(),
        );
        f.shots = vec![bolt(wall + Vec3::X * 0.1, Vec3::NEG_X)];
        assert_eq!(f.incoming(&m, wall - Vec3::X, Vec3::X), None);
    }
    #[test]
    fn catches_match_at_thirty_sixty_one_twenty_and_two_forty_hz() {
        for hz in [30u32, 60, 120, 240] {
            let (m, mut f) = trial();
            let mut at = SPAWN;
            f.shots
                .push(bolt(at.extend(1.6) + Vec3::X * 6., Vec3::NEG_X));
            for i in 0..hz {
                f.guard.input(i == 0, true);
                f.advance(1. / f64::from(hz), &m, &mut at, front());
            }
            assert_eq!((f.guard.caught, f.hull, f.combat_ticks), (1, 100, 120));
        }
    }
}
