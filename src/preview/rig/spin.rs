//! Kestrel revolves around the index finger inside its trigger guard.
//! Coordinates in the receiver are millimetres. Camera space is metres.
use super::*;
use std::f32::consts::TAU;

// Between the lower strap (-61) and the guard (-80), just ahead of the trigger.
const PIN: Vec3 = Vec3::new(0., -70.5, 1.);
const JOINT: Vec3 = Vec3::new(43., -70.5, 1.);

pub(super) fn index(glove: Transform, base: bool) -> Transform {
    if base {
        emit_segment(JOINT, glove.transform_point(Vec3::new(-8., -60., 35.)), 17.)
    } else {
        emit_segment(PIN - Vec3::X * 18., JOINT + Vec3::X * 3., 15.)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Turn {
    angle: f32,
    open: f32,
}

impl Turn {
    pub(super) fn apply(f: &Fight, opt: &Options, gun: &mut Transform) -> Self {
        if opt.calm || f.weapon_slot() != 0 || f.target_slot() != 0 || f.ended() {
            return Self::default();
        }
        let (t, direction) = if f.supply.loading > 0 {
            // Let the last shot vent before the forward roll. The hand
            // catches at the start of the cylinder flick, then banks into it.
            let elapsed = supply::LOAD[0].saturating_sub(f.supply.loading) as f32;
            ((elapsed - 4.) / reload::KESTREL_TURN as f32, -1.)
        } else {
            // The first fifteen ticks belong to the outgoing weapon.
            let start = 15. * DT;
            ((f.swap_age - start) / (tool::LOCK - start), 1.)
        };
        if !(0. < t && t < 1.) {
            return Self::default();
        }

        // Wind against the spin. Coast through the two verticals, then
        // let the catch kick the wrist a few degrees past the stop.
        let u = sat((t - 0.085) / 0.74);
        let wind = ease(t / 0.085) * tail(t - 0.085, 0.10);
        let catch = ease((t - 0.74) / 0.10) * tail(t - 0.84, 0.16);
        let angle = direction * (TAU * (0.65 * u + 0.35 * ease(u)) - 0.09 * wind + 0.127 * catch);
        let open = ease(t / 0.12) * tail(t - 0.84, 0.16);

        // Show the side of the frame. Let the fist give slightly against
        // the barrel's weight to keep the front sight inside the picture.
        let lift = ease(t / 0.235) * tail(t - 0.72, 0.28);
        let turn = Quat::from_rotation_x(angle);
        let tip = turn * (rack::TIPS[0] - PIN);
        let high = Vec3::new(0.225 - 0.00020 * tip.z, -0.02 - 0.00018 * tip.y, -0.72);
        let pivot = gun.transform_point(PIN).lerp(high, lift);
        let side = Quat::from_rotation_y(1.09);
        gun.rotation = gun.rotation.slerp(side, lift) * turn;
        gun.translation = pivot - gun.rotation * (gun.scale * PIN);
        Self { angle, open }
    }

    pub(super) fn needs_coat(self) -> bool {
        self.open > 0.5
    }

    pub(super) fn glove(self, held: Transform) -> Transform {
        if self.open == 0. {
            return held;
        }
        // Uncurl the other fingers to the right of the frame. Cancel just
        // the barrel's turn. The glove still follows the moving bearing.
        let palm = Quat::from_rotation_x(0.73 * self.open);
        let undo = Quat::from_rotation_x(-self.angle);
        let offset = Vec3::X * (91. * self.open) + palm * (held.translation - PIN);
        Transform::from_translation(PIN + undo * offset).with_rotation(undo * palm * held.rotation)
    }
}

// A second tap can reverse a draw, or cancel the loading stroke, anywhere
// on the arc. Keep the last grip together as it drops below the frame.
// The chamber, simulation ray and reload clock never read this display cache.
impl Stow {
    pub(super) fn follow(&mut self, f: &Fight, opt: &Options, wp: &mut WeaponPose) {
        if wp.turn.open > 0. {
            self.last = Some(*wp);
            self.from = None;
        } else if !opt.calm
            && f.weapon_slot() == 0
            && f.swap_age < 0.115
            && !f.ended()
            && let Some(last) = self.last
        {
            let from = *self.from.get_or_insert(f.swap_age);
            let drop = ease((f.swap_age - from) / (0.115 - from));
            *wp = last;
            wp.transform.translation += Vec3::new(0.038, -0.72, 0.) * drop;
        } else {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(reloading: bool, tick: u16) -> Fight {
        let mut f = Fight {
            age: 2.,
            ..default()
        };
        if reloading {
            f.supply.loading = supply::LOAD[0] - 4 - tick;
        } else {
            f.swap_age = (15. + f32::from(tick)) * DT;
        }
        f
    }

    #[test]
    fn both_turns_clear_the_glove_and_show_four_quadrants_at_sixty_hz() {
        let opt = Options::default();
        let palm = hand();
        let coat = spin_coat();
        coat.verify();
        index_link().verify();
        let slope = (PerspectiveProjection::default().fov * 0.5).tan();
        for reload in [false, true] {
            for parity in [0, 1] {
                let mut quadrants = [false; 4];
                let mut furthest = 0_f32;
                for tick in (parity..=23).step_by(2) {
                    let f = frame(reload, tick);
                    let wp = display_pose(&f, &opt, Vec2::X);
                    let gun = wp.transform;
                    let turn = wp.turn;
                    let glove = turn.glove(Transform::IDENTITY);
                    let pin = gun.transform_point(PIN);
                    let tip = gun.transform_point(f.tip());
                    let angle = turn.angle * if reload { -1. } else { 1. };
                    furthest = furthest.max(angle);
                    // The guard stays on the straight part of the index.
                    let stem = index(glove, false);
                    let bearing = stem.transform_point(Vec3::Z * (18. / 64. - 0.5));
                    assert!(gun.transform_point(bearing).distance(pin) < 1e-5);
                    assert!((pin.distance(tip) - PIN.distance(f.tip()) * 0.001).abs() < 1e-5);
                    if (3..=19).contains(&tick) {
                        let screen = tip.xy() / (-tip.z * slope);
                        assert!(screen.y.abs() < 1. && (0.05..16. / 9.).contains(&screen.x));
                        let d = tip.xy() / -tip.z - pin.xy() / -pin.z;
                        quadrants[usize::from(d.x > 0.) + 2 * usize::from(d.y > 0.)] = true;
                        // The nearest thumb vertex must clear the 35 mm cheek.
                        assert!(
                            palm.pos
                                .iter()
                                .all(|p| glove.transform_point(Vec3::from(*p)).x > 35.)
                        );
                        let arm = gun.mul_transform(glove);
                        for v in coat.pos.iter().filter(|v| v[2] == 425.) {
                            let end = arm.transform_point(Vec3::from(*v));
                            assert!(end.z < -0.07 && end.y < slope * end.z);
                        }
                    }
                }
                assert!(quadrants.into_iter().all(|q| q));
                assert!((TAU..TAU + 0.15).contains(&furthest));
            }
        }
    }

    #[test]
    fn reverse_turn_finishes_before_the_hulls_and_loader_come_out() {
        let mut f = Fight {
            age: 2.,
            ..default()
        };
        let opt = Options::default();
        let seated = Transform::from_xyz(0., -19., 0.);
        let mut extraction = false;
        let mut insertion = false;
        for left in (1..=supply::LOAD[0]).rev() {
            f.supply.loading = left;
            let stroke = reload::Stroke::current(&f, &opt).unwrap();
            let wp = display_pose(&f, &opt, Vec2::X);
            let ejecting = stroke.eject(wp.transform).is_some();
            if wp.turn.angle.abs() > 0.2 && wp.turn.angle.abs() < TAU {
                assert_eq!(stroke.drum(seated), seated);
            }
            if ejecting || stroke.holding() {
                assert_eq!(wp.turn.open, 0.);
            }
            extraction |= ejecting;
            insertion |= stroke.holding() && stroke.inserting();
        }
        assert!(extraction && insertion);
    }

    #[test]
    fn swapping_mid_turn_carries_the_pose_down_and_clears_the_cache() {
        let opt = Options::default();
        for reload in [false, true] {
            let mut f = frame(reload, 10);
            let mut stow = Stow::default();
            let mut wp = display_pose(&f, &opt, Vec2::X);
            stow.follow(&f, &opt, &mut wp);
            let before = wp.transform;
            f.choose_slot(SHRIKE);
            assert_eq!(f.supply.loading, 0);
            let mut wp = display_pose(&f, &opt, Vec2::X);
            stow.follow(&f, &opt, &mut wp);
            assert_eq!(wp.transform, before);
            for _ in 0..16 {
                f.chamber();
                let mut wp = display_pose(&f, &opt, Vec2::X);
                stow.follow(&f, &opt, &mut wp);
            }
            assert_eq!(f.weapon_slot(), SHRIKE);
            assert!(stow.last.is_none());
        }
    }

    #[test]
    fn no_turn_in_calm_view_on_another_weapon_or_at_the_first_legal_shot() {
        let opt = Options::default();
        let calm = Options {
            calm: true,
            ..default()
        };
        for reload in [false, true] {
            let mut f = frame(reload, 10);
            let muzzle = weapon_pose(&f, false, Vec2::X).transform;
            assert_eq!(display_pose(&f, &opt, Vec2::X).turn.open, 1.);
            assert_eq!(display_pose(&f, &calm, Vec2::X).turn.open, 0.);
            assert_eq!(weapon_pose(&f, false, Vec2::X).transform, muzzle);
            f.rack.mounted = 3;
            f.rack.draw = 3;
            assert_eq!(display_pose(&f, &opt, Vec2::X).turn.open, 0.);
        }
        let mut f = Fight {
            age: 2.,
            fire_age: 0.,
            swap_age: tool::LOCK,
            ..default()
        };
        let first = display_pose(&f, &opt, Vec2::X);
        assert_eq!(first.turn.open, 0.);
        f.swap_age = 10.;
        assert_eq!(first.transform, display_pose(&f, &opt, Vec2::X).transform);
    }
}
