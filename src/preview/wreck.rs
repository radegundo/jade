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
    pub stills: [Option<Exposure>; MAX_FOES],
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
        for i in 0..MAX_FOES {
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

// A single registered crop of the depth-tested image. Never change the camera,
// aim, view model or HUD. Coordinates are in screen heights, with positive Y up.
const MAX_HOLD: f32 = 0.19;
const AFTERGLOW: f32 = 0.145;
const FRAME: usize = 10;
type Print = [Vec4; FRAME + 1];

fn project(at: Vec3, cam: &Transform, lens: Vec2) -> Option<Vec3> {
    let p = cam.rotation.inverse() * (at - cam.translation);
    (p.z < -0.02).then(|| (p.xy() * (lens.x / -p.z)).extend(-p.z))
}

// Pull a peripheral kill into the central field of the print. Preserve the
// regular aim point for direct hits. The live world and camera never move.
fn register(body: Vec3) -> f32 {
    0.18 / body.xy().length().max(0.18)
}

// Target about a third of the picture for an ordinary distant casting.
// A wide fan or off-centre shot can only reduce the enlargement. Preserve
// the anchor, proportions and every visible hit, even on a narrow screen.
fn magnification(body: Vec3, lens: Vec2, sites: &[Vec4]) -> f32 {
    let mut zoom = (0.127 * body.z / lens.x).clamp(1., 12.);
    let bounds = Vec2::new(lens.y, 1.) * 0.5;
    for site in sites {
        let delta = site.xy() - body.xy();
        for axis in 0..2 {
            if delta[axis].abs() > 0.0001 {
                let room = bounds[axis] - delta[axis].signum() * body[axis] * register(body) - 0.04;
                zoom = zoom.min(room / delta[axis].abs());
            }
        }
    }
    zoom.max(1.)
}

#[derive(Default)]
pub(super) struct View {
    stamp: u16,
    lens: Vec2,
    pose: Transform,
    shot: u32,
    image: Print,
}
impl View {
    fn capture(&mut self, f: &Fight, i: usize, s: Exposure, body: Vec3) {
        let lens = self.lens;
        let cam = &self.pose;
        let mut n = 0;
        for &at in &s.sites[..s.count] {
            let Some(site) = project(at, cam, lens) else {
                continue;
            };
            let q = site.xy();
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
        if n == 0 {
            return;
        }
        let zoom = magnification(body, lens, &self.image[1..=n]);
        // Rows 1..=9 are the real contacts (or a core and its twelve rays).
        // Last row registers the centre and the crop against the same lens.
        self.image[FRAME] = body.xy().extend(zoom).extend(register(body));
        self.image[0] = Vec4::new(
            4. * (i + 1) as f32,
            0.,
            n as f32,
            65536. + f32::from(self.stamp),
        );
    }

    pub fn frame(&mut self, f: &Fight, allow: bool, cam: &Transform, lens: Vec2) -> Print {
        let r = &f.wreck;
        let Some(i) = r.lead else {
            *self = Self::default();
            return self.image;
        };
        if self.stamp == r.serial && self.image[0].x == 0. {
            return self.image;
        }
        let body = project(f.centers[i], cam, lens);
        let still = r.stills[i];
        let hide = !allow
            || f.paused
            || f.hull == 0
            || f.damage > 0.27
            || f.centers[i].distance(cam.translation) < 1.65
            || r.elapsed >= MAX_HOLD + AFTERGLOW
            || (still.is_some() && r.elapsed >= MAX_HOLD);
        if self.stamp != r.serial {
            self.stamp = r.serial;
            self.pose = *cam;
            self.lens = lens;
            self.shot = f.serial;
            self.image = Print::default();
            if !hide && let (Some(s), Some(center)) = (still, body) {
                self.capture(f, i, s, center);
            }
        }

        // At running speed the old fixed 1.8-unit limit missed most of the
        // volley. Give a steady run its own budget. A dash, turn, approach
        // under the machine or a substantial aim change releases immediately.
        let stride = (RUN_SPEED * r.elapsed + 0.6).max(1.8);
        if hide
            || self.pose.rotation.dot(cam.rotation).abs() < 0.999
            || self.pose.translation.distance_squared(cam.translation) > stride * stride
            || body.is_none_or(|b| b.xy().distance(self.image[FRAME].xy()) > 0.21)
            // Allow shotgun recoil but release for a scope or aspect change.
            || self.lens.y != lens.y
            || (self.lens.x - lens.x).abs() > 0.1 * self.lens.x
            || self.shot != f.serial
        {
            self.image = Print::default();
        }
        if self.image[0].x == 0. {
            return self.image;
        }
        if let Some(s) = still {
            self.image[0].y = (s.ticks as f32 / TICKS as f32).max(r.elapsed / MAX_HOLD);
        } else if let Some(center) = body
            && f.busted[i] > 0.
            && f.busted[i] < AFTERGLOW
        {
            // Cue::Break and the core have already fired. Drop the held HDR
            // attachment now. Only a narrow burst follows the live camera.
            let mut live = self.image;
            live[0].w = 0.;
            live[0].y = f.busted[i] / AFTERGLOW;
            live[FRAME] = center
                .xy()
                .extend((8. * lens.x / center.z).clamp(0.7, 1.28))
                .extend(0.);
            return live;
        } else {
            self.image = Print::default();
        }
        self.image
    }
}

#[cfg(test)]
mod print_tests {
    use super::*;
    const LENS: Vec2 = Vec2::new(1., 16. / 9.);

    fn distant_volley() -> Fight {
        let center = Vec3::NEG_Z * 60.;
        let mut f = Fight {
            hp: trio([1, 3, 3]),
            centers: [center; MAX_FOES],
            ..default()
        };
        f.pellet_hits(std::array::from_fn(|j| {
            let at = center + Vec3::X * (j as f32 - 4.) * 0.3;
            Some((0, 60., at, j as u32))
        }));
        f
    }

    #[test]
    fn run_keeps_all_nine_contacts_then_releases_to_a_live_burst_on_the_break_tick() {
        let mut f = distant_volley();
        let mut view = View::default();
        for tick in 0..=40 {
            let cam = Transform::from_xyz(tick as f32 * DT * RUN_SPEED, 0., 0.);
            let pic = view.frame(&f, true, &cam, LENS);
            assert!(pic.iter().all(|v| v.is_finite()));
            if tick < 20 {
                assert_eq!(pic[0].w, 65537.);
                assert_eq!(pic[0].z, 9.);
                assert_eq!(pic[0].y, tick as f32 / 20.);
                assert!(pic[FRAME].z > 7.);
                assert_eq!(pic[FRAME].xy(), Vec2::ZERO);
                for (j, point) in pic[1..FRAME].iter().enumerate() {
                    let mapped = point.x * pic[FRAME].z;
                    assert!((mapped - (j as f32 - 4.) * 0.3 * 0.127).abs() < 0.00001);
                }
                assert_eq!(f.encore.pending, 0);
                assert!(!f.cues.contains(&Cue::Break));
            } else {
                assert_eq!(pic[0].w, 0., "the HDR hold must be over");
                assert_eq!(f.encore.pending, 1);
                assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Break).count(), 1);
                if f.busted[0] < AFTERGLOW {
                    assert_eq!(pic[0].x, 4.);
                    assert!((pic[FRAME].x + cam.translation.x / 60.).abs() < 0.00001);
                } else {
                    assert_eq!(pic, Print::default());
                }
            }
            f.feedback(cam.translation);
            f.wreck.advance(DT);
        }
    }

    #[test]
    fn crop_keeps_the_anchor_and_never_throws_a_contact_off_a_narrow_view() {
        for aspect in [0.75, 4. / 3., 16. / 9., 21. / 9.] {
            let lens = Vec2::new(1., aspect);
            let edge = lens.y * 0.5;
            for x in [-edge + 0.07, 0., edge - 0.07] {
                for y in [-0.39, 0., 0.39] {
                    let body = Vec3::new(x, y, 250.);
                    let marks =
                        [-1., 1.].map(|sign| Vec4::new(x + 0.022 * sign, y + 0.025 * sign, 0., 0.));
                    let zoom = magnification(body, lens, &marks);
                    assert!((1.0..=12.0).contains(&zoom));
                    if x == 0. && y == 0. {
                        assert_eq!(zoom, 12.);
                    }
                    for site in marks {
                        let center = body.xy() * register(body);
                        assert!(center.length() <= 0.181);
                        let after = center + (site.xy() - body.xy()) * zoom;
                        assert!(after.x.abs() < edge && after.y.abs() < 0.5);
                    }
                }
            }
            assert_eq!(magnification(Vec3::Z * 4., lens, &[Vec4::ZERO]), 1.);
        }
    }

    #[test]
    fn a_dash_new_shot_or_interruption_cannot_replay_either_phase() {
        for after in [false, true] {
            for reason in 0..7 {
                let mut view = View::default();
                let mut f = distant_volley();
                let origin = Transform::IDENTITY;
                assert_ne!(view.frame(&f, true, &origin, LENS)[0].w, 0.);
                if after {
                    for _ in 0..TICKS {
                        f.feedback(Vec3::ZERO);
                        f.wreck.advance(DT);
                    }
                    assert_ne!(view.frame(&f, true, &origin, LENS)[0].x, 0.);
                }
                let mut cam = origin;
                let mut lens = LENS;
                match reason {
                    0 => cam.translation.x = 8.,
                    1 => f.serial += 1,
                    2 => f.paused = true,
                    3 => f.damage = 0.38,
                    4 => lens.y = 1.,
                    5 => lens.x = 3.,
                    _ => {}
                }
                assert_eq!(view.frame(&f, reason != 6, &cam, lens), Print::default());
                f.paused = false;
                f.damage = 0.;
                f.serial = 0;
                assert_eq!(view.frame(&f, true, &origin, LENS), Print::default());
            }
        }
    }

    #[test]
    fn a_followup_during_cooldown_does_not_restart_the_full_screen_cut() {
        let mut f = distant_volley();
        let mut view = View::default();
        let cam = Transform::IDENTITY;
        assert_ne!(view.frame(&f, true, &cam, LENS)[0].w, 0.);
        for _ in 0..TICKS {
            f.feedback(Vec3::ZERO);
            f.wreck.advance(DT);
        }
        f.contact[1] = f.centers[1];
        f.blows(1, 60., 4);
        assert!(f.wreck.held(1));
        assert_eq!(f.wreck.serial, 1);
        assert_eq!(view.frame(&f, true, &cam, LENS)[0].w, 0.);
        for _ in 0..TICKS {
            f.feedback(Vec3::ZERO);
            f.wreck.advance(DT);
            assert_eq!(view.frame(&f, true, &cam, LENS)[0].w, 0.);
        }
        assert_eq!(f.wreck.released, 2);
        f.wreck.advance(0.15);
        f.contact[2] = f.centers[2];
        f.blows(2, 60., 4);
        assert_eq!(view.frame(&f, true, &cam, LENS)[0].w, 65538.);
    }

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
            hp: trio([hp, 3, 3]),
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
            hp: trio([1, 1, 1]),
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
