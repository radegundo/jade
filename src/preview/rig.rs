//! The camera is never a child of a shaking bone. All secondary motion lives on
//! the tool, the machinery or particles. Construct each mesh once at startup.
use super::{geo::*, metal::*, *};
use bevy::math::Mat3;
use std::f32::consts::PI;

mod spin;
pub(super) mod weak_parts;

#[derive(Component, Clone, Copy)]
pub(super) enum Part {
    Weapon,
    Blade,
    SwordGrip,
    Sleeve,
    PommelGrip,
    LeftSleeve,
    CutEdge(usize),
    Housing,
    Group(usize),
    Cartridge(f32, bool),
    Magazine,
    ReloadPalm,
    Charge(usize, bool),
    FurnacePod(u8),
    ReloadLink(usize),
    #[cfg(test)]
    Jacket(f32),
    #[cfg(test)]
    Seal,
    BurstRay(usize),
    Dent(usize),
    Husk(usize),
    Core(usize),
    Runner(usize),
    Skid(usize, f32),
    Twin(usize, f32),
    Portal(usize),
    Semaphore(usize, bool),
    Sleeper(usize),
    Wave(usize),
    Relay,
    Train,
    Lamp(usize),
    Door(f32),
    Rail(f32),
    Breech,
    Hand,
    Index(bool),
    SpinCoat,
    Dial,
    Flash,
    Shell(usize),
    Beam,
    Trail(usize),
    Wavefront(usize),
    Freight(usize, usize),
    Tether(usize),
    Winch(usize),
    Ammo(usize),
    Quarry(usize, usize),
    Wake(usize),
    AshRing(usize, usize),
    Sight(usize),
    Aperture(usize),
    Stolen(usize),
    Stanchion(usize),
    Brace(usize),
    Lance(usize, usize),
    Reticle(usize),
    Mortar(usize),
    Cinder(usize, usize),
    Anchor(usize),
    Head(usize),
    Pupil(usize),
    Crown(usize),
    Shoulder(usize, f32),
    Primary(usize, f32, usize),
    Talon(usize, f32),
    Shadow(usize),
    Ring(usize),
    Cone(usize),
    Round(usize),
    Shard(usize),
    Fan(f32, f32),
}
pub(super) fn setup(
    mut cmds: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    press: Res<PrintAtlas>,
    coats: Res<silhouette::Coats>,
    gear: Res<player::Gear>,
    f: Res<Fight>,
) {
    let mat = press.mat.clone();
    let opaque = |id: Handle<Mesh>| (Mesh3d(id), MeshMaterial3d(mat.clone()));
    let root = (Transform::IDENTITY, Visibility::Visible);
    cmds.spawn((
        Player,
        Transform::from_translation(f.route.sheet.spawn.extend(0.)),
    ));
    let cam = cmds
        .spawn((
            Camera3d::default(),
            IsDefaultUiCamera,
            Projection::Perspective(PerspectiveProjection {
                near: 0.012,
                far: 760.,
                ..default()
            }),
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            Msaa::Off,
            shutter::lens(),
            print::camera(),
        ))
        .id();
    let weapon = cmds.spawn((ChildOf(cam), Part::Weapon, root)).id();
    for (index, g) in works::GROUPS.iter().enumerate() {
        if g.slot == SHRIKE {
            continue;
        }
        cmds.spawn((
            ChildOf(weapon),
            Part::Group(index),
            Visibility::Hidden,
            gear.tool(g.shape(), &mut meshes),
        ));
    }
    cmds.spawn((
        ChildOf(weapon),
        Part::Magazine,
        Visibility::Hidden,
        gear.tool(works::feeder(), &mut meshes),
    ));
    cmds.spawn((
        ChildOf(weapon),
        Part::ReloadPalm,
        Visibility::Hidden,
        gear.tool(works::palm(), &mut meshes),
    ));
    for rounds in 0..=supply::CLIP[3] {
        cmds.spawn((
            ChildOf(weapon),
            Part::FurnacePod(rounds),
            Visibility::Hidden,
            gear.tool(reload::furnace::cassette(rounds), &mut meshes),
        ));
    }
    for slot in (0..SHRIKE).filter(|&i| !matches!(i, 1 | 3 | 6)) {
        for spent in [false, true] {
            cmds.spawn((
                ChildOf(weapon),
                Part::Charge(slot, spent),
                Visibility::Hidden,
                gear.tool(reload::charge(slot, spent), &mut meshes),
            ));
        }
    }
    for link in 0..2 {
        cmds.spawn((
            ChildOf(cam),
            Part::ReloadLink(link),
            Visibility::Hidden,
            gear.tool(works::arm_mesh(link == 1), &mut meshes),
        ));
    }
    for side in [-1., 1.] {
        for spent in [true, false] {
            cmds.spawn((
                ChildOf(weapon),
                Part::Cartridge(side, spent),
                Visibility::Hidden,
                gear.tool(works::cartridge(spent), &mut meshes),
            ));
        }
    }
    for (part, shape) in [
        (Part::Housing, housing()),
        (Part::Breech, bolt()),
        (Part::Rail(-1.), rail(-1.)),
        (Part::Rail(1.), rail(1.)),
        (Part::Dial, dial()),
        (Part::Hand, hand()),
        (Part::Index(false), index_link()),
        (Part::Index(true), index_link()),
        (Part::SpinCoat, spin_coat()),
    ] {
        cmds.spawn((ChildOf(weapon), part, gear.tool(shape, &mut meshes)));
    }
    // The muzzle and the spent shells keep ordinary ink.
    cmds.spawn((
        ChildOf(weapon),
        Part::Flash,
        opaque(meshes.add(flash().mesh())),
    ));
    cmds.spawn((
        ChildOf(cam),
        Part::Blade,
        Visibility::Hidden,
        gear.guard(blade::shape(), &mut meshes),
    ));
    cmds.spawn((
        ChildOf(cam),
        Part::Sleeve,
        Visibility::Hidden,
        gear.tool(blade::sleeve(), &mut meshes),
    ));
    for (part, shape) in [
        (Part::SwordGrip, blade::gauntlet()),
        (Part::PommelGrip, blade::offhand()),
        (Part::LeftSleeve, blade::sleeve()),
    ] {
        cmds.spawn((
            ChildOf(cam),
            part,
            Visibility::Hidden,
            gear.tool(shape, &mut meshes),
        ));
    }
    for index in 0..wrist::N {
        cmds.spawn((
            ChildOf(cam),
            Part::Winch(index),
            Visibility::Hidden,
            gear.tool(wrist::shape(index), &mut meshes),
        ));
    }
    let shell = meshes.add(casing().mesh());
    for i in 0..3 {
        cmds.spawn((ChildOf(cam), Part::Shell(i), opaque(shell.clone())));
    }
    let ammo = meshes.add(supply::box_mesh().mesh());
    for i in 0..supply::CRATES {
        cmds.spawn((Part::Ammo(i), opaque(ammo.clone()), Visibility::Hidden));
    }
    let orange = meshes.add(splinter(false).mesh());
    let mint = meshes.add(ember(true).mesh());
    for i in 0..3 {
        cmds.spawn((
            ChildOf(cam),
            Part::CutEdge(i),
            opaque(mint.clone()),
            Visibility::Hidden,
        ));
    }
    let doorway = meshes.add(gate().mesh());
    let pulse = meshes.add(band(MOON).mesh());
    let faces = [false, true].map(|w| meshes.add(relay_plate(w).mesh()));
    let dormant = meshes.add(signal_eye().mesh());
    let hot = meshes.add(clapper::core().mesh());
    for i in 0..3 {
        cmds.spawn((Part::Core(i), opaque(hot.clone()), Visibility::Hidden));
    }
    let hull = meshes.add(choir::hull().mesh());
    for i in 0..2 {
        cmds.spawn((Part::Husk(i), opaque(hull.clone()), Visibility::Hidden));
    }
    let chip = meshes.add(marks::mesh());
    for i in 0..marks::CAPACITY {
        cmds.spawn((Part::Dent(i), opaque(chip.clone())));
    }
    for i in 0..tool::PELLETS - 1 {
        cmds.spawn((Part::BurstRay(i), opaque(mint.clone())));
    }
    for i in 0..2 {
        cmds.spawn((Part::Portal(i), opaque(doorway.clone())));
        for (index, face) in faces.iter().enumerate() {
            cmds.spawn((Part::Semaphore(i, index == 1), opaque(face.clone())));
        }
        cmds.spawn((Part::Sleeper(i), opaque(dormant.clone())));
        cmds.spawn((Part::Wave(i), opaque(pulse.clone())));
    }
    cmds.spawn((
        Part::Relay,
        opaque(meshes.add(highline::marker().mesh())),
        Visibility::Hidden,
    ));
    cmds.spawn((Part::Train, opaque(meshes.add(platform().mesh()))));
    for i in 0..3 {
        cmds.spawn((
            Part::Lamp(i),
            opaque(meshes.add(platform_lamps(i, true).mesh())),
        ));
    }
    for s in [-1., 1.] {
        cmds.spawn((Part::Door(s), opaque(meshes.add(portal_leaf(s).mesh()))));
    }
    let crawler = meshes.add(silhouette::etched(runner()));
    let shoes = [-1., 1.].map(|s| meshes.add(silhouette::etched(runner_skid(s))));
    let wheel = meshes.add(flywheel().mesh());
    for (x, y) in [(30., 16.36), (52., 16.36), (74., 16.36), (96., 16.36)] {
        cmds.spawn((Part::Fan(x, y), opaque(wheel.clone())));
    }
    let eye_mesh = meshes.add(eye().mesh());
    let bird = meshes.add(silhouette::etched(crown()));
    let head_mesh = meshes.add(silhouette::etched(sentry()));

    let shock = meshes.add(band(LIGHT).mesh());
    let warning = meshes.add(warning().mesh());
    let ground = meshes.add(shade().mesh());
    let arms = [-1., 1.].map(|s| {
        (
            s,
            meshes.add(silhouette::etched(shoulder(s))),
            meshes.add(silhouette::etched(talon(s))),
            [0, 1, 2].map(|j| meshes.add(silhouette::etched(quill(s, j)))),
        )
    });
    let mut cast = vec![Vec::new(); hunt::COUNT as usize + 1];
    for (index, group) in specimens::GROUPS.iter().enumerate() {
        let row = &mut cast[group.id as usize];
        row.push(weak_parts::Casting::bake(index, row.len(), &mut meshes));
    }
    let pressure = meshes.add(band(HONEY).mesh());
    let ember_tip = meshes.add(cinder().mesh());
    let mut hot = Geo::default();
    hot.slab([0., 0., 0.], [1., 1., 1.], 0., SIGNAL);
    let stripe = meshes.add(hot.mesh());
    let aperture = meshes.add(aperture().mesh());
    for (i, coat) in coats.0.iter().enumerate() {
        let enamel = |id| (Mesh3d(id), MeshMaterial3d(coat.clone()));
        let anchor = cmds.spawn((Part::Anchor(i), root)).id();
        for j in 0..cast.iter().map(Vec::len).max().unwrap_or(0) {
            cmds.spawn((
                Part::Quarry(i, j),
                enamel(head_mesh.clone()),
                Visibility::Hidden,
            ));
        }
        cmds.spawn((Part::Wake(i), opaque(pressure.clone()), Visibility::Hidden));
        cmds.spawn((Part::Sight(i), opaque(stripe.clone()), Visibility::Hidden));
        cmds.spawn((
            Part::Aperture(i),
            opaque(aperture.clone()),
            Visibility::Hidden,
        ));
        cmds.spawn((Part::Stolen(i), opaque(orange.clone()), Visibility::Hidden));
        cmds.spawn((Part::Stanchion(i), opaque(mint.clone()), Visibility::Hidden));
        cmds.spawn((Part::Brace(i), opaque(pressure.clone()), Visibility::Hidden));
        cmds.spawn((
            Part::Reticle(i),
            opaque(pressure.clone()),
            Visibility::Hidden,
        ));
        cmds.spawn((
            Part::Mortar(i),
            opaque(ember_tip.clone()),
            Visibility::Hidden,
        ));
        for j in 0..8 {
            cmds.spawn((
                Part::Lance(i, j),
                opaque(ember_tip.clone()),
                Visibility::Hidden,
            ));
        }
        for j in 0..5 {
            cmds.spawn((
                Part::AshRing(i, j),
                opaque(pressure.clone()),
                Visibility::Hidden,
            ));
            cmds.spawn((
                Part::Cinder(i, j),
                opaque(ember_tip.clone()),
                Visibility::Hidden,
            ));
        }
        for (part, id) in [
            (Part::Runner(i), crawler.clone()),
            (Part::Skid(i, -1.), shoes[0].clone()),
            (Part::Skid(i, 1.), shoes[1].clone()),
            (Part::Head(i), head_mesh.clone()),
        ] {
            cmds.spawn((ChildOf(anchor), part, enamel(id)));
        }
        for (part, id) in [
            (Part::Twin(i, -1.), eye_mesh.clone()),
            (Part::Twin(i, 1.), eye_mesh.clone()),
            (Part::Ring(i), shock.clone()),
            (Part::Cone(i), warning.clone()),
        ] {
            cmds.spawn((ChildOf(anchor), part, opaque(id)));
        }
        let neck = cmds
            .spawn((ChildOf(anchor), Part::Crown(i), enamel(bird.clone())))
            .id();
        cmds.spawn((ChildOf(neck), Part::Pupil(i), opaque(eye_mesh.clone())));
        for (s, arm, foot, quills) in &arms {
            cmds.spawn((ChildOf(anchor), Part::Talon(i, *s), enamel(foot.clone())));
            let elbow = cmds
                .spawn((ChildOf(anchor), Part::Shoulder(i, *s), enamel(arm.clone())))
                .id();
            for (j, id) in quills.iter().enumerate() {
                cmds.spawn((ChildOf(elbow), Part::Primary(i, *s, j), enamel(id.clone())));
            }
        }
        cmds.spawn((Part::Shadow(i), opaque(ground.clone())));
    }
    let ball = meshes.add(plasma().mesh());
    for i in 0..12 {
        cmds.spawn((Part::Round(i), opaque(ball.clone())));
    }
    cmds.spawn((Part::Beam, opaque(mint.clone())));
    for i in 0..rack::TRAILS {
        cmds.spawn((Part::Trail(i), opaque(mint.clone())));
    }
    for i in 0..rack::RINGS {
        cmds.spawn((Part::Wavefront(i), opaque(pulse.clone())));
    }
    for kind in [3, 5] {
        let handle = meshes.add(freight(kind).mesh());
        for i in 0..rack::FLYING {
            cmds.spawn((Part::Freight(i, kind), opaque(handle.clone())));
        }
    }
    for i in 0..7 {
        let id = if i == 6 {
            meshes.add(freight(1).mesh())
        } else {
            mint.clone()
        };
        cmds.spawn((Part::Tether(i), opaque(id)));
    }
    // Two shared fragment meshes, selected by handle. No entity is allocated when a machine breaks.
    for i in 0..fx::COUNT {
        cmds.spawn((Part::Shard(i), opaque(orange.clone())));
    }
    cmds.insert_resource(Fragments {
        cast,
        orange,
        mint: meshes.add(splinter(true).mesh()),
    });
}
#[derive(Resource)]
pub(super) struct Fragments {
    cast: Vec<Vec<weak_parts::Casting>>,
    orange: Handle<Mesh>,
    mint: Handle<Mesh>,
}
// Lock the leaves before moving the coach. In calm mode the car holds still
// and the indicator changes state directly, without a chase.
fn train_state(f: &Fight, calm: bool) -> (f32, f32, usize) {
    let ended = f.route.timeout || f.route.extracted;
    let open = if calm {
        f32::from(!ended && f.route.exit_age > 0.)
    } else {
        ease((f.route.exit_age - 0.08) / 0.62) * tail((f.ending - 0.08).max(0.), 0.42)
    };
    let travel = if ended && !calm {
        let t = ((f.ending - 0.5) / 1.52).clamp(0., 1.);
        t * t * (2. - t)
    } else {
        0.
    };
    let mut lamps = if f.route.exit_age <= 0. || ended && calm {
        0
    } else if ended {
        3usize.saturating_sub((f.ending / 0.115) as usize + 1)
    } else if calm {
        3
    } else {
        (1 + (f.route.exit_age / 0.115) as usize).min(3)
    };
    if f.deadline() > 0. {
        lamps = lamps.min((f.deadline() - f.elapsed).max(0.).ceil() as usize);
    }
    (open, travel, lamps)
}
// Four split jaws make the lock visible even when looking straight down
// the laser. They are world geometry, so a wall still hides the entire tell.
fn aperture() -> Geo {
    let mut g = Geo::default();
    for i in 0..4 {
        let q = Vec2::from_angle(i as f32 * PI * 0.5);
        let point = |x: f32, y: f32| (q * x + q.perp() * y).to_array();
        g.poly(
            &[
                point(0.7, -0.28),
                point(1.02, 0.),
                point(0.7, 0.28),
                point(0.56, 0.),
            ],
            0.,
            SIGNAL,
        );
        g.poly(
            &[point(0.96, -0.12), point(1.22, 0.), point(0.96, 0.12)],
            0.015,
            HONEY,
        );
        g.poly(
            &[
                point(0.64, 0.40),
                point(0.77, 0.40),
                point(0.40, 0.77),
                point(0.40, 0.64),
            ],
            0.,
            SUN,
        );
    }
    g
}
fn cinder() -> Geo {
    let mut g = Geo::default();
    for (x, y, z, h, c) in [
        (0., 0., 0., 0.96, SIGNAL),
        (-0.36, 0.12, 0.04, 0.55, HONEY),
        (0.37, -0.25, 0.12, 0.44, SUN),
    ] {
        let v = Vec3::new(x, y, z);
        let rim = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y].map(|d| v + d * 0.19 + Vec3::Z * 0.10);
        let tip = v + Vec3::new(0.23, 0.08, h);
        for j in 0..4 {
            g.face(
                &[rim[j], rim[(j + 1) % 4], tip],
                if j == 2 { SUN } else { c },
            );
            g.face(&[rim[(j + 1) % 4], rim[j], v - Vec3::Z * 0.15], SIGNAL);
        }
    }
    g
}
fn pose(p: Vec3, q: Quat, s: f32) -> Transform {
    Transform::from_translation(p)
        .with_rotation(q)
        .with_scale(Vec3::splat(s))
}
fn z_along(axis: Vec3) -> Quat {
    if axis.length_squared() < 1e-8 {
        Quat::IDENTITY
    } else {
        Quat::from_rotation_arc(Vec3::Z, axis.normalize())
    }
}
pub(super) fn basis(yaw: f32) -> Quat {
    let local_z = Vec2::from_angle(yaw).extend(0.);
    Quat::from_mat3(&Mat3::from_cols(Vec3::Z.cross(local_z), Vec3::Z, local_z))
}

#[derive(Clone, Copy, Debug)]
pub(super) struct WeaponPose {
    turn: spin::Turn,
    pub transform: Transform,
    pub kick: f32,
    pub slide: f32,
    pub tuck: f32,
    pub action: f32,
}
pub(super) fn weapon_pose(f: &Fight, calm: bool, front: Vec2) -> WeaponPose {
    // Pure simulation uses the unmodified barrel regardless of display preferences.
    posed(f, calm, front, true, true)
}
pub(super) fn display_pose(f: &Fight, opt: &Options, front: Vec2) -> WeaponPose {
    let mut p = posed(f, opt.calm, front, opt.prefs.bob, opt.prefs.kick);
    if !opt.calm && opt.prefs.bob {
        // The wrist catches the tool after the arm. It responds to a
        // counter-strafe during the dash, without rotating the camera or ray.
        let t = f.dash_age;
        let bank = f.dash_dir.dot(front.perp());
        let counter =
            (f.lean - bank).clamp(-1., 1.) * ease(t / 0.115) * tail((t - 0.150).max(0.), 0.195);
        let rebound = ease((t - 0.310) / 0.123) * tail((t - 0.433).max(0.), 0.167);
        let travel = counter * 0.71 + bank * rebound * 0.26;
        p.transform.translation +=
            Vec3::new(-0.013 * travel, -0.0025 * rebound, 0.011 * counter.abs());
        p.transform.rotation *= Quat::from_euler(
            EulerRot::YXZ,
            0.032 * travel,
            -0.013 * rebound,
            -0.124 * travel,
        );
        p.tuck += 0.028 * rebound;
    }
    // Turn the grip out about the muzzle. This gives the barrel a longer
    // side plane at low resolution, but the flash stays over the live ray.
    if f.weapon_slot() == 3 {
        reload::furnace::frame(&mut p.transform);
    } else {
        present_bore(&mut p.transform);
    }
    works::present(f, opt, &mut p);
    if let Some(stroke) = reload::Stroke::current(f, opt) {
        stroke.wrist(&mut p.transform);
    }
    let swap = f.lower();
    if swap > 0. && !opt.calm {
        // Both guns pass the same point below the frame. Blend after the
        // wrist motion so changing hands mid-dash cannot pull a shroud back in.
        let pocket = Vec3::new(0.127, -0.307, -0.356);
        let cant = Quat::from_euler(EulerRot::XYZ, -0.52, 0.04, 0.43);
        p.transform.translation = p.transform.translation.lerp(pocket, swap);
        p.transform.rotation = p.transform.rotation.slerp(cant, swap);
    }
    p.turn = spin::Turn::apply(f, opt, &mut p.transform);
    p
}
fn present_bore(tool: &mut Transform) {
    let tip = Vec3::new(0., 0., -241.);
    let fixed = tool.transform_point(tip);
    tool.rotation *= Quat::from_euler(EulerRot::YXZ, 0.135, 0.067, -0.032);
    tool.translation += fixed - tool.transform_point(tip);
}

fn posed(f: &Fight, calm: bool, front: Vec2, bob: bool, kick_enabled: bool) -> WeaponPose {
    let age = f.mechanism_age();
    let a = if f.burst { age * 0.68 } else { age };
    let action = if calm { 0. } else { 1. };
    let kick = (ease(a / 0.019) * tail((a - 0.017).max(0.), 0.080)
        - 0.165 * ease((a - 0.070) / 0.031) * tail((a - 0.105).max(0.), 0.072))
        * action
        * f32::from(kick_enabled);
    let slide = if calm || !kick_enabled {
        0.
    } else {
        ease(a / 0.032) * (1. - ease((a - 0.066) / 0.092))
    };
    let d = f.dash_age;
    let bank = (f.dash_dir.dot(front.perp()) * 0.68 + 0.32).clamp(-1., 1.);
    let tuck = if calm {
        0.
    } else {
        ease(d / 0.050) * tail((d - 0.10).max(0.), 0.20)
            - 0.095 * ease((d - 0.22) / 0.065) * tail((d - 0.30).max(0.), 0.13)
    };
    let lift = if calm {
        0.
    } else {
        tail(f.age, 0.32) - 0.08 * ease((f.age - 0.22) / 0.10) * tail((f.age - 0.32).max(0.), 0.14)
    };
    let down = if f.hull == 0 {
        ease(f.ending / 0.45)
    } else {
        0.
    };
    let step = if calm || !bob || f.flight.airborne() {
        0.
    } else {
        f.run
    };
    let travel = if calm || !bob {
        0.
    } else {
        f.flight.spring + 0.32 * (f.flight.up / 18.).clamp(-1., 1.)
    };
    let lean = if bob { f.lean } else { 0. };
    let sway = if bob { f.sway } else { Vec2::ZERO };
    let (phase, stride) = f.step.sin_cos();
    let drift = if bob { (f.age * 2.6).sin() } else { 0. };
    let roll = if calm {
        0.
    } else {
        0.085 * lean + 0.030 * phase * step + 0.35 * sway.x
            - 0.61 * bank * tuck
            - 0.79 * lift
            - 0.67 * down
    };
    let pos = Vec3::new(
        0.145 + action * (0.0105 * phase * step - 0.009 * lean - 0.07 * sway.x)
            - 0.049 * bank * tuck
            + 0.028 * lift,
        -0.077 - travel * 0.018
            + action * (0.0016 * drift + 0.006 * (0.45 - stride.abs()) * step + 0.036 * sway.y)
            + 0.008 * kick
            - 0.018 * tuck
            - 0.105 * lift
            - 0.11 * down,
        -0.448 + 0.018 * kick + 0.020 * tuck + 0.005 * stride * step,
    );
    let pitch = -0.028 - travel * 0.045 + 0.148 * kick - 0.074 * tuck - 0.33 * lift
        + 0.015 * stride * step
        - 0.11 * action * sway.y;
    let yaw = 0.011 + 0.065 * tuck + action * (0.018 * lean + 0.21 * sway.x);
    let q = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
    WeaponPose {
        turn: default(),
        transform: {
            let load = if f.burst {
                action * (ease((age - 0.09) / 0.12) * tail((age - 0.27).max(0.), 0.26))
            } else {
                0.
            };
            let shift = Vec3::new(0., -0.010 * load, 0.011 * load);
            let bias = if f.burst {
                0.095 * kick - 0.062 * load
            } else {
                0.
            };
            pose(
                pos + shift,
                q * Quat::from_euler(EulerRot::XYZ, bias, 0., 0.22 * load),
                0.001,
            )
        },
        kick,
        slide,
        tuck,
        action,
    }
}
#[cfg(test)]
fn jacket_pose(age: f32, side: f32, action: f32) -> Transform {
    let a = age - if side > 0. { 0.045 } else { 0. };
    let open = action * ease(a / 0.145) * tail((a - 0.225).max(0.), 0.29);
    pose(
        Vec3::new(side * open * 15., -4. * open, 31. * open),
        Quat::from_rotation_y(0.052 * side * open),
        1.,
    )
}
pub(super) fn windup(f: &Fight, i: usize) -> f32 {
    if !f.active(i) || !f.started {
        return 0.;
    }
    let t = 0.6 - f.timers[i];
    // Compress, spread the feathers and hold a split warning for the last 160 ms.
    ease(t / 0.44)
}
pub(super) fn quarry_pose(
    f: &Fight,
    i: usize,
    j: usize,
    group: &specimens::Group,
    calm: bool,
) -> Transform {
    let id = group.id;
    let a = f.hunt.actors[i];
    let motion = specimens::Motion {
        clock: if f.sleeping(i) {
            0.
        } else {
            f.age + 0.61 * i as f32
        },
        stride: a.stride,
        swivel: f.facing[i] - a.turret,
        speed: sat(a.velocity.length() / 9.),
        charge: if f.shutters(i) {
            windup(f, i).max(0.78)
        } else {
            windup(f, i)
        },
        shot: f.sent[i],
        hurt: f.hurt[i],
        fall: if f.hp[i] == 0 { f.busted[i] } else { 10. },
        calm: calm || f.sleeping(i),
    };
    // Surveyor turns at its yoke in local space, with the entire tripod
    // at its deployment bearing. Turntable turns above its drive (0–2).
    let yaw = if id == 9 || id == 16 && j >= 3 {
        a.turret
    } else {
        f.facing[i]
    };
    let anchor = pose(f.centers[i], basis(yaw), 1.);
    anchor.mul_transform(group.sample(motion))
}

pub(super) fn twin_pose(f: &Fight, i: usize, s: f32) -> Transform {
    let rise = windup(f, i);
    pose(
        Vec3::new(s * 0.49, 0.08, 0.96),
        Quat::IDENTITY,
        0.42 + rise * 0.32,
    )
}

pub(super) fn pupil_pose(f: &Fight, i: usize) -> Transform {
    pose(
        Vec3::new(0.325, 0.32, 0.879),
        Quat::IDENTITY,
        0.88 + windup(f, i) * 0.49 - 0.26 * tail(f.sent[i], 0.17),
    )
}

pub(super) fn skid_pose(f: &Fight, i: usize, s: f32, calm: bool) -> Transform {
    let t = f.busted[i];
    let action = if calm { 0. } else { 1. };
    let a = f.lane_time[i];
    let crouch = ease(a / 0.16) * tail((a - 0.21).max(0.), 0.28);
    let fold = if calm {
        0.
    } else {
        0.18 * crouch + 0.21 * windup(f, i)
    };
    pose(
        Vec3::new(
            s * (1.16 + fold + 2.7 * t * action),
            (-0.18 - fold - 3.1 * t * t).max(-0.94),
            -0.21 + 0.45 * t,
        ),
        Quat::from_euler(
            EulerRot::ZYX,
            s * fold,
            s * 5.2 * t * action,
            3.8 * t * action,
        ),
        tail((t - 0.32).max(0.), 0.53).max(0.001),
    )
}

pub(super) fn body(f: &Fight, i: usize, calm: bool) -> Transform {
    let hp = f.hp[i];
    let action = if calm || f.sleeping(i) { 0.1 } else { 1. };
    let recoil = tail(f.sent[i], 0.19);
    let hit = tail(f.hurt[i], 0.21);
    let t = f.age * 2.55 + i as f32 * 2.27;
    let bob = (t.sin() * 0.10 + 0.03 * (t * 2.33).sin()) * action;
    let aim = basis(f.facing[i]);
    let lift = if hp == 0 {
        0.
    } else {
        bob + 0.15 * windup(f, i) * action
    };
    let push = action * (-0.19 * recoil - 0.245 * hit + 0.125 * windup(f, i));
    let rock = action * (0.045 * (t * 1.35).sin() + 0.16 * hit * (f.hurt[i] * 45.).cos());
    pose(
        f.centers[i]
            + Vec3::Z * (lift - if f.sleeping(i) { 0.52 } else { 0. })
            + aim * Vec3::Z * push,
        aim * Quat::from_rotation_z(
            rock + if f.hunt.mode != 0 {
                -0.024
                    * action
                    * f.hunt.actors[i]
                        .velocity
                        .dot(Vec2::from_angle(f.facing[i]).perp())
            } else if f.flanker(i) {
                0.22 * f.lane_side[i]
                    * action
                    * ease(f.lane_time[i] / 0.36)
                    * tail((f.lane_time[i] - 0.45).max(0.), 0.42)
            } else {
                0.
            },
        ),
        1.,
    )
}
fn fall(t: f32, speed: f32) -> f32 {
    (t * (speed - 9.85 * t)).max(-1.51)
}
// Shoulder, wrist and feathers travel in successive arcs. Break the symmetry
// with an asymmetric glide and a folded far wing. The wing actually turns
// through the depth axis, so its thin end can slice across the body.
fn stroke(f: &Fight, i: usize, lag: f32) -> f32 {
    let phase = f.age * 4.85 + i as f32 * 2.35 - lag;
    phase.sin() * 0.43 + (phase * 2. - 0.45).sin() * 0.094
}
pub(super) fn shoulder_pose(f: &Fight, i: usize, s: f32, calm: bool) -> Transform {
    let t = f.busted[i];
    let k = if calm || f.sleeping(i) { 0.08 } else { 1. };
    let flick = tail(f.sent[i], 0.25);
    let charge = windup(f, i);
    let drift = stroke(f, i, 0.);
    let close = tail(f.age, 0.44);
    let nudge = tail(f.hurt[i], 0.156);
    let sweep = if s > 0. { 0.87 } else { 0.29 };
    let z = s
        * (0.05
            + k * (drift * (1. - charge) + 0.28 * charge
                - 0.64 * flick
                - 0.41 * close
                - 0.21 * nudge));
    let rest = if f.sleeping(i) {
        1.
    } else if let Some(gate) = f.route.sheet.actors.get(i).and_then(|a| a.wake) {
        tail(f.route.pulse[gate], 0.30)
    } else {
        0.
    };
    let z = z - 0.64 * rest * s;
    let mut p = Vec3::new(-0.175, -0.23, -s * 0.52);
    let mut q = Quat::from_euler(
        EulerRot::ZYX,
        z,
        s * (sweep + k * (0.35 * drift - 0.36 * charge + 0.29 * close)),
        k * (0.15 + drift * 0.32),
    );
    if f.hp[i] == 0 {
        p.x += s * t * k * 3.2;
        p.y = (p.y + fall(t, if s < 0. { 4.42 } else { 3.28 })).max(-1.36);
        p.z += s * t * k * 1.9;
        q *= Quat::from_euler(EulerRot::XYZ, 6. * t * k, s * 5.2 * t * k, 4.7 * t * k);
    }
    pose(p, q, tail((t - 0.44).max(0.), 0.48).max(0.001))
}
pub(super) fn feather_pose(f: &Fight, i: usize, s: f32, j: usize, calm: bool) -> Transform {
    let t = f.busted[i];
    let k = if calm || f.sleeping(i) { 0.08 } else { 1. };
    let charge = windup(f, i);
    let row = j as f32;
    let flutter = stroke(f, i, 0.57 + row * 0.16);
    let fan = 0.07 + 0.15 * charge - 0.09 * tail(f.sent[i], 0.22);
    let z =
        s * ((1. - row) * fan + k * (flutter * 0.76 * (1. - charge) - 0.58 * tail(f.age, 0.44)));
    let off = if f.hp[i] == 0 {
        t * t * (row + 1.) * k
    } else {
        0.
    };
    let p = Vec3::new(
        s * (1.08 + off),
        0.865 - 0.193 * row + off * 0.65,
        0.04 * row - 0.22 * off,
    );
    let q = Quat::from_euler(EulerRot::ZYX, z + off, s * 0.23 * flutter * k, off * 3.);
    pose(p, q, 1. - 0.25 * ease(t / 0.8))
}
pub(super) fn neck_pose(f: &Fight, i: usize, calm: bool) -> Transform {
    let w = windup(f, i);
    let fire = tail(f.sent[i], 0.24);
    let hit = tail(f.hurt[i], 0.21);
    let t = f.busted[i];
    let power = if calm { 0.10 } else { 1. };
    let tilt = 0.065 * (f.age * 2.73 + i as f32).sin() + 0.17 * w - 0.31 * fire + 0.21 * hit;
    let p = Vec3::new(
        -0.12 * w + 0.17 * fire + 2.4 * t,
        (0.058 * w - 0.14 * fire + fall(t, 1.43)).max(-1.12),
        -0.105 * w + 0.38 * fire - 1.6 * t,
    );
    let rot = Quat::from_euler(
        EulerRot::ZYX,
        tilt * power + 3.4 * t * power,
        -0.23 * power * w - 5. * power * t,
        0.1 * power * fire,
    );
    let mut at = p * power;
    // The bill reaches beyond the breast on the bird's left. Draw the
    // neck in near the player, keeping the visible lens and hit sensor
    // together. The wings and the physical collision radius stay free.
    let tuck = f.hunt.actors[i].tuck * tail(t, 0.19);
    if tuck > 0. {
        let root = body(f, i, calm);
        let tip = root.transform_point(at + rot * Vec3::new(2.05, -0.34, 1.30));
        let span = (tip - f.centers[i]).xy();
        let pull = span - span.clamp_length_max(1.84);
        at -= root.rotation.inverse() * pull.extend(0.) * tuck;
    }
    pose(at, rot, tail((t - 0.19).max(0.), 0.54).max(0.001))
}
pub(super) fn foot_pose(f: &Fight, i: usize, s: f32, calm: bool) -> Transform {
    let k = if calm { 0.08 } else { 1. };
    let t = f.busted[i];
    let swing =
        0.28 * stroke(f, i, 1.16 + s * 0.31) - windup(f, i) * 0.43 + tail(f.sent[i], 0.28) * 0.33;
    pose(
        Vec3::new(
            -0.51 + s * 0.18,
            -0.28 - 0.065 * s - (5. * t * t).min(1.05),
            s * 0.253,
        ),
        Quat::from_rotation_z(k * (swing - 2. * t)),
        tail(t, 0.65).max(0.001),
    )
}
pub(super) fn head(f: &Fight, i: usize, calm: bool) -> Transform {
    let t = f.busted[i];
    let k = if calm { 0.2 } else { 1. };
    if f.hp[i] == 0 {
        return pose(
            Vec3::new(
                -0.74 * t * k,
                (0.18 * t - 11.5 * t * t).max(-1.19),
                -1.3 * t * k,
            ),
            Quat::from_euler(EulerRot::XYZ, 2.1 * t * k, 3.2 * t * k, -3.3 * t * k),
            tail(t, 0.70).max(0.001),
        );
    }
    pose(
        Vec3::ZERO,
        Quat::from_rotation_z(k * (0.05 * (f.age * 2.1).cos() + 0.26 * windup(f, i))),
        1.,
    )
}
// A hot chip can pass within centimetres of the eye during a lunge.
// Limit its angular footprint and shorten the tail before it crosses the lens.
fn spark_extent(distance: f32, width: f32, length: f32) -> (f32, f32) {
    let taper = ease((distance - 0.34) / 0.9);
    (
        width.min(distance * 0.036) * taper,
        length.min(distance * 0.21) * taper,
    )
}

fn freight(kind: usize) -> Geo {
    let mut m = Geo::default();
    match kind {
        1 => {
            m.wheel([0., 0., 0.], 0.13, 0., 0.43, 6, SIGNAL);
            for s in [-1., 1.] {
                let mut prong = Geo::default();
                prong.plate(
                    &[
                        [0., 0.16],
                        [s * 0.25, 0.02],
                        [s * 0.34, -0.23],
                        [s * 0.16, -0.13],
                        [0., 0.28],
                    ],
                    0.,
                    0.05,
                    EDGE,
                );
                m.mount(prong, Vec3::ZERO, Quat::from_rotation_x(PI * 0.5), 1.);
            }
        }
        3 => {
            m.wheel([0., 0., 0.], 0.22, 0., 0.72, 8, LIVERY);
            m.wheel([0., 0., 0.38], 0.19, 0., 0.14, 8, LIGHT);
            m.wheel([0., 0., -0.42], 0.16, 0., 0.18, 8, SIGNAL);
            m.wheel([0., 0., -0.66], 0.092, 0., 0.32, 6, BONE);
        }
        5 => {
            m.wheel([0.; 3], 0.49, 0.15, 0.076, 10, EDGE);
            m.wheel([0.; 3], 0.15, 0., 0.09, 8, SUN);
            for i in 0..10 {
                let pt =
                    |d: f32, r: f32| (Vec2::from_angle((i as f32 + d) * PI * 0.2) * r).to_array();
                m.plate(
                    &[pt(0., 0.45), pt(0.94, 0.45), pt(0.9, 0.668)],
                    0.,
                    0.055,
                    LIGHT,
                );
            }
        }
        _ => {
            m.wheel([0.; 3], 0.168, 0., 0.68, 6, SIGNAL);
        }
    }
    m
}
// A point-blank hit can end at the eye itself. On the next frame a
// moving player can also cross an old trail anywhere along its length.
// Keep the simulation ray intact and bound only the rendered width.
fn sight_line(eye: Vec3, a: Vec3, b: Vec3, width: f32, visible: &mut bool) -> Transform {
    let v = b - a;
    let t = sat((eye - a).dot(v) / v.length_squared().max(1e-8));
    let distance = eye.distance(a + v * t);
    let w = width.min(distance * 0.066) * ease((distance - 0.23) / 0.32);
    *visible &= w > 0.0002 && v.length_squared() > 0.0001;
    if *visible {
        emit_segment(a, b, w)
    } else {
        Transform::IDENTITY
    }
}
fn emit_segment(a: Vec3, b: Vec3, width: f32) -> Transform {
    let d = b - a;
    Transform::from_translation((a + b) * 0.5)
        .with_rotation(z_along(d))
        .with_scale(Vec3::new(width, width, d.length().max(0.001)))
}

pub(super) const EJECT_TICK: u8 = 3;
pub(super) const EJECT_PORT: Vec3 = Vec3::new(52., 19., 23.);

fn shell_pose(f: &Fight, slot: usize, calm: bool) -> Option<Transform> {
    let ticks = f.shell_ticks[slot];
    let a = ticks.saturating_sub(EJECT_TICK) as f32 * DT;
    if calm || ticks < EJECT_TICK || a >= 0.46 {
        return None;
    }
    let p = f.shell_origin[slot]
        + Vec3::new(
            a * (0.62 + slot as f32 * 0.055),
            0.94 * a - 3.1 * a * a,
            0.17 * a,
        );
    Some(pose(
        p * 0.18,
        Quat::from_euler(EulerRot::XYZ, 11. * a, 27. * a, 14. * a),
        0.00018,
    ))
}

#[derive(Default)]
pub(super) struct Stow {
    last: Option<WeaponPose>,
    from: Option<f32>,
}

#[allow(clippy::type_complexity)]
pub(super) fn animate(
    mut stow: Local<Stow>,
    f: Res<Fight>,
    opt: Res<Options>,
    colors: Res<Fragments>,
    view: Res<ViewInfo>,
    player: Single<&Transform, With<Player>>,
    mut pieces: Query<
        (&Part, &mut Visibility, &mut Transform, Option<&mut Mesh3d>),
        Without<Player>,
    >,
) {
    let calm = opt.calm;
    let front = (player.rotation * Vec3::X).xy();
    let mut wp = display_pose(&f, &opt, front);
    stow.follow(&f, &opt, &mut wp);
    let glove = wp.turn.glove(pose(
        Vec3::new(-2. * wp.tuck, -wp.kick * 3., -wp.kick * 7.),
        Quat::from_rotation_z(-0.048 * wp.tuck),
        1.,
    ));
    let stroke = reload::Stroke::current(&f, &opt);
    let slot = f.weapon_slot();
    let fork = stroke.map_or(0., |s| s.fork());
    let free = f.rack.line.is_none();
    let blade_hand = if slot == SHRIKE {
        f.blade_pose(0., &opt)
    } else {
        Transform::IDENTITY
    };
    let loading = free && slot == 1 && (0.201..0.473).contains(&fork);
    let grip = stroke.and_then(|s| s.loading_hand(free, wp.transform));
    // Keep the cable on the same brass bearing that drives the visible
    // sleeve. This is a display attachment only, never a new collision ray.
    let wrist_port = grip.map(|hand| works::wrist_pin(hand, wp.transform));
    let arm = if loading {
        Some(works::arm(fork, wp.transform))
    } else {
        grip.map(|p| works::arm_at(p, wp.transform))
    };
    let scoped = f.scoped();
    let eye = player.translation.xy().extend(view.eye_height);
    let near = |i: usize| eye.distance_squared(f.centers[i]) < 2.6 * 2.6;
    for (&part, mut v, mut t, mesh) in &mut pieces {
        let mut visible = match part {
            Part::Rail(_) | Part::Dial | Part::Breech | Part::Housing => f.weapon_slot() == 0,
            #[cfg(test)]
            Part::Seal | Part::Jacket(_) => f.burst,
            Part::Fan(_, _) => f.route.sheet.map == "nightfall",
            Part::Crown(i) | Part::Shoulder(i, _) | Part::Talon(i, _) | Part::Primary(i, _, _) => {
                !f.flanker(i) && (f.hp[i] > 0 || f.busted[i] < 0.91)
            }
            _ => true,
        };
        let next = match part {
            // Use a near-space version of the same perspective projection. The
            // barrel cannot disappear through a nearby wall. The tracer still
            // starts at the physical muzzle, well ahead of the eye.
            Part::Weapon => {
                visible = slot != SHRIKE;
                let mut a = wp.transform;
                a.translation *= 0.18;
                a.scale *= 0.18;
                a
            }
            Part::Blade => {
                visible = slot == SHRIKE;
                blade_hand
            }
            Part::SwordGrip => {
                visible = slot == SHRIKE;
                blade::grip(blade_hand)
            }
            Part::Sleeve => {
                visible = slot == SHRIKE;
                blade::arm(blade_hand)
            }
            Part::PommelGrip | Part::LeftSleeve => {
                // Both the hook and this grip use the player's left hand.
                visible = slot == SHRIKE && free;
                let glove = blade::support(blade_hand);
                if matches!(part, Part::LeftSleeve) {
                    blade::arm_at(glove, true)
                } else {
                    glove
                }
            }
            Part::CutEdge(i) => {
                visible = slot == SHRIKE
                    && !calm
                    && opt.prefs.flashes
                    && opt.prefs.streaks
                    && (9..=20).contains(&f.sword.frame);
                if visible {
                    let [a, b] = blade::edge(f.blade_pose((i + 1) as f32 * 0.012, &opt));
                    emit_segment(a.lerp(b, 0.07 * i as f32), b, 0.0007 - 0.00017 * i as f32)
                } else {
                    Transform::IDENTITY
                }
            }
            Part::Housing => Transform::IDENTITY,
            Part::Group(j) => {
                let group = &works::GROUPS[j];
                let reload_only = matches!(
                    group.name,
                    "liveRound" | "spentCase" | "smokeA" | "smokeB" | "smokeC"
                );
                visible = f.weapon_slot() == group.slot
                    && group.name != "hook"
                    && (!reload_only || stroke.is_some())
                    && !stroke.is_some_and(|s| s.detached(group));
                if !visible {
                    Transform::IDENTITY
                } else if let Some(stroke) = stroke {
                    let part = if slot == 6 && group.name == "liveRound" {
                        stroke.feed(wp.transform)
                    } else {
                        stroke.part(group)
                    };
                    if reload_only && part.scale.x < 0.001 {
                        visible = false;
                    }
                    part
                } else {
                    group.sample(if calm || !opt.prefs.kick || slot == 1 {
                        0.
                    } else {
                        f.mechanism_age()
                    })
                }
            }
            Part::ReloadLink(i) => {
                visible = arm.is_some();
                arm.map_or(Transform::IDENTITY, |links| links[i])
            }
            Part::Magazine => {
                visible = loading;
                if visible {
                    works::loader(fork, wp.transform)
                } else {
                    Transform::IDENTITY
                }
            }
            Part::ReloadPalm => {
                visible = grip.is_some();
                grip.unwrap_or_default()
            }
            Part::FurnacePod(rounds) => {
                let pose = if slot == 3 {
                    reload::furnace::cassette_pose(&f.supply, stroke, wp.transform, rounds)
                } else {
                    None
                };
                visible = pose.is_some();
                pose.unwrap_or_default()
            }
            Part::Charge(index, spent) => {
                let charge = if index != slot {
                    None
                } else if spent {
                    stroke.and_then(|s| s.eject(wp.transform))
                } else {
                    stroke
                        .filter(|s| s.inserting())
                        .map(|s| s.feed(wp.transform))
                };
                visible = charge.is_some();
                charge.unwrap_or_default()
            }
            Part::Cartridge(side, spent) => {
                let shell = if slot == 1 && (!spent || f.choir.seated(side)) {
                    works::chamber(&f.supply, side, spent, fork, wp.transform)
                } else {
                    None
                };
                visible = shell.is_some();
                shell.unwrap_or_default()
            }
            #[cfg(test)]
            Part::Jacket(s) => jacket_pose(f.mechanism_age(), s, wp.action),
            #[cfg(test)]
            Part::Seal => pose(Vec3::new(0., 0., 129. + wp.slide * 6.), Quat::IDENTITY, 1.),
            Part::Core(i) => {
                let core = f.encore.cores[i];
                visible = core.is_some() && !f.ended();
                core.map_or(Transform::IDENTITY, |c| clapper::pose(c.pos, c.age, calm))
            }
            Part::Husk(i) => {
                let pose = f.choir.pose(i, calm, eye);
                visible = !f.ended() && pose.is_some();
                pose.unwrap_or_default()
            }
            Part::Dent(i) => {
                let dent = f
                    .marks
                    .pose(i)
                    .filter(|p| p.translation.distance_squared(eye) >= 0.6 * 0.6);
                visible = dent.is_some();
                dent.unwrap_or_default()
            }
            Part::BurstRay(i) => {
                let b = f.wings[i];
                let age = f.fire_age;
                // All nine trails share the physical muzzle and stop at
                // their individual, depth-tested contacts.
                let a = f.muzzle;
                visible = f.fired_kiln
                    && !calm
                    && opt.prefs.flashes
                    && opt.prefs.streaks
                    && f.streak > 0.
                    && a.distance_squared(b) > 0.26;
                let start = a.lerp(b, ease((age - 0.017) / 0.123));
                sight_line(
                    eye,
                    start,
                    b,
                    (0.022 * tail(age, 0.142)).max(0.001),
                    &mut visible,
                )
            }
            Part::Semaphore(i, _) | Part::Sleeper(i) => {
                if let Some(gate) = f.route.sheet.gates.get(i) {
                    let target = f.route.sheet.actors.iter().position(|a| a.wake == Some(i));
                    let open = f.route.opened[i];
                    let age = f.route.pulse[i];
                    if let Part::Semaphore(_, marked) = part {
                        visible = marked == target.is_some() && (!open || (!calm && age < 0.17));
                        let mut plate = pose(gate.center().extend(0.013), basis(PI), 1.);
                        plate.scale.x = (gate.to_y - gate.from_y) / 10.;
                        if open {
                            let fold = ease(age / 0.17);
                            plate.scale.x *= (1. - fold).max(0.001);
                        }
                        plate
                    } else if let Some(j) = target {
                        visible = !open && f.hp[j] > 0;
                        let at = f.centers[j] + Vec3::Z * 1.98;
                        pose(
                            at,
                            basis((player.translation.xy() - at.xy()).to_angle()),
                            0.96,
                        )
                    } else {
                        visible = false;
                        Transform::IDENTITY
                    }
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Portal(i) | Part::Wave(i) => {
                if let Some(gate) = f.route.sheet.gates.get(i) {
                    let mid = gate.center();
                    if matches!(part, Part::Portal(_)) {
                        let mut r = pose(mid.extend(0.013), basis(PI), 1.);
                        r.scale.x = (gate.to_y - gate.from_y) / 10.;
                        r
                    } else {
                        let t = f.route.pulse[i];
                        visible = !calm && t < 0.44;
                        let mut pos = mid.extend(1.75);
                        let target = f
                            .route
                            .sheet
                            .actors
                            .iter()
                            .position(|a| a.wake == Some(i))
                            .map(|j| f.centers[j])
                            .unwrap_or(pos + 16. * Vec3::X);
                        pos = pos.lerp(target, ease((t + 0.065) / 0.50));
                        pose(pos, basis(PI), 0.25 + 1.5 * tail(t, 0.44))
                    }
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Relay => {
                visible = f.relay() && f.ready_to_leave() && !f.ended();
                if visible {
                    let at = f.route.sheet.exit.unwrap();
                    let ground = f.route.boarding_height;
                    let turn = if calm { 0. } else { f.route.exit_age * 0.68 };
                    pose(at.extend(ground + 0.07), Quat::from_rotation_z(turn), 1.)
                } else {
                    Transform::IDENTITY
                }
            }
            Part::Train | Part::Door(_) | Part::Lamp(_) => {
                if let Some(at) = f.route.sheet.exit
                    && !f.relay()
                {
                    let (open, depart, lamps) = train_state(&f, calm);
                    if let Part::Lamp(i) = part {
                        visible = i < lamps;
                    }
                    let mut p =
                        at.extend(f.route.boarding_height) + Vec3::new(5.43, -depart * 16., 0.);
                    if let Part::Door(s) = part {
                        p += Vec3::new(-0.64, -s * (0.035 + 3.41 * open), 0.);
                    }
                    pose(p, basis(PI), 1.)
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Runner(i) => {
                visible = f.flanker(i) && (f.hp[i] > 0 || f.busted[i] < 0.70);
                head(&f, i, calm)
            }
            Part::Skid(i, s) => {
                let t = f.busted[i];
                visible = f.flanker(i) && t < 0.85;
                skid_pose(&f, i, s, calm)
            }
            Part::Twin(i, s) => {
                visible = f.flanker(i) && f.active(i) && !near(i);
                twin_pose(&f, i, s)
            }
            Part::Rail(s) => pose(
                Vec3::new(s * 3.2 * wp.slide, wp.kick * 2., (21. + s * 4.) * wp.slide),
                Quat::from_rotation_z(-0.032 * wp.slide * s),
                1.,
            ),
            Part::Breech => pose(
                Vec3::new(0., 2. * wp.slide, -41. * wp.slide),
                Quat::IDENTITY,
                1.,
            ),
            Part::Hand if slot == 3 => {
                let mut held = glove;
                held.translation += Vec3::new(0., -52., -80.);
                held
            }
            Part::Hand => glove,
            Part::Index(base) => {
                visible = slot == 0;
                spin::index(glove, base)
            }
            Part::SpinCoat => {
                visible = wp.turn.needs_coat();
                glove
            }
            Part::Dial => {
                // Carry the chamber through one flat as the slide comes back.
                // An eight-sided drum finishes with the next face in register.
                let turn = ease((f.mechanism_age() - 0.017) / 0.101);
                let spin = wp.action * std::f32::consts::FRAC_PI_4 * turn;
                let seated = pose(Vec3::new(0., -19., 0.), Quat::from_rotation_z(spin), 1.);
                stroke.map_or(seated, |s| s.drum(seated))
            }
            Part::Flash => {
                let a = if f.fired_kiln {
                    f.fire_age * 0.69
                } else {
                    f.fire_age
                };
                visible = !calm && opt.prefs.flashes && a < 0.073;
                let s = (0.78 + 0.76 * ease(a / 0.014))
                    * tail((a - 0.018).max(0.), 0.055)
                    * if f.fired_kiln { 1.38 } else { 1. };
                pose(
                    f.tip() - Vec3::Z * (5. + f.fire_age.min(0.06) * 740.),
                    Quat::from_rotation_z(f.serial as f32 * 2.39),
                    s.max(0.002),
                )
            }
            Part::Shell(i) => match shell_pose(&f, i, calm) {
                Some(shell) => shell,
                None => {
                    visible = false;
                    Transform::IDENTITY
                }
            },
            Part::Beam => {
                let a = f.muzzle;
                let b = f.aim_end;
                let last = if f.fired_kiln { 0.142 } else { 0.108 };
                visible = !calm
                    && opt.prefs.flashes
                    && opt.prefs.streaks
                    && f.streak > 0.
                    && a.distance_squared(b) > 0.26;
                let start = a.lerp(b, ease((f.fire_age - 0.022) / (last - 0.022)));
                let w = if f.fired_kiln { 0.039 } else { 0.032 };
                sight_line(
                    eye,
                    start,
                    b,
                    (w * tail(f.fire_age, last)).max(0.001),
                    &mut visible,
                )
            }
            Part::Trail(i) => {
                if let Some(r) = f.rack.trails.get(i) {
                    let a = if r.life < 0.08 {
                        r.start.lerp(r.end, sat(r.time / r.life))
                    } else {
                        r.start
                    };
                    let w = r.width * tail(r.time, r.life).max(0.06);
                    visible = !calm && opt.prefs.flashes && opt.prefs.streaks;
                    sight_line(eye, a, r.end, w, &mut visible)
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Wavefront(i) => {
                if let Some(r) = f.rack.rings.get(i) {
                    visible = !calm && opt.prefs.flashes && r.time < 0.18;
                    pose(
                        r.pos,
                        z_along(r.dir) * Quat::from_rotation_z(r.time * 2.7),
                        r.radius * (0.12 + 0.88 * ease(r.time / 0.18)),
                    )
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Freight(i, kind) => {
                if let Some(r) = f.rack.projectiles.get(i).filter(|r| r.kind == kind) {
                    let mut rot = z_along(r.dir);
                    if kind == 5 {
                        rot =
                            rot * Quat::from_rotation_x(1.34) * Quat::from_rotation_z(21. * r.age);
                    }
                    pose(r.pos, rot, 1.)
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Ammo(i) => {
                let site = f.supply.crates[i];
                visible = site.is_some()
                    && f.supply.dry[i] <= 0.
                    && !f.drill
                    && eye.distance_squared(site.unwrap_or_default() + Vec3::Z * 0.7) > 1.1;
                pose(
                    site.unwrap_or_default(),
                    basis(if i % 2 == 0 { 2.85 } else { 3.47 }),
                    1.,
                )
            }
            Part::Winch(j) => {
                if let Some(line) = f.rack.line.filter(|_| wrist_port.is_none()) {
                    let mut w = wrist::pose(j, line.age, calm);
                    w.translation *= 0.18;
                    w.scale *= 0.18;
                    w
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Tether(i) => {
                if let Some(line) = f.rack.line {
                    let face = front.extend(view.pitch).normalize_or_zero();
                    let eye = player.translation.xy().extend(view.eye_height);
                    let camera = Transform::from_translation(eye).looking_to(face, Vec3::Z);
                    let port = wrist_port.unwrap_or_else(|| wrist::port(line.age));
                    let a = camera.transform_point(port);
                    let delta = line.at - a;
                    let sample = |j| {
                        let v = j as f32 / 6.;
                        a + delta * v - Vec3::Z * (v * (1. - v) * delta.length().min(9.) * 0.082)
                    };
                    if i == 6 {
                        pose(line.at, z_along(delta), delta.length().clamp(0.11, 1.))
                    } else {
                        // The loading hand can pass much closer to the lens
                        // than the outstretched winch. Match its angular gauge.
                        let width = if i == 0 && wrist_port.is_some() {
                            (-port.z * 0.032).clamp(0.005, 0.022)
                        } else {
                            0.022 + 0.002 * i as f32
                        };
                        emit_segment(sample(i), sample(i + 1), width)
                    }
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Quarry(i, j) => {
                let id = f.hunt.id[i] as usize;
                if id > 0
                    && (f.hp[i] > 0 || f.busted[i] < 0.91)
                    && let Some(casting) = colors.cast[id].get(j)
                {
                    let handle = casting.handle(&f, i);
                    if let Some(mut slot) = mesh
                        && slot.0 != *handle
                    {
                        slot.0 = handle.clone();
                    }
                    quarry_pose(&f, i, j, &specimens::GROUPS[casting.index], calm)
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Brace(i) => {
                let q = f.centers[i];
                let front = Vec2::from_angle(f.facing[i]).extend(0.);
                visible = f.shutters(i) && !f.ended();
                pose(q + front * 1.17, z_along(front), 1.56)
            }
            Part::Stolen(i) => {
                let a = f.hunt.actors[i];
                let front = Vec2::from_angle(f.facing[i]).extend(0.);
                visible = a.stolen && f.active(i) && !f.ended();
                pose(
                    f.centers[i] + front * 0.52 + Vec3::Z * 0.85,
                    z_along(front),
                    0.46,
                )
            }
            Part::Stanchion(i) => {
                let a = f.hunt.actors[i];
                let [q, r] = a.ray.unwrap_or([Vec3::ZERO, Vec3::X]);
                visible = f.hunt.id[i] == 13 && f.active(i) && !f.ended() && a.ray.is_some();
                sight_line(eye, q, r, 0.108, &mut visible)
            }
            Part::Aperture(i) => {
                let a = f.hunt.actors[i];
                let p = f.centers[i] + a.aim * 1.86;
                visible = f.hunt.id[i] == 9
                    && f.active(i)
                    && !f.ended()
                    && f.timers[i] <= 0.60
                    && a.ray.is_some()
                    && !near(i);
                let close = if calm {
                    if a.locked { 1. } else { 0. }
                } else {
                    ease((0.60 - f.timers[i]) / (0.60 - hunt::BEAM_LOCK))
                };
                let roll = if calm { 0. } else { (1. - close) * PI * 0.25 };
                let radius = (2.65 - close * 1.2) * sat(eye.distance(p) / 9.);
                pose(
                    p,
                    z_along(a.aim) * Quat::from_rotation_z(roll),
                    radius.max(0.01),
                )
            }
            Part::Sight(i) | Part::Lance(i, _) => {
                let a = f.hunt.actors[i];
                let id = f.hunt.id[i];
                let jet = id == 10 && f.sent[i] < 0.63;
                let beam = id == 9 && f.attack_age(i).is_some();
                let heat = 1. - sat(f.sent[i] / hunt::BEAM_TRAIL);
                let [q, mut end] = a.ray.unwrap_or([Vec3::ZERO, Vec3::X]);
                // End a laser just short of the near plane if the player is
                // looking down it. A full-screen red slab hides the timing.
                let axis = (end - q).normalize_or_zero();
                let near = (eye - q).dot(axis);
                if near > 0.
                    && near < (end - q).length() + 1.3
                    && (q + axis * near).distance(eye) < 1.3
                {
                    end = q + axis * (near - 1.42).max(0.);
                }
                visible = id != 13
                    && f.active(i)
                    && !f.ended()
                    && a.ray.is_some()
                    && end.distance(q) > 0.26;
                if let Part::Lance(_, j) = part {
                    visible &= jet || beam && !calm;
                    let shift = if calm { 0.4 } else { (f.sent[i] * 6.).fract() };
                    let t = (j as f32 + shift) / 8.;
                    let blade = if j % 2 == 0 { 1. } else { -1. };
                    let spread = axis.xy().perp().extend(blade * 0.68);
                    // A straight line of embers cuts across the painted
                    // lane on release. The Welder plume keeps its wider fan.
                    let (p, scale) = if beam {
                        (q.lerp(end, t), 0.32 + heat * 0.75)
                    } else {
                        (q.lerp(end, t) + spread * blade * t * 0.48, 0.38 + 0.89 * t)
                    };
                    visible &= p.distance_squared(eye) > 1.;
                    pose(p, z_along(axis), scale)
                } else {
                    let width = if beam {
                        if calm {
                            0.10
                        } else {
                            0.05 + 0.21 * heat * heat
                        }
                    } else if id == 9 && a.locked {
                        0.075
                    } else if jet {
                        0.21
                    } else if id == 11 && f.sent[i] < 0.33 {
                        0.095
                    } else if a.locked {
                        0.048
                    } else {
                        0.024
                    };
                    sight_line(eye, q, end, width, &mut visible)
                }
            }
            Part::Reticle(i) | Part::Mortar(i) => {
                let a = f.hunt.actors[i];
                let t = f.sent[i];
                let [q, apex, end] = a.drop.unwrap_or([Vec3::ZERO; 3]);
                let wait = windup(&f, i) > 0.;
                visible = f.active(i)
                    && !f.ended()
                    && f.hunt.id[i] == 12
                    && a.drop.is_some()
                    && (wait || t < 0.77);
                if matches!(part, Part::Mortar(_)) {
                    visible &= t < 0.56;
                    let p = if t < 0.28 {
                        q.lerp(apex, sat(t / 0.28))
                    } else {
                        apex.lerp(end, sat((t - 0.28) / 0.28))
                    };
                    pose(p, Quat::from_rotation_x(PI), 1.5)
                } else {
                    let radius = if wait {
                        6.5 - windup(&f, i)
                    } else if t < 0.56 {
                        5.5 - 1.3 * ease(t / 0.56)
                    } else {
                        4.2
                    };
                    pose(
                        end,
                        Quat::from_rotation_z(if calm { 0. } else { f.age * 2.35 }),
                        radius,
                    )
                }
            }
            Part::AshRing(i, j) | Part::Cinder(i, j) => {
                let a = f.hunt.actors[i];
                let t = f.sent[i] - j as f32 * 0.09;
                let ring = matches!(part, Part::AshRing(..));
                visible = f.hunt.id[i] == 7
                    && f.active(i)
                    && !f.ended()
                    && !a.hit
                    && a.ash[j].is_some()
                    && t < 1.55
                    && (ring || t >= 0.);
                let at = a.ash[j].unwrap_or(Vec3::ZERO);
                let rot = Quat::from_rotation_z(j as f32 * 1.63 + if calm { 0. } else { t * 1.75 });
                if ring {
                    pose(at, rot, 2.1 + (1. - ease(t / 0.32)) * 0.54)
                } else {
                    let p = a.source.lerp(at, ease(t / 0.32));
                    let size = if t < 0.32 {
                        0.66
                    } else {
                        1.08 + if calm { 0. } else { 0.22 * (t * 18.).sin() }
                    };
                    pose(p, rot, (size * tail((t - 1.29).max(0.), 0.26)).max(0.01))
                }
            }
            Part::Wake(i) => {
                let progress = windup(&f, i);
                let mut floor = f.centers[i] - Vec3::Z * (f.hunt.actors[i].base - 0.085);
                let id = f.hunt.id[i];
                let wave = (f.sent[i] - 0.072) * 24.;
                let shock = id == 3 && (0.25..19.).contains(&wave);
                visible = id != 0 && f.active(i) && (shock || progress > 0.);
                let radius = if shock { wave } else { 3.1 - 1.08 * progress };
                if shock {
                    floor.z += 0.12
                }
                pose(
                    floor,
                    Quat::from_rotation_z(if calm { 0. } else { progress * 1.1 }),
                    radius.max(0.01),
                )
            }
            Part::Anchor(i) => {
                visible = f.hunt.id[i] == 0 && (f.hp[i] != 0 || f.busted[i] < 1.);
                body(&f, i, calm)
            }
            Part::Head(i) => {
                visible = !f.flanker(i) && (f.hp[i] != 0 || f.busted[i] < 0.70);
                head(&f, i, calm)
            }
            Part::Shoulder(i, s) => shoulder_pose(&f, i, s, calm),
            Part::Primary(i, s, j) => feather_pose(&f, i, s, j, calm),
            Part::Crown(i) => neck_pose(&f, i, calm),
            Part::Talon(i, s) => foot_pose(&f, i, s, calm),
            Part::Pupil(i) => {
                visible = f.active(i) && !f.flanker(i) && !near(i);
                pupil_pose(&f, i)
            }
            Part::Shadow(i) => {
                let center = f.centers[i];
                let mut shadow = pose(
                    Vec3::new(
                        center.x,
                        center.y,
                        center.z
                            - if f.hunt.id[i] != 0 {
                                f.hunt.actors[i].base - 0.015
                            } else if f.flanker(i) {
                                1.285
                            } else {
                                1.785
                            },
                    ),
                    Quat::IDENTITY,
                    1.,
                );
                let dim = if f.hp[i] > 0 {
                    1.
                } else {
                    tail(f.busted[i], 0.84)
                };
                visible = dim > 0.;
                shadow.scale = Vec3::new(1.53 * dim, 1.37 * dim, 1.).max(Vec3::splat(0.001));
                shadow
            }
            Part::Cone(i) => {
                let charge = windup(&f, i);
                visible = f.active(i) && f.started && f.timers[i] < 0.6 && !near(i);
                pose(
                    Vec3::new(0.82, 1.41 + 0.21 * charge, 1.04),
                    Quat::IDENTITY,
                    0.69 + 0.36 * charge,
                )
            }
            Part::Ring(i) => {
                let t = f.busted[i];
                let live = f.active(i);
                visible = !calm
                    && opt.prefs.flashes
                    && !f.sleeping(i)
                    && !near(i)
                    && if live {
                        f.sent[i] < 0.153
                    } else {
                        t < 0.24 && f.debris_gap[i] < 1.
                    };
                let radius = if live {
                    0.43 + sat(f.sent[i] / 0.153) * 0.91
                } else {
                    0.3 + 2.2 * ease(t / 0.24)
                };
                pose(Vec3::new(0., 0., 1.22), Quat::IDENTITY, radius)
            }
            Part::Round(i) => {
                if let Some(b) = f.shots.get(i) {
                    pose(
                        b.pos,
                        z_along(b.dir) * Quat::from_rotation_z(if calm { 0. } else { 2.1 * f.age }),
                        0.89 * sat(0.35
                            + 0.14
                                * b.pos
                                    .distance(player.translation.xy().extend(view.eye_height))),
                    )
                } else {
                    visible = false;
                    Transform::IDENTITY
                }
            }
            Part::Shard(i) => {
                let spark = &f.fx.row[i];
                visible = spark.age < spark.life && (!calm || i % 5 == 0);
                if !visible {
                    Transform::IDENTITY
                } else {
                    let repair = spark.kind == fx::Kind::Repair;
                    let want = if repair { &colors.mint } else { &colors.orange };
                    if let Some(mut mesh) = mesh
                        && mesh.0 != *want
                    {
                        mesh.0 = want.clone();
                    }
                    let w = match spark.kind {
                        fx::Kind::Repair => 0.063,
                        fx::Kind::Shatter if i % 4 == 0 => 0.115,
                        _ => 0.041,
                    };
                    let scale = 1. - ease((spark.age / spark.life - 0.53) / 0.47);
                    let width = w * scale * wp.action.max(0.54);
                    let len = (spark.v.length() * 0.031).min(0.69) * scale;
                    let distance = spark
                        .p
                        .distance(player.translation.xy().extend(view.eye_height));
                    let (width, len) = spark_extent(distance, width, len);
                    visible = width > 0.0001 && (!repair || distance * distance >= 0.62);
                    emit_segment(
                        spark.p - spark.v.normalize_or_zero() * len,
                        spark.p,
                        width.max(0.0001),
                    )
                }
            }
            Part::Fan(x, y) => pose(
                Vec3::new(x, y, 7.85),
                Quat::from_rotation_y(if calm { 0. } else { f.age * 0.54 + x }),
                1.,
            ),
        };
        // An impact print uses the visible facets of the defeated machine.
        // Leave the walls and other actors in the depth buffer. The print
        // draws each player tracer itself, in contact order. A foreground
        // muzzle flash would punch a second hole in that silhouette.
        if !calm
            && opt.prefs.flashes
            && f.wreck.lead.is_some_and(|i| f.wreck.held(i))
            && (matches!(
                part,
                Part::Flash | Part::BurstRay(_) | Part::Beam | Part::Trail(_)
            ) || matches!(part, Part::Ring(i) if f.wreck.held(i))
                || matches!(part, Part::Shard(i) if f.fx.row[i].kind == fx::Kind::Hit))
        {
            visible = false;
        }
        // Hide camera-mounted roots only. World tracers and threats stay live.
        if scoped
            && matches!(
                part,
                Part::Weapon
                    | Part::Blade
                    | Part::SwordGrip
                    | Part::PommelGrip
                    | Part::LeftSleeve
                    | Part::Sleeve
                    | Part::CutEdge(_)
                    | Part::Winch(_)
                    | Part::Shell(_)
                    | Part::ReloadLink(_)
            )
        {
            visible = false;
        }
        v.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if visible {
            t.set_if_neq(next);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn near_tracers_never_fill_the_sight_even_when_crossed_mid_flight() {
        let eye = Vec3::new(8., 4., 1.6);
        for (start, end) in [(0., 1.), (1., 0.), (-3., 12.), (-1., 0.), (0., 0.)] {
            for i in 0..100 {
                let a = eye + Vec3::X * start + Vec3::Y * i as f32 * 0.01;
                let b = a + Vec3::X * (end - start);
                let mut visible = true;
                let t = sight_line(eye, a, b, 0.108, &mut visible);
                assert!(t.translation.is_finite() && t.rotation.is_finite());
                if visible {
                    assert!(
                        i > 23 && t.scale.x <= (i as f32 * 0.01 + 0.0001) * 0.066 && start != end
                    );
                } else {
                    assert!(i < 27 || start == end);
                }
            }
        }
        let mut visible = true;
        let t = sight_line(eye, eye + Vec3::X, eye + Vec3::X * 12., 0.03, &mut visible);
        assert!(visible);
        assert_eq!(t.scale, Vec3::new(0.03, 0.03, 11.));
        visible = false;
        sight_line(eye, eye + Vec3::X, eye + Vec3::X * 12., 0.03, &mut visible);
        assert!(!visible);
    }
    #[test]
    fn fragments_taper_at_the_lens_and_keep_their_full_span_at_range() {
        let mut last = (0., 0.);
        for i in 0..500 {
            let d = i as f32 * 0.01;
            let (w, l) = spark_extent(d, 0.115, 0.69);
            assert!(w >= last.0 && l >= last.1);
            assert!(w <= d * 0.036 && l <= d * 0.21);
            if d <= 0.34 {
                assert_eq!((w, l), (0., 0.));
            }
            last = (w, l);
        }
        assert_eq!(last, (0.115, 0.69));
    }
    #[test]
    fn low_motion_keeps_both_kiln_shrouds_closed_through_reload() {
        let mut f = Fight {
            burst: true,
            fired_kiln: true,
            want: true,
            age: 1.,
            ..default()
        };
        let calm = Options {
            calm: true,
            ..default()
        };
        for tick in 0..=78 {
            f.fire_age = tick as f32 * DT;
            let grip = display_pose(&f, &calm, Vec2::X);
            for s in [-1., 1.] {
                assert_eq!(
                    jacket_pose(f.mechanism_age(), s, grip.action),
                    Transform::IDENTITY
                );
                let travel = jacket_pose(f.mechanism_age(), s, 1.);
                if tick == 24 {
                    assert!(travel.translation.x * s > 14.);
                    assert!(travel.translation.z > 30.);
                }
                if tick == 0 || tick == 78 {
                    assert_eq!(travel, Transform::IDENTITY);
                }
            }
        }
    }

    #[test]
    fn framing_the_receiver_preserves_the_muzzle_through_the_recoil_arc() {
        let muzzle = Vec3::new(0., 0., -241.);
        for tick in 0..65 {
            let f = Fight {
                age: 3.,
                fire_age: tick as f32 * DT,
                dash_age: tick as f32 * DT,
                dash_dir: Vec2::Y,
                ..default()
            };
            let old = weapon_pose(&f, false, Vec2::X).transform;
            let mut shown = old;
            present_bore(&mut shown);
            assert!(
                shown
                    .transform_point(muzzle)
                    .abs_diff_eq(old.transform_point(muzzle), 1e-6)
            );
            assert!(shown.translation.distance(old.translation) > 0.025);
        }
    }

    #[test]
    fn both_equipment_changes_pass_below_the_widest_dashing_view() {
        let mut app = App::new();
        app.init_resource::<Fight>()
            .init_resource::<Options>()
            .init_resource::<ViewInfo>()
            .insert_resource(Fragments {
                cast: default(),
                orange: default(),
                mint: default(),
            })
            .add_systems(Update, animate);
        let world = app.world_mut();
        world.spawn((Player, Transform::IDENTITY));
        let arm = world
            .spawn((Part::Weapon, Transform::IDENTITY, Visibility::Inherited))
            .id();
        let meshes = [
            (Part::Breech, bolt()),
            (Part::Rail(-1.), rail(-1.)),
            (Part::Rail(1.), rail(1.)),
            (Part::Jacket(-1.), jacket(-1.)),
            (Part::Jacket(1.), jacket(1.)),
            (Part::Seal, mask()),
            (Part::Dial, dial()),
            (Part::Hand, hand()),
        ]
        .map(|(part, mesh)| {
            (
                world
                    .spawn((part, Transform::IDENTITY, Visibility::Inherited))
                    .id(),
                mesh,
            )
        });
        let body = housing();
        let slope = (0.5 * (PerspectiveProjection::default().fov + 0.114)).tan();
        for kiln in [false, true] {
            let mut f = Fight {
                age: 1.,
                burst: kiln,
                want: kiln,
                fired_kiln: kiln,
                fire_age: 0.,
                dash_age: 0.,
                dash_dir: Vec2::Y,
                lean: 1.,
                ..default()
            };
            f.equip(!kiln);
            let mut seen = [false; 2];
            for tick in 1..=15 {
                f.feedback(SPAWN.extend(1.6));
                if tick < 14 {
                    continue;
                }
                seen[f.burst as usize] = true;
                app.insert_resource(f);
                app.update();
                let world = app.world();
                let root = world.get::<Transform>(arm).unwrap();
                let below = |p: Vec3| {
                    let v = root.transform_point(p);
                    assert!(
                        v.y < slope * v.z && v.z < -0.012,
                        "visible at tick {tick}: {v}"
                    );
                };
                for p in &body.pos {
                    below(Vec3::from_array(*p));
                }
                for (id, mesh) in &meshes {
                    if world.get::<Visibility>(*id) == Some(&Visibility::Hidden) {
                        continue;
                    }
                    let joint = world.get::<Transform>(*id).unwrap();
                    for p in &mesh.pos {
                        below(joint.transform_point(Vec3::from_array(*p)));
                    }
                }
                f = app.world_mut().remove_resource::<Fight>().unwrap();
            }
            assert_eq!(seen, [true, true]);
        }
    }
    #[test]
    fn low_motion_holds_the_grip_while_the_chamber_changes() {
        let opt = Options {
            calm: true,
            ..default()
        };
        let mut f = Fight {
            age: 1.,
            ..default()
        };
        let rest = display_pose(&f, &opt, Vec2::X).transform;
        for kiln in [true, false] {
            f.equip(kiln);
            for _ in 0..40 {
                f.feedback(SPAWN.extend(1.6));
                assert_eq!(display_pose(&f, &opt, Vec2::X).transform, rest);
            }
            assert_eq!(f.burst, kiln);
        }
    }
    #[test]
    fn casings_leave_the_displayed_port_and_keep_their_arc_through_a_swap() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let map =
            crate::map::save::load_map("nightfall", app.world().resource::<AssetServer>()).unwrap();
        let held = Control {
            front: Vec2::NEG_X,
            motion: Vec2::Y,
            eye: 1.6,
            hold: true,
            ..default()
        };
        for bob in [true, false] {
            for kick in [true, false] {
                let mut opt = Options::default();
                opt.prefs.bob = bob;
                opt.prefs.kick = kick;
                let mut f = Fight {
                    age: 2.,
                    ..default()
                };
                // The two close discharges come from a fan. Switching
                // while both casings fly must cancel the third round.
                f.supply.alt = true;
                let mut pos = SPAWN;
                let mut step = |f: &mut Fight, ticks, c| {
                    f.advance_frame(f64::from(ticks) / 120., &map, &mut pos, c, &opt);
                };
                step(&mut f, 3, held);
                assert_eq!(f.serial, 1);
                assert!(shell_pose(&f, 1, false).is_none());
                step(&mut f, 1, held);
                let port = display_pose(&f, &opt, held.front)
                    .transform
                    .transform_point(EJECT_PORT);
                assert!(
                    shell_pose(&f, 1, false)
                        .unwrap()
                        .translation
                        .abs_diff_eq(port * 0.18, 1e-6)
                );
                // A long display frame includes the next shot, which uses a
                // different slot. Then dash and lower the gun while both fly.
                step(&mut f, 15, held);
                assert_eq!(f.serial, 2);
                f.jump = true;
                f.equip(true);
                let moving = Control {
                    hold: false,
                    motion: Vec2::NEG_Y,
                    ..held
                };
                for frame in 19..60 {
                    let a = (frame - 4) as f32 * DT;
                    let want = port + Vec3::new(0.675 * a, 0.94 * a - 3.1 * a * a, 0.17 * a);
                    let shell = shell_pose(&f, 1, false).unwrap();
                    assert!(shell.translation.abs_diff_eq(want * 0.18, 1e-6));
                    assert!(shell_pose(&f, 1, true).is_none());
                    if frame == 22 {
                        let other_port = display_pose(&f, &opt, moving.front)
                            .transform
                            .transform_point(EJECT_PORT);
                        let other = shell_pose(&f, 2, false).unwrap();
                        assert!(other.translation.abs_diff_eq(other_port * 0.18, 1e-6));
                    }
                    step(&mut f, 1, moving);
                }
                assert!(f.burst && f.dash < DASH && f.dash > 0.);
                assert_eq!(f.serial, 2);
                assert!(shell_pose(&f, 1, false).is_none());
            }
        }
    }

    #[test]
    fn coach_locks_before_departure_and_counts_down_with_the_bells() {
        let mut f = Fight::default();
        f.route.sheet.deadline = 38.;
        assert_eq!(train_state(&f, false), (0., 0., 0));
        for (t, n) in [(0.01, 1), (0.14, 2), (0.24, 3)] {
            f.route.exit_age = t;
            assert_eq!(train_state(&f, false).2, n);
        }
        f.route.exit_age = 1.;
        for calm in [true, false] {
            for (sec, n) in [(35., 3), (36., 2), (37., 1), (38., 0)] {
                f.elapsed = sec;
                assert_eq!(train_state(&f, calm), (1., 0., n));
            }
        }
        for missed in [true, false] {
            f.route.timeout = missed;
            f.route.extracted = !missed;
            f.elapsed = if missed { 38. } else { 14. };
            for t in 0..300 {
                f.ending = t as f32 * DT;
                let (open, travel, _) = train_state(&f, false);
                assert!(open == 0. || travel == 0.);
                assert_eq!(train_state(&f, true), (0., 0., 0));
            }
            assert_eq!(train_state(&f, false), (0., 1., 0));
        }
    }
    #[test]
    fn poses_settle_and_accessibility_does_not_change_the_shot() {
        for hz in [30u32, 60, 120] {
            let mut f = Fight {
                age: 1.,
                fire_age: 0.,
                dash_age: 0.,
                ..default()
            };
            let mut peak = 0.0_f32;
            let mut apex = 0.;
            let mut min_slide = 0.0_f32;
            for i in 0..=hz {
                f.fire_age = i as f32 / hz as f32;
                f.dash_age = f.fire_age;
                let p = weapon_pose(&f, false, Vec2::X);
                assert!(
                    p.transform.translation.is_finite() && p.transform.rotation.is_normalized()
                );
                if p.kick > peak {
                    peak = p.kick;
                    apex = f.fire_age;
                }
                min_slide = min_slide.max(p.slide);
                assert_eq!(weapon_pose(&f, true, Vec2::X).tuck, 0.);
            }
            assert!((apex - 0.019_f32).abs() < 1. / hz as f32);
            assert!(peak > 0.86 && min_slide > 0.98);
            let p = weapon_pose(&f, false, Vec2::X);
            assert_eq!((p.kick, p.tuck, p.slide), (0., 0., 0.));
        }
    }
    #[test]
    fn telegraph_has_anticipation_hold_and_release() {
        let mut f = Fight {
            started: true,
            ..default()
        };
        for (time, want) in [
            (0.61, 0.),
            (0.60, 0.),
            (0.38, 0.5),
            (0.14, 1.),
            (0.01, 1.),
            (2.15, 0.),
        ] {
            f.timers[0] = time;
            assert!((windup(&f, 0) - want).abs() < 1e-5);
        }
    }
    #[test]
    fn collapse_paths_remain_finite() {
        for dead in 0..3 {
            let mut f = Fight::default();
            f.hp[dead] = 0;
            for n in 0..120 {
                f.busted[dead] = n as f32 * DT;
                for j in 0..3 {
                    let p = shoulder_pose(&f, dead, -1., false);
                    let primary = feather_pose(&f, dead, 1., j, false);
                    assert!(primary.rotation.is_normalized() && primary.translation.is_finite());
                    assert!(p.translation.y > -1.8);
                    assert!(p.rotation.is_normalized() && p.scale.min_element() > 0.);
                }
            }
        }
    }
}
