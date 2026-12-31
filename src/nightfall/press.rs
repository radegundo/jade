//! The whole station, its machines, particle trails and interface use the same
//! set of inks. Each mesh stores the centre of one texel for each flat face.
//! Changing printing inks never re-tessellates the level or touches simulation.
use super::{Options, *};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
pub(super) type Ink = usize;
pub(super) const BLACK: Ink = 0;
pub(super) const DUSK: Ink = 1;
pub(super) const SHADE: Ink = 2;
pub(super) const DECK: Ink = 3;
pub(super) const SKY: Ink = 4;
pub(super) const EDGE: Ink = 5;
pub(super) const SUN: Ink = 6;
pub(super) const MOON: Ink = 11;
pub(super) const LIGHT: Ink = 7;
pub(super) const SIGNAL: Ink = 8; // danger accent, also identified by a split arrow
pub(super) const BONE: Ink = 9;
pub(super) const MIST: Ink = 10;
pub(super) const LIVERY: Ink = 12;
// Cold forgings and hot brass use separate faces on the same small mesh.
pub(super) const WINE: Ink = 13;
pub(super) const PATINA: Ink = 14;
pub(super) const BRONZE: Ink = 15;
pub(super) const HONEY: Ink = 16;
pub(super) const COUNT: usize = 17;
pub(super) const DEFAULT: usize = 0;
#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub name: &'static str,
    pub ink: [u32; COUNT],
}
pub(super) const EDITIONS: [Palette; 5] = [
    Palette {
        name: "RED MOON",
        ink: [
            0x0e0e13, 0x1e1e25, 0x2d2c31, 0x444349, 0x797675, 0x939090, 0xc5352e, 0xf2e5ce,
            0xffcb55, 0xf7eed8, 0x555259, 0xd7d1c1, 0xb72825, 0x5c0c1b, 0x4b2a1e, 0x97683f,
            0xdfb57b,
        ],
    },
    Palette {
        name: "ASH",
        ink: [
            0x101018, 0x1d1d25, 0x303139, 0x494950, 0x79787d, 0x9a999a, 0xe5e2d7, 0xf5ebd6,
            0xff402a, 0xf5f2e7, 0x55545d, 0xe3dbc9, 0x605e61, 0x42343b, 0x3e3938, 0x7d746a,
            0xded1b6,
        ],
    },
    Palette {
        name: "MIDNIGHT",
        ink: [
            0x090c18, 0x15192c, 0x212a43, 0x283554, 0x394f74, 0x637b9b, 0xacbdd8, 0xffcf8a,
            0xff6327, 0xf9ebcc, 0x35466b, 0xaabbd5, 0x4d6386, 0x223145, 0x30262c, 0x95684a,
            0xffcb87,
        ],
    },
    Palette {
        name: "OXBLOOD",
        ink: [
            0x100b13, 0x21121c, 0x3e1a26, 0x40202c, 0x742735, 0xb3625a, 0xd35838, 0xf8d9af,
            0xffb819, 0xffebce, 0x592033, 0xefd1ac, 0xa8362b, 0x570b26, 0x4f2422, 0xa26548,
            0xe29d6b,
        ],
    },
    Palette {
        name: "AMBER",
        ink: [
            0x120e15, 0x261a21, 0x412828, 0x603829, 0x976039, 0xb77b46, 0xf4b355, 0xffdda1,
            0xff3d26, 0xffe6bc, 0x71442b, 0xffdc98, 0x95602e, 0x462228, 0x392020, 0xa26230,
            0xf2bc73,
        ],
    },
];
impl Palette {
    pub fn rgba(self, k: Ink) -> [u8; 4] {
        let [_, r, g, b] = self.ink[k].to_be_bytes();
        [r, g, b, 255]
    }
    fn background(self) -> Color {
        let [r, g, b, _] = self.rgba(SKY);
        Color::srgb_u8(r, g, b)
    }
    fn pixels(self) -> Vec<u8> {
        (0..COUNT).flat_map(|k| self.rgba(k)).collect()
    }
}
// Three alternate plates use identical texel coordinates. Material swaps light
// the weapon, struck metal and idle machines independently of the scenery.
const LIT: [Ink; COUNT] = [
    DUSK, SHADE, MOON, LIGHT, LIGHT, BONE, LIGHT, BONE, SIGNAL, BONE, LIGHT, BONE, SUN, LIVERY,
    BRONZE, HONEY, LIGHT,
];
const STRUCK: [Ink; COUNT] = [
    LIVERY, BONE, LIGHT, LIGHT, MOON, BONE, BLACK, BLACK, SIGNAL, BLACK, LIGHT, BLACK, BONE, BLACK,
    LIVERY, MOON, BONE,
];
const PARKED: [Ink; COUNT] = [
    SHADE, SHADE, DECK, DECK, DECK, MIST, SHADE, EDGE, SHADE, EDGE, DECK, MIST, MIST, SHADE, SHADE,
    DECK, MIST,
];
fn plates(p: Palette) -> [Vec<u8>; 4] {
    let print = |inks: [Ink; COUNT]| inks.iter().flat_map(|&k| p.rgba(k)).collect();
    [p.pixels(), print(LIT), print(STRUCK), print(PARKED)]
}
#[derive(Resource)]
pub(super) struct PrintAtlas {
    atlas: [Handle<Image>; 4],
    pub mat: Handle<StandardMaterial>,
    pub muzzle: Handle<StandardMaterial>,
    edition: usize,
}
impl PrintAtlas {
    pub(super) fn machine_plate(&self, f: &Fight, opt: &Options, i: usize) -> Handle<Image> {
        let index = if f.sleeping(i) {
            3
        } else if !opt.calm
            && opt.prefs.flashes
            && f.debris_gap[i] < 1.
            && f.hurt[i] < if f.hp[i] == 0 { 0.072 } else { 0.047 }
        {
            2
        } else {
            0
        };
        self.atlas[index].clone()
    }
    pub(super) fn surface_ink(&self) -> Handle<Image> {
        self.atlas[0].clone()
    }
}
pub(super) fn setup(
    mut cmds: Commands,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    opt: Res<Options>,
) {
    let palette = EDITIONS[opt.edition];
    let atlas = plates(palette).map(|pixels| {
        let mut image = Image::new(
            Extent3d {
                width: COUNT as u32,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        image.sampler = ImageSampler::nearest();
        images.add(image)
    });
    let [mat, muzzle] = [atlas[0].clone(), atlas[1].clone()].map(|texture| {
        materials.add(StandardMaterial {
            base_color_texture: Some(texture),
            unlit: true,
            cull_mode: None,
            ..default()
        })
    });
    cmds.insert_resource(PrintAtlas {
        atlas,
        mat,
        muzzle,
        edition: opt.edition,
    });
    cmds.insert_resource(ClearColor(palette.background()));
}
pub(super) fn update(
    opt: Res<Options>,
    mut press: ResMut<PrintAtlas>,
    mut images: ResMut<Assets<Image>>,
    mut sky: ResMut<ClearColor>,
) {
    if opt.edition == press.edition {
        return;
    }
    let palette = EDITIONS[opt.edition];
    for (h, pixels) in press.atlas.iter().zip(plates(palette)) {
        if let Some(mut atlas) = images.get_mut(h) {
            atlas.data = Some(pixels);
        }
    }
    sky.0 = palette.background();
    press.edition = opt.edition;
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_atlas_tracks_parked_and_struck_machines_in_both_light_modes() {
        let images = Assets::<Image>::default();
        let ink = PrintAtlas {
            atlas: std::array::from_fn(|_| images.reserve_handle()),
            mat: default(),
            muzzle: default(),
            edition: DEFAULT,
        };
        for shade in [true, false] {
            let mut f = Fight {
                drill: true,
                ..default()
            };
            let mut opt = Options::default();
            opt.prefs.ink_shading = shade;
            // A sleeping unit stays on the muted plate, even in a hit window.
            f.hurt[1] = 0.;
            assert_eq!(ink.machine_plate(&f, &opt, 1), ink.atlas[3]);
            f.hurt[0] = 0.046;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[2]);
            f.hurt[0] = 0.047;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[0]);
            f.hp[0] = 0;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[2]);
            opt.prefs.flashes = false;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[0]);
            opt.prefs.flashes = true;
            opt.calm = true;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[0]);
            opt.calm = false;
            f.hurt[0] = 0.072;
            assert_eq!(ink.machine_plate(&f, &opt, 0), ink.atlas[0]);
        }
    }
    #[test]
    fn every_edition_has_an_independent_signal_and_paper() {
        for p in EDITIONS {
            let lum = |k| {
                let [r, g, b, _] = p.rgba(k);
                let rgb = Color::srgb_u8(r, g, b).to_linear();
                rgb.red * 0.2126 + rgb.green * 0.7152 + rgb.blue * 0.0722
            };
            assert!((lum(BONE) + 0.05) / (lum(DUSK) + 0.05) > 8.);
            assert!((lum(SIGNAL) + 0.05) / (lum(BLACK) + 0.05) > 4.5);
            assert!(lum(SKY) > lum(SHADE));
            assert_eq!(p.pixels().len(), COUNT * 4);
            assert_ne!(p.ink[SIGNAL], p.ink[LIGHT]);
        }
    }
}
