//! A broken line along the outward folds of the machines. Bake the printable
//! edges once, on the actual plates, so the wings can fold across each other.
use super::{geo::Geo, press::PrintAtlas, *};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::{Shader, ShaderRef},
};
use std::collections::BTreeMap;

const SHADER: Handle<Shader> = uuid_handle!("4a20d427-6c66-4a2d-b1ef-fb00227335df");

pub(super) fn register(app: &mut App) {
    #[cfg(feature = "preview")]
    load_internal_asset!(app, SHADER, "../preview/silhouette.wgsl", Shader::from_wgsl);
    #[cfg(not(feature = "preview"))]
    load_internal_asset!(app, SHADER, "silhouette.wgsl", Shader::from_wgsl);
    app.add_plugins(MaterialPlugin::<Enamel>::default())
        .add_systems(Update, develop.after(super::play));
}

type Point = [i32; 3];
fn edge(a: Vec3, b: Vec3) -> [Point; 2] {
    // Separate face vertices meet along the same cut. Quantize away the last
    // rounding bit of an extrusion, well below the smallest engraved detail.
    let key = |p: Vec3| p.to_array().map(|x| (x * 100_000.).round() as i32);
    let ends = [key(a), key(b)];
    if ends[0] <= ends[1] {
        ends
    } else {
        [ends[1], ends[0]]
    }
}

pub(super) fn etched(part: Geo) -> Mesh {
    let mut mesh = part.mesh();
    mesh.duplicate_vertices();
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let mut joins = BTreeMap::new();
    for (tri, ns) in positions
        .as_chunks::<3>()
        .0
        .iter()
        .zip(normals.as_chunks::<3>().0)
    {
        let n = Vec3::from(ns[0]);
        for j in 0..3 {
            let key = edge(tri[j].into(), tri[(j + 1) % 3].into());
            let pair = joins.entry(key).or_insert([n; 2]);
            if n.dot(pair[0]) < 0.99 {
                pair[1] = n;
            }
        }
    }

    let mut adjacent = Vec::with_capacity(positions.len());
    let mut widths = Vec::with_capacity(positions.len());
    for (tri, ns) in positions
        .as_chunks::<3>()
        .0
        .iter()
        .zip(normals.as_chunks::<3>().0)
    {
        let n = Vec3::from(ns[0]);
        let mut best = 0.;
        let mut neighbor = Vec3::ZERO;
        let mut distances = [8.; 3];
        let mut gain = 0.;
        for j in 0..3 {
            let a = Vec3::from(tri[(j + 1) % 3]);
            let b = Vec3::from(tri[(j + 2) % 3]);
            let [u, v] = joins[&edge(a, b)];
            // Coplanar fan diagonals and open painted decals have no partner.
            if u.dot(v).abs() >= 0.70 {
                continue;
            }
            let lit = (u + v).dot(Vec3::new(-0.49, 0.85, 0.18));
            let score = (lit + 0.06) * a.distance(b);
            if score <= best {
                continue;
            }
            let height = (Vec3::from(tri[j]) - a)
                .cross((b - a).normalize_or_zero())
                .length();
            if height < 0.012 {
                continue;
            }
            best = score;
            neighbor = if n.dot(u) > n.dot(v) { v } else { u };
            distances = [0.; 3];
            distances[j] = height;
            gain = (0.25 + 0.72 * lit).clamp(0.18, 1.);
        }
        // The rigid plates have uniform scale. Bevy transforms this adjacent
        // face normal as a direction in its stock tangent vertex channel.
        let tangent = if gain > 0. {
            neighbor.extend(1.)
        } else {
            Vec4::ZERO
        };
        adjacent.extend([tangent.to_array(); 3]);
        widths.extend(distances.map(|d| [d, gain]));
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, adjacent);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, widths);
    mesh
}

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct Impression {
    // x is idle edge strength; y is the raised tell; z is the hit response.
    edge: Vec4,
    // xyz stays at the final contact, w is the advancing tear radius.
    tear: Vec4,
    // Preview uses the spare HDR alpha channel as a visible actor mask.
    #[cfg(feature = "preview")]
    owner: Vec4,
}

fn impression(f: &Fight, opt: &Options, i: usize) -> Impression {
    let moving = !opt.calm && opt.prefs.flashes;
    let gap = f.debris_gap[i];
    if f.hp[i] == 0 && gap > 0. && f.busted[i] < 1. && (!moving || !opt.prefs.ink_shading) {
        // A plain cut keeps the sight clear without the animated, lit rim.
        return Impression {
            tear: f.centers[i].extend(-gap),
            ..default()
        };
    }
    if !opt.prefs.ink_shading || f.sleeping(i) {
        return Impression::default();
    }
    if f.hp[i] > 0 {
        return Impression {
            edge: Vec4::new(
                if f.flanker(i) { 0.78 } else { 0.68 },
                if moving { rig::windup(f, i) } else { 0. },
                if moving { tail(f.hurt[i], 0.115) } else { 0. },
                if f.flanker(i) { 1. } else { 0. },
            ),
            ..default()
        };
    }
    if !moving || (f.busted[i] <= 0.075 && gap == 0.) || f.busted[i] >= 1. {
        return Impression::default();
    }
    // Trace contacts are on the generous gameplay envelope. Bring the origin
    // onto the actual enamel before the wave tears across the moving parts.
    let center = f.centers[i];
    let origin = center + (f.contact[i] - center).clamp_length_max(1.0) * 0.65;
    let radius = 6.1 * ease((f.busted[i] - 0.075) / 0.61);
    Impression {
        tear: origin.extend(radius.max(gap)),
        ..default()
    }
}

fn coating(f: &Fight, opt: &Options, i: usize) -> Impression {
    let coat = impression(f, opt, i);
    #[cfg(feature = "preview")]
    if f.active(i) || f.wreck.held(i) {
        // Leave headroom for bloom and antialiased coverage. A unique value per
        // machine keeps the front silhouette when two rigs cross.
        return Impression {
            owner: Vec4::X * (4. * (i + 1) as f32),
            ..coat
        };
    }
    coat
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct Enamel {
    #[uniform(0)]
    frame: Impression,
    #[texture(1)]
    ink: Handle<Image>,
    #[texture(2)]
    plate: Handle<Image>,
}
impl Material for Enamel {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Mask(0.5)
    }
    fn specialize(
        _: &MaterialPipeline,
        desc: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        desc.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Resource)]
pub(super) struct Coats(pub [Handle<Enamel>; MAX_FOES]);

pub(super) fn prepare(
    mut commands: Commands,
    mut materials: ResMut<Assets<Enamel>>,
    atlas: Res<PrintAtlas>,
    f: Res<Fight>,
    opt: Res<Options>,
) {
    commands.insert_resource(Coats(std::array::from_fn(|i| {
        materials.add(Enamel {
            ink: atlas.surface_ink(),
            plate: atlas.machine_plate(&f, &opt, i),
            frame: coating(&f, &opt, i),
        })
    })));
}

fn develop(
    coats: Res<Coats>,
    mut materials: ResMut<Assets<Enamel>>,
    atlas: Res<PrintAtlas>,
    f: Res<Fight>,
    opt: Res<Options>,
) {
    for (i, id) in coats.0.iter().enumerate() {
        let frame = coating(&f, &opt, i);
        let plate = atlas.machine_plate(&f, &opt, i);
        if materials
            .get(id)
            .is_some_and(|m| m.frame != frame || m.plate != plate)
            && let Some(mut m) = materials.get_mut(id)
        {
            m.frame = frame;
            m.plate = plate;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nightfall::metal::{crown, quill, runner, runner_skid, sentry, shoulder, talon};
    use bevy::mesh::VertexAttributeValues;

    #[cfg(feature = "preview")]
    #[test]
    fn only_a_live_awake_rig_marks_its_visible_plates() {
        let mut f = Fight {
            started: true,
            drill: true,
            ..default()
        };
        f.hp = trio([1, 1, 1]);
        let mut opt = Options::default();
        for i in 0..3 {
            let code = 4. * (i + 1) as f32;
            assert_eq!(coating(&f, &opt, i).owner.x, code);
            if i < 2 {
                assert_eq!(coating(&f, &opt, i + 1).owner.x, 0.);
            }
            opt.calm = true;
            opt.prefs.ink_shading = false;
            assert_eq!(coating(&f, &opt, i).owner.x, code);
            f.hp[i] = 0;
            f.busted[i] = 0.15;
            assert_eq!(coating(&f, &opt, i).owner.x, 0.);
        }
    }

    #[test]
    fn both_rigs_have_partial_edges_on_real_folds() {
        for part in [
            sentry(),
            crown(),
            shoulder(1.),
            quill(-1., 0),
            talon(1.),
            runner(),
            runner_skid(-1.),
        ] {
            let mesh = etched(part);
            let Some(VertexAttributeValues::Float32x2(widths)) =
                mesh.attribute(Mesh::ATTRIBUTE_UV_1)
            else {
                panic!("missing edge distances")
            };
            assert_eq!(widths.len(), mesh.count_vertices());
            let marked = widths
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|tri| tri[0][1] > 0.)
                .count();
            assert!(marked > 0 && marked < widths.len() / 3);
            for tri in widths
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|tri| tri[0][1] > 0.)
            {
                assert_eq!(tri.iter().filter(|v| v[0] == 0.).count(), 2);
                assert!(tri.iter().all(|v| v[0].is_finite() && v[1] <= 1.));
            }
        }
    }

    #[test]
    fn passing_through_a_broken_machine_does_not_reseal_the_sight() {
        let mut f = Fight::default();
        let eye = f.centers[0] - Vec3::X;
        let mut opt = Options::default();
        f.clear_scrap(eye);
        assert_eq!(f.debris_gap, [0.; MAX_FOES]);
        f.hp[0] = 0;
        f.contact[0] = eye;
        f.clear_scrap(eye - Vec3::X * 8.);
        assert_eq!(f.debris_gap, [0.; MAX_FOES]);
        f.clear_scrap(eye);
        let full = impression(&f, &opt, 0);
        assert!(full.tear.w > 3. && full.tear.w <= 4.1);
        f.clear_scrap(eye - Vec3::X * 8.);
        assert_eq!(impression(&f, &opt, 0), full);
        opt.calm = true;
        let plain = impression(&f, &opt, 0);
        assert_eq!(plain.tear.w, -full.tear.w);
        opt.calm = false;
        opt.prefs.ink_shading = false;
        assert_eq!(impression(&f, &opt, 0), plain);
        assert_eq!(&f.debris_gap[1..], &[0.; MAX_FOES - 1]);
    }

    #[test]
    fn only_a_live_awake_machine_carries_a_line() {
        let mut f = Fight {
            started: true,
            drill: true,
            ..default()
        };
        let mut opt = Options::default();
        assert_eq!(impression(&f, &opt, 1), Impression::default());
        let idle = impression(&f, &opt, 0);
        f.timers[0] = 0.10;
        f.hurt[0] = 0.02;
        let ready = impression(&f, &opt, 0);
        assert!(ready.edge.y > idle.edge.y && ready.edge.z > idle.edge.z);
        opt.calm = true;
        assert_eq!(impression(&f, &opt, 0), idle);
        opt.calm = false;
        opt.prefs.flashes = false;
        assert_eq!(impression(&f, &opt, 0), idle);
        opt.prefs.ink_shading = false;
        assert_eq!(impression(&f, &opt, 0), Impression::default());
    }

    #[test]
    fn the_break_opens_from_a_fixed_contact_after_the_original_strike() {
        let mut f = Fight::default();
        f.hp[0] = 0;
        f.contact[0] = f.centers[0] + Vec3::X * 1.34;
        let mut opt = Options::default();
        assert_eq!(impression(&f, &opt, 0), Impression::default());
        f.busted[0] = 0.14;
        let early = impression(&f, &opt, 0);
        f.busted[0] = 0.43;
        f.facing[0] += 1.;
        let late = impression(&f, &opt, 0);
        assert_eq!(early.tear.truncate(), late.tear.truncate());
        assert!(late.tear.w > early.tear.w && early.tear.w > 0.);
        assert_eq!(late.edge, Vec4::ZERO);
        opt.calm = true;
        assert_eq!(impression(&f, &opt, 0), Impression::default());
        opt.calm = false;
        opt.prefs.flashes = false;
        assert_eq!(impression(&f, &opt, 0), Impression::default());
        opt.prefs.flashes = true;
        opt.prefs.ink_shading = false;
        assert_eq!(impression(&f, &opt, 0), Impression::default());
    }
}
