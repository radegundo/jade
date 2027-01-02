//! Shrike uses a separate swing clock. It neither spends a round nor
//! reloads an unfinished gun. The blade crosses the sight at 92 ms.
use super::*;

pub(super) const SHRIKE: usize = 7;
const CONTACT: u8 = 11;
const LINK: u8 = 38;
const IDLE: u8 = 48;

/// Keep the established gun and magazine indices, including old profile
/// binds. Only the player-facing order changes. This is its own inverse.
pub(super) const fn slot(i: usize) -> usize {
    match i {
        0 => SHRIKE,
        SHRIKE => 0,
        _ => i,
    }
}

pub(super) struct Sword {
    pub frame: u8,
    pub rising: bool,
    pub swings: u32,
    pub cuts: u32,
    pub motion: blade::Motion,
    pub loose: f32,
    queued: bool,
}
impl Default for Sword {
    fn default() -> Self {
        Self {
            frame: IDLE,
            rising: false,
            swings: 0,
            cuts: 0,
            motion: default(),
            loose: 0.,
            queued: false,
        }
    }
}

impl Sword {
    pub fn cancel(&mut self) {
        self.motion = default();
        self.stop_cut();
    }
    pub fn stop_cut(&mut self) {
        self.queued = false;
        self.frame = IDLE;
    }
}

impl Fight {
    pub(super) fn ready_blade(&mut self) {
        self.rack.mounted = SHRIKE;
        self.rack.draw = SHRIKE;
        self.burst = false;
        self.want = false;
    }

    pub(super) fn holding_blade(&self) -> bool {
        self.weapon_slot() == SHRIKE && self.target_slot() == SHRIKE
    }

    pub(super) fn blade_pose(&self, trail: f32, opt: &Options) -> Transform {
        let moving = opt.prefs.bob && !opt.calm;
        let idle = if moving { (self.age * 2.35).sin() } else { 0. };
        let (s, c) = self.step.sin_cos();
        let stride = if moving { self.run } else { 0. };
        let air = if moving {
            self.flight.spring + 0.32 * (self.flight.up / 18.).clamp(-1., 1.)
        } else {
            0.
        };
        let pan = if moving { self.sway } else { Vec2::ZERO };
        // The elbow opens to free the left gauntlet for a cast. The
        // pommel dips under the frame again as the free hand returns.
        let cable = ease(self.sword.loose);
        let shift = Vec3::new(
            8. * s * stride - 65. * pan.x + 68. * cable,
            2.8 * idle + 6. * (0.45 - c.abs()) * stride - 30. * air - 70. * pan.y - 66. * cable,
            3. * idle + 4. * c * stride - 12. * cable,
        );
        let turn = Vec3::new(
            0.9 * idle + 1.6 * c * stride - 17. * pan.x + 6. * cable,
            -0.5 * idle - 1.6 * s * stride + 9. * air + 13. * pan.y - 9. * cable,
            1.8 * s * stride - 17. * pan.x,
        );
        self.sword
            .motion
            .pose(trail, self.lower(), opt.calm, shift, turn)
    }

    pub(super) fn ammo_recipient(&self) -> usize {
        if rack::is_gun(self.weapon_slot()) {
            return self.weapon_slot();
        }
        if let Some(last) = self.rack.previous.filter(|&i| rack::is_gun(i)) {
            return last;
        }
        rack::guns()
            .min_by_key(|&i| {
                let reserve = if self.supply.limited {
                    self.supply.reserve[i]
                } else {
                    0
                };
                u16::from(self.supply.mag[i] + reserve) * 100 / u16::from(supply::CLIP[i])
            })
            .unwrap()
    }

    pub(super) fn sweep(&mut self, map: &Map, eye: Vec3, c: Control) {
        // A parry always wins, even on the contact tick. Neither a pause nor
        // a swap can bank an unresolved slash for a different weapon.
        if self.guard.busy() || self.guard.raised_at.is_some_and(|t| self.age - t < 0.18) {
            self.sword.stop_cut();
            return;
        }
        let sword = &mut self.sword;
        sword.frame = (sword.frame + 1).min(IDLE);
        if self.trigger && sword.frame >= LINK - 7 {
            sword.queued = true;
        }
        if sword.frame >= LINK && (c.hold || sword.queued) {
            sword.queued = false;
            // Lift only from a linked low finish. After recovery the blade
            // is back by the right shoulder and can lead a fresh cut.
            sword.rising = !sword.rising && sword.frame < IDLE;
            sword.swings = sword.swings.wrapping_add(1);
            sword.frame = 0;
            sword.motion.start(if sword.rising {
                blade::Action::Lift
            } else {
                blade::Action::Cut
            });
            self.started = true;
            self.steam.armed = self.route.sheet.vent.is_some();
            self.cues.push(Cue::Swing(sword.rising));
        }
        if sword.frame != CONTACT {
            return;
        }
        let aim = c.front.extend(c.pitch).normalize_or_zero();
        let side = Vec3::Z.cross(aim).normalize_or_zero();
        let up = aim.cross(side);
        let mut connected = false;
        let rising = self.sword.rising;
        let mut targets = [(f32::INFINITY, 0usize); MAX_FOES];
        for (i, t) in targets.iter_mut().enumerate() {
            if !self.active(i) {
                continue;
            }
            let delta = self.centers[i] - eye;
            let forward = delta.dot(aim);
            let across = delta.dot(side);
            let reach = delta.length();
            // The broad cut can carry through neighbours. The blade never
            // reaches through scenery or all the way around the player's back.
            if reach <= 8.4
                && forward > reach * 0.52
                && delta.dot(up).abs() < 1.65 + 0.39 * reach
                && trace::surface(map, eye, self.centers[i]).is_none()
            {
                *t = (if rising { -across } else { across }, i);
            }
        }
        targets.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (d, i) in targets {
            if !d.is_finite() {
                break;
            }
            let at = self.centers[i];
            let to = at - eye;
            let point = at - to.normalize_or_zero() * to.length().min(0.82);
            let tangent = (side + up * if rising { 0.72 } else { -0.72 }).normalize_or_zero();
            let hp = self.hp[i];
            let count = if to.length() < 4.9 { 4 } else { 3 };
            if !self.counter_hit(
                i,
                eye,
                point,
                breach::Impact::Blade,
                count,
                eye.distance(point),
            ) {
                // Keep the full arc and the heavy follow-through on an
                // exposed engine. A glancing cut cannot cancel an attack.
                let bites = if self.plated(i) { 1 } else { count };
                self.hit_machine(i, point, eye, bites);
            }
            if self.hp[i] < hp {
                if let Some(hold) = &mut self.wreck.stills[i] {
                    hold.cut = if rising { 1. } else { -1. };
                }
                if self.hunt.id[i] == 0 {
                    self.supply.pin[i] = self.supply.pin[i].max(0.18);
                }
                connected = true;
                for s in [-1., 1.] {
                    let end = point + tangent * (s * 1.67);
                    let end = point.lerp(end, trace::surface(map, point, end).unwrap_or(1.));
                    self.rack.streak(point, end, 0.083, 0.16);
                }
            }
        }
        if connected {
            self.sword.motion.contact = true;
            self.sword.cuts = self.sword.cuts.saturating_add(1);
            self.cues.push(Cue::Shear);
        } else if let Some(t) = trace::surface(map, eye, eye + aim * 6.4) {
            self.fx.burst(
                eye + aim * (6.4 * t - 0.045).max(0.),
                self.sword.swings,
                fx::Kind::Miss,
            );
            self.sword.motion.contact = true;
            self.cues.push(Cue::CatchLine);
        }
    }
}
