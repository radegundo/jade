//! A separate timetable on the Boiler Floor. It uses real bolts, return
//! traces and attack clocks. Practice never owns the campaign checkpoint.
use super::*;

pub(super) const ROW: usize = episode::CHAPTERS.len();
pub(super) const YARD: usize = ROW + 1;
pub(super) const HIGH: usize = YARD + 1;
pub(super) const SIDING: &str = "nf_siding";

pub(super) fn level(row: usize) -> &'static str {
    match row {
        ROW => episode::CHAPTERS[0],
        YARD => SIDING,
        i if i >= HIGH => highline::NAMES[i - HIGH],
        _ => episode::CHAPTERS[row],
    }
}

impl Fight {
    /// Only the safe lesson may pace an incoming bolt. On slow displays the
    /// previous frame can otherwise be in the queue when contact is resolved.
    /// No time debt carries over into the next lane or a real fight.
    pub(super) fn pad_step(&mut self, dt: f64) -> f64 {
        const STEP: f64 = 1. / 24.;
        if !self.drill || self.shots.is_empty() {
            self.pad_paced = false;
            return dt;
        }
        self.pad_paced |= dt > STEP + 1e-6;
        dt.min(STEP)
    }

    pub(super) fn set_drill(&mut self, enabled: bool) {
        self.drill = enabled;
        self.ready_blade();
        if enabled {
            // Each sentry waits its turn. Give a first-time visitor time
            // to read the pad, then a short breath between lanes.
            self.started = true;
            self.timers = trio([1.65, 1.15, 1.15]);
        }
    }

    pub(super) fn retry(&mut self, map: &Map, support: settings::Support) {
        let prior_help = self.route.prior_help;
        let drill = self.drill;
        let limited = self.supply.limited;
        let mode = self.hunt.mode;
        let run = self.route.run.take();
        let sheet = run
            .as_ref()
            .map_or_else(|| self.route.sheet.clone(), |r| (*r.original).clone());
        *self = Self::load_sheet(sheet, map, self.route.prior);
        self.supply.limited = limited;
        self.route.prior_help = prior_help;
        self.route.support = support;
        self.set_drill(drill);
        if let Some(r) = run {
            self.board_line(map, r.practice);
        } else {
            self.set_hunt(map, mode);
        }
        self.guard.interrupt();
    }

    pub(super) fn practice_row(&self) -> Option<usize> {
        if self.drill {
            Some(ROW)
        } else if self.route.sheet.map == SIDING {
            Some(YARD)
        } else if let Some(i) = highline::NAMES
            .iter()
            .position(|&n| n == self.route.sheet.map)
        {
            Some(HIGH + i)
        } else {
            self.route.sheet.ordinal()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new_drill() -> (Map, Fight) {
        let (m, mut f) = episode::level(episode::CHAPTERS[0], 0.).unwrap();
        f.set_drill(true);
        (m, f)
    }
    fn control(f: &Fight) -> Control {
        let i = (0..3).find(|&i| f.active(i)).unwrap_or(0);
        Control {
            front: (f.centers[i].xy() - SPAWN).normalize(),
            eye: 1.6,
            motion: Vec2::Y,
            hold: true,
            ..default()
        }
    }
    #[test]
    fn a_late_pad_press_never_coaches_a_longer_wait() {
        for delay in [1, 2, 6, 12, 24, 45, 54] {
            let (m, mut f) = new_drill();
            let mut p = SPAWN;
            for _ in 0..400 {
                f.tick(&m, &mut p, control(&f));
                if f.taken == 1 {
                    break;
                }
            }
            assert_eq!(f.taken, 1);
            for _ in 1..delay {
                f.tick(&m, &mut p, control(&f));
            }
            f.guard.input(true, true);
            f.tick(&m, &mut p, control(&f));
            assert_eq!((f.guard.caught, f.guard.attempts), (0, 1));
            assert!(f.guard.late_on_pad(), "miss + {delay} ticks");
            for _ in 0..52 {
                f.tick(&m, &mut p, control(&f));
                assert!(f.guard.late_on_pad());
            }
            for _ in 0..34 {
                f.tick(&m, &mut p, control(&f));
            }
            assert!(!f.guard.late_on_pad());
            f.guard.input(true, true);
            f.tick(&m, &mut p, control(&f));
            assert!(!f.guard.late_on_pad(), "press for next lane");
            f.retry(&m, default());
            assert!(!f.guard.late_on_pad());
        }
    }

    #[test]
    fn wrong_time_advice_clears_on_pause_and_valid_inputs_still_score() {
        let (m, mut f) = new_drill();
        let mut p = SPAWN;
        f.guard.input(true, true);
        for _ in 0..48 {
            f.tick(&m, &mut p, control(&f));
        }
        assert!(f.guard.cooldown > 0 && !f.guard.late_on_pad());
        for _ in 0..360 {
            f.tick(&m, &mut p, control(&f));
            if f.taken > 0 {
                break;
            }
        }
        f.guard.input(true, true);
        f.tick(&m, &mut p, control(&f));
        assert!(f.guard.late_on_pad());
        f.guard.interrupt();
        assert!(!f.guard.late_on_pad());
        f.guard.input(false, false);
        for _ in 0..500 {
            let press = f.guard.signal == counter::Signal::Now;
            f.guard.input(press, press);
            f.tick(&m, &mut p, control(&f));
            if f.guard.caught == 1 {
                break;
            }
        }
        assert_eq!(f.guard.caught, 1);
        assert!(!f.guard.late_on_pad());
    }

    #[test]
    fn first_pad_signal_has_time_for_a_deliberate_press() {
        let (map, base) = new_drill();
        for hz in [5u32, 8, 12, 15, 20, 30, 60, 90, 120, 144, 240] {
            for delay in [0u32, 50, 100, 150, 200, 250, 300, 350] {
                let mut f = Fight::load_sheet(base.route.sheet.clone(), &map, 0.);
                f.set_drill(true);
                let mut p = SPAWN;
                let mut first = None;
                let mut press = None;
                let mut contact = None;
                for frame in 0..(hz * 4) {
                    if f.guard.signal == counter::Signal::Now && first.is_none() {
                        first = Some(frame);
                    }
                    let edge =
                        press.is_none() && first.is_some_and(|t| (frame - t) * 1000 >= hz * delay);
                    if edge {
                        press = Some(frame);
                    }
                    f.guard.input(edge, edge);
                    f.advance(1. / f64::from(hz), &map, &mut p, control(&f));
                    if f.taken > 0 && contact.is_none() {
                        contact = Some(frame);
                    }
                    if f.guard.attempts > 0 && (f.guard.caught > 0 || f.taken > 0) {
                        break;
                    }
                }
                let cue = first.expect("the first pad shot is signalled");
                let tap = press.unwrap();
                assert_eq!(f.guard.attempts, 1);
                let hit = f.guard.caught == 1;
                if delay <= 200 {
                    assert!(hit, "expected a return at {hz} Hz, delay {delay} ms");
                }
                if contact.is_some_and(|t| t < tap) {
                    assert!(f.guard.late_on_pad());
                }
                eprintln!(
                    "PAD {hz} {delay} {cue} {tap} {} {} {}",
                    u8::from(hit),
                    contact.unwrap_or_default(),
                    u8::from(f.guard.late_on_pad())
                );
            }
        }
    }

    #[test]
    fn slow_pad_allows_two_queued_frames_before_a_deliberate_press() {
        for hz in [4u32, 5, 6, 8, 10, 12, 15, 20, 24, 30, 60, 120] {
            let (m, mut f) = new_drill();
            let mut p = SPAWN;
            let mut cue = None;
            let mut slowed = false;
            let mut sent = false;
            for frame in 0..(hz * 12) {
                if f.guard.signal == counter::Signal::Now {
                    cue.get_or_insert(frame);
                }
                // Visible after two frame intervals, then 150 ms to respond.
                let edge = !sent
                    && cue.is_some_and(|start| frame >= start + 2 + (hz * 150).div_ceil(1000));
                sent |= edge;
                f.guard.input(edge, edge);
                f.advance(1. / f64::from(hz), &m, &mut p, control(&f));
                slowed |= f.pad_paced;
                if f.guard.hits > 0 {
                    break;
                }
            }
            assert!(sent);
            assert_eq!(f.guard.attempts, 1);
            assert_eq!(f.guard.hits, 1, "{hz} Hz, cue {cue:?}");
            assert_eq!(f.taken, 0);
            assert_eq!(slowed, hz < 24);
            assert!(!f.pad_paced);
        }
    }

    #[test]
    fn slow_rendering_never_extends_a_bolt_in_a_real_fight() {
        let (map, mut f) = new_drill();
        let mut p = SPAWN;
        assert_eq!(f.pad_step(0.25), 0.25);
        while f.shots.is_empty() && f.age < 3. {
            f.tick(&map, &mut p, control(&f));
        }
        assert!(!f.shots.is_empty());
        assert_eq!(f.pad_step(0.25), 1. / 24.);
        f.set_drill(false);
        for hz in [4, 5, 10, 20, 30, 60, 120, 144, 240] {
            let dt = 1. / f64::from(hz);
            assert_eq!(f.pad_step(dt), dt);
            assert!(!f.pad_paced);
        }
    }

    #[test]
    fn safety_pad_cannot_be_shot_through_or_kill_the_learner() {
        let (map, mut f) = new_drill();
        let mut p = SPAWN;
        // Six free impacts exceed a regular hull, even on the longer return clock.
        for _ in 0..(120 * 20) {
            f.jump = true;
            f.trigger = true;
            f.tick(&map, &mut p, control(&f));
        }
        assert_eq!(p, SPAWN);
        assert!(f.taken >= 6);
        assert_eq!(
            (f.hp, f.hull, f.serial, f.guard.attempts),
            (trio([3; 3]), 100, 0, 0)
        );
        assert_eq!(f.stage(), Stage::Fighting);
        assert_eq!(f.left(), 1);
    }
    #[test]
    fn three_lanes_accept_timed_edges_and_both_retry_paths_start_clean() {
        let (map, mut f) = new_drill();
        let mut p = SPAWN;
        f.guard.input(true, true);
        // Sample the first bolt in flight, 350 ms after the pad launches.
        for _ in 0..240 {
            f.tick(&map, &mut p, control(&f));
        }
        assert_eq!((f.guard.attempts, f.guard.caught), (1, 0));
        assert_eq!(f.shots.len(), 1);
        f.retry(&map, default());
        let again = |f: &Fight| {
            assert_eq!(f.practice_row(), Some(ROW));
            assert_eq!(f.guard.attempts, 0);
            assert!(f.shots.is_empty() && f.guard.darts.is_empty() && f.guard.contact.is_none());
            assert_eq!(
                (f.hp, f.age, f.elapsed, f.guard.cooldown),
                (trio([3; 3]), 0., 0., 0)
            );
            assert_eq!(f.timers, trio([1.65, 1.15, 1.15]));
        };
        again(&f);
        f.guard.input(false, false);
        for tick in 0..2000 {
            let press = tick == 6 || f.guard.signal == counter::Signal::Now;
            f.guard.input(press, press);
            f.tick(&map, &mut p, control(&f));
            if f.ended() {
                break;
            }
        }
        assert_eq!(f.stage(), Stage::Cleared);
        assert_eq!(
            (f.guard.attempts, f.guard.caught, f.guard.hits, f.taken),
            (4, 3, 3, 0)
        );
        f.retry(&map, default());
        again(&f);
        f.guard.input(true, true);
        f.tick(&map, &mut p, control(&f));
        assert_eq!(f.guard.attempts, 0);
        f.guard.input(false, false);
        f.guard.input(true, true);
        f.tick(&map, &mut p, control(&f));
        assert_eq!(f.guard.attempts, 1);
    }
}
