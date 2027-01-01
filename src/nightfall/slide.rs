//! Hold the current dash binding through the landing to carry speed.
//! The extra stride uses the same swept movement as ordinary footwork.
use super::*;

const TICKS: u8 = 36;
const RISE: f32 = 6.;

#[derive(Clone, Copy, Default)]
pub(super) struct Slide {
    held: bool,
    linked: bool,
    ticks: u8,
    pub(super) weight: f32,
    pub(super) bank: f32,
    pub(super) carry: f32,
}
impl Slide {
    pub(super) fn grip(&mut self, held: bool) {
        self.held = held;
        if !held {
            self.linked = false;
            self.weight = 0.;
        }
    }

    pub(super) fn caught(&self) -> bool {
        self.ticks == 1 && self.weight > 0.
    }

    pub(super) fn launch(&mut self) {
        self.linked = self.held;
        self.ticks = 0;
        self.weight = 0.;
    }

    // Integrate lean on the same clock as the feet. The short lunge follows
    // the launch direction. The longer catch follows the player's steering.
    pub(super) fn settle(&mut self, age: f32, launch: Vec2, front: Vec2, motion: Vec2) {
        let thrust = ease(age / 0.051) * tail((age - 0.078).max(0.), 0.15);
        let lateral = (launch * (0.044 * thrust) + motion * (0.055 * self.weight))
            .dot(front.perp())
            .clamp(-0.059, 0.059);
        self.bank += 0.24 * (lateral - self.bank);
        self.carry += 0.29 * (self.weight - self.carry);
        if self.bank.abs() < 0.00005 {
            self.bank = 0.;
        }
        if self.carry < 0.0001 {
            self.carry = 0.;
        }
    }

    pub(super) fn stride(&mut self, age: f32, forward: Vec2, movement: Vec2) -> f32 {
        if !self.linked || age < BURST {
            return RUN_SPEED;
        }
        // Take a corner, or release either input to brake. A reversal never
        // launches a second slide. Only another paid dash can arm it again.
        if self.ticks >= TICKS || movement == Vec2::ZERO || movement.dot(forward) < -0.001 {
            self.grip(false);
            return RUN_SPEED;
        }
        // Six ticks to catch the rail, thirty to slow down. Sampling at
        // tick centres integrates to 18 extra normal strides (4.5 units).
        let t = f32::from(self.ticks) + 0.5;
        self.ticks += 1;
        self.weight = ease(t / RISE) * tail((t - RISE).max(0.), f32::from(TICKS) - RISE);
        RUN_SPEED * (1. + self.weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ride() -> Control {
        Control {
            front: Vec2::X,
            motion: Vec2::X,
            eye: 1.6,
            ..default()
        }
    }

    #[test]
    fn held_dash_has_one_steerable_landing_at_every_display_rate() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for hz in [30u32, 60, 120, 144, 165, 240] {
            for held in [false, true] {
                let mut f = Fight {
                    jump: true,
                    ..default()
                };
                f.slide.grip(held);
                let mut p = SPAWN + Vec2::Y * 5.;
                for _ in 0..hz {
                    f.advance(1. / f64::from(hz), &map, &mut p, ride());
                }
                let extra = if held { 4.5 } else { 0. };
                assert!(
                    (p.x - SPAWN.x - RUN_SPEED - DASH_RANGE - extra).abs() < 0.0005,
                    "{hz} {held} {p}"
                );
                assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dash).count(), 1);
                assert_eq!(
                    f.cues.iter().filter(|&&c| c == Cue::Glide).count(),
                    usize::from(held)
                );
                assert_eq!(f.dash, 0.);
                assert_eq!(f.slide.weight, 0.);
            }
        }
    }
    #[test]
    fn lean_mirrors_turns_settles_after_braking_and_cannot_build_up() {
        let mut left = Slide::default();
        let mut right = Slide::default();
        for tick in 0..96 {
            let age = tick as f32 * DT;
            left.weight = if (16..31).contains(&tick) { 1. } else { 0. };
            right.weight = left.weight;
            left.settle(age, Vec2::Y, Vec2::X, Vec2::Y);
            right.settle(age, -Vec2::Y, Vec2::X, -Vec2::Y);
            assert_eq!(left.bank, -right.bank);
            assert!((0.0..0.06).contains(&left.bank));
            if tick == 10 {
                assert!(left.bank > 0.03);
            }
            if tick == 30 {
                assert!(left.bank > 0.055);
            }
            if tick == 31 {
                assert!(left.bank > 0.035 && left.carry > 0.65);
            }
        }
        assert_eq!((left.bank, left.carry), (0., 0.));
        for tick in 0..64 {
            left.settle(tick as f32 * DT, Vec2::X, Vec2::X, Vec2::X);
            assert_eq!(left.bank, 0.);
        }
    }

    #[test]
    fn release_stop_and_reversal_cut_the_glide_without_spending_another_dash() {
        let mut slide = Slide::default();
        slide.grip(true);
        slide.launch();
        for _ in 0..6 {
            assert!(slide.stride(BURST, Vec2::X, Vec2::Y) > RUN_SPEED);
        }
        assert!(slide.weight > 0.95);
        for motion in [Vec2::ZERO, Vec2::NEG_X] {
            let mut s = slide;
            assert_eq!(s.stride(BURST, Vec2::X, motion), RUN_SPEED);
            s.grip(true);
            assert_eq!(s.stride(BURST, Vec2::X, Vec2::X), RUN_SPEED);
        }
        slide.grip(false);
        slide.grip(true);
        assert_eq!(slide.stride(BURST, Vec2::X, Vec2::X), RUN_SPEED);
        slide.launch();
        assert!(slide.stride(BURST, Vec2::X, Vec2::X) > RUN_SPEED);
    }
    #[test]
    fn a_slide_cannot_push_through_a_wall_or_store_speed_against_it() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        let mut p = SPAWN;
        let mut c = ride();
        c.motion = Vec2::NEG_Y;
        for _ in 0..300 {
            f.tick(&map, &mut p, c);
        }
        let limit = p;
        f.slide.grip(true);
        f.jump = true;
        for _ in 0..23 {
            f.tick(&map, &mut p, c);
        }
        assert_eq!(p, limit);
        assert!(!f.cues.contains(&Cue::Glide));
        assert_eq!(f.slide.weight, 0.);
        f.tick(&map, &mut p, ride());
        assert!((p.distance(limit) - DT * RUN_SPEED).abs() < 0.0001);
    }
}
