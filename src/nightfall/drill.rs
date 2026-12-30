//! A separate timetable on the Boiler Floor. It uses real bolts, return
//! traces and attack clocks. Practice never owns the campaign checkpoint.
use super::*;

pub(super) const ROW: usize = episode::CHAPTERS.len();
pub(super) const YARD: usize = ROW + 1;
pub(super) const SIDING: &str = "nf_siding";

pub(super) fn level(row: usize) -> &'static str {
    match row {
        ROW => episode::CHAPTERS[0],
        YARD => SIDING,
        _ => episode::CHAPTERS[row],
    }
}

impl Fight {
    pub(super) fn set_drill(&mut self, enabled: bool) {
        self.drill = enabled;
        if enabled {
            // Each sentry waits its turn. Give a first-time visitor time
            // to read the pad, then a short breath between lanes.
            self.started = true;
            self.timers = [1.65, 1.15, 1.15];
        }
    }

    pub(super) fn retry(&mut self, map: &Map, support: settings::Support) {
        let prior_help = self.route.prior_help;
        let drill = self.drill;
        *self = Self::load_sheet(self.route.sheet.clone(), map, self.route.prior);
        self.route.prior_help = prior_help;
        self.route.support = support;
        self.set_drill(drill);
        self.guard.interrupt();
    }

    pub(super) fn practice_row(&self) -> Option<usize> {
        if self.drill {
            Some(ROW)
        } else if self.route.sheet.map == SIDING {
            Some(YARD)
        } else {
            self.route.sheet.ordinal()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new_drill() -> (Map, Fight) {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let (m, mut f) = episode::level(
            episode::CHAPTERS[0],
            a.world().resource::<AssetServer>(),
            0.,
        )
        .unwrap();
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
            ([3; 3], 100, 0, 0)
        );
        assert_eq!(f.stage(), Stage::Fighting);
        assert_eq!(f.left(), 1);
    }
    #[test]
    fn three_lanes_accept_timed_edges_and_both_retry_paths_start_clean() {
        let (map, mut f) = new_drill();
        let mut p = SPAWN;
        f.guard.input(true, true);
        for _ in 0..300 {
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
                ([3; 3], 0., 0., 0)
            );
            assert_eq!(f.timers, [1.65, 1.15, 1.15]);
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
