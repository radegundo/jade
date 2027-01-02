//! Single-use impact frames. A missed brace gets no reward. The presentation
//! clock may hold a picture, never a projectile, key edge or route timer.
use super::*;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    Kiln = 1,
    Break = 2,
    Relay = 3,
    Hurt = 4,
    Catch = 5,
    Reversal = 6,
}
impl Mark {
    fn choose(cues: &[Cue]) -> Option<Self> {
        if cues.iter().any(|e| matches!(e, Cue::Return(_))) {
            Some(Self::Catch)
        } else if cues.contains(&Cue::ReturnHit) {
            Some(Self::Reversal)
        } else if cues.contains(&Cue::Pain) {
            Some(Self::Hurt)
        } else if cues.contains(&Cue::Burst) && cues.contains(&Cue::Hit) {
            Some(Self::Kiln)
        } else if cues.contains(&Cue::Break) {
            Some(Self::Break)
        } else if cues.contains(&Cue::Gate) {
            Some(Self::Relay)
        } else {
            None
        }
    }
    fn length(self) -> f32 {
        match self {
            Self::Catch => 0.212,
            Self::Reversal => 0.181,
            Self::Hurt => 0.117,
            Self::Break | Self::Kiln => 0.100,
            Self::Relay => 0.133,
        }
    }
}

#[derive(Default)]
pub(super) struct Exposure {
    mark: Option<Mark>,
    start: f32,
    serial: u16,
    origin: Vec2,
    pose: Transform,
    still: bool,
    last_cut: Option<f32>,
}

// +Y is up. Units are screen heights, independent of aspect and resolution.
fn locate(at: Vec3, cam: &Transform, scale: f32) -> Vec2 {
    let p = cam.rotation.inverse() * (at - cam.translation);
    if p.z >= -0.01 {
        return Vec2::ZERO;
    }
    (p.xy() * scale / (-p.z)).clamp(Vec2::new(-0.74, -0.41), Vec2::new(0.74, 0.41))
}
fn focus(mark: Mark, f: &Fight, cam: &Transform, scale: f32) -> Vec2 {
    match mark {
        Mark::Catch => f
            .guard
            .contact
            .map_or(Vec2::ZERO, |(_, b)| locate(b.pos, cam, scale)),
        Mark::Relay => Vec2::ZERO,
        Mark::Hurt => {
            let src = if f.hit_dir == Vec2::ZERO {
                Vec2::NEG_Y
            } else {
                let v = cam.rotation.inverse() * f.hit_dir.extend(0.);
                Vec2::new(v.x, -v.z).normalize_or_zero()
            };
            src * 0.49
        }
        _ => {
            let index = f
                .cues
                .iter()
                .position(|k| *k == Cue::Break)
                .and_then(|i| f.emitter.get(i))
                .map(|&i| i as usize)
                .unwrap_or_else(|| {
                    (0..f.contact.len())
                        .min_by(|&a, &b| f.hurt[a].total_cmp(&f.hurt[b]))
                        .unwrap()
                });
            locate(f.contact[index.min(f.contact.len() - 1)], cam, scale)
        }
    }
}
impl Exposure {
    pub(super) fn frame(
        &mut self,
        f: &Fight,
        opt: &Options,
        active: bool,
        cam: &Transform,
        scale: f32,
    ) -> Vec4 {
        if !active || f.paused || opt.calm || !opt.prefs.flashes || f.age < self.start {
            self.mark = None;
            self.still = false;
            self.last_cut = None;
            return Vec4::ZERO;
        }
        let now = f.age;
        if let Some(new) = Mark::choose(&f.cues) {
            // Reserve the one large contrast cut for the catch. Lesser hits
            // on adjacent ticks can't strobe or steal its release frame.
            let protect = self.mark == Some(Mark::Catch) && now - self.start < 0.107;
            let essential = matches!(new, Mark::Catch | Mark::Reversal | Mark::Hurt);
            if essential || (!protect && self.last_cut.is_none_or(|t| now - t >= 0.105)) {
                self.mark = Some(new);
                self.start = now;
                self.pose = *cam;
                self.origin = focus(new, f, cam, scale);
                self.serial = self.serial.wrapping_add(1).max(1);
                self.still = new == Mark::Catch;
                self.last_cut = Some(now);
            }
        }
        let Some(m) = self.mark else {
            return Vec4::ZERO;
        };
        let age = now - self.start;
        if age >= m.length() {
            self.mark = None;
            return Vec4::ZERO;
        }
        // A deliberate mouse flick or dash yields immediately to live aim.
        self.still &= age < 0.045
            && self.pose.rotation.dot(cam.rotation).abs() > 0.99994
            && self.pose.translation.distance_squared(cam.translation) < 1.01;
        Vec4::new(
            self.origin.x,
            self.origin.y,
            age,
            if self.still {
                f32::from(self.serial)
            } else {
                0.
            },
        )
    }

    pub(super) fn kind(&self) -> f32 {
        self.mark.map_or(0., |m| m as u8 as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_caught_bolt_earns_the_long_cut() {
        for cues in [
            vec![Cue::Brace],
            vec![Cue::Shot, Cue::Hit],
            vec![Cue::Burst],
            vec![Cue::Dash],
        ] {
            assert_eq!(Mark::choose(&cues), None);
        }
        for (cues, mark) in [
            (vec![Cue::Return(0), Cue::Pain], Mark::Catch),
            (
                vec![Cue::ReturnHit, Cue::Hit, Cue::Break, Cue::Clear],
                Mark::Reversal,
            ),
            (vec![Cue::Burst, Cue::Hit, Cue::Break], Mark::Kiln),
            (vec![Cue::Hit, Cue::Break], Mark::Break),
            (vec![Cue::Pain, Cue::Break], Mark::Hurt),
            (vec![Cue::Gate], Mark::Relay),
        ] {
            assert_eq!(Mark::choose(&cues), Some(mark));
        }
    }
    #[test]
    fn only_the_first_three_sixtieths_hold_and_motion_can_cut_them_short() {
        for fps in [30, 60, 90, 120, 144, 240] {
            let mut s = Exposure::default();
            let cam = Transform::IDENTITY;
            let mut f = Fight {
                cues: vec![Cue::Return(1)],
                ..default()
            };
            for i in 0..fps / 2 {
                f.age = i as f32 / fps as f32;
                let mark = s.frame(&f, &Options::default(), true, &cam, 1.);
                assert_eq!(mark.w > 0., f.age < 0.045);
                assert_eq!(s.kind() > 0., f.age < 0.212);
                f.cues.clear();
            }
        }
        let mut f = Fight {
            cues: vec![Cue::Return(0)],
            ..default()
        };
        let mut s = Exposure::default();
        for (i, p) in [0., 0.04, 0.].into_iter().enumerate() {
            let cam = Transform::from_rotation(Quat::from_rotation_y(p));
            assert_eq!(
                s.frame(&f, &Options::default(), true, &cam, 1.).w > 0.,
                i == 0
            );
            f.cues.clear();
            f.age += DT;
        }
    }
    #[test]
    fn quiet_modes_interrupt_and_do_not_replay_a_catch() {
        for reason in 0..5 {
            let mut s = Exposure::default();
            let mut f = Fight {
                age: 2.,
                cues: vec![Cue::Return(1)],
                ..default()
            };
            let mut opt = Options::default();
            let cam = Transform::IDENTITY;
            assert!(s.frame(&f, &opt, true, &cam, 1.).w > 0.);
            f.cues.clear();
            opt.calm = reason == 0;
            opt.prefs.flashes = reason != 1;
            f.paused = reason == 2;
            if reason == 3 {
                f.age = 0.;
            }
            assert_eq!(s.frame(&f, &opt, reason != 4, &cam, 1.), Vec4::ZERO);
            f.paused = false;
            assert_eq!(s.frame(&f, &Options::default(), true, &cam, 1.), Vec4::ZERO);
        }
        assert_eq!(
            locate(Vec3::new(1., -0.5, -4.), &Transform::IDENTITY, 1.),
            Vec2::new(0.25, -0.125)
        );
    }
}
