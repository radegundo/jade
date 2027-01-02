//! All distances on the receiver are millimetres. The left arm solves in
//! camera space, so the latch follows the gun even during a dash or a turn.
use super::{geo::*, *};
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) mod furnace;

const CHAMBER: Vec3 = Vec3::new(-17., 2., -168.);
const AXLE: Vec3 = Vec3::new(0., 3., -188.);
const RELEASE: f32 = 0.20;
// Only the closed-gun lead-in changes. Keep the audible seat at 16 left
// and the whole latch, loader withdrawal and recovery on the original clock.
pub(super) const KESTREL_TURN: u16 = 24;
const SEATED: f32 = 0.78;
const VENT: f32 = 0.135;
const EXTRACTION: f32 = 0.175;

/// Map the fixed simulation clock to a common mechanical lock point. The
/// last 16 ticks are always the seat sound, the follow-through and recovery.
#[derive(Clone, Copy)]
pub(super) struct Stroke {
    slot: usize,
    u: f32,
    open: f32,
    catch: f32,
    resumed_at: f32,
}

impl Stroke {
    pub fn current(f: &Fight, opt: &Options) -> Option<Self> {
        let slot = f.weapon_slot();
        let left = f.supply.held_loading(slot);
        if left == 0 || opt.calm || f.ended() {
            return None;
        }
        let mut stroke = Self::at(slot, left);
        if slot == 6 && f.supply.rifle_index != 0 {
            stroke.resumed_at = Self::at(slot, f.supply.rifle_index).u;
        }
        Some(stroke)
    }

    pub(super) fn at(slot: usize, left: u16) -> Self {
        let left = left as f32;
        let u = if left > 16. && slot == 0 {
            let travel = (supply::LOAD[0] - KESTREL_TURN) as f32 - 16.;
            0.72 * (1. - (left - 16.) / travel).max(0.)
        } else if left > 16. {
            0.72 * (1. - (left - 16.) / (supply::LOAD[slot] as f32 - 16.))
        } else {
            1. - 0.28 * left / 16.
        };
        Self::new(slot, u)
    }

    fn new(slot: usize, u: f32) -> Self {
        Self {
            slot,
            u,
            open: ease(u / 0.28) * tail(u - 0.72, 0.24),
            catch: ease((u - 0.65) / 0.07) * tail(u - 0.72, 0.12),
            resumed_at: 0.,
        }
    }

    /// The socket closes before the wrist returns. Pitch, yaw, and roll have
    /// separate peaks so each movement reads even at the 640×360 art scale.
    pub fn wrist(self, t: &mut Transform) {
        let Self {
            u,
            slot,
            open: o,
            catch: k,
            ..
        } = self;
        let flick = ease(u / 0.16) * tail(u - 0.16, 0.16);
        let lock = ease((u - 0.72) / 0.11) * tail(u - 0.83, 0.17);
        let draw = ease((u - 0.10) / 0.31) * tail(u - 0.45, 0.27);
        let (shift, angle) = match slot {
            // Kestrel. Flick the cylinder out and snap it back under the thumb.
            0 => (
                [
                    -49. * o + 16. * lock,
                    27. * o + 18. * flick - 11. * k,
                    34. * draw,
                ],
                [
                    0.20 * o + 0.18 * flick - 0.11 * k,
                    0.32 * o,
                    -0.83 * o - 0.32 * flick + 0.21 * lock,
                ],
            ),
            // Grapnel. Break it high, then drop the stock out from
            // under the right case as both rims leave the extractor.
            // Use the fork clock so the loading hand follows at any speed.
            1 => {
                let clear = ease((self.fork() - 0.116) / 0.109) * tail(self.fork() - 0.246, 0.098);
                (
                    [
                        -60. * o,
                        42. * o + 21. * flick - 18. * lock - 92. * clear,
                        -18. * draw + 19. * k,
                    ],
                    [
                        0.22 * o + 0.17 * flick - 0.22 * lock - 0.12 * clear,
                        0.10 * o,
                        -0.50 * o + 0.14 * lock,
                    ],
                )
            }
            // Riveter. Rotate the feed rail up to accept the strip from the left.
            2 => (
                [-20. * o, 23. * o - 8. * k, 26. * o - 13. * lock],
                [0.06 * o, 0.42 * o - 0.14 * k, -1.03 * o + 0.12 * lock],
            ),
            3 => return furnace::wrist(t, u),
            // Dynamo. Pivot the forks up to catch a quarter-turn contact.
            4 => (
                [-39. * o + 12. * k, 29. * o + 11. * draw, 41. * draw],
                [
                    0.26 * o - 0.12 * k,
                    0.26 * o,
                    -0.64 * o - 0.29 * draw + 0.10 * lock,
                ],
            ),
            // Sawbill. Show the broad side of the wheel as it comes off the axle.
            5 => (
                [-29. * o, 12. * o + 14. * k, 45. * o - 19. * lock],
                [0.08 * o, 0.71 * o - 0.11 * k, -0.28 * o - 0.22 * flick],
            ),
            // Trestle. Cant the receiver toward the left hand; turn the side
            // chamber into view, then re-shoulder only after the bolt locks.
            6 => {
                let chamber = ease((u - 0.12) / 0.16) * tail(u - 0.33, 0.14);
                let seat = ease((u - 0.69) / 0.12) * tail(u - 0.84, 0.13);
                (
                    [
                        -46. * o + 8. * seat,
                        25. * o + 12. * chamber - 9. * seat,
                        28. * o + 16. * lock,
                    ],
                    [
                        0.13 * o - 0.20 * seat,
                        0.25 * o - 0.08 * seat,
                        -0.91 * o + 0.26 * lock,
                    ],
                )
            }
            // Bellows. Compress, breathe in, and lock the pressure lever.
            _ => (
                [
                    -58. * o,
                    29. * o - 23. * flick + 17. * draw,
                    -41. * flick + 44. * draw - 32. * k,
                ],
                [
                    0.10 * o - 0.18 * flick + 0.09 * draw,
                    -0.21 * o,
                    0.37 * o - 0.24 * k,
                ],
            ),
        };
        t.translation += Vec3::from_array(shift) * 0.001;
        t.rotation *= Quat::from_euler(EulerRot::YXZ, angle[1], angle[0], angle[2]);
    }

    // Retiming keeps the fork, cups and both shell rims on a single clock.
    pub fn fork(self) -> f32 {
        if self.u < 0.72 {
            0.348 * self.u / 0.72
        } else {
            0.348 + 0.252 * (self.u - 0.72) / 0.28
        }
    }

    pub fn drum(self, mut drum: Transform) -> Transform {
        let out = ease(self.u / 0.26) * tail(self.u - 0.75, 0.16);
        drum.translation += Vec3::new(-76. * out, -5. * out, 13. * out);
        drum.rotation *= Quat::from_rotation_z(TAU * ease((self.u - 0.12) / 0.35));
        drum
    }

    /// Keep a hinge at its physical pivot, rather than revolving the whole
    /// component around the origin of the player's hand.
    pub fn part(self, g: &works::Group) -> Transform {
        let Self {
            slot,
            u,
            open: o,
            catch: k,
            ..
        } = self;
        if slot == 1 {
            return g.sample(self.fork());
        }
        let mut t = g.sample(0.);
        let pivot =
            |pos: Vec3, q: Quat| Transform::from_translation(pos - q * pos).with_rotation(q);
        let side = if matches!(g.name, "port" | "portVent" | "left" | "leftTip" | "valveL") {
            -1.
        } else {
            1.
        };
        let pull = ease((u - 0.12) / 0.21) * tail(u - 0.75, 0.12);
        match (slot, g.name) {
            (2, "feeder") => t.translation.x -= 19. * o,
            (2, "hammer" | "ratchet" | "buffer") => t.translation.z += 32. * pull - 5. * k,
            (3, name) => return furnace::part(name, u),
            (4, "left" | "leftTip" | "right" | "rightTip") => {
                t = pivot(
                    Vec3::new(side * 24., 0., -141.),
                    Quat::from_rotation_y(-side * 0.24 * o),
                )
            }
            (4, "coil") => {
                t = pivot(
                    Vec3::Y,
                    Quat::from_rotation_z(TAU * ease((u - 0.15) / 0.68)),
                )
            }
            (5, "wheel") => {
                // Brake before the hand arrives. The wheel is stationary
                // at both handoffs and only spins again on the next shot.
                t = pivot(AXLE, Quat::from_rotation_x(TAU * ease(u / RELEASE)));
            }
            (5, "carriage") => t.translation.z += 48. * pull,
            (5, "port" | "starboard") => t.translation.x += side * 21. * o,

            (6, "barrel" | "brake") => {
                // Short recoil of the inner tube. The shroud stays planted.
                t.translation.z += 38. * ease(u / 0.038) * tail(u - 0.045, 0.12);
            }
            (6, "port" | "portVent" | "bolt" | "handle") => {
                let extract = ease((u - 0.075) / 0.16);
                let close = ease((u - 0.71) / 0.145);
                let slide = extract * (1. - close);
                let lift = ease((u - 0.05) / 0.08) * tail(u - 0.805, 0.125);
                if g.name == "handle" {
                    t = pivot(
                        Vec3::new(-24., 1., -134.),
                        Quat::from_rotation_z(-0.65 * lift),
                    );
                }
                t.translation.z += 84. * slide;
            }
            (6, "starboard" | "starboardVent") => t.translation.z += 9. * k,
            (6, "smokeA" | "smokeB" | "smokeC") => {
                // Three drifting puffs leave the port in sequence. Positive X
                // on the rolled gun points down, so vent across the left rail.
                let n = match g.name {
                    "smokeA" => 0.,
                    "smokeB" => 1.,
                    _ => 2.,
                };
                let age = ((u - VENT - n * 0.066) / 0.49).clamp(0., 1.);
                let curl = (age * 5.2 + n * 2.1).sin();
                let fade = ease(age / 0.148) * tail(age - 0.56, 0.44);
                t.translation = Vec3::new(
                    -31. - 86. * age + curl * 15. * age,
                    8. + 98. * age + 14. * n * age,
                    -184. + n * 9. + 20. * curl * age,
                );
                t.rotation = Quat::from_euler(
                    EulerRot::XYZ,
                    1.14 + 0.76 * age,
                    -0.5 + 0.9 * curl,
                    n * 1.1 + age * 1.8,
                );
                t.scale = Vec3::new(1.2, 0.93, 1.58) * ((0.8 + 3.2 * age) * fade);
            }
            (6, "spentCase") => {
                let age = ((u - EXTRACTION) / 0.39).clamp(0., 1.);
                t.translation = Vec3::new(
                    -21. - 226. * age,
                    6. + 166. * age - 375. * age * age,
                    -174. + 131. * age,
                );
                t.rotation = Quat::from_euler(EulerRot::XYZ, 6.7 * age, -2.95 * age, 3.1 * age);
                t.scale = Vec3::splat(ease(age / 0.04) * tail(age - 0.8, 0.2));
            }
            (6, "liveRound") => t = self.feed(Transform::IDENTITY),
            (6, "dial") => {
                t = pivot(
                    Vec3::new(0., 85., -27.),
                    Quat::from_rotation_y(FRAC_PI_2 * k),
                )
            }
            (7, "valveL" | "valveR") => {
                t = pivot(
                    Vec3::new(side * 40., 69., -52.),
                    Quat::from_rotation_z(side * 0.94 * o),
                )
            }
            (7, "needle") => {
                t = pivot(
                    Vec3::new(-5., 39., 75.),
                    Quat::from_rotation_z(1.24 * pull - 0.37 * k),
                )
            }
            (7, _) if g.name.starts_with("pleat") || g.name == "horn" => {
                let weight = match g.name {
                    "pleat3" => 0.18,
                    "pleat2" => 0.36,
                    "pleat1" => 0.54,
                    "pleat0" => 0.72,
                    _ => 1.,
                };
                t.translation.z = weight * (45. * o - 83. * pull + 47. * k);
            }
            _ => {}
        }
        t
    }

    /// The last few centimetres are straight along the feed axis. A spent
    /// packet peels away earlier, under gravity, with its own rotation.
    pub fn holding(self) -> bool {
        if self.slot == 3 {
            return (furnace::LIFT..0.93).contains(&self.u);
        }
        (0.26..0.94).contains(&self.u)
    }
    pub fn inserting(self) -> bool {
        (0.26..SEATED).contains(&self.u)
    }

    pub fn detached(self, group: &works::Group) -> bool {
        match (self.slot, group.name) {
            (5, "wheel") => (RELEASE..SEATED).contains(&self.u),
            // Smoke and brass that left the port stay behind when stowed.
            // A swap before the port opens still owes the whole extraction.
            (6, "spentCase") => self.resumed_at > EXTRACTION,
            (6, "smokeA" | "smokeB" | "smokeC") => self.resumed_at > VENT,
            _ => false,
        }
    }
    fn socket(self) -> (Vec3, Vec3) {
        match self.slot {
            0 => (Vec3::new(-76., -24., 45.), Vec3::Z),
            2 => (Vec3::new(-53., -33., -123.), Vec3::NEG_X),
            3 => (furnace::SEAT, Vec3::Z),
            4 => (Vec3::new(-45., 20., -100.), Vec3::NEG_X),
            5 => (AXLE, Vec3::NEG_X),
            6 => (CHAMBER, Vec3::NEG_X),
            _ => (Vec3::new(0., 41., 78.), Vec3::Z),
        }
    }

    pub fn eject(self, gun: Transform) -> Option<Transform> {
        if !(RELEASE..0.54).contains(&self.u) || self.slot == 1 {
            return None;
        }
        let a = (self.u - RELEASE) / 0.30;
        let (seat, out) = self.socket();
        let flight = (a - 0.20).max(0.);
        // A rolled receiver changes the initial impulse, never gravity.
        let at = seat
            + out * (a * 93.)
            + gun.rotation.inverse()
                * Vec3::new(
                    -156. * flight,
                    43. * flight - 730. * flight * flight,
                    26. * flight,
                );
        Some(
            Transform::from_translation(at).with_rotation(Quat::from_euler(
                EulerRot::XYZ,
                flight * 3.,
                flight * 1.8,
                -flight * 2.,
            )),
        )
    }

    // During a heavy hand load the cable runs from the loading wrist. The
    // other tools still yield the hand to the separate winch as before.
    pub fn loading_hand(self, free: bool, gun: Transform) -> Option<Transform> {
        (self.slot != 1 && (free || matches!(self.slot, 3 | 6)) && self.holding())
            .then(|| self.grip(gun))
    }
    pub fn grip(self, gun: Transform) -> Transform {
        // Seat the thumb under the near rim. The charge can turn inside
        // the gripper without sending the elbow over the sight.
        if self.slot == 3 {
            return furnace::grip(self.u, gun);
        }
        let feed = self.feed(gun);
        let back = gun.rotation.inverse();
        let palm = back * Quat::from_euler(EulerRot::XYZ, -0.15, 0.12, 0.43 + 0.16 * self.catch);
        let edge = match self.slot {
            0 => Vec3::new(-15., -14., 6.),
            2 => Vec3::new(-18., -1., 18.),
            4 => Vec3::new(-17., -3., 8.),
            // Push against the near hub, clear of the tooth ring.
            5 => Vec3::new(-33., -6., 1.),
            6 => Vec3::new(-8., -7., 3.),
            _ => Vec3::new(-20., -12., 10.),
        };
        let contact = feed.transform_point(edge);
        let thumb = Vec3::new(-38., 14., 22.);
        Transform::from_translation(contact - palm * thumb).with_rotation(palm)
    }

    pub fn feed(self, gun: Transform) -> Transform {
        if self.slot == 3 {
            return furnace::feed(self.u, gun);
        }
        let (seat, out) = self.socket();
        let u = self.u;
        let retreat = ease((u - 0.74) / 0.20);
        let bank = tail(u - 0.28, 0.28) + retreat;
        let slide = tail(u - 0.55, 0.17) + ease((u - SEATED) / 0.10);
        let close = seat + out * (slide * 82.);
        let low = Vec3::new(-0.175, -0.314, -0.29);
        let at = gun.transform_point(close).lerp(low, bank)
            + Vec3::new(-0.054, 0.021, 0.) * (4. * bank * (1. - bank));
        let twist = match self.slot {
            0 => -0.72,
            4 => FRAC_PI_2,
            5 => -0.82,
            7 => 0.93,
            _ => 0.,
        } * tail(u - 0.34, 0.38);
        let mut load = Transform::from_translation(
            gun.rotation.inverse() * (at - gun.translation) / gun.scale,
        )
        .with_rotation(
            Quat::from_euler(EulerRot::XYZ, -0.26 * bank, 0.20 * bank, 0.41 * bank)
                * Quat::from_axis_angle(out, twist),
        );
        if self.slot == 6 {
            load.scale = Vec3::splat(ease((u - 0.34) / 0.06) * tail(u - 0.72, SEATED - 0.72));
        }
        load
    }
}

/// Attachments travel in receiver space. Keep the glove separate from the
/// cassette so the fingers can come back empty after the locking click.
pub(super) fn charge(slot: usize, spent: bool) -> Geo {
    let mut m = Geo::default();
    let bright = if spent { SHADE } else { HONEY };
    let band = if spent { DUSK } else { LIVERY };
    match slot {
        0 => {
            m.wheel([0., 0., 4.], 29., 8., 7., 12, DECK);
            m.wheel([0., 0., 10.], 10., 0., 10., 8, WINE);
            for j in 0..6 {
                let x = Vec2::from_angle(TAU * j as f32 / 6.) * 19.;
                m.wheel(
                    [x.x, x.y, -14.],
                    6.9,
                    if spent { 5. } else { 0. },
                    32.,
                    8,
                    BRONZE,
                );
                m.wheel([x.x, x.y, 8.], 7.7, 0., 4., 8, bright);
                m.wheel([x.x, x.y, 11.], 3., 0., 2., 6, BLACK);
            }
        }
        2 => {
            m.slab([0., 0., 0.], [17., 43., 88.], 4., WINE);
            for i in 0..6 {
                let z = 13. * i as f32 - 33.;
                m.slab([-11., 0., z], [7., 46., 8.], 1., BRONZE);
                m.slab([-12., 19., z], [9., 10., 10.], 2., bright);
            }
            m.slab([-13., -18., 0.], [8., 11., 91.], 2., SHADE);
        }
        3 => return furnace::cassette(if spent { 0 } else { supply::CLIP[3] }),
        4 => {
            m.slab([0., 0., 0.], [33., 44., 72.], 6., BLACK);
            for z in [-22., -7., 8., 23.] {
                m.slab([-17., 0., z], [11., 37., 9.], 3., bright);
                m.slab([0., 21., z], [30., 6., 9.], 2., BRONZE);
            }
            m.slab([-19., 0., 0.], [11., 12., 76.], 3., WINE);
        }
        5 => {
            // Use the mounted blade on both sides of the exchange. Its authored
            // vertices are in receiver space, while a loose part spins about its hub.
            let wheel = works::GROUPS
                .iter()
                .find(|g| g.slot == 5 && g.name == "wheel")
                .unwrap();
            m.mount(wheel.shape(), -AXLE, Quat::IDENTITY, 1.);
        }
        7 => {
            m.wheel([0., 0., -16.], 27., 0., 61., 10, SHADE);
            for z in [-33., -19., -5., 9.] {
                m.wheel([0., 0., z], 30., 0., 6., 10, BRONZE);
            }
            m.wheel([0., 0., 14.], 22., 0., 6., 8, band);
            m.wheel([0., 0., 20.], 13., 4., 8., 8, bright);
        }
        _ => unreachable!(),
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sawbill_hands_off_the_authored_blade_at_both_ends_of_the_exchange() {
        let w = works::GROUPS
            .iter()
            .find(|g| g.slot == 5 && g.name == "wheel")
            .unwrap();
        let receiver = w.shape();
        let gun = Transform::IDENTITY;
        for (u, spent) in [(RELEASE, true), (0.72, false)] {
            let stroke = Stroke::new(5, u);
            assert!(stroke.detached(w));
            let loose = charge(5, spent);
            let pose = if spent {
                stroke.eject(gun).unwrap()
            } else {
                stroke.feed(gun)
            };
            assert_eq!(loose.pos.len(), receiver.pos.len());
            for (p, target) in loose.pos.iter().zip(&receiver.pos) {
                assert!(
                    pose.transform_point(Vec3::from_array(*p))
                        .distance(Vec3::from_array(*target))
                        < 0.001
                );
            }
        }
        assert!(!Stroke::new(5, 0.).detached(w));
        assert!(!Stroke::new(5, SEATED).detached(w));
        assert!(!Stroke::new(5, SEATED).inserting());
    }

    #[test]

    fn trestle_presents_one_cartridge_and_extracts_before_seating() {
        let find = |name| {
            works::GROUPS
                .iter()
                .find(|p| p.slot == 6 && p.name == name)
                .unwrap()
        };
        let port = find("port");
        let spent = find("spentCase");
        let live = find("liveRound");
        assert_eq!(supply::CLIP[6], 1);
        let empty = Stroke::new(6, 0.32);
        assert!(empty.part(port).translation.z > 80.);
        assert!(empty.part(spent).scale.x > 0.95);
        assert_eq!(empty.part(live).scale.x, 0.);
        let fresh = Stroke::new(6, 0.72);
        assert_eq!(fresh.part(spent).scale.x, 0.);
        assert_eq!(fresh.part(live).translation, CHAMBER);
        assert_eq!(fresh.part(live).scale, Vec3::ONE);
        let shut = Stroke::new(6, 0.96);
        assert_eq!(shut.part(port).translation, Vec3::ZERO);
        assert_eq!(shut.part(live).scale, Vec3::ZERO);
    }
    #[test]
    fn one_round_tracks_the_loading_glove_and_never_appears_at_rest() {
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        let opt = Options::default();
        for left in 0..=supply::LOAD[6] {
            f.supply.loading = left;
            let Some(stroke) = Stroke::current(&f, &opt) else {
                assert_eq!(left, 0);
                continue;
            };
            let gun = rig::display_pose(&f, &opt, Vec2::X).transform;
            let load = stroke.feed(gun);
            if (0.35..0.72).contains(&stroke.u) {
                let hand = stroke.grip(gun);
                assert!(
                    hand.transform_point(Vec3::new(-38., 14., 22.))
                        .distance(load.transform_point(Vec3::new(-8., -7., 3.)))
                        < 0.001
                );
            }
            if stroke.u < 0.26 || stroke.u >= SEATED {
                assert_eq!(load.scale.x, 0.);
            }
        }
    }

    #[test]
    fn receivers_close_and_the_load_reaches_its_socket_on_the_sound_tick() {
        for i in 0..8 {
            let mut f = Fight {
                age: 2.,
                ..default()
            };
            f.rack.mounted = i;
            f.burst = i == 1;
            f.supply.loading = 16;
            let opt = Options::default();
            let stroke = Stroke::current(&f, &opt).unwrap();
            assert!((stroke.u - 0.72).abs() < 1e-5);
            let mut gun = rig::display_pose(&f, &opt, Vec2::X).transform;
            if i == 1 {
                assert!((stroke.fork() - 0.348).abs() < 0.0001);
            } else {
                if i == 6 {
                    for group in works::GROUPS.iter().filter(|g| g.slot == 6) {
                        group.shape().verify();
                    }
                } else {
                    for spent in [true, false] {
                        charge(i, spent).verify();
                    }
                }
                let socket = stroke.socket().0;
                let feed = stroke.feed(gun);
                assert!(feed.translation.distance(socket) < 0.001, "slot {i}");
                assert!(feed.rotation.angle_between(Quat::IDENTITY) < 0.001);
            }
            let copy = gun;
            Stroke::new(i, 1.).wrist(&mut gun);
            assert_eq!(gun, copy);
            f.supply.cancel();
            assert!(Stroke::current(&f, &opt).is_none());
        }
    }

    #[test]
    fn eight_different_loads_keep_the_camera_and_calm_view_still() {
        let mut paths = Vec::new();
        for i in 0..8 {
            let mut f = Fight {
                age: 2.,
                ..default()
            };
            f.rack.mounted = i;
            f.burst = i == 1;
            let calm = Options {
                calm: true,
                ..default()
            };
            let idle = rig::display_pose(&f, &calm, Vec2::X).transform;
            let muzzle = rig::weapon_pose(&f, false, Vec2::X).transform;
            let mut sample = None;
            for tick in (1..=supply::LOAD[i]).rev() {
                f.supply.loading = tick;
                assert_eq!(idle, rig::display_pose(&f, &calm, Vec2::X).transform);
                assert_eq!(muzzle, rig::weapon_pose(&f, false, Vec2::X).transform);
                let pose = rig::display_pose(&f, &Options::default(), Vec2::X).transform;
                assert!(pose.translation.is_finite() && pose.rotation.is_normalized());
                let stroke = Stroke::current(&f, &Options::default()).unwrap();
                if stroke.holding() && i != 1 {
                    let hand = stroke.grip(pose);
                    let links = works::arm_at(hand, pose);
                    assert!(
                        links[0]
                            .transform_point(Vec3::Z * 265.)
                            .distance(links[1].translation)
                            < 0.0001
                    );
                    assert!(
                        links[1]
                            .transform_point(Vec3::Z * 280.)
                            .distance(Vec3::new(-0.165, -0.241, -0.128) * 0.18)
                            < 0.0001,
                        "overextension {i} {tick}"
                    );
                }
                if tick == 24 {
                    sample = Some(pose.translation);
                }
            }
            let sample = sample.unwrap();
            assert!(!paths.contains(&sample));
            paths.push(sample);
        }
    }
}

#[cfg(test)]
mod trestle_authored_cases {
    use super::*;

    #[test]
    fn trestle_smoke_vents_only_during_open_chamber_and_tapers_out() {
        for name in ["smokeA", "smokeB", "smokeC"] {
            let group = works::GROUPS
                .iter()
                .find(|g| g.slot == 6 && g.name == name)
                .unwrap();
            let before = Stroke::new(6, 0.12).part(group);
            let peak = Stroke::new(6, 0.37).part(group);
            let closed = Stroke::new(6, 0.90).part(group);
            assert!(before.scale.length_squared() < 0.01, "{name} before vent");
            assert!(
                peak.scale.length_squared() > 0.1,
                "{name} missing at chamber open"
            );
            assert!(
                closed.scale.length_squared() < 0.01,
                "{name} survived chamber close"
            );
            assert!(peak.translation.y > before.translation.y);
        }
    }

    #[test]
    fn trestle_case_and_round_are_never_static_during_their_handoffs() {
        let groups = ["spentCase", "liveRound"];
        for name in groups {
            let group = works::GROUPS
                .iter()
                .find(|g| g.slot == 6 && g.name == name)
                .unwrap();
            let poses: Vec<_> = [0.20, 0.34, 0.52, 0.68, 0.80]
                .into_iter()
                .map(|u| Stroke::new(6, u).part(group))
                .collect();
            assert!(
                poses
                    .windows(2)
                    .any(|p| p[0].translation.distance(p[1].translation) > 0.002),
                "{name} frozen"
            );
            assert!(
                poses
                    .iter()
                    .all(|p| p.translation.is_finite() && p.scale.is_finite())
            );
        }
    }

    #[test]
    fn stowing_leaves_only_already_emitted_brass_and_smoke_behind() {
        for (elapsed, smoke, spent) in [(12, false, false), (24, true, false), (34, true, true)] {
            let mut f = Fight::default();
            f.rack.mounted = 6;
            f.rack.draw = 6;
            f.supply.mag[6] = 0;
            f.supply.loading = supply::LOAD[6] - elapsed;
            f.choose_slot(0);
            f.choose_slot(6);
            let s = Stroke::current(&f, &Options::default()).unwrap();
            for group in works::GROUPS.iter().filter(|g| g.slot == 6) {
                let skip = match group.name {
                    "spentCase" => spent,
                    "smokeA" | "smokeB" | "smokeC" => smoke,
                    _ => false,
                };
                assert_eq!(s.detached(group), skip, "{}", group.name);
            }
        }
    }

    #[test]
    fn a_winch_shares_the_loading_wrist_only_on_the_two_heavy_actions() {
        for slot in [0, 1, 3, 6] {
            let mut f = Fight {
                age: 2.,
                ..default()
            };
            f.rack.mounted = slot;
            f.rack.draw = slot;
            let opt = Options::default();
            let mut shared = 0;
            for left in 1..=supply::LOAD[slot] {
                f.supply.loading = left;
                let stroke = Stroke::current(&f, &opt).unwrap();
                let gun = rig::display_pose(&f, &opt, Vec2::X).transform;
                let hand = stroke.loading_hand(false, gun);
                assert_eq!(hand.is_some(), matches!(slot, 3 | 6) && stroke.holding());
                if let Some(hand) = hand {
                    shared += 1;
                    assert_eq!(Some(hand), stroke.loading_hand(true, gun));
                    let port = works::wrist_pin(hand, gun);
                    assert!(port.is_finite() && port.z < 0.);
                    let sleeve = works::arm_at(hand, gun)[0];
                    assert!(sleeve.translation.distance(port * 0.18) < 1e-6);
                }
            }
            assert_eq!(shared != 0, matches!(slot, 3 | 6));
        }
    }
}
