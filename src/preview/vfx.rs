//! Red Moon uses cut silhouettes at contact and narrow, overlapping ribbons in
//! recovery. All geometry is built once. Actors and particles never own timers
//! that can change the damage model, the 120 Hz clock or the cursor position.
use super::{
    geo::*,
    rig::{Part, basis},
    *,
};
use std::f32::consts::{PI, TAU};

#[derive(Component, Clone, Copy)]
pub(super) enum Effect {
    Cut(usize),
    Crack(usize),
    Halo(usize),
    Petal(usize, usize),
    Stain(usize),
    Foil(usize, usize),
    Tell(usize),
    Comet(usize),
    Return(usize),
    Platform,
    Boarding,
    Ripple(usize),
    Pressure(grate::Piece),
}

// Short tapered brushstroke with a narrow edge. Local +Y along the stroke.
fn plume() -> Geo {
    let mut g = Geo::default();
    g.facet(
        [
            [-0.11, 0., 0.],
            [0.12, 0., 0.012],
            [0.07, 0.6, 0.022],
            [-0.16, 1.0, 0.],
        ],
        LIVERY,
    );
    g.facet(
        [[0.08, 0., 0.012], [0.26, 0.28, -0.05], [0.07, 0.6, 0.022]],
        SUN,
    );
    g.facet(
        [[-0.11, 0., 0.], [-0.16, 1.0, 0.], [-0.24, 0.57, -0.055]],
        BLACK,
    );
    g.facet(
        [[0.18, 0.34, -0.03], [0.32, 0.43, 0.01], [0.13, 0.86, 0.]],
        LIVERY,
    );
    g
}
fn flake() -> Geo {
    let mut g = Geo::default();
    g.facet(
        [
            [-0.20, -0.52, 0.],
            [0.17, 0.12, 0.08],
            [-0.08, 0.58, 0.],
            [-0.26, 0.14, -0.04],
        ],
        BLACK,
    );
    g.facet(
        [[-0.14, -0.24, 0.03], [0.18, 0.13, 0.09], [-0.08, 0.58, 0.]],
        LIVERY,
    );
    g.facet(
        [[0.01, -0.24, -0.04], [0.23, -0.04, 0.], [-0.04, 0.48, 0.08]],
        MOON,
    );
    g
}
fn impact() -> Geo {
    let mut g = Geo::default();
    // Four lightning cuts, one long and three broken. Leave room inside the
    // elbow for the fixed sight and the target's eye.
    for (i, (a, r)) in [
        (0.42, 1.),
        (3.55, 0.86),
        (2.19, 0.59),
        (5.16, 0.50),
        (0.14, 0.67),
        (3.10, 0.44),
    ]
    .into_iter()
    .enumerate()
    {
        let u = Vec2::from_angle(a);
        let b = u.perp();
        let k = if i < 2 { 1. } else { 0.58 };
        for (off, z, w, c) in [
            (-0.027, 0., 0.087, BLACK),
            (0.017, 0.023, 0.073, SUN),
            (0., 0.054, 0.041, BONE),
        ] {
            let p = |x: f32, y: f32| (u * x + b * (k * y + off)).extend(z);
            g.face(
                &[p(0.01, 0.), p(r * 0.19, -w), p(r, 0.047), p(r * 0.14, w)],
                c,
            );
        }
    }
    g
}
// A pair of broken arcs. Each is a sequence of tapered, uneven facets, rather
// than a rectangle rotating in camera space. The second arc curls behind it.
fn arc(c: Ink, d: Ink, segments: usize) -> Geo {
    let mut g = Geo::default();
    for k in 0..segments {
        for j in 0..9 {
            let point = |index: usize, edge: bool| {
                let t = index as f32 / 9.;
                let a = TAU * (k as f32 + t * 0.78) / segments as f32;
                let width = if edge { 0.014 + 0.12 * (1. - t) } else { 0. };
                (Vec2::from_angle(a) * (0.97 + 0.07 * t - width)).extend(0.1 * t)
            };
            g.face(
                &[
                    point(j, false),
                    point(j + 1, false),
                    point(j + 1, true),
                    point(j, true),
                ],
                if j < 2 { d } else { c },
            );
        }
    }
    g
}
fn imprint() -> Geo {
    let mut g = Geo::default();
    for j in 0..19 {
        let d = Vec2::from_angle(j as f32 * 2.399963);
        let w = d.perp();
        let r = 0.76 + ((j * 17) % 11) as f32 * 0.156;
        let width = 0.12 + 0.052 * ((j * 13) % 7) as f32;
        let layer = 0.0007 * j as f32;
        let p = |x: f32, y: f32| (d * (r * x) + w * y).extend(layer);
        g.face(
            &[
                p(0., 0.),
                p(0.32, -width),
                p(1., 0.1),
                p(0.52, width * 0.47),
            ],
            if j % 3 == 0 { BLACK } else { LIVERY },
        );
        if j % 2 == 0 {
            g.face(&[p(1.02, 0.09), p(1.41, 0.19), p(1.08, -0.045)], LIVERY);
        }
        if j % 3 == 1 {
            g.face(&[p(0.83, 0.39), p(1.13, 0.57), p(0.76, 0.62)], BLACK);
        }
    }
    g
}
fn wake() -> Geo {
    let mut g = Geo::default();
    for i in 0..4 {
        let u = Vec2::from_angle(i as f32 * PI * 0.5);
        let v = u.perp();
        let p = |x: f32, y: f32, z: f32| (u * x + v * y).extend(z);
        g.face(
            &[p(0.16, -0.092, 0.), p(0.16, 0.092, 0.), p(0.09, 0., -1.)],
            SIGNAL,
        );
        g.face(
            &[p(0.21, 0.052, 0.), p(0.21, 0.11, -0.08), p(0.30, 0., -0.64)],
            LIGHT,
        );
    }
    g
}
// The return has a split ivory tail. Hostile, gold bolts keep their round core.
// Normalized depth lets the tail grow from the contact without crossing the player.
fn return_dart() -> Geo {
    let mut g = Geo::default();
    for j in 0..4 {
        let v = Vec2::from_angle(j as f32 * PI * 0.5);
        let point = |x: f32, y: f32, z: f32| (v * x + v.perp() * y).extend(z);
        let p = point(0.27, 0., -0.09);
        let q = point(0., 0.27, -0.09);
        g.face(&[p, q, Vec3::ZERO], BONE);
        g.face(&[q, p, point(0., 0., -0.41)], MOON);
        g.face(
            &[
                point(0.20, -0.07, -0.04),
                point(0.73, 0., -0.32),
                point(0.38, 0., -0.31),
                point(0.20, 0., -0.25),
            ],
            BLACK,
        );
        g.face(
            &[
                point(0.22, 0., -0.07),
                point(0.63, 0., -0.30),
                point(0.24, 0., -0.20),
            ],
            BONE,
        );
        g.face(
            &[
                point(0.29, -0.05, -0.18),
                point(0.41, 0.04, -0.31),
                point(0.32, 0., -1.),
            ],
            BONE,
        );
        g.face(
            &[
                point(0.18, 0., -0.13),
                point(0.31, 0.06, -0.25),
                point(0.14, 0., -0.78),
            ],
            SUN,
        );
    }
    g
}
fn boarding(arrow: bool) -> Geo {
    let mut g = Geo::default();
    if arrow {
        for j in 0..3 {
            let x = j as f32 * 1.6 - 1.6;
            for side in [-1., 1.] {
                g.poly(
                    &[
                        [x + 0.69, 0.],
                        [x - 0.37, side * 1.37],
                        [x - 1., side * 1.37],
                        [x, 0.],
                    ],
                    0.,
                    LIGHT,
                );
            }
        }
        return g;
    }
    // Mark the exact area used by the radial crossing check, even on an
    // approach from the side. The longer bars lead to the physical doors.
    for i in 0..32 {
        let p = |j: f32, r: f32| Vec2::from_angle((i as f32 + j) * TAU / 32.) * r;
        let r = episode::BOARD_RADIUS;
        let a = p(0., r);
        let b = p(0.9, r);
        let c = p(0.9, r - 0.25);
        let d = p(0., r - 0.25);
        g.poly(
            &[a.to_array(), b.to_array(), c.to_array(), d.to_array()],
            0.,
            if i % 2 == 0 { BONE } else { LIVERY },
        );
    }
    for s in [-1., 1.] {
        g.poly(
            &[
                [2.9, s * 1.49],
                [4.67, s * 1.49],
                [4.67, s * 1.77],
                [2.9, s * 1.77],
            ],
            0.007,
            BONE,
        );
    }
    g
}
pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    ink: Res<PrintAtlas>,
) {
    let mut set = |effect, mesh: &Handle<Mesh>| {
        commands.spawn((
            effect,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(ink.mat.clone()),
            Visibility::Hidden,
        ));
    };
    let needle = meshes.add(grate::needle().mesh());
    let fin = meshes.add(grate::fin().mesh());
    let jets = meshes.add(grate::jet().mesh());
    for side in [-1., 1.] {
        set(Effect::Pressure(grate::Piece::Dial(side)), &needle);
        set(Effect::Pressure(grate::Piece::Fin(side)), &fin);
    }
    for j in 0..10 {
        set(Effect::Pressure(grate::Piece::Steam(j)), &jets);
    }
    let crack = meshes.add(impact().mesh());
    let halo = meshes.add(arc(BONE, SUN, 3).mesh());
    let curl = meshes.add(arc(LIVERY, BLACK, 2).mesh());
    let spray = meshes.add(plume().mesh());
    let confetti = meshes.add(flake().mesh());
    let stain = meshes.add(imprint().mesh());
    let tell = meshes.add(arc(SIGNAL, BLACK, 4).mesh());
    let tracer = meshes.add(wake().mesh());
    let dart = meshes.add(return_dart().mesh());
    for i in 0..counter::RETURNS {
        set(Effect::Return(i), &dart);
    }
    let pulse = meshes.add(arc(MOON, LIVERY, 6).mesh());
    for i in 0..3 {
        set(Effect::Cut(i), &crack);
        set(Effect::Crack(i), &curl);
        set(Effect::Halo(i), &halo);
        set(Effect::Stain(i), &stain);
        set(Effect::Tell(i), &tell);
        for j in 0..13 {
            set(Effect::Petal(i, j), &spray);
            set(Effect::Foil(i, j), &confetti);
        }
    }
    for i in 0..12 {
        set(Effect::Comet(i), &tracer);
    }
    for i in 0..2 {
        set(Effect::Ripple(i), &pulse);
    }
    set(Effect::Platform, &meshes.add(boarding(false).mesh()));
    set(Effect::Boarding, &meshes.add(boarding(true).mesh()));
}

fn pose(at: Vec3, r: Quat, s: Vec3) -> Transform {
    Transform {
        translation: at,
        rotation: r,
        scale: s.max(Vec3::splat(0.0001)),
    }
}
fn at_floor(f: &Fight, i: usize) -> Vec3 {
    f.centers[i]
        - Vec3::Z
            * (if f.hunt.id[i] != 0 {
                f.hunt.actors[i].base
            } else if f.flanker(i) {
                1.30
            } else {
                1.80
            })
}
// Keep the biggest shapes local to the hit. Even a point-blank shutdown can't
// push a giant triangle through the eye and cover the following threat.
fn weight(p: Vec3, eye: Vec3) -> f32 {
    sat((p.distance(eye) - 0.58) / 6.7)
}
fn place(effect: Effect, f: &Fight, eye: Vec3, calm: bool) -> Option<Transform> {
    let new = |p, q, s| Some(pose(p, q, Vec3::splat(s)));
    match effect {
        Effect::Pressure(piece) => grate::pose(piece, f, eye, calm),
        Effect::Boarding | Effect::Platform => {
            let p = f.route.sheet.exit?;
            if !f.ready_to_leave() || f.route.extracted {
                return None;
            }
            let arrow = matches!(effect, Effect::Boarding);
            let d = if arrow && !calm {
                0.29 * (f.route.exit_age * 6.).sin()
            } else {
                0.
            };
            new(
                p.extend(if arrow { 0.049 } else { 0.034 }) + Vec3::X * d,
                Quat::IDENTITY,
                1.,
            )
        }
        Effect::Stain(i) => {
            let t = f.busted[i];
            if f.hp[i] != 0 || t < 0.107 {
                return None;
            }
            let spread = if calm {
                0.82
            } else {
                0.27 + 0.79 * ease((t - 0.107) / 0.28)
            };
            new(
                at_floor(f, i) + Vec3::Z * 0.047,
                Quat::from_rotation_z(f.facing[i]),
                spread,
            )
        }
        // A return is live ordnance. Keep the compact, unspun version
        // visible even when the decorative impact layers are disabled.
        _ if calm && !matches!(effect, Effect::Return(_)) => None,
        Effect::Cut(i) => {
            let t = f.hurt[i];
            let end = if f.hp[i] == 0 { 0.139 } else { 0.103 };
            if t > end {
                return None;
            }
            let p = f.contact[i];
            let size = if f.hp[i] == 0 { 3.46 } else { 2.08 };
            let r = size * (0.39 + 0.68 * ease(t / 0.023)) * tail((t - 0.027).max(0.), end - 0.027);
            let q = basis(f.facing[i])
                * Quat::from_rotation_z(0.26 * (f.serial as f32 * 2.39).sin() + 0.58 * t);
            new(p, q, r * weight(p, eye))
        }
        Effect::Crack(i) | Effect::Halo(i) => {
            let outer = matches!(effect, Effect::Crack(_));
            let t = f.busted[i] - if outer { 0.038 } else { 0.011 };
            let life = if outer { 0.387 } else { 0.255 };
            if f.hp[i] != 0 || !(0.0..life).contains(&t) {
                return None;
            }
            let p = f.centers[i];
            let u = t / life;
            let turn = if outer { -0.83 } else { 1. };
            let r =
                (0.61 + (1. - (1. - u).powi(3)) * if outer { 4.11 } else { 3.07 }) * weight(p, eye);
            let rotation = basis(f.facing[i])
                * Quat::from_euler(
                    EulerRot::ZYX,
                    turn * (u * 0.94 + i as f32),
                    0.17 * turn,
                    0.22 * turn,
                );
            let mut r = pose(p, rotation, Vec3::new(r, r * (0.82 + 0.18 * u), r));
            r.translation += rotation * Vec3::Z * 0.93;
            // Tilt the ring towards an edge-on view for a clean, shrinking exit.
            r.scale.y *= tail((u - 0.58).max(0.), 0.42);
            Some(r)
        }
        Effect::Petal(i, j) => {
            let t = f.busted[i] - 0.025 - 0.011 * (j % 4) as f32;
            let life = 0.195 + 0.038 * ((j * 7) % 5) as f32;
            if f.hp[i] != 0 || !(0.0..life).contains(&t) {
                return None;
            }
            let a = 2.399963 * j as f32 + 0.46 * i as f32;
            let p = f.centers[i];
            let u = t / life;
            let l = 2.7 + 0.37 * ((j * 11) % 8) as f32;
            let q = basis(f.facing[i])
                * Quat::from_euler(
                    EulerRot::ZXY,
                    a + 0.24 * u,
                    0.37 * (a * 6.).cos(),
                    0.18 * (a * 3.).sin(),
                );
            let start = 0.29 + u * u * l;
            let end = l * (0.23 + 0.78 * (1. - (1. - u).powi(3)));
            let base = p + q * Vec3::Y * start - Vec3::Z * 4.8 * t * t;
            if base.z < 0.05 || end <= start {
                return None;
            }
            let w = (0.56 + 0.5 * (1. - u)) * weight(base, eye) * tail((u - 0.45).max(0.), 0.55);
            Some(pose(
                base,
                q,
                Vec3::new(w, (end - start) * weight(p, eye), w),
            ))
        }
        Effect::Foil(i, j) => {
            let t = f.busted[i] - 0.018 * (j % 3) as f32;
            if f.hp[i] != 0 || !(0.0..0.94).contains(&t) {
                return None;
            }
            let a = 2.399963 * j as f32 + i as f32;
            let speed = 4.8 + (j * 13 % 9) as f32 * 0.91;
            let up = 1.5 + (j * 5 % 7) as f32 * 0.93;
            let ground = at_floor(f, i).z + 0.076;
            let h = f.centers[i].z - ground;
            let land = (up + (up * up + 54. * h).sqrt()) / 27.;
            let after = (t - land).max(0.);
            let mut p =
                f.centers[i] + Vec2::from_angle(a).extend(0.) * speed * (t.min(land) + 0.4 * after);
            p.z = if after > 0. {
                ground + (after * (2.5 - 13.5 * after)).max(0.)
            } else {
                p.z + t * (up - 13.5 * t)
            };
            let q = Quat::from_euler(EulerRot::ZYX, a + t * 8., 2.2 * a + t * 11., a + t * 4.8);
            let s = (0.26 + 0.12 * (j % 4) as f32)
                * tail((t - 0.46).max(0.), 0.48)
                * sat((p.distance(eye) - 0.73) / 1.8);
            new(p, q, s)
        }
        Effect::Tell(i) => {
            if !f.active(i) || !f.started || f.timers[i] > 0.60 {
                return None;
            }
            let t = rig::windup(f, i);
            let q = basis(f.facing[i]);
            let p = f.centers[i] + q * Vec3::Z * 1.15;
            let s = 2.04 - 1.11 * t;
            new(
                p,
                q * Quat::from_rotation_z(-0.88 + 1.23 * t),
                s * weight(p, eye),
            )
        }
        Effect::Return(i) => {
            let b = f.guard.darts.get(i)?;
            let length = b
                .pos
                .distance(b.start)
                .clamp(0.15, if calm { 1.65 } else { 5.3 });
            let radius = sat(0.1 + eye.distance(b.pos) * 0.1);
            let spin = if calm { 0. } else { length * 0.22 };
            Some(pose(
                b.pos,
                Quat::from_rotation_arc(Vec3::Z, b.dir) * Quat::from_rotation_z(spin),
                Vec3::new(radius, radius, length),
            ))
        }
        Effect::Comet(i) => {
            let b = f.shots.get(i)?;
            let distance = b.pos.distance(b.start).min(4.7);
            if distance < 0.075 {
                return None;
            }
            let r = sat(0.28 + 0.12 * eye.distance(b.pos));
            Some(pose(
                b.pos,
                Quat::from_rotation_arc(Vec3::Z, b.dir),
                Vec3::new(r, r, distance),
            ))
        }
        Effect::Ripple(i) => {
            let t = f.route.pulse[i];
            if t > 0.42 {
                return None;
            }
            let pos = f.route.sheet.gates.get(i)?.center().extend(0.046);
            let scale = 0.51 + 6.46 * ease(t / 0.42);
            Some(pose(
                pos,
                Quat::from_rotation_z(1.34 * t),
                Vec3::new(scale, scale, 0.02),
            ))
        }
    }
}
// A change of magnification moves every pixel without moving the player.
// Suppress that one velocity sample, then allow ordinary movement blur again.
pub(super) fn focus(
    f: Res<Fight>,
    opt: Res<Options>,
    mut shutter: Single<&mut bevy::post_process::motion_blur::MotionBlur, With<Camera3d>>,
    mut last: Local<Option<f32>>,
) {
    let power = f.optic_power(&opt);
    if last
        .replace(power)
        .is_some_and(|p| (p - power).abs() > 1e-5)
    {
        shutter.shutter_angle = 0.;
    }
}
pub(super) fn animate(
    f: Res<Fight>,
    opt: Res<Options>,
    view: Res<ViewInfo>,
    player: Single<&Transform, With<Player>>,
    mut pieces: Query<(&Effect, &mut Visibility, &mut Transform), Without<Player>>,
    mut projection: Single<&mut Projection, With<Camera3d>>,
) {
    let eye = player.translation.xy().extend(view.eye_height);
    if let Projection::Perspective(lens) = &mut **projection {
        lens.fov = camera_fov(&f, &opt);
    }
    for (&effect, mut v, mut p) in &mut pieces {
        if let Some(t) = place(
            effect,
            &f,
            eye,
            opt.calm || !opt.prefs.flashes && matches!(effect, Effect::Cut(_) | Effect::Crack(_)),
        ) {
            p.set_if_neq(t);
            v.set_if_neq(Visibility::Inherited);
        } else {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}
pub(super) fn camera_fov(f: &Fight, opt: &Options) -> f32 {
    let base = PerspectiveProjection::default().fov;
    if f.scoped() {
        2. * ((0.5 * base).tan() / f.optic_power(opt)).atan()
    } else {
        base + lens_pulse(f, opt.calm || !opt.prefs.lens)
    }
}
fn lens_pulse(f: &Fight, calm: bool) -> f32 {
    if calm {
        return 0.;
    }
    let d = f.dash_age;
    let a = f.fire_age;
    let thrust = 0.079 * ease(d / 0.047) * tail((d - 0.07).max(0.), 0.197);
    let boom = if f.fired_kiln {
        0.034 * ease(a / 0.028) * tail((a - 0.03).max(0.), 0.124)
    } else {
        0.
    };
    // Let the catch breathe without exceeding the tested handoff frustum.
    thrust.max(0.038 * f.slide.carry) + boom
}
pub(super) fn expose(
    f: Res<Fight>,
    opt: Res<Options>,
    ink: Res<PrintAtlas>,
    mut meshes: Query<(&Part, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (&part, mut material) in &mut meshes {
        let plate = match part {
            Part::Weapon
            | Part::Rail(_)
            | Part::Breech
            | Part::Dial
            | Part::Group(_)
            | Part::Cartridge(_, _)
            | Part::TrestleClip(_)
            | Part::Housing
            | Part::Hand => {
                if !opt.calm
                    && opt.prefs.flashes
                    && f.fire_age < if f.fired_kiln { 0.069 } else { 0.038 }
                {
                    &ink.muzzle
                } else {
                    &ink.mat
                }
            }
            _ => continue,
        };
        if material.0 != *plate {
            material.0 = plate.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trestle_triples_focal_length_and_reduced_motion_skips_the_ramp() {
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        let mut opt = Options::default();
        opt.prefs.lens = true;
        let base = camera_fov(&f, &opt);
        for (left, power) in [(3., 1.), (2.93, 2.), (2., 3.), (0.09, 2.), (0., 1.)] {
            f.supply.braced = left;
            let ratio = (0.5 * base).tan() / (0.5 * camera_fov(&f, &opt)).tan();
            assert!((ratio - power).abs() < 0.0001);
            assert!((ratio - f.optic_power(&opt)).abs() < 0.0001);
        }
        f.supply.braced = 3.;
        opt.calm = true;
        let fixed = camera_fov(&f, &opt);
        assert_eq!(f.optic_power(&opt), 3.);
        f.supply.braced = 0.03;
        opt.calm = false;
        opt.prefs.lens = false;
        assert_eq!(camera_fov(&f, &opt), fixed);
        f.choose_slot(1);
        assert_eq!(camera_fov(&f, &opt), base);
    }
    #[test]
    fn reduced_motion_keeps_a_real_return_on_its_lane_without_spinning() {
        let mut f = Fight::default();
        let start = Vec3::new(1., 0., 0.);
        f.guard.darts.push(Bolt {
            start,
            pos: Vec3::X * 6.,
            dir: Vec3::X,
            passed: false,
        });
        let low = place(Effect::Return(0), &f, Vec3::ZERO, true).unwrap();
        let full = place(Effect::Return(0), &f, Vec3::ZERO, false).unwrap();
        assert_eq!(low.translation, full.translation);
        assert_eq!(low.scale.z, 1.65);
        assert_eq!(low.rotation, Quat::from_rotation_arc(Vec3::Z, Vec3::X));
        assert!(low.scale.z < full.scale.z);
        assert!(place(Effect::Comet(0), &f, Vec3::ZERO, true).is_none());
        f.clear_projectiles();
        assert!(place(Effect::Return(0), &f, Vec3::ZERO, true).is_none());
    }
    #[test]
    fn all_prints_are_indexed_and_finite() {
        for g in [
            impact(),
            plume(),
            flake(),
            imprint(),
            arc(BONE, SUN, 3),
            arc(LIVERY, BLACK, 2),
            arc(SIGNAL, BLACK, 4),
            arc(MOON, LIVERY, 6),
            wake(),
            return_dart(),
            boarding(true),
            boarding(false),
        ] {
            g.verify();
        }
    }
    #[test]
    fn debris_is_bounded_and_lands_in_the_room() {
        let mut f = Fight {
            hp: [0, 3, 3],
            ..default()
        };
        let eye = SPAWN.extend(1.6);
        for n in 0..=150 {
            let t = n as f32 * DT;
            f.busted[0] = t;
            f.hurt[0] = t;
            f.contact[0] = f.centers[0] - Vec3::X * 1.6;
            for j in 0..13 {
                for id in [
                    Effect::Cut(0),
                    Effect::Petal(0, j),
                    Effect::Foil(0, j),
                    Effect::Crack(0),
                    Effect::Halo(0),
                ] {
                    assert!(place(id, &f, eye, true).is_none());
                    if let Some(q) = place(id, &f, eye, false) {
                        assert!(
                            q.translation.is_finite()
                                && q.rotation.is_normalized()
                                && q.scale.is_finite()
                        );
                        assert!(q.scale.min_element() > 0. && q.scale.max_element() < 6.0);
                        assert!(t < 1.0);
                        if matches!(id, Effect::Foil(..)) {
                            assert!(q.translation.z >= 0.075);
                        }
                    }
                }
            }
        }
        let p = place(Effect::Stain(0), &f, eye, false).unwrap();
        assert_eq!(p.translation.xy(), f.centers[0].xy());
        assert!(p.translation.z > 0.02 && p.translation.z < 0.08);
        assert!(place(Effect::Stain(1), &f, eye, false).is_none());
        assert!(place(Effect::Stain(0), &Fight::default(), eye, false).is_none());
    }
    #[test]
    fn calm_lens_is_fixed_and_normal_lens_settles() {
        let mut f = Fight {
            burst: true,
            fired_kiln: true,
            ..default()
        };
        let mut high = 0f32;
        for i in 0..60 {
            f.dash_age = DT * i as f32;
            f.fire_age = f.dash_age;
            assert_eq!(lens_pulse(&f, true), 0.);
            let v = lens_pulse(&f, false);
            assert!((0.0..0.114).contains(&v));
            high = high.max(v);
            if i >= 33 {
                assert_eq!(v, 0.)
            }
        }
        assert!(high > 0.08);
    }
    #[test]
    fn a_swap_cannot_start_or_cut_off_the_last_shots_lens_pulse() {
        for kiln in [false, true] {
            let mut f = Fight {
                burst: kiln,
                fired_kiln: kiln,
                fire_age: 0.125,
                ..default()
            };
            let pulse = lens_pulse(&f, false);
            assert_eq!(pulse > 0., kiln);
            f.burst = !kiln;
            assert_eq!(lens_pulse(&f, false), pulse);
            assert_eq!(lens_pulse(&f, true), 0.);
        }
    }
    #[test]
    fn bolt_trail_is_bounded_by_its_actual_source() {
        let mut f = Fight::default();
        let start = Vec3::new(73., 50., 1.8);
        let eye = SPAWN.extend(1.6);
        let axis = (eye - start).normalize();
        for n in 1..=90 {
            let pos = start + axis * 21. * DT * n as f32;
            f.shots.clear();
            f.shots.push(Bolt {
                passed: false,
                start,
                pos,
                dir: axis,
            });
            let bullet = place(Effect::Comet(0), &f, eye, false).unwrap();
            let rear = bullet.transform_point(-Vec3::Z);
            assert!(pos.distance(rear) <= 4.701);
            assert!((rear - start).dot(axis) >= -0.0001);
            assert!(place(Effect::Comet(0), &f, eye, true).is_none());
        }
    }
    #[test]
    fn exit_paint_only_when_boarding_is_possible() {
        let mut f = Fight::default();
        let eye = SPAWN.extend(1.6);
        let paint = |a: &Fight, calm| place(Effect::Platform, a, eye, calm);
        let p = Vec2::new(121., 50.);
        f.route.sheet.exit = Some(p);
        assert!(paint(&f, false).is_none());
        f.hp = [0; 3];
        for calm in [false, true] {
            assert_eq!(paint(&f, calm).unwrap().translation.xy(), p);
        }
        f.update_route(p - Vec2::X * (episode::BOARD_RADIUS + 0.001));
        assert!(!f.route.extracted);
        f.update_route(p - Vec2::X * (episode::BOARD_RADIUS - 0.001));
        assert!(f.route.extracted);
        assert!(paint(&f, false).is_none());
    }
}
