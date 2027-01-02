//! Working faces on the sixteen numbered machines. Fit two positions of the
//! hardware to the original casting at startup. Both use the same bone, depth
//! pass, near fade, damage mask and lifetime as the rest of that casting.
use super::*;
use std::sync::LazyLock;

struct Socket {
    bone: usize,
    at: Vec3,
    yaw: f32,
    lift: f32,
}

impl Socket {
    const fn new(bone: usize, xyz: [f32; 3], yaw: f32, lift: f32) -> Self {
        Self {
            bone,
            at: Vec3::from_array(xyz),
            yaw,
            lift,
        }
    }

    fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw.to_radians())
            * Quat::from_rotation_x(-self.lift.to_radians())
    }
}

// Zero-based JNE1 bones. Coordinates are in the same space as the decoded
// vertices (across, up, forward). The origin is the centre of the exposed face.
// A negative depth beds the housing into its supporting metalwork.
const SOCKETS: [Socket; hunt::COUNT as usize] = [
    Socket::new(0, [0., 0.08, -1.24], 180., 15.), // Stilt, tail keel
    Socket::new(3, [0.47, -0.23, 1.72], 65., 0.), // Spur, right jaw
    Socket::new(1, [0., 1.30, 0.15], 0., 32.),    // Toll, swinging bail
    Socket::new(2, [1.21, 0.80, 0.74], 0., 90.),  // Shears, right vertical pin
    Socket::new(0, [0., 0.02, 0.47], 0., 0.),     // Wick, lantern
    Socket::new(0, [0., -0.52, 0.14], 0., -68.),  // Needle, belly
    Socket::new(0, [0.46, 0.32, 0.46], 54., 35.), // Shroud, wing root
    Socket::new(1, [0., 0.02, 0.29], 0., 0.),     // Chime, pendulum
    Socket::new(4, [0., 0.65, 1.93], 0., 0.),     // Surveyor, sliding lens
    Socket::new(0, [0.55, 0.42, -1.26], 135., 0.), // Welder, rear tank
    Socket::new(0, [0.34, -0.03, 0.35], 37., 0.), // Switchman, post
    Socket::new(4, [0., 1.99, 0.], 0., 90.),      // Pile Driver, cap
    Socket::new(6, [0.38, 1.16, 0.36], 56., 0.),  // Tender, mast trunnion
    Socket::new(3, [0., 0.30, -0.29], 180., 0.),  // Lattice, middle shutter
    Socket::new(10, [0.61, 0.22, 1.62], 45., 17.), // Magpie, basket
    Socket::new(4, [0., -0.08, -2.15], 180., 0.), // Turntable, return wheel
];

// Fetch the matching moving bone in O(1) even for a shotgun fan. Pose sampling
// uses the combat clock, including the independent yoke and turret bearings.
static BONES: LazyLock<[&specimens::Group; SOCKETS.len()]> = LazyLock::new(|| {
    std::array::from_fn(|k| {
        specimens::GROUPS
            .iter()
            .filter(|g| g.id as usize == k + 1)
            .nth(SOCKETS[k].bone)
            .expect("missing working face on numbered machine")
    })
});

fn socket_pose(f: &Fight, i: usize, calm: bool) -> Transform {
    let Some(k) = f.hunt.id[i].checked_sub(1).map(usize::from) else {
        return Transform::from_translation(f.centers[i]);
    };
    let socket = &SOCKETS[k];
    let pose = quarry_pose(f, i, socket.bone, BONES[k], calm);
    Transform::from_translation(pose.transform_point(socket.at))
        .with_rotation(pose.rotation * socket.rotation())
}

pub(in crate::nightfall) fn point(f: &Fight, i: usize, calm: bool) -> Vec3 {
    socket_pose(f, i, calm).translation
}

pub(in crate::nightfall) fn normal(f: &Fight, i: usize, calm: bool) -> Vec3 {
    socket_pose(f, i, calm).rotation * Vec3::Z
}

#[derive(Clone)]
pub(super) struct Casting {
    pub index: usize,
    closed: Handle<Mesh>,
    open: Option<Handle<Mesh>>,
}

impl Casting {
    pub(super) fn bake(index: usize, bone: usize, meshes: &mut Assets<Mesh>) -> Self {
        let group = &specimens::GROUPS[index];
        let socket = &SOCKETS[group.id as usize - 1];
        let fitted = bone == socket.bone;
        let mut bake = |armed| {
            let mut shape = group.shape();
            if fitted {
                shape.mount(
                    hardware(group.id, armed),
                    socket.at,
                    socket.rotation(),
                    0.01,
                );
            }
            meshes.add(silhouette::etched(shape))
        };
        Self {
            index,
            closed: bake(false),
            open: fitted.then(|| bake(true)),
        }
    }

    pub(super) fn handle(&self, f: &Fight, i: usize) -> &Handle<Mesh> {
        // No timers here. A cancelled attack retracts its parts on the same
        // tick. Calm mode has the same readable mechanical states and no flash.
        if let Some(open) = &self.open
            && f.active(i)
            && !f.ended()
            && f.joint_open(i)
        {
            return open;
        }
        &self.closed
    }
}

// Centimetres. Positive z points out of the seat. The moving guards have two
// mechanical stops. Use the existing inks so all five editions stay legible.
fn hardware(id: u8, armed: bool) -> Geo {
    let mut g = Geo::default();
    let rim = if armed { HONEY } else { PATINA };
    let core = if armed { LIGHT } else { BRONZE };
    let seam = if armed { SIGNAL } else { DUSK };
    let travel = if armed { 1. } else { 0. };
    match id {
        1 => {
            // Accordion folds under the tail. The twin exhaust gates part
            // to uncover a narrow hot seam between the cream cheeks.
            g.slab([0., 0., -27.], [42., 33., 52.], 0., DUSK);
            for z in [-38., -25., -12.] {
                g.plate(
                    &[
                        [-29., -10.],
                        [-20., -21.],
                        [20., -21.],
                        [29., -10.],
                        [23., 20.],
                        [-23., 20.],
                    ],
                    z,
                    5.,
                    BRONZE,
                );
            }
            g.slab([0., 0., -3.], [48., 34., 6.], 0., core);
            g.slab([0., 0., 1.], [8., 33., 3.], 0., seam);
            for s in [-1., 1.] {
                let x = s * (12. + 13. * travel);
                g.slab([x, 0., 1.], [17., 43., 10.], 0., SHADE);
                g.slab([x, 0., 7.], [6., 35., 3.], 0., rim);
            }
        }
        2 => {
            // An angled steering clevis, with the wedge withdrawn from the
            // square-ended rack under the eye.
            g.plate(
                &[
                    [-36., -8.],
                    [-16., -20.],
                    [24., -15.],
                    [19., 16.],
                    [-29., 11.],
                ],
                -13.,
                23.,
                DUSK,
            );
            g.slab([-4., 0., -2.], [46., 15., 4.], 0., core);
            g.wheel([0., 0., 1.], 9., 0., 3., 6, seam);
            for s in [-1., 1.] {
                let y = s * (6. + 10. * travel);
                g.bar([-29., y, 0.], [12., y + 3. * s, 0.], 10., 13., rim);
            }
            g.wheel([-25., 0., 4.], 7., 0., 10., 6, BRONZE);
        }
        3 => {
            // Brass bail regulator. The split weights lift and reveal the
            // white keystone between them while the entire bail rocks.
            g.plate(
                &[
                    [-31., -21.],
                    [31., -21.],
                    [23., 13.],
                    [0., 26.],
                    [-23., 13.],
                ],
                -11.,
                19.,
                BLACK,
            );
            g.plate(
                &[[-11., -17.], [11., -17.], [20., 15.], [-20., 15.]],
                -1.,
                3.,
                core,
            );
            g.bar([0., -12., 1.], [0., 13., 1.], 9., 2., seam);
            for s in [-1., 1.] {
                let x = s * (10. + 13. * travel);
                g.bar([s * 24., -18., 2.], [x, 11., 2.], 14., 7., rim);
                g.wheel([x, 11., 5.], 9., 0., 6., 6, BRONZE);
            }
        }
        4 => {
            // The right blade's pivot has two locking dogs which spread
            // apart to expose the shoulder and a slotted screw.
            g.wheel([0., 0., -37.], 14., 0., 34., 8, DUSK);
            g.wheel([0., 0., -14.], 32., 0., 21., 10, BLACK);
            g.wheel([0., 0., -8.], 33., 0., 6., 10, rim);
            g.wheel([0., 0., -2.], 27., 0., 5., 8, core);
            g.slab([0., 0., 2.], [10., 41., 4.], 0., seam);
            for s in [-1., 1.] {
                let x = s * (14. + 16. * travel);
                g.slab([x, 0., 1.], [22., 30., 10.], 0., rim);
                g.wheel([x, 0., 7.], 6., 0., 3., 5, SHADE);
            }
        }
        5 => {
            // Six-cut lantern pane in Wick's existing hood. Leave the pointed
            // glass proud of its cage and give it one diagonal reflection.
            g.plate(
                &[
                    [-22., 9.],
                    [0., 23.],
                    [22., 9.],
                    [18., -12.],
                    [0., -25.],
                    [-18., -12.],
                ],
                -7.,
                12.,
                PATINA,
            );
            g.plate(
                &[
                    [-16., 8.],
                    [0., 18.],
                    [16., 8.],
                    [13., -9.],
                    [0., -19.],
                    [-13., -9.],
                ],
                -2.,
                6.,
                seam,
            );
            let tip = [-5., -4., 6.];
            g.facet([[-16., 8., 0.], [-13., -9., 0.], tip], core);
            g.facet([[-13., -9., 0.], [0., -19., 0.], tip], core);
            g.facet([[0., -19., 0.], [13., -9., 0.], tip], seam);
            g.facet([[13., -9., 0.], [16., 8., 0.], tip], seam);
            g.facet([[16., 8., 0.], [0., 18., 0.], tip], core);
            g.facet([[0., 18., 0.], [-16., 8., 0.], tip], core);
            for s in [-1., 1.] {
                let x = s * (9. + 10. * travel);
                g.bar([x, -19., 2.], [x, 17., 2.], 5., 13., BRONZE);
            }
        }
        6 => {
            // Tapered underside scoop. The two keel skids separate along
            // the flying axis to expose the intake and three angled vanes.
            g.plate(
                &[
                    [-24., 24.],
                    [0., 44.],
                    [24., 24.],
                    [13., -36.],
                    [-13., -36.],
                ],
                -13.,
                24.,
                BLACK,
            );
            g.plate(
                &[
                    [-17., 23.],
                    [0., 36.],
                    [17., 23.],
                    [10., -31.],
                    [-10., -31.],
                ],
                -2.,
                4.,
                core,
            );
            for y in [-16., 0., 16.] {
                g.bar([-13., y - 4., 1.], [13., y + 4., 1.], 6., 3., seam);
            }
            for s in [-1., 1.] {
                let x = s * (8. + 13. * travel);
                g.bar([x, 26., 4.], [x * 0.66, -33., 4.], 12., 5., SHADE);
            }
        }
        7 => {
            // Shroud exhaust. Three overlapping gills draw back to leave a
            // bright, swept-back slit under the leading edge of each blade.
            g.plate(
                &[[-33., -21.], [16., -21.], [30., 19.], [-14., 25.]],
                -17.,
                31.,
                DUSK,
            );
            g.plate(
                &[[-27., -18.], [13., -18.], [25., 16.], [-12., 21.]],
                -1.,
                4.,
                core,
            );
            for y in [-13., 0., 13.] {
                let x = y * 0.36;
                let gap = 12. - 7. * travel;
                g.slab([x, y + 4., 3.], [44., gap, 6.], 0., SHADE);
                g.slab([x, y + 1., 6.], [38., 3., 3.], 0., seam);
            }
        }
        8 => {
            // Chime carries its own flared speaking trumpet. At rest the
            // split mute spans the fork. Both halves swing out when loaded.
            g.wheel([0., 0., -13.], 14., 0., 16., 7, BRONZE);
            g.wheel([0., 0., -5.], 22., 0., 9., 7, PATINA);
            g.wheel([0., 0., 0.], 19., 0., 2., 7, core);
            g.wheel([0., 0., 2.], 10., 0., 4., 7, seam);
            for s in [-1., 1.] {
                let x = s * (8. + 12. * travel);
                g.bar([x, -15., 1.], [x + 3. * s, 14., 1.], 9., 13., rim);
            }
        }
        9 => {
            // The brass carriage advances under the original sunshade.
            // Two light traps uncover the faceted objective at beam lock.
            g.wheel([0., 0., -6.], 36., 0., 10., 10, DUSK);
            g.wheel([0., 0., -1.], 32., 0., 3., 10, core);
            g.wheel([0., 0., 2.], 21., 0., 5., 10, seam);
            g.bar([-9., 8., 5.], [3., 13., 5.], 6., 2., core);
            for s in [-1., 1.] {
                let x = s * (16. + 25. * travel);
                g.slab([39. * s, 0., -3.], [22., 16., 16.], 0., BLACK);
                g.plate(
                    &[
                        [x - 14., -24.],
                        [x - 9., -31.],
                        [x + 9., -31.],
                        [x + 14., -24.],
                        [x + 14., 24.],
                        [x + 9., 31.],
                        [x - 9., 31.],
                        [x - 14., 24.],
                    ],
                    7.,
                    10.,
                    SHADE,
                );
                g.slab([x - 6. * s, 0., 13.], [6., 46., 3.], 0., rim);
                g.slab([x + 6. * s, 0., 13.], [7., 12., 4.], 0., BRONZE);
            }
        }
        10 => {
            // Pressure feed on the tank. The compression collars separate
            // and show the white ceramic neck and its single copper joint.
            g.slab([0., 0., -8.], [27., 58., 16.], 0., core);
            g.bar([-4., 23., -9.], [27., 48., -9.], 17., 13., BRONZE);
            g.slab([0., 0., 1.], [30., 8., 4.], 0., seam);
            for s in [-1., 1.] {
                let y = s * (12. + 13. * travel);
                g.slab([0., y, -10.], [43., 19., 32.], 0., DUSK);
                g.slab([0., y, -8.], [45., 9., 32.], 0., rim);
            }
        }
        11 => {
            // Switchman. The off-centre pawl clears the drum when the
            // chain is taut. The heel of the lever stays on the ratchet.
            g.wheel([0., 0., -17.], 28., 0., 30., 9, BLACK);
            g.wheel([0., 0., -1.], 22., 0., 5., 9, core);
            g.wheel([0., 0., 2.], 10., 0., 3., 6, seam);
            g.bar(
                [-20., 14., 7.],
                [14., -11. + 36. * travel, 7.],
                13.,
                7.,
                rim,
            );
            g.wheel([-20., 14., 3.], 8., 0., 20., 6, MIST);
        }
        12 => {
            // Three steps on a rising ram, with a ceramic end stop. From
            // floor level the light band is visible under the piston head.
            let z = -13. + 13. * travel;
            g.wheel([0., 0., -22.], 34., 0., 12., 10, PATINA);
            g.wheel([0., 0., z - 10.], 24., 0., 18., 10, seam);
            g.wheel([0., 0., z - 1.], 36., 0., 7., 8, rim);
            g.wheel([0., 0., z + 3.], 26., 0., 4., 8, core);
            g.slab([0., 0., z + 5.], [26., 9., 3.], 0., seam);
        }
        13 => {
            // The repair link clamps to the rotating mast bearing. Its
            // terminal forks draw apart and expose a dog-bone fuse.
            g.slab([0., 0., -14.], [43., 37., 26.], 0., DUSK);
            g.slab([0., 0., 0.], [18., 39., 7.], 0., core);
            g.slab([0., 0., 2.], [39., 14., 6.], 0., core);
            g.slab([0., 0., 6.], [8., 8., 3.], 0., seam);
            for s in [-1., 1.] {
                let x = s * (8. + 13. * travel);
                g.bar([x, -16., 2.], [x, 17., 2.], 10., 17., rim);
                g.wheel([x, 15., 11.], 7., 0., 6., 6, BRONZE);
            }
        }
        14 => {
            // Lattice. Opposed ribs reveal the spine from the rear. A long
            // return flange bridges the gap to the moving centre shutter.
            g.slab([0., 0., -12.], [38., 83., 21.], 0., BLACK);
            g.slab([0., 0., -1.], [24., 73., 4.], 0., core);
            g.slab([0., 0., 2.], [8., 66., 3.], 0., seam);
            for s in [-1., 1.] {
                let x = s * (11. + 13. * travel);
                for y in [-24., 0., 24.] {
                    g.bar(
                        [x - 9. * s, y - 5., 2.],
                        [x + 8. * s, y + 6., 2.],
                        11.,
                        13.,
                        rim,
                    );
                }
            }
        }
        15 => {
            // The basket's pincer rises on the actual throwing axle.
            // Two opposed brass hooks open around a faceted capture pin.
            g.slab([0., -7., -13.], [42., 26., 22.], 0., DUSK);
            g.wheel([0., 0., -3.], 18., 0., 9., 6, core);
            g.plate(&[[-6., -6.], [6., -6.], [0., 11.]], 2., 4., seam);
            for s in [-1., 1.] {
                let x = s * (11. + 13. * travel);
                g.bar([15. * s, -15., 2.], [x, 17., 2.], 9., 15., rim);
                g.bar([x, 17., 6.], [x - 9. * s, 9., 6.], 8., 8., rim);
            }
        }
        16 => {
            // Turntable. Two counterweights run on the return ring. Its
            // projecting key and the interrupted rim turn with the rear hub.
            g.wheel([0., 0., -12.], 45., 0., 13., 10, DUSK);
            g.wheel([0., 0., -3.], 40., 24., 8., 10, core);
            g.wheel([0., 0., -2.], 17., 0., 9., 6, seam);
            g.slab([0., 23., 5.], [10., 28., 6.], 0., BRONZE);
            for s in [-1., 1.] {
                let x = s * (25. + 20. * travel);
                g.slab([x, 0., 2.], [20., 42., 11.], 0., rim);
                g.slab([x, 0., 9.], [9., 29., 4.], 0., SHADE);
            }
        }
        _ => unreachable!("only numbered machines have a working face"),
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues::Float32x2;
    use std::collections::BTreeSet;

    #[test]
    fn all_stops_have_distinct_geometry_and_only_exposed_faces_run_hot() {
        let mut shapes = BTreeSet::new();
        for id in 1..=hunt::COUNT {
            for armed in [false, true] {
                let part = hardware(id, armed);
                part.verify();
                let key: Vec<_> = part.pos.iter().map(|p| p.map(f32::to_bits)).collect();
                assert!(shapes.insert(key), "duplicate stop {id} {armed}");
                let mesh = silhouette::etched(part);
                let verts = mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                assert!(verts.len() <= 3 * 264);
                assert!(verts.as_chunks::<3>().0.iter().all(|face| {
                    let [a, b, c] = face.map(Vec3::from_array);
                    (b - a).cross(c - a).length_squared() > 0.0001
                }));
                let Some(Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
                    panic!("no enamel on {id}");
                };
                for ink in [LIGHT, SIGNAL] {
                    assert_eq!(
                        uv.iter()
                            .any(|[u, _]| (*u * press::COUNT as f32) as usize == ink),
                        armed,
                        "machine {id}, ink {ink}"
                    );
                }
            }
        }
    }

    #[test]
    fn sockets_follow_their_actual_bones_in_both_motion_modes() {
        let mut f = Fight {
            started: true,
            ..default()
        };
        f.facing[0] = 0.82;
        f.hunt.actors[0].turret = -1.14;
        f.hunt.actors[0].velocity.x = 5.2;
        f.hunt.actors[0].stride = 1.37;
        assert_eq!(point(&f, 0, false), f.centers[0]);
        for id in 1..=hunt::COUNT {
            f.hunt.id[0] = id;
            let socket = &SOCKETS[id as usize - 1];
            let bone = specimens::GROUPS
                .iter()
                .filter(|g| g.id == id)
                .nth(socket.bone)
                .unwrap();
            for calm in [false, true] {
                for tick in [0, 7, 17, 26, 42, 63, 88, 130] {
                    f.age = tick as f32 * DT;
                    f.sent[0] = f.age;
                    f.hurt[0] = f.age;
                    f.timers[0] = 0.63 - f.age;
                    let posed = quarry_pose(&f, 0, socket.bone, bone, calm);
                    let p = point(&f, 0, calm);
                    let n = normal(&f, 0, calm);
                    assert!(p.is_finite() && n.is_finite() && n.is_normalized());
                    assert!(p.distance(posed.transform_point(socket.at)) < 0.0001);
                    assert!(n.dot(posed.rotation * (socket.rotation() * Vec3::Z)) > 0.9999);
                }
            }
        }
    }

    #[test]
    fn swivel_glass_and_return_wheel_face_their_own_bearings() {
        let mut f = Fight::default();
        f.facing[0] = 0.;
        f.hunt.actors[0].turret = std::f32::consts::FRAC_PI_2;
        f.hunt.id[0] = 9;
        let p = point(&f, 0, false);
        assert!(normal(&f, 0, false).dot(Vec3::X) > 0.9999);
        f.facing[0] = -1.;
        assert!(p.distance(point(&f, 0, false)) > 1.);
        f.hunt.id[0] = 16;
        assert!(normal(&f, 0, true).dot(Vec3::NEG_Y) > 0.9999);
    }

    #[test]
    fn surveyor_reuses_the_same_pair_after_lock_cancel_sleep_and_death() {
        let mut meshes = Assets::<Mesh>::default();
        let lens = specimens::GROUPS
            .iter()
            .enumerate()
            .filter(|(_, g)| g.id == 9)
            .nth(4)
            .unwrap()
            .0;
        let casting = Casting::bake(lens, 4, &mut meshes);
        let mut f = Fight {
            started: true,
            ..default()
        };
        f.hunt.mode = 10;
        f.hunt.id[0] = 9;
        f.timers[0] = 0.1;
        f.hunt.actors[0].locked = true;
        f.hunt.actors[0].ray = Some([f.centers[0], f.centers[0] + Vec3::X * 28.]);
        assert_eq!(casting.handle(&f, 0), casting.open.as_ref().unwrap());
        f.hunt.actors[0].locked = false;
        f.hunt.actors[0].ray = None;
        assert_eq!(casting.handle(&f, 0), &casting.closed);
        f.hunt.actors[0].locked = true;
        f.hunt.actors[0].ray = Some([f.centers[0], f.centers[0] + Vec3::X * 28.]);
        f.hull = 0;
        assert_eq!(casting.handle(&f, 0), &casting.closed);
        f.hull = 100;
        f.drill = true;
        f.hunt.id[1] = 9;
        f.hunt.actors[1] = f.hunt.actors[0];
        f.timers[1] = 0.1;
        assert!(f.sleeping(1));
        assert_eq!(casting.handle(&f, 1), &casting.closed);
        f.hp[0] = 0;
        assert_eq!(casting.handle(&f, 0), &casting.closed);
        assert_eq!(meshes.len(), 2);
    }
}
