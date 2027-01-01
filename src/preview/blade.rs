//! Shrike. Local Y runs from the pommel to the beak. The hands stay
//! 145 mm apart on the grip. All five moving parts share a camera frame.
use super::{geo::Geo, *};

const MM: f32 = 0.00018;
const WRIST: Vec3 = Vec3::new(67., -8., 10.);
const POINT: Vec3 = Vec3::new(-74., 1302., 0.);

// Three fixed groups from the Sculta bench, in works' little-endian JNF1
// format. The film timing lives below so we need no sampled action track.
fn cast(wanted: &str, glove: bool) -> Geo {
    let (mut p, groups, pivot): (&[u8], u8, Vec3) = if wanted == "brace" {
        (include_bytes!("models/works/offhand.jnf"), 1, LEFT_WRIST)
    } else {
        (include_bytes!("models/works/shrike.jnf"), 2, POINT)
    };
    fn read<const N: usize>(p: &mut &[u8]) -> [u8; N] {
        let (a, b) = p.split_at(N);
        *p = b;
        a.try_into().unwrap()
    }
    let count = |p: &mut &[u8]| u16::from_le_bytes(read(p)) as usize;
    let point =
        |p: &mut &[u8]| Vec3::from_array(std::array::from_fn(|_| f32::from_le_bytes(read(p))));
    assert_eq!(read::<4>(&mut p), *b"JNF1");
    assert_eq!(read::<4>(&mut p), [0, groups, 0, 0]);
    assert_eq!(point(&mut p), pivot);
    for _ in 0..groups {
        let (nv, nf) = (count(&mut p), count(&mut p));
        let [frames, n] = read(&mut p);
        assert_eq!(frames, 1);
        let (name, rest) = p.split_at(n as usize);
        p = rest;
        if name == wanted.as_bytes() {
            let v: Vec<_> = (0..nv).map(|_| point(&mut p)).collect();
            let mut g = Geo::default();
            for triangle in 0..nf {
                let [ink] = read(&mut p);
                let face: [Vec3; 3] = std::array::from_fn(|_| v[count(&mut p)]);
                // The original Sculta packet batches the upper glove into
                // the sword. Split at the first palm face to wrap the two
                // wrists around opposite sides of the same handle.
                if (wanted == "frame" && triangle >= 2188) == glove {
                    g.face(&face, ink as usize);
                }
            }
            return g;
        }
        p = &p[12 * nv + 7 * nf + 28..];
    }
    panic!("missing Shrike casting {wanted}")
}
pub(super) fn shape() -> Geo {
    cast("frame", false)
}
pub(super) fn gauntlet() -> Geo {
    cast("frame", true)
}
pub(super) fn sleeve() -> Geo {
    cast("arm", false)
}

/// Camera-space endpoints for the swept edge. The final 242 mm taper
/// slightly toward the spine. The physical strike stays on the aim ray.
pub(super) fn edge(hand: Transform) -> [Vec3; 2] {
    [Vec3::new(-106., 126., 0.), POINT].map(|p| hand.transform_point(p))
}

pub(super) const LEFT_WRIST: Vec3 = Vec3::new(67., -153., -10.);

pub(super) fn offhand() -> Geo {
    cast("brace", false)
}

/// Time in milliseconds, top hand in mm from the eye, then yaw, pitch
/// and edge roll in degrees. The last axis turns the edge in the grip.
/// Keys are timed to two separate events, the cut and the catch.
#[derive(Clone, Copy)]
struct Key(f32, [f32; 3], [f32; 3]);
const READY: Key = Key(0., [118., -108., -493.], [38., 30., -6.]);
// Load near the right shoulder. Push the cross forward, let the blade
// overtake the hands, finish low outside the left hip and gather it back.
const CUT: &[Key] = &[
    READY,
    Key(31., [178., -82., -460.], [58., 43., -8.]),
    Key(51., [207., -57., -486.], [54., 54., -17.]),
    Key(72., [172., -51., -544.], [17., 39., -25.]),
    Key(92., [101., -87., -602.], [-21., 17., -34.]),
    Key(116., [5., -147., -591.], [-48., -9., -31.]),
    Key(156., [-97., -200., -544.], [-69., -29., -13.]),
    Key(204., [-117., -193., -487.], [-67., -33., 6.]),
    Key(265., [-90., -166., -483.], [-51., -26., 17.]),
    Key(317., [-52., -152., -482.], [-35., -17., 22.]),
    Key(390., [48., -164., -482.], [9., -6., 15.]),
    Key(461., [129., -119., -496.], [41., 29., -8.]),
    Key(521., READY.1, READY.2),
];
// From the low left finish, drive the rear hand and lift the short edge.
// The tip follows through over the lead shoulder before the elbows fold.
const LIFT: &[Key] = &[
    READY,
    Key(36., [-70., -184., -491.], [-53., -19., 16.]),
    Key(57., [-96., -160., -553.], [-41., -8., 12.]),
    Key(77., [-80., -119., -584.], [-12., 7., 7.]),
    Key(92., [-56., -81., -617.], [11., 15., -3.]),
    Key(118., [48., -33., -570.], [36., 34., -12.]),
    Key(158., [170., -39., -486.], [64., 50., -22.]),
    Key(202., [204., -53., -453.], [74., 54., -13.]),
    Key(275., [165., -87., -474.], [62., 38., -3.]),
    Key(339., [111., -114., -496.], [35., 28., -8.]),
    Key(424., READY.1, READY.2),
];
// Receive on the strong third by the guard. A missed parry eases down
// without the recoil and outward beat of a successful deflection.
const BRACE: &[Key] = &[
    READY,
    Key(20., [164., -89., -521.], [12., 45., -22.]),
    Key(46., [168., -98., -559.], [-47., 24., -35.]),
    Key(74., [165., -104., -565.], [-51., 27., -37.]),
    Key(138., [154., -99., -551.], [-46., 25., -35.]),
    Key(189., [157., -86., -514.], [-34., 25., -25.]),
    Key(261., [156., -98., -473.], [15., 36., -6.]),
    Key(328., [116., -114., -488.], [41., 27., -6.]),
    Key(392., READY.1, READY.2),
];
const DEFLECT: &[Key] = &[
    READY,
    Key(18., [158., -101., -543.], [-50., 26., -39.]),
    Key(45., [151., -119., -478.], [-57., 32., -47.]),
    Key(81., [169., -70., -544.], [-34., 28., -60.]),
    Key(117., [229., -44., -592.], [15., 36., -35.]),
    Key(178., [239., -81., -506.], [66., 43., -16.]),
    Key(252., [165., -111., -459.], [55., 33., -3.]),
    Key(328., [107., -107., -501.], [34., 28., -6.]),
    Key(435., READY.1, READY.2),
];

#[derive(Default, Clone, Copy)]
pub(super) enum Action {
    #[default]
    Rest,
    Cut,
    Lift,
    Brace,
    Deflect,
}
#[derive(Clone, Copy)]
pub(super) struct Motion {
    from: Key,
    from_drift: f32,
    action: Action,
    age: f32,
    pub contact: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            from: READY,
            from_drift: 1.,
            action: Action::Rest,
            age: 0.,
            contact: false,
        }
    }
}

impl Motion {
    pub fn tick(&mut self, dt: f32) {
        self.age = (self.age + dt).min(1.);
    }
    pub fn start(&mut self, action: Action) {
        // Redirect from the current hand position, including at mid-cut
        // parries and held-input links, without passing through idle.
        self.from = self.at(0.);
        self.from_drift = self.drift(self.age);
        self.action = action;
        self.age = 0.;
        self.contact = false;
    }
    fn drift(&self, age: f32) -> f32 {
        if matches!(self.action, Action::Rest) {
            return 1.;
        }
        // Inherit the previous share of running, turning or reaching for
        // the line, even across a mid-cut parry. Square up before contact.
        self.from_drift * tail(age, 0.044) + ease((age - 0.18) / 0.28)
    }
    fn at(&self, trail: f32) -> Key {
        let keys = match self.action {
            Action::Rest => return READY,
            Action::Cut => CUT,
            Action::Lift => LIFT,
            Action::Brace => BRACE,
            Action::Deflect => DEFLECT,
        };
        let mut ms = (self.age - trail).max(0.) * 1000.;
        // A blade bites briefly on a real hit. Empty swings flow through.
        if self.contact {
            let since = (ms - 91.667).max(0.);
            ms -= since.min(24.) * 0.72 * tail((since - 24.).max(0.), 121.);
        }
        let i = keys.partition_point(|k| k.0 < ms).clamp(1, keys.len() - 1);
        let dt = keys[i].0 - keys[i - 1].0;
        let t = sat((ms - keys[i - 1].0) / dt);
        let value = |axis: fn(Key) -> [f32; 3]| {
            let at = |j| Vec3::from_array(axis(if j == 0 { self.from } else { keys[j] }));
            let rate = |j: usize| {
                if j == 0 || j + 1 == keys.len() {
                    Vec3::ZERO
                } else {
                    (at(j + 1) - at(j - 1)) / (keys[j + 1].0 - keys[j - 1].0)
                }
            };
            (at(i - 1).lerp(at(i), ease(t))
                + (rate(i - 1) * (1. - t) - rate(i) * t) * (dt * t * (1. - t)))
                .to_array()
        };
        Key(0., value(|k| k.1), value(|k| k.2))
    }
    pub fn pose(&self, trail: f32, lower: f32, calm: bool, drift: Vec3, turn: Vec3) -> Transform {
        let key = self.at(trail);
        let mut h = Vec3::from_array(key.1);
        let mut angle = Vec3::from_array(key.2);
        if calm {
            h = Vec3::from_array(READY.1).lerp(h, 0.14) + Vec3::new(21., -12., 0.);
            angle = Vec3::from_array(READY.2).lerp(angle, 0.115);
        } else {
            // With the hands extended, the cutting edge owns the aim line.
            let weight = self.drift(self.age - trail);
            h += drift * weight;
            angle += turn * weight;
        }
        h = h.lerp(Vec3::new(251., -526., -537.), lower);
        angle = angle.lerp(Vec3::new(27., -38., -13.), lower);
        let q = Quat::from_rotation_y(-angle.x.to_radians())
            * Quat::from_rotation_x((angle.y - 90.).to_radians())
            * Quat::from_rotation_y(angle.z.to_radians());
        Transform::from_translation(h * MM)
            .with_rotation(q)
            .with_scale(Vec3::splat(MM))
    }
}

pub(super) fn grip(mut hand: Transform) -> Transform {
    hand.rotation *= Quat::from_rotation_y(74_f32.to_radians());
    hand
}

pub(super) fn support(mut hand: Transform) -> Transform {
    hand.rotation *= Quat::from_rotation_y(148_f32.to_radians());
    hand
}

// Each elbow follows a separate arc. Keep the 278 mm sleeves rigid and
// attach the cuffs directly to the wrist bearings on their respective hands.
pub(super) fn arm_at(hand: Transform, left: bool) -> Transform {
    let pin = hand.transform_point(if left { LEFT_WRIST } else { WRIST });
    let p = pin / MM;
    let elbow = if left {
        Vec3::new(-309., -471., -133.)
    } else {
        Vec3::new(316., -514., -145.)
    };
    let delta = elbow - p;
    let axis = Vec3::new(
        delta.x,
        delta.y.min(-155.),
        delta.z.clamp(48., (p.z.abs() - 131.).max(48.)),
    )
    .normalize();
    // Keep the cuff on its own side of the grip even with crossed wrists.
    let socket = if left { LEFT_WRIST } else { WRIST };
    let out = hand.rotation * Vec3::new(socket.x, 0., socket.z).normalize();
    let axis = (axis + out * (0.295 - axis.dot(out)).max(0.)).normalize();
    Transform::from_translation(pin)
        .with_rotation(Quat::from_rotation_arc(Vec3::Z, axis))
        .with_scale(hand.scale)
}
pub(super) fn arm(hand: Transform) -> Transform {
    arm_at(grip(hand), false)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn at(action: Action, time: f32, down: f32, calm: bool) -> Transform {
        let mut motion = Motion::default();
        motion.start(action);
        motion.tick(time);
        motion.pose(0., down, calm, Vec3::ZERO, Vec3::ZERO)
    }
    fn same(a: Transform, b: Transform) {
        assert!(a.translation.distance(b.translation) < 1e-6);
        assert!(a.rotation.dot(b.rotation).abs() > 0.99999);
    }
    #[test]
    fn both_cuts_and_the_block_pass_over_the_sight_at_contact() {
        for (action, age) in [
            (Action::Cut, 11. / 120.),
            (Action::Lift, 11. / 120.),
            (Action::Brace, 0.055),
            (Action::Deflect, 0.045),
        ] {
            let hand = at(action, age, 0., false);
            let inv = hand.rotation.inverse();
            let origin = inv * (-hand.translation / MM);
            let dir = inv * Vec3::NEG_Z;
            let on = origin - dir * (origin.z / dir.z);
            assert!(on.x.abs() < 62. && (155.0..430.).contains(&on.y), "{on:?}");
            same(at(action, 0.56, 0., false), at(Action::Rest, 0., 0., false));
        }
    }
    #[test]
    fn a_follow_through_can_be_redirected_from_any_caught_or_cut_position() {
        for previous in [Action::Cut, Action::Lift, Action::Brace, Action::Deflect] {
            for next in [Action::Cut, Action::Lift, Action::Brace, Action::Deflect] {
                for i in 0..55 {
                    let mut motion = Motion::default();
                    motion.start(previous);
                    motion.tick(i as f32 / 120.);
                    let cast = |m: &Motion| {
                        m.pose(
                            0.,
                            0.,
                            false,
                            Vec3::new(68., -66., -12.),
                            Vec3::new(6., -9., 0.),
                        )
                    };
                    let before = cast(&motion);
                    motion.start(next);
                    same(before, cast(&motion));
                    motion.tick(0.05);
                    same(
                        cast(&motion),
                        motion.pose(0., 0., false, Vec3::ZERO, Vec3::ZERO),
                    );
                }
            }
        }
    }
    #[test]
    fn bearings_track_and_both_castings_clear_the_camera_and_stow_below_view() {
        let groups = [shape(), gauntlet(), sleeve(), offhand(), sleeve()];
        for group in &groups {
            group.verify();
        }
        assert_eq!(groups[0].pos.len(), 2188 * 3);
        assert_eq!(groups[1].pos.len(), 1372 * 3);
        assert_eq!(groups[3].pos.len(), 1600 * 3);
        for tick in 0..=66 {
            for (action, low, calm) in [
                (Action::Cut, 0., false),
                (Action::Lift, 0., false),
                (Action::Brace, 0., false),
                (Action::Deflect, 0., false),
                (Action::Cut, 0., true),
                (Action::Brace, 0., true),
                (Action::Lift, 1., false),
            ] {
                let h = at(action, tick as f32 / 120., low, calm);
                let l = support(h);
                let parts = [h, grip(h), arm(h), l, arm_at(l, true)];
                assert!(
                    parts[1]
                        .transform_point(WRIST)
                        .distance(parts[2].translation)
                        < 1e-6
                );
                assert!(
                    parts[3]
                        .transform_point(LEFT_WRIST)
                        .distance(parts[4].translation)
                        < 1e-6
                );
                for (mesh, part) in groups.iter().zip(parts) {
                    for p in &mesh.pos {
                        let v = part.transform_point(Vec3::from_array(*p));
                        assert!(v.is_finite() && v.z < -0.02);
                        if low == 1. {
                            assert!(v.y < 0.49 * v.z);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn idle_and_low_motion_leave_the_central_target_visible() {
        let body = shape();
        for action in [
            Action::Rest,
            Action::Cut,
            Action::Lift,
            Action::Brace,
            Action::Deflect,
        ] {
            for i in 0..64 {
                let h = at(action, i as f32 / 120., 0., true);
                for &p in &body.pos {
                    let v = h.transform_point(Vec3::from_array(p));
                    assert!(v.x * v.x + v.y * v.y > (0.055 * v.z).powi(2), "{v:?}");
                }
            }
        }
    }
}
