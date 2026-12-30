//! The last world pass. It runs after velocity blur and the lamp pyramid,
//! before UI composition. Only Nightfall's camera carries this plate.
use super::*;
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    core_pipeline::{Core3dSystems, FullscreenShader, schedule::Core3d, tonemapping::tonemapping},
    post_process::bloom::{Bloom, BloomCompositeMode, BloomPrefilter, bloom},
    render::{
        RenderApp, RenderStartup,
        extract_component::{
            ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
            UniformComponentPlugin,
        },
        render_resource::{
            binding_types::{texture_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, ViewQuery},
        view::ViewTarget,
    },
    shader::Shader,
};

const INK: Handle<Shader> = uuid_handle!("e68df965-4324-4d12-8dcc-9ac0ab85de04");

pub(super) fn register(app: &mut App) {
    load_internal_asset!(app, INK, "print.wgsl", Shader::from_wgsl);
    app.add_plugins((
        ExtractComponentPlugin::<Plate>::default(),
        UniformComponentPlugin::<Plate>::default(),
    ));
    if let Some(renderer) = app.get_sub_app_mut(RenderApp) {
        renderer.add_systems(RenderStartup, prepare).add_systems(
            Core3d,
            apply
                .after(bloom)
                .before(tonemapping)
                .in_set(Core3dSystems::PostProcess),
        );
    }
}

// A uniform table keeps lighting, muzzle flash and sky on the same ink.
// Give almost half the values to graphite, violet and blue shadow ramps.
// The first entry in every coloured ramp is above black.
const RAMPS: [(usize, [u8; 3]); 11] = [
    (48, [255, 255, 255]),
    (32, [216, 212, 250]),
    (24, [156, 189, 255]),
    (16, [175, 251, 255]),
    (24, [255, 183, 207]),
    (24, [255, 54, 50]),
    (20, [255, 95, 55]),
    (16, [255, 147, 132]),
    (16, [255, 193, 81]),
    (16, [255, 201, 163]),
    (20, [255, 242, 219]),
];

fn swatches() -> [Vec4; 256] {
    let mut ink = [Vec4::ZERO; 256];
    let mut first = 0;
    for (count, tint) in RAMPS {
        for j in 0..count {
            let code = if first == 0 {
                j as f32 / (count - 1) as f32
            } else {
                (j + 1) as f32 / count as f32
            };
            let [r, g, b] = tint.map(|c| (c as f32 * code).round() as u8);
            let col = LinearRgba::from(Color::srgb_u8(r, g, b));
            ink[first + j] = Vec4::new(col.red, col.green, col.blue, 1.);
        }
        first += count;
    }
    debug_assert_eq!(first, ink.len());
    ink
}

#[derive(Component, Clone, ExtractComponent, ShaderType)]
pub(super) struct Plate {
    settings: Vec4,
    ink: [Vec4; 256],
}

pub(super) fn camera() -> impl Bundle {
    (
        Plate {
            settings: Vec4::ZERO,
            ink: swatches(),
        },
        Bloom {
            intensity: 0.,
            low_frequency_boost: 0.23,
            low_frequency_boost_curvature: 0.84,
            prefilter: BloomPrefilter {
                threshold: 0.48,
                threshold_softness: 0.21,
            },
            composite_mode: BloomCompositeMode::Additive,
            max_mip_dimension: 512,
            ..Bloom::NATURAL
        },
    )
}

pub(super) fn expose(
    opt: Res<Options>,
    mut lens: Single<(&mut Plate, &mut Bloom), With<Camera3d>>,
) {
    let light = opt.prefs.ink_shading;
    lens.0.settings.x = if light { 1. } else { 0. };
    lens.1.intensity = if light { 0.095 } else { 0. };
}

#[derive(Resource)]
struct Press {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedRenderPipelineId,
}

fn prepare(mut commands: Commands, triangle: Res<FullscreenShader>, pipelines: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "nightfall_ink",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                texture_2d(TextureSampleType::Float { filterable: false }),
                uniform_buffer::<Plate>(true),
            ),
        ),
    );
    let pipeline = pipelines.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("nightfall_ink".into()),
        layout: vec![layout.clone()],
        vertex: triangle.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: INK,
            targets: vec![Some(ColorTargetState {
                format: TextureFormat::Rgba16Float,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(Press { layout, pipeline });
}

fn apply(
    view: ViewQuery<(&ViewTarget, &Plate, &DynamicUniformIndex<Plate>)>,
    press: Option<Res<Press>>,
    pipelines: Res<PipelineCache>,
    plates: Res<ComponentUniforms<Plate>>,
    mut ctx: RenderContext,
) {
    let (screen, plate, index) = view.into_inner();
    if plate.settings.x == 0. || screen.main_texture_format() != TextureFormat::Rgba16Float {
        return;
    }
    let Some(press) = press else { return };
    let (Some(pipeline), Some(uniform)) = (
        pipelines.get_render_pipeline(press.pipeline),
        plates.uniforms().binding(),
    ) else {
        return;
    };
    // Commit the ping-pong swap only after the pipeline and uniform exist.
    let pair = screen.post_process_write();
    let bind = ctx.render_device().create_bind_group(
        "nightfall_ink",
        &pipelines.get_bind_group_layout(&press.layout),
        &BindGroupEntries::sequential((pair.source, uniform)),
    );
    let mut pass = ctx
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("nightfall_ink"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: pair.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &bind, &[index.index()]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plate_has_256_distinct_codes_and_ordered_ramps() {
        let w = swatches();
        let mut keys = std::collections::BTreeSet::new();
        let mut first = 0;
        for (len, _) in RAMPS {
            let mut last = -1.;
            for c in &w[first..first + len] {
                assert!(c.is_finite() && c.min_element() >= 0. && c.max_element() <= 1.);
                let value = c.truncate().max_element();
                assert!(value > last);
                assert!(
                    keys.insert(c.truncate().to_array().map(f32::to_bits)),
                    "{first} {c:?}"
                );
                last = value;
            }
            first += len;
        }
        assert_eq!(keys.len(), 256);
        assert_eq!(w[0], Vec4::W);
        assert_eq!(w[47], Vec4::ONE);
    }
}
