//! Stamped once per station. The four channels store contact, lamp spill,
//! red enamel bounce and cast shadow. They share the exact sector coordinates
//! used by the collision solver and the triangles used to draw the fixtures.
use super::{geo::*, *};
use crate::map::LineDef;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIZE: u32 = 256;
struct Plate {
    lo: Vec2,
    span: Vec2,
    pixels: Vec<[u8; 4]>,
}

impl Plate {
    fn new(map: &Map) -> Self {
        let margin = Vec2::splat(1.);
        let lo = map
            .vertices
            .iter()
            .copied()
            .reduce(Vec2::min)
            .unwrap_or_default()
            - margin;
        let hi = map
            .vertices
            .iter()
            .copied()
            .reduce(Vec2::max)
            .unwrap_or_default()
            + margin;
        Self {
            lo,
            span: hi - lo,
            pixels: vec![[0; 4]; (SIZE * SIZE) as usize],
        }
    }
    fn grid(&self, p: Vec2) -> UVec2 {
        (((p - self.lo) / self.span) * SIZE as f32)
            .clamp(Vec2::ZERO, Vec2::splat((SIZE - 1) as f32))
            .as_uvec2()
    }
    fn strip(&mut self, a: Vec2, b: Vec2, radius: f32, channel: usize, gain: f32) {
        let u = a.min(b) - Vec2::splat(radius);
        let v = a.max(b) + Vec2::splat(radius);
        if u.cmpgt(self.lo + self.span).any() || v.cmplt(self.lo).any() {
            return;
        }
        let start = self.grid(u);
        let end = self.grid(v);
        let edge = b - a;
        let inv = 1. / edge.length_squared().max(0.0001);
        for y in start.y..=end.y {
            for x in start.x..=end.x {
                let p = self.lo + (Vec2::new(x as f32, y as f32) + 0.5) * (self.span / SIZE as f32);
                let d = p - a;
                let len = (d - edge * sat(d.dot(edge) * inv)).length();
                let t = sat(1. - len / radius);
                let intensity = t * t * gain;
                let dst = &mut self.pixels[(y * SIZE + x) as usize][channel];
                *dst = (*dst).max((intensity * 255.) as u8);
            }
        }
    }
    fn edge(&mut self, map: &Map, w: &LineDef, height: f32, moon: Vec2) {
        let a = *w.start(&map.vertices);
        let b = *w.end(&map.vertices);
        self.strip(a, b, 4., 0, 1.);
        // Long shadows run away from the rising moon. Overlap takes the
        // darker footprint exactly once, including at the ends of columns.
        let away = ((a + b) * 0.5 - moon).normalize_or_zero();
        let drift = away * height.min(8.) * 1.36;
        for i in 1..=8 {
            let t = i as f32 / 8.;
            self.strip(a + drift * t, b + drift * t, 2.4 + t, 3, 1. - 0.65 * t);
        }
    }
    fn stamp(&mut self, map: &Map, geo: &Geo, moon: Vec2) {
        for sector in &map.sectors {
            for w in &sector.walls {
                if collision::passage(map, sector, w).is_none() {
                    let a = *w.start(&map.vertices);
                    let b = *w.end(&map.vertices);
                    self.strip(a, b, 3.8, 0, 1.);
                }
            }
            for obstacle in &sector.obstacles {
                if obstacle.top > sector.floor_height
                    && obstacle.bottom < sector.floor_height + crate::EYE_OFFSET
                {
                    for w in &obstacle.edges {
                        self.edge(map, w, obstacle.top - sector.floor_height, moon);
                    }
                }
            }
        }
        for (a, b, ink) in geo.fixtures() {
            if a.z.max(b.z) < 2.4 {
                continue;
            }
            let (channel, radius, strength) = match ink {
                SIGNAL => (2, 8., 1.),
                LIVERY => (2, 9.5, 0.72),
                MOON => (1, 8.5, 0.63),
                _ => (1, 10.4, 1.),
            };
            self.strip(a.xy(), b.xy(), radius, channel, strength);
        }
    }
}

pub(super) fn bake(map: &Map, geo: &Geo, moon: Vec2) -> (Image, Vec4) {
    let mut plate = Plate::new(map);
    plate.stamp(map, geo, moon);
    let bounds = Vec4::new(
        plate.lo.x,
        plate.lo.y,
        plate.span.x.recip(),
        plate.span.y.recip(),
    );
    let mut image = Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        plate.pixels.into_flattened(),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    (image, bounds)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lamps_follow_the_mesh_and_ignore_painted_stripes() {
        let mut a = App::new();
        a.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let (map, _) =
            episode::level(drill::SIDING, a.world().resource::<AssetServer>(), 0.).unwrap();
        let mut g = Geo::default();
        for (z, y, ink) in [(0.01, 50., LIGHT), (5., 61., LIGHT), (4., 87., SIGNAL)] {
            g.slab([65., y, z], [4., 0.4, 0.1], 0., ink);
        }
        let mut plate = Plate::new(&map);
        let moon = Vec2::new(452., 75.);
        plate.stamp(&map, &g, moon);
        let sample = |p: Vec2| {
            let i = plate.grid(p);
            plate.pixels[(i.y * SIZE + i.x) as usize]
        };
        assert_eq!(sample(Vec2::new(65., 50.))[1], 0);
        assert!(sample(Vec2::new(65., 61.))[1] > 200);
        assert!(sample(Vec2::new(65., 87.))[2] > 200);
        assert_eq!(sample(Vec2::new(61., 66.))[0], 0);
        assert!(sample(Vec2::new(50., 66.))[0] > 170);
        let (image, bounds) = bake(&map, &g, moon);
        assert!(bounds.is_finite());
        // Reversing the source changes cast shadows alone. Paving contact
        // and both sets of lamp fixtures are independent of the moon.
        let mut reversed = Plate::new(&map);
        reversed.stamp(&map, &g, Vec2::new(-352., 25.));
        assert!(
            plate
                .pixels
                .iter()
                .zip(&reversed.pixels)
                .all(|(a, b)| a[..3] == b[..3])
        );
        assert!(
            plate
                .pixels
                .iter()
                .zip(&reversed.pixels)
                .any(|(a, b)| a[3] != b[3])
        );
        assert_eq!(image.data.unwrap(), plate.pixels.into_flattened());
    }
}
