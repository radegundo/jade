//! Trestle feedback samples the same animated triangles that draw the machine.
//! No aiming assistance or damage rules live here. The caller checks world cover,
//! range and damage. An intervening limb on this machine hides its own sensor.
use super::{Fight, Transform, Vec3, geo::Geo, metal, rig, specimens};
use std::sync::LazyLock;

struct Ray {
    eye: Vec3,
    dir: Vec3,
}

impl Ray {
    // Preserve the parameter in world units even for scaled pupils and springs.
    fn local(&self, pose: Transform) -> Self {
        let q = pose.rotation.inverse();
        Self {
            eye: (q * (self.eye - pose.translation)) / pose.scale,
            dir: (q * self.dir) / pose.scale,
        }
    }

    // Two-sided like the etched material. Test the actual triangles, including
    // the gaps between feathers, the open jaws and the two separate runner eyes.
    fn triangle(&self, [a, b, c]: [Vec3; 3]) -> Option<f32> {
        let (ab, ac) = (b - a, c - a);
        let h = self.dir.cross(ac);
        let det = ab.dot(h);
        if det.abs() < 1e-9 {
            return None;
        }
        let offset = self.eye - a;
        let u = offset.dot(h) / det;
        if !(0.0..=1.0).contains(&u) {
            return None;
        }
        let q = offset.cross(ab);
        let v = self.dir.dot(q) / det;
        let t = ac.dot(q) / det;
        (v >= 0. && u + v <= 1. && t >= 0.).then_some(t)
    }
}

// Ranges are local to one bone in the numbered JNE1 castings, in source
// triangle order. Where a sensor is built into a much larger body, count the
// lens and its immediate bezel. A signal-coloured torch is not an eye.
fn skull(id: u8, bone: usize, face: usize, p: Vec3) -> bool {
    match (id, bone) {
        (1, 5) => !(36..80).contains(&face), // Stilt, excluding the long bill
        (2, 3) => true,                      // Spur
        (3, 0) => (716..772).contains(&face), // Toll
        (4, 0) => (160..216).contains(&face), // Shears
        (5, 0) => face < 96,                 // Wick, lantern glass
        (6, 2) => true,                      // Needle
        // Shroud's single folded hull encloses the eye bar. The front cap
        // starts at the back edge of that bar in the original Y-up mesh.
        (7, 0) => face >= 18 || p.z >= 0.6704,
        (8, 1) => face >= 20, // Chime, excluding the suspension rod
        (9, 4) => (100..276).contains(&face), // Surveyor, front optic
        (10, 3) => true,      // Welder's mask, never the torch on 8
        (11, 1) => face >= 44 || p.y >= 0.94, // Switchman, excluding the neck
        (12, 3) => true,      // Pile Driver
        (13, 0) => (104..160).contains(&face), // Tender
        (14, 0) => (108..164).contains(&face), // Lattice
        (15, 8) => face < 36, // Magpie, excluding the beak
        (16, 3) => face >= 148, // Turntable, turret optic
        _ => false,
    }
}

struct Contact {
    distance: f32,
    head: bool,
}

impl Contact {
    fn cast(
        &mut self,
        ray: &Ray,
        pose: Transform,
        part: &[[Vec3; 3]],
        heads: std::ops::Range<usize>,
    ) {
        let local = ray.local(pose);
        for (index, &tri) in part.iter().enumerate() {
            if let Some(t) = local.triangle(tri)
                && t < self.distance
            {
                self.distance = t;
                self.head = heads.contains(&index);
            }
        }
    }
}

// Classic art is procedural. Expand the same indices once on first use, then
// transform one ray per rigid part. No mesh allocations on subsequent shots.
type Skin = Vec<[Vec3; 3]>;
fn skin(g: Geo) -> Skin {
    let mut mesh = g.mesh();
    mesh.duplicate_vertices();
    mesh.attribute(super::Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&t| t.map(Vec3::from))
        .collect()
}
static EYE: LazyLock<Skin> = LazyLock::new(|| skin(metal::eye()));
static CROWN: LazyLock<Skin> = LazyLock::new(|| skin(metal::crown()));
static KEEL: LazyLock<Skin> = LazyLock::new(|| skin(metal::sentry()));
static RUNNER: LazyLock<Skin> = LazyLock::new(|| skin(metal::runner()));
static SKIDS: LazyLock<[Skin; 2]> =
    LazyLock::new(|| [-1., 1.].map(|s| skin(metal::runner_skid(s))));
struct Wing {
    arm: Skin,
    foot: Skin,
    feathers: [Skin; 3],
}
static WINGS: LazyLock<[Wing; 2]> = LazyLock::new(|| {
    [-1., 1.].map(|s| Wing {
        arm: skin(metal::shoulder(s)),
        foot: skin(metal::talon(s)),
        feathers: [0, 1, 2].map(|j| skin(metal::quill(s, j))),
    })
});

impl Fight {
    pub(super) fn head_contact(&self, i: usize, eye: Vec3, dir: Vec3) -> Option<f32> {
        if i >= self.hp.len() || !self.active(i) || !eye.is_finite() {
            return None;
        }
        let ray = Ray {
            eye,
            dir: dir.try_normalize()?,
        };
        let mut hit = Contact {
            distance: f32::INFINITY,
            head: false,
        };
        let id = self.hunt.id[i];
        let calm = self.sensor_calm;
        if id != 0 {
            for (bone, group) in specimens::GROUPS.iter().filter(|g| g.id == id).enumerate() {
                let local = ray.local(rig::quarry_pose(self, i, bone, group, calm));
                for (face, (_, tri)) in group.triangles().enumerate() {
                    if let Some(t) = local.triangle(tri)
                        && t < hit.distance
                    {
                        hit.distance = t;
                        hit.head = skull(id, bone, face, local.eye + local.dir * t);
                    }
                }
            }
        } else {
            let root = rig::body(self, i, calm);
            let lens_visible = eye.distance_squared(self.centers[i]) >= 2.6 * 2.6;
            let body = root.mul_transform(rig::head(self, i, calm));
            if self.flanker(i) {
                hit.cast(&ray, body, &RUNNER, 0..0);
                for (k, s) in [-1., 1.].into_iter().enumerate() {
                    hit.cast(
                        &ray,
                        root.mul_transform(rig::skid_pose(self, i, s, calm)),
                        &SKIDS[k],
                        0..0,
                    );
                    if lens_visible {
                        hit.cast(
                            &ray,
                            root.mul_transform(rig::twin_pose(self, i, s)),
                            &EYE,
                            0..EYE.len(),
                        );
                    }
                }
            } else {
                hit.cast(&ray, body, &KEEL, 0..0);
                let neck = root.mul_transform(rig::neck_pose(self, i, calm));
                // The four crown folds are throat, skull, inset cheek and bill.
                hit.cast(&ray, neck, &CROWN, 12..32);
                if lens_visible {
                    hit.cast(
                        &ray,
                        neck.mul_transform(rig::pupil_pose(self, i)),
                        &EYE,
                        0..EYE.len(),
                    );
                }
                for (k, s) in [-1., 1.].into_iter().enumerate() {
                    let wing = &WINGS[k];
                    let arm = root.mul_transform(rig::shoulder_pose(self, i, s, calm));
                    hit.cast(&ray, arm, &wing.arm, 0..0);
                    hit.cast(
                        &ray,
                        root.mul_transform(rig::foot_pose(self, i, s, calm)),
                        &wing.foot,
                        0..0,
                    );
                    for (j, feather) in wing.feathers.iter().enumerate() {
                        let pose = arm.mul_transform(rig::feather_pose(self, i, s, j, calm));
                        hit.cast(&ray, pose, feather, 0..0);
                    }
                }
            }
        }
        hit.head.then_some(hit.distance)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{episode::Kind, hunt, press::SIGNAL};
    use super::*;

    fn lens(f: &Fight, bone: usize) -> (Vec3, Vec3) {
        let group = specimens::GROUPS
            .iter()
            .filter(|g| g.id == f.hunt.id[0])
            .nth(bone)
            .unwrap();
        let pose = rig::quarry_pose(f, 0, bone, group, f.sensor_calm);
        let mut sum = Vec3::ZERO;
        let mut n = 0;
        for (ink, tri) in group.triangles() {
            if ink == SIGNAL {
                for v in tri {
                    sum += v;
                    n += 1;
                }
            }
        }
        assert!(n > 0);
        (
            pose.transform_point(sum / n as f32),
            pose.rotation * Vec3::Z,
        )
    }

    #[test]
    fn every_casting_follows_its_animated_eye() {
        let mut f = Fight {
            started: true,
            age: 1.73,
            ..Fight::default()
        };
        f.facing[0] = 0.82;
        f.hunt.actors[0].turret = -1.14;
        f.hunt.actors[0].stride = 1.37;
        f.hunt.actors[0].velocity.x = 5.2;
        f.sent[0] = 0.095;
        f.hurt[0] = 0.08;
        let bones = [5, 3, 0, 0, 0, 2, 0, 1, 4, 3, 1, 3, 0, 0, 8, 3];
        assert_eq!(bones.len(), usize::from(hunt::COUNT));
        for calm in [false, true] {
            f.sensor_calm = calm;
            for (index, bone) in bones.into_iter().enumerate() {
                let id = (index + 1) as u8;
                f.hunt.id[0] = id;
                let (p, front) = lens(&f, bone);
                // Paired side lenses on the long-billed machines. Look across
                // them, not through the bill, and allow for other moving parts.
                let side = Vec3::Z.cross(front).normalize();
                let seen = [
                    front,
                    side,
                    -side,
                    front + 0.45 * Vec3::Z,
                    front - 0.45 * Vec3::Z,
                ]
                .into_iter()
                .any(|d| {
                    let eye = p + d.normalize() * 18.;
                    f.head_contact(0, eye, p - eye)
                        .is_some_and(|t| (16.5..18.5).contains(&t))
                });
                assert!(seen, "id {id}, calm {calm}");
                assert!(f.head_contact(0, p + front * 18., front).is_none());
            }
        }
    }

    #[test]
    fn turntable_tracks_its_turret_and_its_rear_armor_hides_the_glass() {
        let mut f = Fight::default();
        f.hunt.id[0] = 16;
        f.facing[0] = 0.;
        f.hunt.actors[0].turret = std::f32::consts::FRAC_PI_2;
        let aim = f.centers[0] + Vec3::Z * 0.16;
        let t = f.head_contact(0, aim + Vec3::Y * 20., -Vec3::Y).unwrap();
        assert!((18.68..18.76).contains(&t));
        assert!(f.head_contact(0, aim - Vec3::Y * 20., Vec3::Y).is_none());
        f.hunt.actors[0].turret = 0.;
        assert!(f.head_contact(0, aim + Vec3::Y * 20., -Vec3::Y).is_none());
    }

    #[test]
    fn torch_and_body_hits_are_silent() {
        let mut f = Fight::default();
        f.hunt.id[0] = 10;
        let (p, front) = lens(&f, 8);
        assert!(f.head_contact(0, p + front * 18., -front).is_none());
        f.hunt.id[0] = 13;
        let (p, front) = lens(&f, 0);
        assert!(f.head_contact(0, p - front * 18., front).is_none());
        assert!(f.head_contact(0, p + front * 18., -front).is_some());
        f.hp[0] = 0;
        assert!(f.head_contact(0, p + front * 18., -front).is_none());
    }

    #[test]
    fn classic_sentry_and_both_runner_lights_match_their_visible_faces() {
        let mut f = Fight::default();
        f.route.sheet.actors[0].kind = Kind::Sentry;
        let root = rig::body(&f, 0, false);
        let neck = root.mul_transform(rig::neck_pose(&f, 0, false));
        let pupil = neck.mul_transform(rig::pupil_pose(&f, 0));
        let front = pupil.rotation * Vec3::Z;
        let p = pupil.transform_point(Vec3::Z * 0.10);
        let t = f.head_contact(0, p + front * 12., -front).unwrap();
        assert!((t - 12.).abs() < 0.001);
        assert!(f.head_contact(0, p, Vec3::ZERO).is_none());
        f.route.sheet.actors[0].kind = Kind::Flanker;
        let root = rig::body(&f, 0, false);
        let front = root.rotation * Vec3::Z;
        for s in [-1., 1.] {
            let lens = root.mul_transform(rig::twin_pose(&f, 0, s));
            let p = lens.transform_point(Vec3::Z * 0.10);
            let t = f.head_contact(0, p + front * 12., -front).unwrap();
            assert!((t - 12.).abs() < 0.001);
            // The renderer hides these lenses inside its near cutoff.
            assert!(f.head_contact(0, p + front, -front).is_none());
        }
        assert!(
            f.head_contact(0, root.translation + front * 12., -front)
                .is_none()
        );
    }
}
