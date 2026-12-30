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
}
impl Slide {
    pub(super) fn grip(&mut self, held: bool) {
        self.held = held;
        if !held {
            self.linked = false;
            self.weight = 0.;
        }
    }

    pub(super) fn launch(&mut self) {
        self.linked = self.held;
        self.ticks = 0;
        self.weight = 0.;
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
                let mut p = SPAWN;
                for _ in 0..hz {
                    f.advance(1. / f64::from(hz), &map, &mut p, ride());
                }
                let extra = if held { 4.5 } else { 0. };
                assert!(
                    (p.x - SPAWN.x - RUN_SPEED - DASH_RANGE - extra).abs() < 0.0005,
                    "{hz} {held} {p}"
                );
                assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dash).count(), 1);
                assert_eq!(f.dash, 0.);
                assert_eq!(f.slide.weight, 0.);
            }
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
        assert_eq!(f.slide.weight, 0.);
        f.tick(&map, &mut p, ride());
        assert!((p.distance(limit) - DT * RUN_SPEED).abs() < 0.0001);
    }
}
