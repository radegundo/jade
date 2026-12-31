//! Light reflected in the two things the player carries. Each moving part
//! keeps its own coordinates when the drum turns or a wing folds.
use super::{geo::Geo, press::PrintAtlas, *};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
    },
    shader::{Shader, ShaderRef},
};

const SHADER: Handle<Shader> = uuid_handle!("3cb87fcf-7458-428d-b006-6bfcfc856190");

pub(super) fn register(app: &mut App) {
    load_internal_asset!(app, SHADER, "player.wgsl", Shader::from_wgsl);
    app.add_plugins(MaterialPlugin::<Finish>::default())
        .add_systems(Update, develop.after(super::play));
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct Finish {
    #[uniform(0)]
    pulse: Vec4,
    #[texture(1)]
    ink: Handle<Image>,
}

impl Material for Finish {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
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
pub(super) struct Gear {
    barrel: Handle<Finish>,
    shield: Handle<Finish>,
}

pub(super) fn prepare(
    mut commands: Commands,
    mut paint: ResMut<Assets<Finish>>,
    atlas: Res<PrintAtlas>,
) {
    let mut stamp = || {
        paint.add(Finish {
            pulse: Vec4::ZERO,
            ink: atlas.surface_ink(),
        })
    };
    commands.insert_resource(Gear {
        barrel: stamp(),
        shield: stamp(),
    });
}

impl Gear {
    pub(super) fn tool(
        &self,
        shape: Geo,
        meshes: &mut Assets<Mesh>,
    ) -> (Mesh3d, MeshMaterial3d<Finish>) {
        Self::attach(shape, meshes, &self.barrel, |[x, y, z]| [z + x * 0.41, y])
    }

    pub(super) fn guard(
        &self,
        shape: Geo,
        meshes: &mut Assets<Mesh>,
    ) -> (Mesh3d, MeshMaterial3d<Finish>) {
        Self::attach(shape, meshes, &self.shield, |[x, y, _]| [x, y])
    }

    fn attach(
        shape: Geo,
        meshes: &mut Assets<Mesh>,
        handle: &Handle<Finish>,
        map: fn([f32; 3]) -> [f32; 2],
    ) -> (Mesh3d, MeshMaterial3d<Finish>) {
        let mm: Vec<_> = shape.pos.iter().copied().map(map).collect();
        let m = shape
            .mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, mm);
        (Mesh3d(meshes.add(m)), MeshMaterial3d(handle.clone()))
    }
}

fn reflection(f: &Fight, opt: &Options, active: bool) -> [Vec4; 2] {
    if !print::animated(f, opt, active) {
        return [Vec4::ZERO; 2];
    }
    let dash = if opt.prefs.bob {
        tail(f.dash_age, 0.29)
    } else {
        0.
    };
    let shot = tail(f.fire_age, if f.fired_kiln { 0.225 } else { 0.155 });
    let bruise = sat(f.damage / 0.32);
    let raised = f.guard.raised_at.map_or(0., |t| tail(f.age - t, 0.235));
    let catch = f.guard.contact.map_or(0., |(t, _)| tail(f.age - t, 0.30));
    [
        Vec4::new(shot, dash, bruise, 0.),
        Vec4::new(catch, raised, dash, 1.),
    ]
}

fn develop(
    gear: Res<Gear>,
    mut paint: ResMut<Assets<Finish>>,
    f: Res<Fight>,
    opt: Res<Options>,
    book: Res<profile::Book>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let active = window.focused && !book.screen.stop_input && !book.title && !book.desk.open;
    let [tool, guard] = reflection(&f, &opt, active);
    for (id, pulse) in [(&gear.barrel, tool), (&gear.shield, guard)] {
        if paint.get(id).is_some_and(|m| m.pulse != pulse)
            && let Some(mut m) = paint.get_mut(id)
        {
            m.pulse = pulse;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_catch_sends_a_wave_across_the_shield() {
        let mut f = Fight {
            started: true,
            age: 2.,
            ..default()
        };
        let opt = Options::default();
        f.guard.raised_at = Some(1.95);
        let [gun, shield] = reflection(&f, &opt, true);
        assert_eq!(gun, Vec4::ZERO);
        assert_eq!(shield.x, 0.);
        assert!(shield.y > 0.8);
        f.guard.contact = Some((
            2.,
            Bolt {
                start: Vec3::X,
                pos: Vec3::X,
                dir: Vec3::NEG_X,
                passed: false,
            },
        ));
        let [gun, shield] = reflection(&f, &opt, true);
        assert_eq!(gun, Vec4::ZERO);
        assert_eq!(shield.x, 1.);
        f.age += 0.1;
        let caught = reflection(&f, &opt, true)[1].x;
        assert!(caught > 0. && caught < 1.);
        f.age += 0.22;
        f.fire_age = 0.07;
        let [gun, shield] = reflection(&f, &opt, true);
        assert!(gun.x > 0.);
        assert_eq!(shield.truncate(), Vec3::ZERO);
        f.fired_kiln = true;
        assert!(reflection(&f, &opt, true)[0].x > gun.x);
    }

    #[test]
    fn settings_and_focus_can_park_both_finishes() {
        let mut f = Fight {
            started: true,
            age: 10.,
            fire_age: 0.,
            dash_age: 0.03,
            damage: 0.31,
            ..default()
        };
        let mut opt = Options::default();
        let off = [Vec4::ZERO; 2];
        let [a, b] = reflection(&f, &opt, true);
        assert!(a.x > 0. && a.y > 0. && a.z > 0. && b.z > 0.);
        assert_eq!(reflection(&f, &opt, false), off);
        opt.prefs.bob = false;
        assert_eq!(reflection(&f, &opt, true)[1].z, 0.);
        opt.prefs.flashes = false;
        assert_eq!(reflection(&f, &opt, true), off);
        opt.prefs.flashes = true;
        opt.calm = true;
        assert_eq!(reflection(&f, &opt, true), off);
        opt.calm = false;
        opt.prefs.ink_shading = false;
        assert_eq!(reflection(&f, &opt, true), off);
        opt.prefs.ink_shading = true;
        opt.edition = 1;
        assert_eq!(reflection(&f, &opt, true), off);
        opt.edition = press::DEFAULT;
        f.paused = true;
        assert_eq!(reflection(&f, &opt, true), off);
    }
}
