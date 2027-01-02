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

// The Red Moon print is restricted to these chips, including its impact frames.
// The eight cold steps run from near ink to mist. Reserve the warmest two
// yellows for the eye and the flash. Black and bone carry the silhouettes.
const NIGHT: [u32; 24] = [
    0x0b0a10, 0x19171e, 0x252631, 0x353948, 0x484f62, 0x5d6a82, 0x788aa6, 0x9caec2, 0x241719,
    0x452a24, 0x6a4833, 0x96663f, 0xba8a56, 0xdfb57b, 0xf2d59f, 0xffedc9, 0x320a16, 0x5c0c1b,
    0x861622, 0xad2128, 0xd1362d, 0xff4730, 0xffbc39, 0xfffae5,
];

fn night_inks() -> [Vec4; 24] {
    NIGHT.map(|code| {
        let [_, r, g, b] = code.to_be_bytes();
        let col = Color::srgb_u8(r, g, b).to_linear();
        Vec4::new(col.red, col.green, col.blue, 1.)
    })
}

#[derive(Component, Clone, ExtractComponent, ShaderType)]
pub(super) struct Plate {
    settings: Vec4,
    contact: Vec4,
    ink: [Vec4; 256],
    night: [Vec4; 24],
    border: Vec4,
    #[cfg(feature = "preview")]
    wreck: [Vec4; 11],
}

pub(super) fn camera() -> impl Bundle {
    (
        Plate {
            settings: Vec4::ZERO,
            contact: Vec4::ZERO,
            ink: swatches(),
            night: night_inks(),
            border: Vec4::ZERO,
            #[cfg(feature = "preview")]
            wreck: [Vec4::ZERO; 11],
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

// Never animate signal paint behind a pause or the settings panels.
pub(super) fn animated(f: &Fight, opt: &Options, active: bool) -> bool {
    active
        && f.started
        && !f.paused
        && !f.ended()
        && !opt.calm
        && opt.prefs.flashes
        && opt.prefs.ink_shading
        && opt.edition == press::DEFAULT
}

// Time along the edge, remaining hull pressure, weight and the active symbol.
fn margin(f: &Fight, opt: &Options, active: bool) -> Vec4 {
    if !animated(f, opt, active) {
        return Vec4::ZERO;
    }
    let pressure = sat((60. - f.hull as f32) / 60.);
    let phase = (f.age * 1.125).fract();
    let pulse = tail(phase, 0.23) + 0.46 * tail((phase - 0.29).abs(), 0.095);
    let rise = f
        .guard
        .contact
        .map_or(0., |(t, _)| tail((f.age - t).max(0.), 0.45));
    let (signal, strength) = if f.damage > 0. {
        (2., ease(f.damage / 0.32))
    } else if rise > 0.06 {
        (4., rise)
    } else if f.ready_to_leave() {
        (3., 0.74 + 0.23 * pulse)
    } else {
        (1., (0.16 + 0.33 * pressure) * pulse)
    };
    Vec4::new(f.age, pressure, strength, signal)
}

pub(super) fn expose(
    opt: Res<Options>,
    f: Res<Fight>,
    book: Res<profile::Book>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut state: Local<impact::Exposure>,
    #[cfg(feature = "preview")] mut hold: Local<wreck::View>,
    lens: Single<(&mut Plate, &mut Bloom, &Transform, &Projection), With<Camera3d>>,
) {
    let (mut plate, mut bloom, cam, projection) = lens.into_inner();
    let light = opt.prefs.ink_shading;
    let active = window.focused && !book.screen.stop_input && !book.title && !book.desk.open;
    let scale = match projection {
        Projection::Perspective(lens) => 0.5 / (0.5 * lens.fov).tan(),
        _ => 1.,
    };
    plate.contact = state.frame(&f, &opt, active, cam, scale);
    plate.border = margin(&f, &opt, active);
    plate.settings.x = if light { 1. } else { 0. };
    plate.settings.y = state.kind();
    #[cfg(feature = "preview")]
    {
        let lens = Vec2::new(scale, window.width() / window.height().max(1.));
        let allow = active
            && !book.wheel.active()
            && f.route.travel_to.is_none()
            && !opt.calm
            && opt.prefs.flashes
            && state.kind() < 4.;
        plate.wreck = hold.frame(&f, allow, cam, lens);
        if plate.wreck[0].w > 0. {
            plate.contact.w = plate.wreck[0].w;
        }
        // Breakup releases straight to live play, without a second flash.
        if state.kind() == 2. && f.wreck.lead.is_some_and(|i| f.busted[i] < 0.108) {
            plate.settings.y = 0.;
        }
    }
    plate.settings.z = f32::from(opt.edition == press::DEFAULT);
    bloom.intensity = if light { 0.095 } else { 0. };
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
            shader_defs: if cfg!(feature = "preview") {
                vec!["JADE_CONTOUR".into()]
            } else {
                vec![]
            },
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

// One held HDR picture for a clean catch. Reuse its allocation across
// contacts, but never replay another contact's image after a cut or resize.
struct Held {
    image: Texture,
    view: TextureView,
    stamp: f32,
}
impl Held {
    fn new(ctx: &RenderContext, size: Extent3d) -> Self {
        let image = ctx.render_device().create_texture(&TextureDescriptor {
            label: Some("nightfall_catch"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba16Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = image.create_view(&TextureViewDescriptor::default());
        Self {
            image,
            view,
            stamp: 0.,
        }
    }
}
fn apply(
    view: ViewQuery<(&ViewTarget, &Plate, &DynamicUniformIndex<Plate>)>,
    press: Option<Res<Press>>,
    pipelines: Res<PipelineCache>,
    plates: Res<ComponentUniforms<Plate>>,
    mut held: Local<Option<Held>>,
    mut ctx: RenderContext,
) {
    let (screen, plate, index) = view.into_inner();
    let stamp = plate.contact.w;
    if stamp == 0.
        && let Some(cache) = held.as_mut()
    {
        cache.stamp = 0.;
    }
    // The Preview pass also resolves enemy IDs when grading is disabled.
    if (!cfg!(feature = "preview")
        && plate.settings.x == 0.
        && plate.settings.y == 0.
        && plate.settings.z == 0.)
        || screen.main_texture_format() != TextureFormat::Rgba16Float
    {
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
    let source = if stamp > 0. {
        let size = pair.source_texture.size();
        if held.as_ref().is_some_and(|h| h.image.size() != size) {
            *held = None;
        }
        let h = held.get_or_insert_with(|| Held::new(&ctx, size));
        if h.stamp != stamp {
            ctx.command_encoder().copy_texture_to_texture(
                pair.source_texture.as_image_copy(),
                h.image.as_image_copy(),
                size,
            );
            h.stamp = stamp;
        }
        &h.view
    } else {
        pair.source
    };
    let bind = ctx.render_device().create_bind_group(
        "nightfall_ink",
        &pipelines.get_bind_group_layout(&press.layout),
        &BindGroupEntries::sequential((source, uniform)),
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
    fn border_respects_motion_switches_and_station_state() {
        let mut f = Fight {
            started: true,
            age: 1.75,
            ..default()
        };
        let mut opt = Options::default();
        assert_eq!(margin(&f, &opt, true).w, 1.);
        assert_eq!(margin(&f, &opt, false), Vec4::ZERO);
        f.damage = 0.38;
        assert_eq!(margin(&f, &opt, true).w, 2.);
        f.hull = 20;
        assert!(margin(&f, &opt, true).y > 0.65);
        f.paused = true;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
        f.paused = false;
        opt.calm = true;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
        opt.calm = false;
        opt.prefs.flashes = false;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
        opt.prefs.flashes = true;
        opt.prefs.ink_shading = false;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
        opt.prefs.ink_shading = true;
        opt.edition = 2;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
        opt.edition = 0;
        f.damage = 0.;
        f.route.sheet.exit = Some(Vec2::ONE);
        f.hp = [0; MAX_FOES];
        assert_eq!(margin(&f, &opt, true).w, 3.);
        f.route.extracted = true;
        assert_eq!(margin(&f, &opt, true), Vec4::ZERO);
    }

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

    #[test]
    fn night_inks_separate_the_eye_from_the_sky_and_the_coat_from_the_flare() {
        let chips = night_inks();
        assert_eq!(
            NIGHT
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            24
        );
        let y = |k: usize| chips[k].truncate().dot(Vec3::new(0.2126, 0.7152, 0.0722));
        for ramp in [0..8, 8..16, 16..22] {
            for i in ramp.start + 1..ramp.end {
                assert!(y(i) > y(i - 1));
            }
        }
        assert!((y(22) + 0.05) / (y(2) + 0.05) > 8.);
        assert!((y(15) + 0.05) / (y(17) + 0.05) > 10.);
        assert!(
            chips[6].z > chips[6].x && chips[12].x > chips[12].z && chips[19].x > chips[19].y * 4.
        );
    }
}
