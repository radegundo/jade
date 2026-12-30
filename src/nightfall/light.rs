//! An embedded material for the station. Actors, sights and menus retain
//! their own inks. No runtime asset directory or shader compiler is needed.
use super::*;
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::{Shader, ShaderRef},
};
const STATION: Handle<Shader> = uuid_handle!("d806b368-e827-4b46-9e02-1af30ea68e79");

pub(super) fn register(app: &mut App) {
    load_internal_asset!(app, STATION, "station_light.wgsl", Shader::from_wgsl);
    app.add_plugins(MaterialPlugin::<PrintLight>::default());
}

#[derive(Clone, Copy, Debug, PartialEq, Default, ShaderType)]
struct Exposure {
    bounds: Vec4,
    eye: Vec4,
    muzzle: Vec4,
    bolt: Vec4,
    reply: Vec4,
    steam: Vec4,
    moon: Vec4,
}
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub(super) struct PrintLight {
    #[uniform(0)]
    frame: Exposure,
    #[texture(1)]
    ink: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    field: Handle<Image>,
}
impl Material for PrintLight {
    fn fragment_shader() -> ShaderRef {
        STATION.into()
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
impl PrintLight {
    pub(super) fn backdrop(&self, radius: f32) -> Self {
        let mut sky = self.clone();
        sky.frame.moon.w = radius;
        sky
    }
    pub(super) fn new(
        map: &Map,
        geometry: &geo::Geo,
        ink: Handle<Image>,
        images: &mut Assets<Image>,
        moon: Vec3,
    ) -> Self {
        let (image, bounds) = ground_light::bake(map, geometry, moon.xy());
        Self {
            frame: Exposure {
                bounds,
                // Both materials share one light position. Only the sky draws a disc.
                moon: moon.extend(0.),
                ..default()
            },
            ink,
            field: images.add(image),
        }
    }
}

fn nearest(bolts: &[Bolt], eye: Vec3) -> Vec4 {
    bolts
        .iter()
        .min_by(|a, b| {
            eye.distance_squared(a.pos)
                .total_cmp(&eye.distance_squared(b.pos))
        })
        .map_or(Vec4::ZERO, |bolt| bolt.pos.extend(1.))
}
fn expose(f: &Fight, opt: &Options, eye: Vec3, bounds: Vec4) -> Exposure {
    if !opt.prefs.ink_shading {
        return Exposure {
            bounds,
            ..default()
        };
    }
    let mut image = Exposure {
        bounds,
        eye: eye.extend(1.),
        ..default()
    };
    if !opt.calm && opt.prefs.flashes && !f.ended() {
        let power = if f.burst {
            1.5 * tail(f.fire_age, 0.135)
        } else {
            tail(f.fire_age, 0.084)
        };
        if power > 0. {
            image.muzzle = f.muzzle.extend(power);
        }
        image.bolt = nearest(&f.shots, eye);
        image.reply = nearest(&f.guard.darts, eye);
        if let Some(v) = f.route.sheet.vent {
            let gain = match v.phase(f.steam.clock) {
                vent::Phase::Warning => 0.44,
                vent::Phase::Blast => 1.,
                _ => 0.,
            };
            image.steam = v.at.extend(f.steam.floor + 0.65).extend(gain);
        }
    }
    image
}
pub(super) fn update(
    query: Query<&MeshMaterial3d<PrintLight>>,
    mut materials: ResMut<Assets<PrintLight>>,
    f: Res<Fight>,
    opt: Res<Options>,
    camera: Single<&Transform, With<Camera3d>>,
) {
    for h in &query {
        let Some(mat) = materials.get(&h.0) else {
            continue;
        };
        let mut next = expose(&f, &opt, camera.translation, mat.frame.bounds);
        next.moon = mat.frame.moon;
        if mat.frame != next
            && let Some(mut mat) = materials.get_mut(&h.0)
        {
            mat.frame = next;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flash_overrides_leave_static_shading_independent() {
        let mut f = Fight {
            fire_age: 0.,
            muzzle: Vec3::X,
            ..default()
        };
        f.shots.push(Bolt {
            start: Vec3::Z,
            dir: Vec3::Y,
            passed: false,
            pos: Vec3::X * 4.,
        });
        f.shots.push(Bolt {
            pos: Vec3::Y,
            ..f.shots[0]
        });
        let mut opt = Options::default();
        let sample = |opt: &Options| expose(&f, opt, Vec3::ZERO, Vec4::ONE);
        let full = sample(&opt);
        assert!(full.muzzle.w > 0.99);
        assert_eq!(full.bolt, Vec3::Y.extend(1.));
        opt.prefs.flashes = false;
        let low = sample(&opt);
        assert_eq!(low.muzzle, Vec4::ZERO);
        assert_eq!(low.bolt, Vec4::ZERO);
        assert_eq!(low.eye.w, 1.);
        opt.prefs.flashes = true;
        opt.calm = true;
        assert_eq!(sample(&opt), low);
        opt.prefs.ink_shading = false;
        assert_eq!(sample(&opt).eye, Vec4::ZERO);
    }
}
