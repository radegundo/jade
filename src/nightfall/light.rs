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
    wind: Vec4,
}
// Five value steps for cold masonry, three for reflected station light.
// The drawing, not the name on the save, selects a station's ink stock.
// Red Moon keeps a different paper colour in each of the four rooms.
#[derive(Clone, Debug, ShaderType)]
struct Stock {
    ramp: [Vec4; 8],
    coarse: Vec4,
}
impl Stock {
    fn new(room: Option<usize>, edition: usize) -> Self {
        let chips: [u32; 8] = match (room, edition) {
            (Some(1), press::DEFAULT) => [
                0x0b0c13, 0x151b26, 0x293443, 0x485565, 0x8996a1, 0x553535, 0xb77253, 0xffdb9c,
            ],
            (Some(2), press::DEFAULT) => [
                0x0d0b13, 0x211c29, 0x3b303e, 0x645566, 0xa69397, 0x60262f, 0xc84837, 0xffbb87,
            ],
            (Some(3), press::DEFAULT) => [
                0x0c0d10, 0x191e21, 0x2a3a3b, 0x4c6060, 0x95a3a0, 0x612f25, 0xbb5530, 0xffcd86,
            ],
            #[cfg(feature = "preview")]
            (Some(4), press::DEFAULT) => [
                0x0e0b0c, 0x211c1a, 0x393336, 0x625451, 0xa2998c, 0x632122, 0xba3924, 0xffcb82,
            ],
            #[cfg(feature = "preview")]
            (Some(5), press::DEFAULT) => [
                0x080e13, 0x141e25, 0x273b42, 0x425d62, 0x829e9d, 0x54232a, 0xa7342b, 0xf5c584,
            ],
            #[cfg(feature = "preview")]
            (Some(6), press::DEFAULT) => [
                0x09090f, 0x171720, 0x323441, 0x51556a, 0x9295a7, 0x611c29, 0xc93225, 0xffce97,
            ],
            (_, press::DEFAULT) => [
                0x0b0b11, 0x1b1924, 0x33303c, 0x555360, 0x96939b, 0x58202a, 0xa7302a, 0xf3ac87,
            ],
            _ => {
                let p = press::EDITIONS[edition].ink;
                [
                    press::BLACK,
                    press::DUSK,
                    press::SHADE,
                    press::MIST,
                    press::EDGE,
                    press::DECK,
                    press::LIVERY,
                    press::LIGHT,
                ]
                .map(|idx| p[idx])
            }
        };
        Self::with_inks(chips, edition)
    }
    fn with_inks(chips: [u32; 8], edition: usize) -> Self {
        Self {
            coarse: Vec4::X * f32::from(edition == press::DEFAULT),
            ramp: chips.map(|c| {
                let [_, r, g, b] = c.to_be_bytes();
                let col = LinearRgba::from(Color::srgb_u8(r, g, b));
                Vec4::new(col.red, col.green, col.blue, 1.)
            }),
        }
    }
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
    #[uniform(4)]
    stock: Stock,
    room: Option<usize>,
    edition: usize,
    pigments: Option<[u32; 8]>,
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
        (image, bounds): (Image, Vec4),
        ink: Handle<Image>,
        images: &mut Assets<Image>,
        moon: Vec3,
        room: Option<usize>,
    ) -> Self {
        Self {
            frame: Exposure {
                bounds,
                // Both materials share one light position. Only the sky draws a disc.
                moon: moon.extend(0.),
                ..default()
            },
            ink,
            field: images.add(image),
            stock: Stock::new(room, press::DEFAULT),
            room,
            pigments: None,
            edition: press::DEFAULT,
        }
    }
}

fn nearest(positions: impl Iterator<Item = Vec3>, eye: Vec3) -> Vec4 {
    positions
        .min_by(|&a, &b| eye.distance_squared(a).total_cmp(&eye.distance_squared(b)))
        .map_or(Vec4::ZERO, |pos| pos.extend(1.))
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
        // The stamp belongs to the station. A paused simulation stops its wind.
        wind: Vec4::X * if opt.calm { 0. } else { f.age },
        ..default()
    };
    if let Some(exit) = f.route.sheet.exit
        && f.ready_to_leave()
        && !f.ended()
    {
        image.wind.y = exit.x;
        image.wind.z = exit.y;
        image.wind.w = 1. + if opt.calm { 0. } else { f.route.exit_age };
    }
    if !opt.calm && opt.prefs.flashes && !f.ended() {
        let power = if f.fired_kiln {
            1.5 * tail(f.fire_age, 0.135)
        } else {
            tail(f.fire_age, 0.084)
        };
        if power > 0. {
            image.muzzle = f.muzzle.extend(power);
        }
        image.bolt = nearest(f.shots.iter().map(|b| b.pos), eye);
        image.reply = nearest(f.guard.darts.iter().map(|b| b.pos), eye);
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
        let inks = f.route.sheet.pigments;
        let change = mat.edition != opt.edition || mat.pigments != inks;
        if (mat.frame != next || change)
            && let Some(mut mat) = materials.get_mut(&h.0)
        {
            mat.frame = next;
            if change {
                mat.stock = match inks {
                    Some(chips) => Stock::with_inks(chips, opt.edition),
                    None => Stock::new(mat.room, opt.edition),
                };
                mat.pigments = inks;
                mat.edition = opt.edition;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_eight_authored_swatches_survive_the_linear_round_trip() {
        let chips = [
            0x0b0c13, 0x151b26, 0x293443, 0x485565, 0x8996a1, 0x553535, 0xb77253, 0x92ecff,
        ];
        for edition in 0..press::EDITIONS.len() {
            let stock = Stock::with_inks(chips, edition);
            for (p, code) in stock.ramp.iter().zip(chips) {
                let col = Color::linear_rgb(p.x, p.y, p.z).to_srgba();
                let [r, g, b, _] = col.to_u8_array();
                assert_eq!(u32::from_be_bytes([0, r, g, b]), code);
            }
            assert_eq!(stock.coarse.x, f32::from(edition == press::DEFAULT));
        }
    }

    #[test]
    fn masonry_has_five_ordered_steps_and_keeps_alternate_inks() {
        let rooms = [
            None,
            Some(0),
            Some(1),
            Some(2),
            Some(3),
            #[cfg(feature = "preview")]
            Some(4),
            #[cfg(feature = "preview")]
            Some(5),
            #[cfg(feature = "preview")]
            Some(6),
        ];
        let value = |p: Vec4| p.dot(Vec4::new(0.213, 0.715, 0.072, 0.));
        for (edition, _) in press::EDITIONS.iter().enumerate() {
            let plates = rooms.map(|room| Stock::new(room, edition).ramp);
            for (i, plate) in plates.iter().enumerate() {
                assert!(plate[..5].windows(2).all(|p| value(p[1]) > value(p[0])));
                assert!(
                    plate
                        .iter()
                        .all(|p| p.is_finite() && p.min_element() >= 0. && p.max_element() <= 1.)
                );
                if i > 1 {
                    assert_eq!(plates[..i].contains(plate), edition != press::DEFAULT);
                }
            }
        }
    }

    #[test]
    fn the_boarding_stamp_tracks_the_authored_exit_only_while_it_is_open() {
        let mut f = Fight::default();
        let mut opt = Options::default();
        let light = |f: &Fight, opt: &Options| expose(f, opt, Vec3::Z, Vec4::ONE).wind;
        f.route.sheet.exit = Some(Vec2::new(117.5, 49.));
        assert_eq!(light(&f, &opt).w, 0.);
        f.hp = [0; MAX_FOES];
        f.route.exit_age = 0.25;
        assert_eq!(light(&f, &opt), Vec4::new(0., 117.5, 49., 1.25));
        opt.calm = true;
        assert_eq!(light(&f, &opt).w, 1.);
        f.route.extracted = true;
        assert_eq!(light(&f, &opt).w, 0.);
        f.route.extracted = false;
        f.route.timeout = true;
        assert_eq!(light(&f, &opt).w, 0.);
        f.route.timeout = false;
        f.route.sheet.exit = None;
        assert_eq!(light(&f, &opt).w, 0.);
    }

    #[test]
    fn wind_uses_the_station_clock_and_stops_in_low_motion() {
        let mut f = Fight {
            age: 6.25,
            ..default()
        };
        let mut opt = Options::default();
        let image = |f: &Fight, opt: &Options, eye: Vec3| expose(f, opt, eye, Vec4::ONE).wind;
        assert_eq!(image(&f, &opt, Vec3::ZERO), Vec4::X * 6.25);
        f.paused = true;
        assert_eq!(image(&f, &opt, Vec3::X), Vec4::X * 6.25);
        opt.calm = true;
        assert_eq!(image(&f, &opt, Vec3::X), Vec4::ZERO);
        f.age += 1.;
        assert_eq!(image(&f, &opt, Vec3::X), Vec4::ZERO);
    }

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
