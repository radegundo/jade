//! A short, directional catch. All timing lives in the 120 Hz simulation.
//! A tap survives render frames with no simulation step, never a focus change.
use super::*;

pub(super) const REACH: f32 = 4.5;
pub(super) const OPEN: u8 = 18;
pub(super) const RECOVER: u8 = 84;
const FOLLOW_THROUGH: u8 = 32;

#[derive(Default)]
pub(super) struct Guard {
    queued: bool,
    require_release: bool,
    pub(super) open: u8,
    pub(super) cooldown: u8,
    pub(super) caught: u32,
}
impl Guard {
    pub(super) fn input(&mut self, edge: bool, held: bool) {
        if self.require_release {
            self.require_release = held;
        } else {
            self.queued |= edge;
        }
    }

    pub(super) fn interrupt(&mut self) {
        self.queued = false;
        self.require_release = true;
    }

    fn step(&mut self) {
        self.cooldown = self.cooldown.saturating_sub(1);
        self.open = self.open.saturating_sub(1);
        if std::mem::take(&mut self.queued) && self.cooldown == 0 {
            self.open = OPEN;
            self.cooldown = RECOVER;
        }
    }
}

impl Fight {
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

    pub(super) fn counter(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        self.guard.step();
        if self.guard.open == 0 {
            return;
        }
        let Some(i) = self.incoming(map, eye, aim) else {
            return;
        };
        let bolt = self.shots.remove(i);
        self.guard.caught = self.guard.caught.saturating_add(1);
        self.guard.open = 0;
        self.guard.cooldown = FOLLOW_THROUGH;
        self.dash = 0.;
        self.fx.burst(bolt.pos, self.guard.caught, fx::Kind::Hit);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn trial() -> (Map, Fight) {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let (m, mut f) =
            episode::level("nightfall", a.world().resource::<AssetServer>(), 0.).unwrap();
        f.started = true;
        f.timers = [100.; 3];
        (m, f)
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
