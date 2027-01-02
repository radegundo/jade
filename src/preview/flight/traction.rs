//! A paid Grapnel discharge can kick off the surface under the sight.
use super::*;

const FLOOR_REACH: f32 = 4.5;
const WALL_REACH: f32 = 3.;

impl Fight {
    pub(in super::super) fn grapnel_jump(&mut self, map: &Map, eye: Vec3, aim: Vec3, point: Vec3) {
        let distance = eye.distance(point);
        if !(0.35..=FLOOR_REACH).contains(&distance)
            || self.flight.clearance(map, eye.xy()) - self.flight.deck - self.flight.height <= 0.20
        {
            return;
        }

        // The muzzle can touch a near wall before it clears the player.
        // Accept it only if the sight hits the same patch of that face.
        // A jamb clipping the barrel beside an open doorway cannot launch us.
        let (sight, target, wall) = self.trace_round(map, eye, aim, FLOOR_REACH + 0.01);
        if !wall || target.is_some() {
            return;
        }
        let delta = point - sight;
        if self.rack.obstructed {
            let Some((a, _)) = marks::plane(map, point, -aim) else {
                return;
            };
            let Some((b, _)) = marks::plane(map, sight, -aim) else {
                return;
            };
            if a.dot(b) < 0.999 || delta.dot(a).abs() > 0.002 || delta.length_squared() > 0.36 {
                return;
            }
        } else if delta.length_squared() > 0.002_f32.powi(2) {
            return;
        }
        // Open sides and the sky have collision but no visible face. Never
        // let a roof, an underside or an overhead shot buy a second jump.
        let Some((normal, lift)) = marks::plane(map, point, -aim) else {
            return;
        };
        let floor = normal.z > 0.5;
        let reach = if floor { FLOOR_REACH } else { WALL_REACH };
        if normal.z < 0. || aim.z > 0.12 || distance > reach {
            return;
        }

        // A steep shot favours height. The horizontal component tends to
        // zero underfoot. A wall also pushes along its outward normal.
        let close = 1. - ease((distance - 2.) / (reach - 2.));
        let double = f32::from(self.supply.tight);
        let vertical = 15.5 + 3. * sat(-aim.z / 0.8) + 2. * close + 2.75 * double;
        let away = if floor {
            -aim.xy()
        } else {
            (normal.xy() - aim.xy()).normalize_or_zero()
        };
        if !self.impulse(map, eye, away, vertical, 6) {
            return;
        }

        // The last sweep includes a running stride, a slide or a swing.
        // Only cancel motion into the struck wall. Hand the result back to
        // normal coasting, steering and swept collision on the next step.
        let f = &mut self.flight;
        let n = normal.xy();
        let carry = f.velocity - n * f.velocity.dot(n).min(0.);
        let thrust = 17. + 7. * close + 8. * double;
        f.velocity = (carry + away * thrust).clamp_length_max(76.);
        f.coasting = true;
        f.drift = Vec2::ZERO;
        f.extra = 0.;
        self.rack
            .ring(point + normal * (lift + 0.015), normal, 1.8 + 0.6 * double);
    }
}

#[cfg(test)]
mod tests;
