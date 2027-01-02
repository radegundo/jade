//! Faceted, flat-colour metalwork. Each moving part is one indexed mesh.
//! Local X is right, Y is up, Z points toward the viewer.
use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;

pub(super) use super::press::*;

#[derive(Default)]
pub(super) struct Geo {
    pub(super) pos: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    texels: Vec<[f32; 2]>,
    idx: Vec<u32>,
}
impl Geo {
    pub(super) fn face(&mut self, v: &[Vec3], ink: Ink) {
        let n = (v[1] - v[0]).cross(v[2] - v[0]).normalize_or_zero();
        let base = self.pos.len() as u32;
        debug_assert!(ink < COUNT);
        let texel = [(ink as f32 + 0.5) / COUNT as f32, 0.5];
        for &p in v {
            self.pos.push(p.to_array());
            self.normals.push(n.to_array());
            self.texels.push(texel);
        }
        for j in 2..v.len() as u32 {
            self.idx.extend([base, base + j - 1, base + j]);
        }
    }
    /// Recover fixture spans from the finished station, including mounted
    /// pieces. Floor paint uses the same inks, so the bake checks elevation.
    pub(super) fn fixtures(&self) -> impl Iterator<Item = (Vec3, Vec3, Ink)> + '_ {
        self.idx.as_chunks::<3>().0.iter().filter_map(|t| {
            let ink = (self.texels[t[0] as usize][0] * COUNT as f32) as Ink;
            if !matches!(ink, LIGHT | SIGNAL | MOON | LIVERY) {
                return None;
            }
            let v = |i: usize| Vec3::from_array(self.pos[t[i] as usize]);
            let (a, b, c) = (v(0), v(1), v(2));
            let (from, to) = [(a, b), (b, c), (c, a)]
                .into_iter()
                .max_by(|(p, q), (r, s)| {
                    p.xy()
                        .distance_squared(q.xy())
                        .total_cmp(&r.xy().distance_squared(s.xy()))
                })?;
            Some((from, to, ink))
        })
    }
    pub(super) fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.texels)
        .with_inserted_indices(Indices::U32(self.idx))
    }
    fn connect(&mut self, a: &[Vec3], b: &[Vec3], c: Ink) {
        for j in 0..a.len() {
            let k = (j + 1) % a.len();
            self.face(&[a[j], a[k], b[k], b[j]], c);
        }
    }
    /// Extrude a convex silhouette, with a second cut across the end caps.
    pub(super) fn plate(&mut self, profile: &[[f32; 2]], z: f32, depth: f32, ink: Ink) {
        let mut front: Vec<_> = profile
            .iter()
            .map(|&[x, y]| Vec3::new(x, y, z + depth * 0.5))
            .collect();
        if (front[1] - front[0]).cross(front[2] - front[0]).z < 0. {
            front.reverse();
        }
        let mut back: Vec<_> = front.iter().map(|&p| p - Vec3::Z * depth).collect();
        self.connect(&back, &front, ink);
        self.face(&front, ink);
        back.reverse();
        self.face(&back, ink);
    }
    pub(super) fn slab(&mut self, xyz: [f32; 3], whd: [f32; 3], cut: f32, c: Ink) {
        let [x, y, z] = xyz;
        let [w, h, d] = whd.map(|x| x * 0.5);
        let e = cut.min(w * 0.86).min(h * 0.86);
        if e <= 0. {
            self.plate(
                &[
                    [x - w, y - h],
                    [x + w, y - h],
                    [x + w, y + h],
                    [x - w, y + h],
                ],
                z,
                2. * d,
                c,
            );
            return;
        }
        let rim = (e * 0.42).min(d * 0.55);
        let path = |r: f32, at: f32| {
            let a = w - r;
            let b = h - r;
            let k = e - r * 0.52;
            [
                [-a + k, -b],
                [a - k, -b],
                [a, -b + k],
                [a, b - k],
                [a - k, b],
                [-a + k, b],
                [-a, b - k],
                [-a, -b + k],
            ]
            .map(|[dx, dy]| Vec3::new(x + dx, y + dy, at))
        };
        let mut back = path(rim, z - d);
        let a = path(0., z - d + rim);
        let b = path(0., z + d - rim);
        let front = path(rim, z + d);
        self.connect(&back, &a, c);
        self.connect(&a, &b, c);
        self.connect(&b, &front, c);
        self.face(&front, c);
        back.reverse();
        self.face(&back, c);
    }
    pub(super) fn bar(&mut self, a: [f32; 3], b: [f32; 3], width: f32, depth: f32, c: Ink) {
        let a = Vec3::from(a);
        let b = Vec3::from(b);
        let v = b - a;
        let r = v.xy().perp().normalize_or_zero() * width * 0.5;
        self.plate(
            &[
                (a.xy() + r).to_array(),
                (a.xy() - r).to_array(),
                (b.xy() - r).to_array(),
                (b.xy() + r).to_array(),
            ],
            (a.z + b.z) * 0.5,
            depth,
            c,
        );
    }
    /// Annular extrusion with planar flanks and separately lit facets.
    pub(super) fn wheel(&mut self, at: [f32; 3], r: f32, bore: f32, d: f32, n: usize, c: Ink) {
        let [x, y, z] = at;
        let pt = |j: usize, a: f32, h: f32| {
            let v = Vec2::from_angle(TAU * (j as f32 + 0.5) / n as f32);
            Vec3::new(x + v.x * a, y + v.y * a, z + h * d * 0.5)
        };
        for j in 0..n {
            let k = j + 1;
            let a = pt(j, r, 1.);
            let b = pt(k, r, 1.);
            let s = pt(j, r, -1.);
            let t = pt(k, r, -1.);
            self.face(&[s, t, b, a], c);
            let i = pt(j, bore, 1.);
            let l = pt(k, bore, 1.);
            let ii = pt(j, bore, -1.);
            let ll = pt(k, bore, -1.);
            if bore > 0. {
                self.face(&[a, b, l, i], c);
                self.face(&[ll, ii, i, l], c);
                self.face(&[t, s, ii, ll], c);
            } else {
                self.face(&[a, b, i], c);
                self.face(&[t, s, ii], c);
            }
        }
    }
    pub(super) fn rotate(&mut self, q: Quat) {
        for p in self.pos.iter_mut().chain(self.normals.iter_mut()) {
            *p = (q * Vec3::from(*p)).to_array();
        }
    }
    /// Stretch a mounted set piece across a wider map. Keep its elevation
    /// and transform normals with the inverse scale.
    #[cfg(feature = "preview")]
    pub(super) fn scale_xy(&mut self, scale: f32) {
        for p in &mut self.pos {
            p[0] *= scale;
            p[1] *= scale;
        }
        for n in &mut self.normals {
            *n = Vec3::new(n[0] / scale, n[1] / scale, n[2])
                .normalize_or_zero()
                .to_array();
        }
    }

    /// A shape can be reused on doors, carriages and platform signs.
    pub(super) fn mount(&mut self, mut part: Geo, at: Vec3, q: Quat, s: f32) {
        let start = self.pos.len() as u32;
        part.rotate(q);
        self.pos.extend(
            part.pos
                .into_iter()
                .map(|p| (Vec3::from(p) * s + at).to_array()),
        );
        self.normals.extend(part.normals);
        self.texels.extend(part.texels);
        self.idx.extend(part.idx.into_iter().map(|i| i + start));
    }
    pub(super) fn poly(&mut self, pts: &[[f32; 2]], z: f32, c: Ink) {
        let v: Vec<_> = pts.iter().map(|&[x, y]| Vec3::new(x, y, z)).collect();
        self.face(&v, c);
    }
    pub(super) fn facet<const N: usize>(&mut self, pts: [[f32; 3]; N], c: Ink) {
        self.face(&pts.map(Vec3::from), c)
    }
    pub(super) fn stroke(&mut self, p: Vec3, b: Vec3, w: f32, c: Ink) {
        let axis = (b - p).normalize_or_zero();
        let side = axis.any_orthonormal_vector() * w * 0.5;
        let edge = axis.cross(side);
        for r in [side, edge] {
            self.face(&[p - r, p + r, b + r, b - r], c)
        }
    }
    #[cfg(all(feature = "preview", test))]
    pub(super) fn triangles(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.idx
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| Vec3::from_array(self.pos[i as usize])))
    }

    #[cfg(test)]
    pub(super) fn verify(&self) {
        assert!(!self.pos.is_empty());
        assert_eq!(self.pos.len(), self.normals.len());
        assert_eq!(self.pos.len(), self.texels.len());
        assert!(self.idx.iter().all(|i| (*i as usize) < self.pos.len()));
        assert!(self.pos.iter().flatten().all(|n| n.is_finite()));
        assert!(
            self.texels
                .iter()
                .all(|[u, v]| *u > 0. && *u < 1. && *v == 0.5)
        );
    }
}
