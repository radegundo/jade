//! A moving chassis is solid on both sides of the fixed tick. Resolve the
//! player's accepted path first, then sweep each machine against that result.
//! A wingtip, muzzle or blade is not another invisible wall.
use super::*;

const EPS: f32 = 0.0001;
const HEAD: f32 = 0.24;

#[derive(Clone, Copy)]
struct Body {
    gap: f32,
    low: f32,
    high: f32,
}
impl Body {
    fn overlaps(self, feet: f32, head: f32) -> bool {
        feet < self.high - EPS && head > self.low + EPS
    }
}

// Return entry distance and normal, including a grazing segment that ends
// outside the far side. A pre-existing overlap may escape in any outward
// direction. Tiny rounding errors at contact must never consume the tangent.
fn sweep(origin: Vec2, delta: Vec2, center: Vec2, radius: f32) -> Option<(f32, Vec2)> {
    let dir = delta.normalize_or_zero();
    let to = center - origin;
    let along = dir.dot(to);
    if along <= 0. || along > delta.length() + radius {
        return None;
    }
    let chord = radius * radius - dir.perp_dot(to).powi(2);
    if chord <= 0. {
        return None;
    }
    let distance = (along - chord.sqrt()).max(0.);
    if distance >= delta.length() {
        return None;
    }
    Some((distance, (dir * distance - to).normalize_or_zero()))
}

impl Fight {
    fn body(&self, i: usize, center: Vec3) -> Body {
        // Use the cast's ground pivots and flying keel heights. Narrow
        // runners leave room to sidestep. The widest ram is still within
        // contact reach and the point-blank Shrike cut.
        let (radius, down, up) = match self.hunt.id[i] {
            0 if self.flanker(i) => (1.22, 1.30, 0.69),
            0 => (1.55, 1.80, 0.70),
            1 => (1.25, 2.07, 1.10),
            2 => (1.17, 1.22, 0.91),
            3 => (1.58, 1.76, 1.45),
            4 => (1.28, 0.94, 0.71),
            5 => (0.90, 1.58, 1.00),
            6 => (1.05, 0.47, 0.83),
            7 => (1.32, 0.74, 0.70),
            8 => (1.19, 1.72, 1.34),
            9 => (1.31, 2.03, 1.20),
            10 => (1.52, 1.82, 1.40),
            11 => (1.33, 1.89, 1.34),
            12 => (1.61, 1.75, 1.63),
            13 => (1.15, 1.30, 1.10),
            14 => (1.37, 1.54, 1.62),
            15 => (1.11, 1.65, 1.20),
            _ => (1.69, 1.80, 1.61),
        };
        Body {
            gap: radius + collision::CLEARANCE,
            low: center.z - down,
            high: center.z + up,
        }
    }

    pub(super) fn sole(&self, eye: Vec3) -> f32 {
        eye.z - crate::EYE_OFFSET + (self.flight.deck + self.flight.height - self.flight.offset())
    }

    pub(super) fn meets_player(&self, i: usize, center: Vec3, eye: Vec3) -> bool {
        self.body(i, center).overlaps(self.sole(eye), eye.z + HEAD)
    }

    pub(super) fn actor_step(&self, i: usize, center: Vec3, eye: Vec3, delta: Vec2) -> Vec2 {
        let skin = self.body(i, center);
        if skin.overlaps(self.sole(eye), eye.z + HEAD)
            && let Some((distance, _)) = sweep(center.xy(), delta, eye.xy(), skin.gap)
        {
            return delta.normalize_or_zero() * distance;
        }
        delta
    }

    pub(super) fn air_clear(&self, i: usize, center: Vec3, eye: Vec3) -> bool {
        let skin = self.body(i, center);
        center.xy().distance_squared(eye.xy()) >= (skin.gap - EPS).powi(2)
            || !skin.overlaps(self.sole(eye), eye.z + HEAD)
    }

    // A downward crossing can land on the back of a machine. Keep world
    // height until the player steps off. This is not a floor landing, so
    // it cannot refresh an air dash, focus, double jump or wall kick.
    pub(super) fn vertical_contact(&mut self, map: &Map, p: Vec2, before: Vec3) {
        let mut eye = self.player_eye(map, p, before.z);
        let now = self.sole(eye);
        let then = now + before.z - eye.z;
        for i in 0..MAX_FOES {
            if !self.active(i) {
                continue;
            }
            let q = self.centers[i];
            let skin = self.body(i, q);
            if p.distance_squared(q.xy()) >= (skin.gap - EPS).powi(2) {
                continue;
            }
            let lift = if then >= skin.high - EPS && self.sole(eye) < skin.high {
                skin.high - self.sole(eye)
            } else if before.z + HEAD <= skin.low + EPS && eye.z + HEAD > skin.low {
                (skin.low - HEAD - eye.z).max(-self.flight.height)
            } else {
                continue;
            };
            self.flight.height += lift;
            self.flight.up = 0.;
            eye.z += lift;
        }
    }

    // Check clearance at the prospective impact, not at the start of a
    // long pull on stairs. No gate, vent or floor observes a rejected leg.
    fn clip_bodies(&self, map: &Map, at: Vec2, step: Vec2) -> (Vec2, Vec2) {
        let mut limit = step.length();
        let dir = step.normalize_or_zero();
        let mut normal = Vec2::ZERO;
        for i in 0..MAX_FOES {
            if self.hp[i] == 0 {
                continue;
            }
            let q = self.centers[i];
            let skin = self.body(i, q);
            let Some((distance, n)) = sweep(at, step, q.xy(), skin.gap) else {
                continue;
            };
            if distance >= limit {
                continue;
            }
            let hit = at + dir * distance;
            if self.sleeping(i)
                && !self
                    .route
                    .sheet
                    .actors
                    .get(i)
                    .and_then(|a| a.wake)
                    .is_some_and(|k| self.route.sheet.gates[k].crossed(at, hit))
            {
                continue;
            }
            let mut eye = self.player_eye(map, hit, crate::EYE_OFFSET);
            if self.flight.airborne() || self.flight.deck > 0. {
                eye.z = self
                    .player_eye(map, at, eye.z)
                    .z
                    .max(eye.z - self.flight.height - self.flight.deck);
            }
            let feet = self.sole(eye);
            if !skin.overlaps(feet, eye.z + HEAD) {
                continue;
            }
            // An adjacent room, column or thin partition can be closer
            // than the combined radii. Only block in shared open space.
            let z = (skin.low.max(feet) + skin.high.min(eye.z + HEAD)) * 0.5;
            if trace::surface(map, hit.extend(z), q.xy().extend(z)).is_some() {
                continue;
            }
            limit = distance;
            normal = n;
        }
        if normal == Vec2::ZERO {
            (step, normal)
        } else {
            (dir * limit, normal)
        }
    }

    fn walk_axis(&mut self, map: &Map, at: Vec2, axis: Vec2) -> (Vec2, Vec2) {
        if at + axis == at {
            return (at, Vec2::ZERO);
        }
        let step = self
            .flight
            .clip_axis(map, at, axis, self.route.platform.is_some());
        let (allowed, normal) = self.clip_bodies(map, at, step);
        let tops = self.route.platform.is_some();
        let feet = self.flight.pass_height(map, at, tops);
        let next = collision::walk_above(map, at, allowed, feet, |a, b| {
            if self.steam.armed
                && let Some(plate) = self.route.sheet.vent
            {
                self.steam.observe(plate, a, b);
            }
            self.crossing(a, b);
        });
        self.flight.follow_floor(map, at, next, tops);
        let rest = step - allowed;
        let slide = if normal == Vec2::ZERO || next != at + allowed {
            Vec2::ZERO
        } else {
            rest - normal * rest.dot(normal)
        };
        (next, slide)
    }

    pub(super) fn walk(&mut self, map: &Map, p: Vec2, delta: Vec2) -> Vec2 {
        let mut at = p;
        for axis in [Vec2::X * delta.x, Vec2::Y * delta.y] {
            let (next, slide) = self.walk_axis(map, at, axis);
            at = next;
            // Spend only the tangent. The off-axis component opens the
            // gap first. Test both legs against other bodies and masonry.
            if slide != Vec2::ZERO {
                let x = Vec2::X * slide.x;
                let y = Vec2::Y * slide.y;
                for leg in if axis.x != 0. { [y, x] } else { [x, y] } {
                    at = self.walk_axis(map, at, leg).0;
                }
            }
        }
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn forward() -> Control {
        Control {
            front: Vec2::X,
            motion: Vec2::X,
            eye: crate::EYE_OFFSET,
            ..default()
        }
    }

    #[test]
    fn boiler_opening_dash_stops_at_iris_but_a_running_vault_clears_her() {
        let map = episode::level("nightfall", 0.).unwrap().0;
        for hz in [30u32, 60, 120, 240] {
            for leap in [false, true] {
                let mut f = initial("nightfall", &map).unwrap();
                assert_eq!(f.route.sheet.actors[0].id, "iris");
                assert_eq!(f.hunt.mode, 0);
                let mut p = f.route.sheet.spawn;
                f.jump = !leap;
                for frame in 0..hz * 6 / 5 {
                    // Space 0.47s into W puts the running apex over x=73.
                    if leap && frame == hz * 7 / 15 {
                        f.flight.input(true, false, false);
                    }
                    f.advance(1. / f64::from(hz), &map, &mut p, forward());
                    assert!(
                        f.air_clear(0, f.centers[0], f.player_eye(&map, p, 1.6)),
                        "{hz} {frame} {p}"
                    );
                }
                assert_eq!(f.hull, 100);
                assert!(!f.started && !f.flight.airborne());
                if leap {
                    assert!(p.x > 85., "{hz} {p}");
                } else {
                    assert!((p.x - 70.8).abs() < 0.001, "{hz} {p}");
                    assert!(f.dash_age > 1.);
                    let side = f.walk(&map, p, Vec2::Y * 4.);
                    assert!(f.walk(&map, side, Vec2::X * 8.).x > 78.);
                }
            }
        }
    }

    #[test]
    fn both_sides_of_every_body_sweep_and_death_opens_the_path() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        for id in 0..=hunt::COUNT {
            f.set_hunt(&map, id + 1);
            f.hp = trio([3, 0, 0]);
            // Low pass puts every airframe in the player's vertical span.
            let q = Vec3::new(60., 50., 1.6);
            f.centers[0] = q;
            let gap = f.body(0, q).gap;
            assert!((1.5..2.45).contains(&gap));
            let end = f.walk(&map, SPAWN, Vec2::X * 24.);
            assert!((end.x + gap - q.x).abs() < EPS, "player into {id}: {end}");
            let stop = f.actor_step(0, q, SPAWN.extend(1.6), Vec2::NEG_X * 24.);
            assert!((q.x + stop.x - SPAWN.x - gap).abs() < EPS, "{id}");
            let high = q + Vec3::Z * 5.;
            assert_eq!(
                f.actor_step(0, high, SPAWN.extend(1.6), Vec2::NEG_X * 24.),
                Vec2::NEG_X * 24.
            );
            assert_eq!(f.walk(&map, end, Vec2::NEG_X), end - Vec2::X);
            f.hp[0] = 0;
            assert_eq!(f.walk(&map, end, Vec2::X * 6.), end + Vec2::X * 6.);
        }
    }

    #[test]
    fn gates_only_observe_the_accepted_path_and_wake_a_solid_body_in_the_same_sweep() {
        let (map, mut f) = episode::level("nf_gallery", 0.).unwrap();
        let start = Vec2::new(60., 50.);
        f.centers[0] = Vec3::new(65., 50., 1.8);
        let end = f.walk(&map, start, Vec2::X * 32.);
        assert!(end.x < 63. && f.sleeping(2) && !f.started);
        f.hp[0] = 0;
        f.centers[2] = Vec3::new(74., 50., 1.8);
        assert!(f.walk(&map, Vec2::new(70., 50.), Vec2::X * 8.).x > 77.);
        assert!(f.sleeping(2));
        let end = f.walk(&map, start, Vec2::X * 18.);
        assert!(end.x > 71. && end.x < 72. && f.active(2));
        assert_eq!(f.cues, [Cue::Gate]);
    }

    #[test]
    fn a_landing_never_buries_the_camera_or_resets_the_second_jump() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        let mut p = f.centers[0].xy();
        f.flight.height = 2.55;
        f.flight.up = -12.;
        f.flight.jumped_twice = true;
        for _ in 0..12 {
            f.tick(&map, &mut p, Control::default());
            assert!(f.flight.height >= 2.5 - EPS && f.flight.jumped_twice);
        }
        for _ in 0..80 {
            f.tick(&map, &mut p, forward());
        }
        assert!(p.x > 89. && !f.flight.airborne() && !f.flight.jumped_twice);
        f.set_hunt(&map, 8);
        f.centers[0] = Vec3::new(60., 50., 3.8);
        assert_eq!(f.walk(&map, SPAWN, Vec2::X * 18.), SPAWN + Vec2::X * 18.);
        f.flight.height = 2.;
        assert!(f.walk(&map, SPAWN, Vec2::X * 18.).x < 59.);
    }
}
