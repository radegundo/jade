//! Voluntary pursuit only. A committed lunge, impact, pin and impulse have
//! their own clocks. Never feed an impulse back into the walking motor.
use super::*;

pub(super) struct Gait {
    pub(super) yaw: f32,
    acceleration: f32,
    brake: f32,
}
impl Gait {
    pub(super) fn for_body(id: u8) -> Self {
        // Rates in radians/s and world units/s². Heavy mounts brake harder
        // than they start, but still need room when a player cuts across.
        let (yaw, acceleration, brake) = match id {
            2 => (7.3, 125., 166.),          // Spur
            5 | 6 | 15 => (6.6, 105., 142.), // light airframes
            3 => (2.6, 22., 36.),            // Toll
            12 => (3.15, 25., 42.),          // Pile Driver
            14 => (1.95, 21., 38.),          // Lattice
            16 => (2.25, 19., 34.),          // Turntable treads
            7 | 8 => (4.6, 47., 76.),        // heavy airframes
            _ => (5.2, 65., 96.),
        };
        Self {
            yaw,
            acceleration,
            brake,
        }
    }

    pub(super) fn approach(&self, current: Vec2, requested: Vec2) -> Vec2 {
        let delta = requested - current;
        // Bound the change of the complete vector. Diagonal acceleration
        // cannot exceed the axial limit. A reversal brakes before rebuilding.
        let amount = if delta.dot(current) < 0. {
            self.brake
        } else {
            self.acceleration
        };
        if delta.length_squared() <= (amount * DT).powi(2) {
            requested
        } else {
            current + delta.normalize() * amount * DT
        }
    }

    pub(super) fn stop_in(&self, speed: f32) -> f32 {
        speed / self.brake + DT
    }
}

// The original eye or a heavy mount follows the physical yaw of the barrel. A
// cross at point-blank range can run past it. Remember that miss in the
// wind-up instead of snapping the target back onto the player on release.
pub(super) fn barrel_mark(id: u8, pivot: Vec3, target: Vec3, yaw: f32) -> Vec3 {
    if !matches!(id, 0 | 12 | 14 | 16) {
        return target;
    }
    let lane = target.xy() - pivot.xy();
    let forward = Vec2::from_angle(yaw);
    if forward.dot(lane) >= lane.length() - 1e-5 {
        return target;
    }
    (pivot.xy() + forward * lane.length()).extend(target.z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn walking_acceleration_and_braking_are_bounded_on_both_axes() {
        for id in 0..=COUNT {
            let gait = Gait::for_body(id);
            let dir = Vec2::new(0.6, 0.8);
            let goal = dir * 6.;
            let mut v = Vec2::ZERO;
            let mut ticks = 0;
            while v != goal && ticks < 120 {
                let w = gait.approach(v, goal);
                assert!(w.distance(v) <= gait.acceleration * DT + 1e-5);
                assert!(w.length() <= goal.length() + 1e-5 && w.length() > v.length());
                ticks += 1;
                v = w;
            }
            assert_eq!(v, goal);
            let reversed = gait.approach(v, -goal);
            assert!(reversed.dot(goal) > 0. && reversed.length() < v.length());
            let mut braking = 0;
            while v != Vec2::ZERO && braking < 120 {
                let w = gait.approach(v, Vec2::ZERO);
                assert!(w.distance(v) <= gait.brake * DT + 1e-5);
                assert!(w.dot(dir) >= -1e-6 && w.length() < v.length());
                v = w;
                braking += 1;
            }
            assert_eq!(v, Vec2::ZERO);
            assert!(braking as f32 * DT <= gait.stop_in(goal.length()) + 1e-5);
            assert!(braking <= ticks);
            eprintln!("GAIT {id} {ticks} {braking} {}", gait.yaw);
        }
        let heavy = Gait::for_body(16);
        let light = Gait::for_body(2);
        assert!(heavy.stop_in(6.) > light.stop_in(6.) * 3.);
    }

    #[test]
    fn yaw_crosses_the_angle_seam_by_the_short_arc() {
        for id in 0..=COUNT {
            let gait = Gait::for_body(id);
            for sign in [-1., 1.] {
                let mut angle = sign * (PI - 0.09);
                let goal = Vec2::from_angle(-angle);
                for _ in 0..48 {
                    let step = turn(angle, goal, gait.yaw);
                    assert!((step - angle).abs() <= gait.yaw * DT + 1e-5);
                    assert!((step - angle) * sign >= -1e-5);
                    angle = step;
                }
                assert!(Vec2::from_angle(angle).dot(goal) > 0.99999);
                assert_eq!(turn(angle, Vec2::ZERO, gait.yaw), angle);
            }
        }
    }

    fn crossing(id: u8, hz: u32) -> Vec<(Vec2, f32, f32)> {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&m, id + 1);
        f.hp[1] = 0;
        f.hp[2] = 0;
        f.started = true;
        f.facing[0] = PI;
        f.hunt.actors[0].turret = PI;
        f.timers[0] = 5.;
        let q = f.centers[0].xy();
        let mut history = Vec::new();
        // Keep the crossing in fixed 30 Hz world intervals, regardless of
        // how many picture frames the renderer uses to show each interval.
        for i in 0..24 {
            let mut p = q + Vec2::new(-6., (i as f32 - 12.) * 0.9);
            let before = f.facing[0];
            for _ in 0..hz / 30 {
                let c = Control {
                    front: Vec2::X,
                    eye: 1.6,
                    ..default()
                };
                f.advance(1. / f64::from(hz), &m, &mut p, c);
            }
            assert!((f.facing[0] - before).abs() <= Gait::for_body(id).yaw / 30. + 1e-5);
            history.push((f.centers[0].xy(), f.facing[0], f.hunt.actors[0].turret));
        }
        assert!(history[0].0.distance(history[23].0) > 0.1);
        history
    }

    #[test]
    fn a_close_crossing_has_the_same_turns_at_30_60_and_120_hz() {
        for id in [1, 2, 5, 12, 14, 16] {
            let base = crossing(id, 30);
            for hz in [60, 120] {
                assert_eq!(base, crossing(id, hz), "{id} / {hz} Hz");
            }
        }
    }

    #[test]
    fn heavy_barrels_do_not_reverse_on_the_release_tick() {
        for id in [12, 14, 16] {
            let (m, mut f) = episode::level("nightfall", 0.).unwrap();
            f.set_hunt(&m, id + 1);
            f.hp[1] = 0;
            f.hp[2] = 0;
            f.started = true;
            f.timers[0] = DT;
            f.facing[0] = PI;
            let q = f.centers[0];
            let old = q - Vec3::X * 7.;
            let behind = q + Vec3::X * 2.;
            let mark = barrel_mark(id, q, behind, PI);
            assert!((mark - q).dot(Vec3::NEG_X) > 1.99);
            let a = &mut f.hunt.actors[0];
            a.locked = true;
            a.seen = true;
            a.memory = 1.;
            a.turret = PI;
            a.marked = old;
            a.last = old;
            a.aim = Vec3::NEG_X;
            f.hunt_attack(0, &m, behind, Vec2::NEG_X);
            let a = &f.hunt.actors[0];
            assert_eq!(a.rounds, 1, "{id}");
            assert_eq!(a.marked, old);
            assert_eq!(a.aim, Vec3::NEG_X);
        }
    }
}
