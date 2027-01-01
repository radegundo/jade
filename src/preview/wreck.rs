//! Only a fatal blow with force left over makes a hold. The hit, score,
//! healing and collision changes are immediate. The picture never owns input.
use super::*;

const TICKS: u8 = 20;
#[derive(Clone, Copy)]
pub(super) struct Exposure {
    pub ticks: u8,
    pub count: usize,
    pub cut: f32,
    pub core: Option<Vec3>,
    pub sites: [Vec3; tool::PELLETS],
}

#[derive(Default)]
pub(super) struct Reel {
    pub stills: [Option<Exposure>; 3],
    pub lead: Option<usize>,
    pub elapsed: f32,
    pub serial: u16,
    pub released: u32,
}

impl Reel {
    pub fn held(&self, i: usize) -> bool {
        self.stills[i].is_some()
    }
    pub fn expose(&mut self, i: usize, sites: &[Vec3]) {
        let mut impact = Exposure {
            ticks: 0,
            count: sites.len(),
            cut: 0.,
            core: None,
            sites: [Vec3::ZERO; tool::PELLETS],
        };
        impact.sites[..sites.len()].copy_from_slice(sites);
        self.stills[i] = Some(impact);
        // Several kills in the same fan break independently but get only
        // one screen cut. Never prolong a hold with another explosion.
        if self.serial == 0 || self.elapsed >= 0.46 {
            self.lead = Some(i);
            self.elapsed = 0.;
            self.serial = self.serial.wrapping_add(1).max(1);
        }
    }
    pub fn advance(&mut self, real: f32) {
        self.elapsed = (self.elapsed + real).min(1.);
    }
}

impl Fight {
    pub(super) fn blows(&mut self, i: usize, d: f32, count: usize) {
        for left in (0..count).rev() {
            if left == 0 {
                self.strike(i, d);
            } else {
                self.damage_at(i, d, &[self.contact[i]]);
            }
            if self.hp[i] == 0 {
                break;
            }
        }
    }
    pub(super) fn shatter(&mut self, i: usize) {
        if let Some(slot) = self.emitter.get_mut(self.cues.len()) {
            *slot = i as u8;
        }
        self.cues.push(Cue::Break);
        self.fx.burst(
            self.centers[i],
            self.serial.wrapping_add(17),
            fx::Kind::Shatter,
        );
    }
    pub(super) fn break_apart(&mut self) {
        for i in 0..3 {
            let Some(still) = &mut self.wreck.stills[i] else {
                continue;
            };
            still.ticks += 1;
            if still.ticks < TICKS {
                continue;
            }
            // Lift the stored contact points off the shell as the main
            // casting breaks. Leave space in the shared spark pool.
            for (j, &point) in still.sites[..still.count].iter().step_by(4).enumerate() {
                self.fx.burst(
                    point,
                    self.serial.wrapping_add(j as u32 + 29),
                    fx::Kind::Hit,
                );
            }
            self.wreck.stills[i] = None;
            self.encore.pending |= 1 << i;
            self.wreck.released = self.wreck.released.saturating_add(1);
            self.shatter(i);
        }
    }
}

// Keep mark coordinates and the captured colour attachment on the same camera.
// A hard turn, a dash, a new shot, danger or a settings change ends the hold.
#[derive(Default)]
pub(super) struct View {
    stamp: u16,
    lens: Vec2,
    pose: Transform,
    shot: u32,
    image: [Vec4; 10],
}
impl View {
    pub fn frame(&mut self, f: &Fight, allow: bool, cam: &Transform, lens: Vec2) -> [Vec4; 10] {
        let r = &f.wreck;
        let photo = r.lead.and_then(|i| r.stills[i].map(|s| (i, s)));
        let Some((i, s)) = photo else {
            *self = Self::default();
            return self.image;
        };
        let hide = !allow
            || f.paused
            || f.hull == 0
            || f.damage > 0.27
            || r.elapsed >= 0.19
            || f.centers[i].distance(cam.translation) < 1.65;
        if self.stamp != r.serial {
            self.stamp = r.serial;
            self.pose = *cam;
            self.lens = lens;
            self.shot = f.serial;
            self.image = [Vec4::ZERO; 10];
            if !hide {
                let mut n = 0;
                for &at in &s.sites[..s.count] {
                    let p = cam.rotation.inverse() * (at - cam.translation);
                    if p.z >= -0.02 {
                        continue;
                    }
                    let q = p.xy() * (lens.x / -p.z);
                    if q.x.abs() > lens.y * 0.5 || q.y.abs() > 0.5 {
                        continue;
                    }
                    n += 1;
                    self.image[n] = Vec4::new(q.x, q.y, s.cut, 0.);
                }
                if n == 1
                    && let Some(from) = s.core
                {
                    // A core has one contact per victim. Reuse the spare
                    // pellet slots to hold six pairs of world-space rays.
                    let local = |p| cam.rotation.inverse() * (p - cam.translation);
                    let source: Vec3 = local(from);
                    if source.z < -0.02 {
                        let origin = source.xy() * (lens.x / -source.z);
                        self.image[1].w = 1.;
                        self.image[2] = origin.extend(0.).extend(0.);
                        for (j, tracer) in f
                            .rack
                            .trails
                            .iter()
                            .filter(|r| r.start == from)
                            .take(12)
                            .enumerate()
                        {
                            let tip = local(tracer.end);
                            let u = if tip.z >= -0.02 {
                                source.lerp(tip, (-0.02 - source.z) / (tip.z - source.z))
                            } else {
                                tip
                            };
                            let offset = u.xy() * (lens.x / -u.z) - origin;
                            let row = &mut self.image[3 + j / 2];
                            let col = (j % 2) * 2;
                            row[col] = offset.x;
                            row[col + 1] = offset.y;
                        }
                    }
                }
                if n != 0 {
                    self.image[0] = Vec4::new(
                        4. * (i + 1) as f32,
                        0.,
                        n as f32,
                        65536. + f32::from(self.stamp),
                    );
                }
            }
        }
        if hide
            || self.pose.rotation.dot(cam.rotation).abs() < 0.999
            || self.pose.translation.distance_squared(cam.translation) > 3.24
            // The shotgun pulses the lens on the frame after discharge.
            // Retain the registered picture through recoil. Release it for
            // an actual scope change or a new window aspect.
            || self.lens.y != lens.y
            || (self.lens.x - lens.x).abs() > 0.1 * self.lens.x
            || self.shot != f.serial
        {
            self.image = [Vec4::ZERO; 10];
        }
        if self.image[0].x > 0. {
            self.image[0].y = (s.ticks as f32 / TICKS as f32).max(r.elapsed / 0.19);
        }
        self.image
    }
}

#[cfg(test)]
mod print_tests {
    use super::*;
    #[test]
    fn print_keeps_real_visible_points_and_releases_on_camera_motion() {
        let mut f = Fight::default();
        let cam = Transform::IDENTITY;
        let mut view = View::default();
        let lens = Vec2::new(1., 16. / 9.);
        f.centers[2] = Vec3::NEG_Z * 8.;
        f.wreck.expose(
            2,
            &[
                Vec3::X * 2. + f.centers[2],
                Vec3::Z,
                Vec3::new(20., 0., -2.),
                f.centers[2],
            ],
        );
        let pic = view.frame(&f, true, &cam, lens);
        assert_eq!(pic[0], Vec4::new(12., 0., 2., 65537.));
        assert_eq!(pic[1].xy(), Vec2::new(0.25, 0.));
        assert_eq!(pic[2].xy(), Vec2::ZERO);
        f.wreck.advance(0.06);
        let slight = Transform::from_xyz(0.05, 0., 0.);
        let shifted = view.frame(&f, true, &slight, Vec2::new(0.963, lens.y));
        assert_eq!(pic[1..], shifted[1..]);
        assert!(shifted[0].y > 0.3);
        let moved = Transform::from_rotation(Quat::from_rotation_y(0.25));
        assert_eq!(view.frame(&f, true, &moved, lens)[0], Vec4::ZERO);
        assert_eq!(view.frame(&f, true, &cam, lens)[0], Vec4::ZERO);
    }
    #[test]
    fn the_fragment_plate_projects_twelve_real_rays_and_clips_at_the_eye() {
        let mut f = Fight::default();
        let cam = Transform::IDENTITY;
        let mut view = View::default();
        let lens = Vec2::new(1., 16. / 9.);
        let from = Vec3::NEG_Z * 4.;
        f.centers[0] = Vec3::new(2., 0., -8.);
        f.wreck.expose(0, &[f.centers[0]]);
        f.wreck.stills[0].as_mut().unwrap().core = Some(from);
        for j in 0..12 {
            let at = Vec3::new(0.5, j as f32, if j == 11 { 1. } else { -2. });
            f.rack.streak(from, at, 0.04, 0.36);
        }
        let pic = view.frame(&f, true, &cam, lens);
        assert!(pic.iter().all(|v| v.is_finite()));
        assert_eq!(pic[1], Vec4::new(0.25, 0., 0., 1.));
        assert_eq!(pic[3], Vec4::new(0.25, 0., 0.25, 0.5));
        assert_eq!(pic[8].y, 5.);
        assert!(pic[8].w > 10.);
    }

    #[test]
    fn a_rejected_flash_cannot_reappear_or_stay_up_during_slow_motion() {
        let mut f = Fight::default();
        let lens = Vec2::new(1., 16. / 9.);
        let cam = Transform::IDENTITY;
        f.wreck.expose(0, &[Vec3::NEG_Z * 10.]);
        f.centers[0] = Vec3::NEG_Z * 10.;
        let mut view = View::default();
        assert_eq!(view.frame(&f, false, &cam, lens)[0], Vec4::ZERO);
        assert_eq!(view.frame(&f, true, &cam, lens)[0], Vec4::ZERO);
        let mut view = View::default();
        assert!(view.frame(&f, true, &cam, lens)[0].w > 65536.);
        f.wreck.advance(0.19);
        assert_eq!(view.frame(&f, true, &cam, lens)[0], Vec4::ZERO);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn volley(hp: u8, n: usize) -> Fight {
        let mut f = Fight {
            hp: [hp, 3, 3],
            ..default()
        };
        f.pellet_hits(std::array::from_fn(|j| {
            (j < n).then_some((0, 10., Vec3::X * j as f32, j as u32))
        }));
        f
    }
    #[test]
    fn only_a_spare_damage_group_can_expose_a_machine() {
        for hp in 1..=4 {
            for n in 0..=9 {
                let f = volley(hp, n);
                assert_eq!(f.hp[0], hp.saturating_sub(n.div_ceil(3) as u8));
                assert_eq!(f.wreck.held(0), n > 3 * hp as usize);
                if let Some(s) = f.wreck.stills[0] {
                    assert_eq!(s.count, n);
                    for (j, &p) in s.sites[..n].iter().enumerate() {
                        assert_eq!(p, Vec3::X * j as f32);
                    }
                }
            }
        }
    }
    #[test]
    fn the_crossfire_stays_separate_and_only_one_cut_plays() {
        let mut f = Fight {
            hp: [1, 1, 1],
            ..default()
        };
        f.pellet_hits(std::array::from_fn(|j| {
            Some((j % 2, 20., Vec3::Y * j as f32, j as u32))
        }));
        assert_eq!(f.wreck.lead, Some(0));
        assert_eq!(f.wreck.serial, 1);
        for (i, pending) in f.wreck.stills[..2].iter().enumerate() {
            let s = pending.unwrap();
            assert_eq!(s.count, 5 - i);
            for (j, &p) in s.sites[..s.count].iter().enumerate() {
                assert_eq!(p, Vec3::Y * (2 * j + i) as f32);
            }
        }
        f.strike(2, 20.);
        assert!(f.ended());
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 1);
        for _ in 0..TICKS {
            f.feedback(Vec3::ZERO);
        }
        assert_eq!(f.wreck.released, 2);
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 3);
    }
    #[test]
    fn holds_do_not_delay_kills_healing_or_lock_a_second_hit() {
        let mut f = Fight {
            hull: 55,
            ..default()
        };
        f.contact[0] = Vec3::X;
        f.blows(0, 6., 4);
        assert!(!f.active(0));
        assert_eq!(f.hull, 75);
        assert_eq!(f.wreck.stills[0].unwrap().count, 1);
        f.blows(0, 6., 5);
        for _ in 1..TICKS {
            f.feedback(Vec3::ZERO);
            assert!(f.wreck.held(0));
            assert_eq!(f.busted[0], 0.);
            assert!(!f.cues.contains(&Cue::Break));
        }
        f.feedback(Vec3::ZERO);
        assert_eq!(f.wreck.released, 1);
        assert!(!f.wreck.held(0));
        assert_eq!(f.busted[0], DT);
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 1);
        f.wreck.advance(0.5);
        f.blows(1, 16., 4);
        assert_eq!(f.wreck.lead, Some(1));
        assert_eq!(f.hull, 75);
    }
}
