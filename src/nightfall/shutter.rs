//! Short, movement-driven exposure. Bevy samples the depth and velocity of
//! the rendered meshes. The ink HUD is composited afterwards, outside the pass.
use super::*;
use bevy::post_process::motion_blur::MotionBlur;

pub(super) fn lens() -> MotionBlur {
    MotionBlur {
        shutter_angle: 0.,
        samples: 3,
    }
}

#[derive(Default)]
pub(super) struct Exposure {
    previous: Option<(Transform, f32)>,
}
impl Exposure {
    fn sample(&mut self, camera: Transform, age: f32, dt: f32, live: bool) -> f32 {
        if !live || !(0.0001..=0.08).contains(&dt) {
            self.previous = None;
            return 0.;
        }
        let Some((old, before)) = self.previous.replace((camera, age)) else {
            return 0.;
        };
        let travel = camera.translation.distance(old.translation);
        let turn = camera.rotation.angle_between(old.rotation).abs();
        // Never expose a restart, a station switch, a warp or an abrupt snap.
        // Fixed steps can straddle two presentation frames at high refresh rates.
        let top_speed = RUN_SPEED + 2. * DASH_RANGE / BURST;
        if age < before || travel > top_speed * (dt + DT) || turn > 0.63 {
            return 0.;
        }
        let speed = travel / dt;
        let running = ease(speed / RUN_SPEED);
        let lunging = ease((speed - RUN_SPEED) / (2. * RUN_SPEED));
        let turning = ease(turn / (3.4 * dt));
        let shutter = 0.12 + (0.32 * running + 0.32 * lunging).max(0.44 * turning);
        // Cap the exposure on a slow GPU. A late frame shouldn't turn a dodge
        // into a long smear. Also limit the angular span of a fast flick.
        shutter * (1. / (60. * dt)).min(1.) * (0.095 / turn.max(0.095))
    }
}

// sync_camera_to_player supplies a fresh, upright look direction each frame.
// Rotate around that exact sight line. Neither the aim ray nor the HUD moves.
fn tilt(camera: &mut Transform, radians: f32, opt: &Options, playing: bool) {
    if playing && opt.prefs.lens && !opt.calm && radians != 0. {
        camera.rotate_local_z(radians);
    }
}

pub(super) fn expose(
    f: Res<Fight>,
    opt: Res<Options>,
    book: Res<profile::Book>,
    window: Single<&Window, With<PrimaryWindow>>,
    clock: Res<Time>,
    mut camera: Single<(&mut Transform, &mut MotionBlur), With<Camera3d>>,
    mut state: Local<Exposure>,
) {
    let playing = window.focused
        && !book.screen.stop_input
        && !book.title
        && !book.desk.open
        && !f.paused
        && !f.ended();
    tilt(&mut camera.0, f.slide.bank, &opt, playing);
    let live = opt.prefs.blur && !opt.calm && playing;
    let angle = state.sample(*camera.0, f.age, clock.delta_secs(), live);
    camera.1.shutter_angle = angle;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_bank_preserves_the_aim_ray_and_respects_the_lens_and_comfort_controls() {
        for aim in [
            Vec3::X,
            Vec3::new(1., -0.8, 1.53),
            Vec3::new(-1., 0.7, -1.58),
        ] {
            let start = Transform::from_xyz(13., 14., 7.).looking_to(aim, Vec3::Z);
            let mut opt = Options::default();
            opt.prefs.blur = false;
            for (play, lens, calm) in [
                (true, true, false),
                (true, false, false),
                (true, true, true),
                (false, true, false),
            ] {
                opt.prefs.lens = lens;
                opt.calm = calm;
                let mut tr = start;
                tilt(&mut tr, 0.055, &opt, play);
                assert!(tr.forward().distance(*start.forward()) < 0.000001);
                assert_eq!(tr.translation, start.translation);
                if play && lens && !calm {
                    assert!(tr.up().dot(*start.left()) > 0.05);
                } else {
                    assert_eq!(tr, start);
                }
            }
        }
    }

    fn measure(speed: f32, yaw: f32, fps: f32) -> f32 {
        let mut exposure = Exposure::default();
        let dt = 1. / fps;
        assert_eq!(exposure.sample(Transform::IDENTITY, 1., dt, true), 0.);
        exposure.sample(
            Transform::from_xyz(speed * dt, 0., 0.).with_rotation(Quat::from_rotation_z(yaw * dt)),
            1. + dt,
            dt,
            true,
        )
    }
    #[test]
    fn run_turn_and_lunge_have_distinct_capped_exposures() {
        let still = measure(0., 0., 60.);
        let run = measure(RUN_SPEED, 0., 60.);
        let whip = measure(0., 4., 60.);
        let lunge = measure(120., 0., 60.);
        assert!(still < run && run < whip && whip < lunge && lunge < 0.8);
        assert!(measure(0., 18., 60.) < whip);
        assert!((measure(120., 0., 30.) * 2. - lunge).abs() < 0.0001);
        assert_eq!(measure(120., 0., 120.), lunge);
    }
    #[test]
    fn cuts_stalls_and_return_from_a_menu_have_no_trail() {
        let mut e = Exposure::default();
        let a = Transform::IDENTITY;
        assert_eq!(e.sample(a, 1., DT, true), 0.);
        assert!(e.sample(a, 2., DT, true) > 0.);
        assert_eq!(e.sample(a, 0., DT, true), 0.);
        assert_eq!(e.sample(a, 0.1, DT, false), 0.);
        assert_eq!(e.sample(a, 0.2, DT, true), 0.);
        assert_eq!(e.sample(a, 0.3, 0.12, true), 0.);
        assert_eq!(e.sample(a, 0.4, DT, true), 0.);
        assert_eq!(measure(900., 0., 60.), 0.);
        assert_eq!(measure(0., 60., 60.), 0.);
    }
}
