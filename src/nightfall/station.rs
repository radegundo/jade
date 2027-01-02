//! Hand-set station silhouettes. XY follows Jade map space. The sector loops
//! and obstacle polygons are the source of all walkable floors and cover.
//! The skyline, train sidings and signal boxes sit beyond the collision line.
use super::{geo::*, *};
#[cfg(feature = "preview")]
#[path = "../preview/contact_wire.rs"]
pub(super) mod contact_wire;
#[cfg(feature = "preview")]
#[path = "../preview/yards.rs"]
mod yards;
use crate::{
    map::{
        LineDef,
        save::{self, SaveLine, SaveMap},
    },
    surface::triangulate_polygon,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::{Arc, OnceLock};
#[derive(Component)]
pub(super) struct Station;
#[allow(clippy::too_many_arguments)]
pub(super) fn build(
    mut cmds: Commands,
    old: Query<Entity, With<Station>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut surfaces: ResMut<Assets<light::PrintLight>>,
    map: Res<Map>,
    press: Res<PrintAtlas>,
    f: Res<Fight>,
    fields: Local<Fields>,
) {
    for e in &old {
        cmds.entity(e).despawn();
    }
    let room = dressing(&map);
    if let Some(plate) = f.route.sheet.vent {
        let origin = plate.at.extend(trace::ground(&map, plate.at));
        cmds.spawn((
            Station,
            Mesh3d(meshes.add(grate::plate().mesh())),
            MeshMaterial3d(press.mat.clone()),
            Transform::from_translation(origin).with_rotation(grate::turn(plate)),
        ));
    }
    let hall = architecture(&map, room);
    let sky = horizon(&map, room);
    let source = sky.moon();
    let field = fields.for_map(&map, &hall, room);
    let lamp = light::PrintLight::new(field, press.surface_ink(), &mut images, source.xyz(), room);
    if let Some(i) = room.filter(|i| *i < episode::CHAPTERS.len()) {
        fields.prepare((i + 1) % episode::CHAPTERS.len());
    }
    #[cfg(feature = "preview")]
    if let Some(i) = room
        && f.express().is_some()
        && i + 1 < PLANS_TOTAL
    {
        // Only the through service continues into a neighbouring yard.
        // Bake its larger light field while the current crew is active.
        fields.prepare(i + 1);
    }
    cmds.spawn((
        Station,
        Mesh3d(meshes.add(sky.landscape().mesh())),
        MeshMaterial3d(surfaces.add(lamp.backdrop(source.w))),
    ));
    cmds.spawn((
        Station,
        Mesh3d(meshes.add(hall.mesh())),
        MeshMaterial3d(surfaces.add(lamp)),
    ));
}
// One CPU lightmap per stock hall, scoped to this world. Only an exact match
// against the bundled floor plan can reuse a field. Live event light,
// current materials and the phase of a workshop vent stay outside it.
const PLANS_TOTAL: usize = if cfg!(feature = "preview") { 7 } else { 4 };
type Field = (Image, Vec4);
#[derive(Default)]
pub(super) struct Fields([Arc<OnceLock<Field>>; PLANS_TOTAL]);

impl Fields {
    fn for_map(&self, map: &Map, hall: &Geo, room: Option<usize>) -> Field {
        let bake = || ground_light::bake(map, hall, horizon(map, room).moon().xy());
        match room {
            Some(i) => self.0[i].get_or_init(bake).clone(),
            None => bake(),
        }
    }

    fn prepare(&self, next: usize) {
        let slot = &self.0[next];
        if slot.get().is_some() {
            return;
        }
        let slot = Arc::clone(slot);
        // No resource access or file I/O on the task. Repeated visits
        // share the finished pixels, even if a transfer starts early.
        bevy::tasks::AsyncComputeTaskPool::get()
            .spawn(async move {
                slot.get_or_init(|| planned_field(next));
            })
            .detach();
    }
}

fn planned_field(i: usize) -> Field {
    let map = save::geometry(plans()[i].clone());
    let hall = architecture(&map, Some(i));
    ground_light::bake(&map, &hall, horizon(&map, Some(i)).moon().xy())
}

fn plans() -> &'static [SaveMap; PLANS_TOTAL] {
    static PLANS: OnceLock<[SaveMap; PLANS_TOTAL]> = OnceLock::new();
    PLANS.get_or_init(|| {
        [
            include_str!("../../assets/maps/nightfall.json"),
            include_str!("../../assets/maps/nf_gallery.json"),
            include_str!("../../assets/maps/nf_platform.json"),
            include_str!("../../assets/maps/nf_siding.json"),
            #[cfg(feature = "preview")]
            include_str!("../../assets/maps/nf_freight.json"),
            #[cfg(feature = "preview")]
            include_str!("../../assets/maps/nf_spillway.json"),
            #[cfg(feature = "preview")]
            include_str!("../../assets/maps/nf_viaduct.json"),
        ]
        .map(|json| serde_json::from_str(json).expect("bundled station plan"))
    })
}

/// The workshop renames a map on save or preview. Match the fixed scenery
/// to the actual floor plan, independently of campaign identity and rules.
/// A moved wall, opening or prop makes the stock trim unsafe to place.
pub(super) fn dressing(map: &Map) -> Option<usize> {
    let edges = |a: &[LineDef], b: &[SaveLine]| {
        a.len() == b.len()
            && a.iter().zip(b).all(|(w, r)| {
                w.start_idx == r.start_idx
                    && w.end_idx == r.end_idx
                    && w.front_side_def.facing == r.front.facing
                    && w.back_side_def.as_ref().map(|s| s.facing)
                        == r.back.as_ref().map(|s| s.facing)
            })
    };
    plans().iter().position(|plan| {
        map.vertices == plan.vertices
            && map.sectors.len() == plan.sectors.len()
            && map.sectors.iter().zip(&plan.sectors).all(|(s, r)| {
                s.floor_height == r.floor_height
                    && s.ceiling_height == r.ceiling_height
                    && edges(&s.walls, &r.walls)
                    && s.obstacles.len() == r.obstacles.len()
                    && s.obstacles.iter().zip(&r.obstacles).all(|(o, p)| {
                        o.bottom == p.bottom && o.top == p.top && edges(&o.edges, &p.edges)
                    })
            })
    })
}

fn rect(g: &mut Geo, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, c: Ink) {
    g.poly(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], z, c);
}
fn wall(g: &mut Geo, a: Vec2, b: Vec2, bottom: f32, top: f32, c: Ink) {
    if (top - bottom).abs() > 1e-4 {
        g.face(
            &[
                a.extend(bottom),
                b.extend(bottom),
                b.extend(top),
                a.extend(top),
            ],
            c,
        );
    }
}
fn cord(g: &mut Geo, p: [f32; 3], q: [f32; 3], r: f32, c: Ink) {
    g.stroke(Vec3::from(p), Vec3::from(q), r, c);
}
fn disc(g: &mut Geo, center: Vec3, r: f32, x: Vec3, y: Vec3, c: Ink) {
    let vertices: Vec<_> = (0..84)
        .map(|i| {
            let (t, u) = (i as f32 * TAU / 84.).sin_cos();
            center + (x * t + y * u) * r
        })
        .collect();
    g.face(&vertices, c)
}
/// The mountain profiles make one unbroken loop all the way around the depot.
fn range(g: &mut Geo, r: f32, z: f32, amp: f32, p: f32, c: Ink) {
    let point = |i: usize| {
        let t = TAU * (i % 112) as f32 / 112.;
        let h = (t * 4. + p).sin() * 0.66 + (t * 11. + p).cos() * 0.26 + (t * 23. - p).sin() * 0.11;
        let near = 1.0 - (t.cos().max(0.)).powi(19);
        (Vec2::new(83., 50.) + Vec2::from_angle(t) * r)
            .extend(z + amp * h - amp * (1. - near) * 0.81)
    };
    for i in 0..112 {
        let a = point(i);
        let b = point(i + 1);
        g.face(&[a, b, b.with_z(-116.), a.with_z(-116.)], c)
    }
}
/// A long stone span. The negative shape under each arch is real sky.
fn viaduct(g: &mut Geo, x: f32, y: f32, z: f32, r: f32, c: Ink) {
    let crown = |y| Vec3::new(x, y, z);
    for i in -10..=10 {
        let mid = y + i as f32 * r * 2.35;
        let foot = z - 1.22 * r;
        let a = Vec2::new(x, mid + r);
        let b = Vec2::new(x, mid + r * 1.35);
        wall(g, a, b, -68., z, c);
        let arc = |j: i32| {
            let v = Vec2::from_angle(PI * j as f32 / 14.) * r;
            Vec3::new(x, mid + v.x, foot + v.y)
        };
        for j in 0..14 {
            let a = arc(j);
            let b = arc(j + 1);
            g.face(&[a, b, crown(b.y), crown(a.y)], c)
        }
    }
}
fn pine(g: &mut Geo, at: Vec3, h: f32, c: Ink) {
    let peak = at + Vec3::Z * h;
    g.stroke(at, peak, h * 0.058, c);
    for j in 0..6 {
        let width = (0.24 - j as f32 * 0.024) * h;
        let base = at + Vec3::Z * (0.14 + j as f32 * 0.119) * h;
        let top = base + Vec3::Z * 0.282 * h;
        for k in 0..6 {
            let root =
                |n: f32| base + Vec2::from_angle(TAU * n / 6. + 0.26 * j as f32).extend(0.) * width;
            g.face(&[top, root(k as f32), root(k as f32 + 1.)], c);
        }
    }
}
/// Windswept stone pine, a spare forked silhouette printed across the disc.
fn umbrella(g: &mut Geo, p: Vec3, h: f32) {
    let a = p + Vec3::new(0., 0.09, 0.44) * h;
    let b = p + Vec3::new(0., 0.065, 0.63) * h;
    let t = p + Vec3::new(0., 0.115, 0.90) * h;
    for (l, r, d) in [(p, a, 0.069), (a, b, 0.045), (b, t, 0.035)] {
        g.stroke(l, r, d * h, BLACK);
    }
    for (j, (from, side, up, w)) in [
        (a, -0.21, 0.2, 0.142),
        (b, 0.16, 0.12, 0.152),
        (b, -0.12, 0.19, 0.12),
        (t, 0.02, 0.035, 0.19),
    ]
    .into_iter()
    .enumerate()
    {
        let joint = from + Vec3::new(0., side * 0.87, up * 0.58) * h;
        let tip = from + Vec3::new(0., side, up) * h;
        g.stroke(from, joint, h * 0.023, BLACK);
        g.stroke(joint, tip, h * 0.014, BLACK);
        for k in 0..5 {
            let q = tip
                + Vec3::new(
                    0.,
                    (k as f32 - 2.) * w * 0.38,
                    0.014 * ((j + k) % 3) as f32 - 0.017 * (k as f32 - 2.).abs(),
                ) * h;
            let wing = Vec3::Y * h * w * 0.527;
            let crest = Vec3::Z * h * 0.054;
            g.face(
                &[
                    q - wing,
                    q - wing * 0.48 + crest * 0.74,
                    q + crest,
                    q + wing * 0.62 + crest * 0.55,
                    q + wing,
                ],
                BLACK,
            );
        }
    }
}
#[cfg(feature = "preview")]
pub(super) const SKY_LIMIT: f32 = 8_192.;
const SKY_ORIGIN: Vec3 = Vec3::new(50., 50., 1.6);
// Mountains, trees, the arched bridge and the dome form one opaque model.
// A ridge inside a yard would hide targets without stopping a single pellet.
// Keep the original framing for the four small stations. Fit larger plans,
// including renamed or edited copies, inside the empty centre of the model.
#[derive(Clone, Copy)]
struct Horizon {
    room: Option<usize>,
    offset: Vec3,
    scale: f32,
}

fn horizon(map: &Map, room: Option<usize>) -> Horizon {
    if matches!(room, Some(0..=3)) || map.vertices.is_empty() {
        return Horizon {
            room,
            offset: Vec3::ZERO,
            scale: 1.,
        };
    }
    let lo = map.vertices.iter().copied().reduce(Vec2::min).unwrap();
    let hi = map.vertices.iter().copied().reduce(Vec2::max).unwrap();
    let ground = map
        .sectors
        .iter()
        .map(|s| s.floor_height)
        .reduce(f32::min)
        .unwrap_or(0.);
    let top = map
        .sectors
        .iter()
        .map(|s| s.ceiling_height)
        .reduce(f32::max)
        .unwrap_or(0.);
    // The nearest standing scenery clears ±32 in at least one
    // horizontal axis. Leave a margin for the camera, feet and overhangs.
    let scale = ((hi - lo).max_element() / 64.)
        .max((top - ground) / 64.)
        .max(1.);
    let centre = ((lo + hi) * 0.5).extend(ground + SKY_ORIGIN.z);
    Horizon {
        room,
        offset: centre - SKY_ORIGIN * scale,
        scale,
    }
}

impl Horizon {
    fn moon(self) -> Vec4 {
        let lamp = moon(self.room);
        (self.offset + lamp.xyz() * self.scale).extend(lamp.w * self.scale)
    }

    fn landscape(self) -> Geo {
        let mut sky = landscape(self.room);
        if self.scale != 1. || self.offset != Vec3::ZERO {
            for p in &mut sky.pos {
                *p = (self.offset + Vec3::from_array(*p) * self.scale).to_array();
            }
        }
        sky
    }
}

fn moon(room: Option<usize>) -> Vec4 {
    let (offset, lift, r) = match room {
        Some(1) => (0.31, 0.12, 0.17),
        Some(2) => (-0.295, 0.152, 0.175),
        Some(3) => (0.062, 0.175, 0.154),
        #[cfg(feature = "preview")]
        Some(4) => (-0.292, 0.29, 0.158),
        #[cfg(feature = "preview")]
        Some(5) => return (SKY_ORIGIN + 410. * Vec3::new(0.35, 1., 0.3).normalize()).extend(68.),
        #[cfg(feature = "preview")]
        Some(6) => (0.205, 0.24, 0.20),
        _ => (0.362, 0.112, 0.183),
    };
    (SKY_ORIGIN + 410. * Vec3::new(1., offset, lift).normalize()).extend(r * 410.)
}

fn landscape(room: Option<usize>) -> Geo {
    let mut g = Geo::default();
    // A clipped octahedron would cut straight through the moon at shallow
    // elevations. These rings stay behind the farthest ridge at every pitch.
    let at = |i: i32, j: i32| {
        let (y, x) = (TAU * i as f32 / 32.).sin_cos();
        let (z, r) = (PI * (j as f32 / 16. - 0.5)).sin_cos();
        SKY_ORIGIN + Vec3::new(x * r, y * r, z) * 564.
    };
    for i in 0..32 {
        for j in 0..16 {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            if j > 0 {
                g.face(&[a, b, c], SKY);
            }
            if j < 15 {
                g.face(&[a, c, d], SKY);
            }
        }
    }
    let source = moon(room);
    let d = (source.xyz() - SKY_ORIGIN).normalize();
    let u = Vec3::Z.cross(d).normalize();
    disc(&mut g, source.xyz(), source.w, u, d.cross(u), SUN);
    range(&mut g, 278., 12., 31., -0.74, MIST);
    range(&mut g, 214., 2., 21., -0.53, SHADE);
    viaduct(&mut g, 200., 46., 5., 6.15, MIST);
    range(&mut g, 108., -4., 14., 1.09, DUSK);
    rect(&mut g, -140., 280., -250., 250., -27., SHADE);
    for (x, y, z, h) in [
        (155., 88., -10., 33.),
        (161., 84., -9., 23.),
        (147., 78., -11., 21.),
        (11., 113., -8., 36.),
    ] {
        umbrella(&mut g, Vec3::new(x, y, z), h)
    }
    for j in 0..48 {
        let a = TAU * (j as f32 * 0.618034).fract();
        let pos = Vec2::new(81., 50.) + Vec2::from_angle(a) * (87. + (j * 13 % 21) as f32);
        let h = 8. + (j * 17 % 19) as f32 * 0.85;
        if pos.y < -6. || pos.y > 117. || pos.x < 13. {
            pine(&mut g, pos.extend(-8.), h, DUSK);
        }
    }
    for j in 0..8 {
        let x = 28. + j as f32 * 15.;
        let w = 2. + (j * 4 % 7) as f32;
        let h = 5. + (j * 7 % 12) as f32;
        g.slab([x, -19., -3.], [12., 19., h + 10.], 0., SHADE);
        g.slab([x, -18., h * 0.5], [w, 4., h * 2.2], 0., DUSK);
        g.slab([x, -18., h * 1.5], [w + 0.9, 5., 1.6], 0., BLACK);
        for k in 0..3 {
            g.slab(
                [x - 3. + k as f32 * 2., -9.46, 0.5 * h],
                [1.2, 0.1, 1.3],
                0.,
                DECK,
            );
        }
    }
    g
}

/// A light in a flared pier head. Negative gaps recur on feathers and the tool.
fn capital(g: &mut Geo, base: Vec3, axis: Vec2, r: f32, h: f32) {
    let u = axis.extend(0.);
    let near = u.cross(Vec3::Z);
    let at = |s: f32, t: f32, d: f32| base + u * s * r + Vec3::Z * t * h + d * near;
    g.face(
        &[
            at(-0.49, 0., 0.),
            at(0.49, 0., 0.),
            at(1., 1., 0.),
            at(-1., 1., 0.),
        ],
        BLACK,
    );
    for j in -1..=1 {
        let f = j as f32;
        g.face(
            &[
                at(0.21 * f - 0.058, 0.07, 0.015),
                at(0.21 * f + 0.058, 0.07, 0.015),
                at(0.61 * f + 0.216, 0.93, 0.015),
                at(0.61 * f - 0.216, 0.93, 0.015),
            ],
            LIGHT,
        );
    }
}
fn cap(g: &mut Geo, vertices: &[Vec2], z: f32, ink: Ink) {
    for t in triangulate_polygon(vertices, true).as_chunks::<3>().0 {
        let pt = |i: usize| vertices[t[i] as usize].extend(z);
        g.face(&[pt(0), pt(1), pt(2)], ink);
    }
}
fn plan(map: &Map, edges: &[LineDef]) -> Vec<Vec2> {
    edges.iter().map(|e| map.vertices[e.start_idx]).collect()
}
fn railing(g: &mut Geo, a: Vec2, b: Vec2, z: f32) {
    let p = (a + b) * 0.5;
    let d = (b - a).abs();
    let dist = a.distance(b);
    wall(g, a, b, z - 1.10, z + 0.14, DUSK);
    for h in [0.55, 1.12] {
        g.slab(
            [p.x, p.y, z + h],
            [d.x + 0.09, d.y + 0.09, 0.105],
            0.,
            BLACK,
        );
    }
    let n = (dist / 3.5).ceil() as i32;
    for j in 0..n {
        let k = a.lerp(b, j as f32 / n as f32);
        g.slab([k.x, k.y, z + 0.61], [0.12, 0.12, 1.21], 0., BLACK);
    }
}
fn cover(g: &mut Geo, v: &[Vec2], z0: f32, z1: f32, over: bool) {
    let h = z1 - z0;
    cap(g, v, z1, EDGE);
    cap(g, v, z0, BLACK);
    for (&a, &b) in v.iter().zip(v.iter().cycle().skip(1)) {
        let axis = (b - a).normalize();
        let normal = axis.perp();
        let d = normal * 0.015;
        let w = a.distance(b);
        let bright = normal.y > 0.5 || normal.x < -0.5;
        let mid = (a + b) * 0.5;
        let color = if bright { DECK } else { DUSK };
        wall(g, a, b, z0, z1, BLACK);
        if over {
            wall(
                g,
                a + d,
                b + d,
                z0 + 0.04,
                z0 + h * 0.25,
                if w >= 5. { LIGHT } else { DECK },
            );
            continue;
        }
        let post = h > 5.1;
        let margin = if post { 0.12 } else { 0.06 };
        let left = a.lerp(b, margin);
        let right = b.lerp(a, margin);
        let top = z1 - if post { 0.22 * h } else { h * 0.12 };
        wall(g, left + d, right + d, z0 + 0.1 * h, top, color);
        wall(
            g,
            left + 2. * d,
            right + 2. * d,
            z0 + 0.05 * h,
            z0 + 0.075 * h,
            SHADE,
        );
        if post {
            let cw = (w * 0.67).min(2.42);
            capital(g, (mid + 2. * d).extend(top), -axis, cw, h * 0.21);
            wall(
                g,
                left + 2. * d,
                right + 2. * d,
                top - 0.15,
                top - 0.06,
                if bright { EDGE } else { DECK },
            );
        } else {
            wall(g, a + d, b + d, z1 - h * 0.08, z1 - h * 0.03, EDGE);
            let off = axis * (0.13 * w);
            for j in 0..3 {
                let q = a.lerp(b, 0.23 + 0.154 * j as f32) + 2. * d;
                let foot = (q - off * 0.2).extend(z0 + h * 0.53);
                let top = (q + off * 0.40).extend(z0 + h * 0.73);
                g.face(
                    &[
                        foot,
                        foot + (off * 0.66).extend(0.),
                        top + (off * 0.66).extend(0.),
                        top,
                    ],
                    BLACK,
                )
            }
        }
    }
}
// Mesh generation and pellet impacts must agree on which collision
// planes have real faces. Leave outdoor sky and invisible rails unpainted.
pub(super) fn has_roof(room: Option<usize>, span_y: f32) -> bool {
    room.is_none() || span_y < 15. || room == Some(1)
}

pub(super) fn open_side(room: Option<usize>, a: Vec2, b: Vec2) -> bool {
    #[cfg(feature = "preview")]
    if let Some(i @ 4..=6) = room {
        return yards::exposed(i, a, b);
    }
    if room == Some(0) {
        a.y == b.y && a.y == 84. || a.x == b.x && a.x == 102.
    } else if room == Some(3) {
        (a.y == b.y && a.y == 105.) || (a.x == b.x && (a.x == 114. || a.x == 108.))
    } else if room == Some(2) {
        a.y == b.y && (a.y < 29. || a.y > 70.) || a.x == b.x && a.x == 150.
    } else {
        false
    }
}

fn envelope(g: &mut Geo, map: &Map, room: Option<usize>) {
    for s in &map.sectors {
        let v = plan(map, &s.walls);
        let lo = s.floor_height;
        let hi = s.ceiling_height;
        let min = v.iter().copied().reduce(Vec2::min).unwrap();
        let max = v.iter().copied().reduce(Vec2::max).unwrap();
        let enclosed = room.is_none() || max.y - min.y < 15.;
        let roof = has_roof(room, max.y - min.y);
        cap(g, &v, lo, if enclosed { SHADE } else { DECK });
        if roof {
            cap(g, &v, hi, BLACK);
        }
        #[cfg(feature = "preview")]
        if !roof {
            contact_wire::build(g, &v, hi, matches!(room, Some(4..=6)));
        }
        for e in &s.walls {
            let a = map.vertices[e.start_idx];
            let b = map.vertices[e.end_idx];
            if let Some(t) = &e.back_side_def {
                let adjacent = &map.sectors[t.facing];
                if s.id < t.facing {
                    wall(g, a, b, lo, adjacent.floor_height, DUSK);
                    wall(g, a, b, hi, adjacent.ceiling_height, BLACK);
                }
                continue;
            }
            if open_side(room, a, b) {
                let exit = room == Some(2)
                    && a.x == 150.
                    && b.x == 150.
                    && a.y.min(b.y) >= 44.
                    && a.y.max(b.y) <= 56.;
                if !exit {
                    railing(g, a, b, lo);
                }
                continue;
            }
            let u = (b - a).normalize();
            let d = u.perp() * 0.02;
            let w = a.distance(b);
            wall(g, a, b, lo, hi, DUSK);
            wall(g, a + d, b + d, lo, lo + 0.33, BLACK);
            wall(g, a + d, b + d, lo + 0.33, lo + 0.40, EDGE);
            let n = (w / 6.4).ceil() as usize;
            let h = hi - lo;
            for j in 0..n {
                let l = a.lerp(b, (j as f32 + 0.035) / n as f32);
                let r = a.lerp(b, (j as f32 + 0.965) / n as f32);
                let shade = if (j + s.id).is_multiple_of(3) && !enclosed {
                    DECK
                } else {
                    SHADE
                };
                wall(g, l + d, r + d, lo + h * 0.12, lo + h * 0.92, shade);
                let w = l.distance(r);
                let inlay = d * 2.;
                if roof {
                    for k in 0..3 {
                        let off = u * w * (0.13 + 0.275 * k as f32);
                        wall(
                            g,
                            l + off + inlay,
                            l + off + inlay + u * w * 0.18,
                            lo + 0.50 * h,
                            lo + 0.82 * h,
                            if enclosed { DECK } else { EDGE },
                        )
                    }
                    wall(g, l + inlay, r + inlay, lo + 0.45 * h, lo + 0.49 * h, BLACK);
                    if !enclosed {
                        wall(
                            g,
                            l + 3. * d,
                            r + 3. * d,
                            lo + 0.46 * h,
                            lo + 0.474 * h,
                            LIGHT,
                        );
                    }
                } else {
                    wall(g, l + inlay, r + inlay, hi - h * 0.27, hi - h * 0.13, BLACK);
                    for k in 0..4 {
                        let off = u * w * (0.09 + 0.215 * k as f32);
                        wall(
                            g,
                            l + off + d * 3.,
                            l + off + u * w * 0.154 + d * 3.,
                            lo + h * 0.75,
                            lo + h * 0.84,
                            if j % 3 == 0 { LIGHT } else { EDGE },
                        );
                    }
                }
            }
        }
        for o in &s.obstacles {
            let contour = plan(map, &o.edges);
            #[cfg(feature = "preview")]
            if let Some(i @ 4..=6) = room
                && o.bottom == lo
            {
                yards::load(g, &contour, o.bottom, o.top, i);
                continue;
            }
            #[cfg(feature = "preview")]
            if let Some(i @ 4..=6) = room
                && o.top - o.bottom == 0.75
            {
                yards::gallery(g, &contour, o.bottom, o.top, s.ceiling_height, i);
                continue;
            }
            let soffit = if room == Some(0) && o.top == 12. && contour.iter().all(|v| v.y < 50.) {
                8.15
            } else {
                o.top
            };
            cover(g, &contour, o.bottom, soffit, o.bottom > lo + 3.);
            if soffit < o.top {
                for edge in &o.edges {
                    wall(
                        g,
                        *edge.start(&map.vertices),
                        *edge.end(&map.vertices),
                        soffit,
                        o.top,
                        BLACK,
                    );
                }
                cap(g, &contour, o.top, BLACK);
            }
        }
        #[cfg(feature = "preview")]
        if let Some(i @ 4..=6) = room {
            yards::paving(g, map, s, i);
            continue;
        }
        if room.is_some() {
            // Registration cuts on paving end flush at each room boundary.
            let mut x = min.x + 4.;
            while x < max.x - 0.08 {
                rect(g, x, x + 0.035, min.y, max.y, lo + 0.005, DUSK);
                x += 7.5;
            }
            let mut y = min.y + 3.3;
            while y < max.y - 0.08 {
                rect(g, min.x, max.x, y, y + 0.045, lo + 0.006, DUSK);
                y += 9.;
            }
            if enclosed {
                for s in [-1., 1.] {
                    let y = (min.y + max.y) * 0.5 + s * (max.y - min.y) * 0.39;
                    rect(g, min.x, max.x, y - 0.05, y + 0.05, lo + 0.014, MOON);
                    rect(g, min.x, max.x, y - 0.14, y + 0.14, hi - 0.03, LIGHT);
                }
            }
        }
    }
}

/// A hanging platform roof. The cut-outs recede in perspective as one row.
fn canopy(g: &mut Geo, x0: f32, x1: f32, y: f32, depth: f32, z: f32) {
    let s = depth.signum();
    let inner = y + depth;
    g.slab(
        [(x0 + x1) * 0.5, y + depth * 0.5, z + 0.65],
        [x1 - x0, depth.abs(), 1.3],
        0.,
        BLACK,
    );
    rect(g, x0, x1, y + 0.12 * s, y + 0.54 * s, z - 0.017, LIVERY);
    // Tapered ribs and dark gaps give the roof weight from below. Hang
    // warm tubes in alternating bays well back from the fighting line.
    let mut x = x0;
    let mut lit = false;
    while x < x1 - 1.6 {
        let b = (x + 7.7).min(x1);
        rect(g, x, b, y + 0.83 * s, y + 1.24 * s, z - 0.032, SHADE);
        g.poly(
            &[
                [x, y + 1.35 * s],
                [x + 1.35, y + 1.35 * s],
                [(x + 3.9).min(x1), inner],
                [x, inner],
            ],
            z - 0.048,
            DUSK,
        );
        if lit && b - x > 5. {
            let span = depth.abs().min(12.);
            let far = y + (span * 0.75) * s;
            let near = y + (span * 0.50) * s;
            rect(g, x + 1.7, b - 1.35, near, far, z - 0.066, BLACK);
            rect(
                g,
                x + 2.25,
                b - 1.90,
                near + 0.38 * s,
                far - 0.38 * s,
                z - 0.082,
                LIGHT,
            );
        }
        lit = !lit;
        x += 8.2;
    }
}
fn overhead(g: &mut Geo, base: Vec3, dir: Vec3, n: usize) {
    let side = Vec3::Z.cross(dir);
    let step = dir * 19.;
    for j in 0..n {
        let root = base + step * j as f32;
        let peak = root + Vec3::Z * 11.2;
        let arm = peak - Vec3::Z * 1.52;
        g.stroke(root, peak, 0.32, BLACK);
        g.stroke(arm - side, arm + side * 5.2, 0.27, BLACK);
        g.stroke(arm - Vec3::Z * 2.35, arm + side * 2., 0.19, BLACK);
        for d in [2.4, 4.4] {
            let p = arm + side * d;
            g.stroke(p, p - Vec3::Z * 1.16, 0.164, BLACK);
            for k in 0..3 {
                g.slab(
                    (p - Vec3::Z * (0.30 + 0.23 * k as f32)).to_array(),
                    [0.36, 0.31, 0.112],
                    0.,
                    BLACK,
                );
            }
            if j + 1 < n {
                let pt = p - Vec3::Z * 1.15;
                let mid = pt + step * 0.5 - Vec3::Z * 0.27;
                g.stroke(pt, mid, 0.069, BLACK);
                g.stroke(mid, pt + step, 0.069, BLACK);
            }
        }
        g.stroke(
            arm + side * 2.4 - Vec3::Z * 1.16,
            arm + side * 4.4 - Vec3::Z * 1.16,
            0.107,
            BLACK,
        );
        if j + 1 < n {
            g.stroke(peak, peak + step, 0.071, BLACK);
        }
    }
}
fn edge(g: &mut Geo, x0: f32, x1: f32, y: f32, s: f32, z: f32) {
    rect(g, x0, x1, y - 0.11, y + 0.11, z + 0.018, BLACK);
    rect(g, x0, x1, y + 0.14 * s, y + 0.31 * s, z + 0.019, MOON);
    let mut x = x0;
    while x < x1 - 0.5 {
        rect(
            g,
            x,
            (x + 1.66).min(x1),
            y + 0.59 * s,
            y + 1.37 * s,
            z + 0.021,
            MOON,
        );
        x += 1.95;
    }
}
fn clock(g: &mut Geo, point: Vec3, r: f32) {
    let mut m = Geo::default();
    m.wheel([0., 0., 0.], 1., 0., 0.30, 32, BLACK);
    m.wheel([0., 0., 0.17], 0.87, 0., 0.05, 32, MOON);
    for j in 0..12 {
        let axis = Vec2::from_angle(TAU * j as f32 / 12.);
        m.bar(
            (axis * 0.66).extend(0.20).to_array(),
            (axis * 0.82).extend(0.2).to_array(),
            0.05,
            0.02,
            BLACK,
        )
    }
    for q in [[-0.27, 0.46, 0.23], [0.55, -0.24, 0.23]] {
        m.bar([0., 0., 0.23], q, 0.098, 0.05, BLACK);
    }
    g.mount(m, point, super::rig::basis(PI), r);
}
// Air dashes put the eye above the old diagonal trusses. Mount the
// underside above the contact wire and its 0.26-high ceramic clips.
// The campaign without Preview retains its original low rafters.
fn roof_height(ceiling: f32, original: f32) -> f32 {
    if cfg!(feature = "preview") {
        ceiling + 0.40
    } else {
        original
    }
}

// One flat gusset under a rib. The diagonal is pressed into the roof,
// leaving the entire opening clear for the player, brass and hook.
fn gusset(g: &mut Geo, x: f32, from: f32, to: f32, z: f32) {
    let sign = (to - from).signum();
    let foot = x + 3.8 * sign;
    rect(g, x - 0.39, x + 0.39, from, to, z - 0.10, BLACK);
    g.poly(
        &[
            [x - 0.34, to],
            [x + 0.34, to],
            [foot + 0.34, from],
            [foot - 0.34, from],
        ],
        z - 0.11,
        DUSK,
    );
    for y in [from + 0.5 * sign, to - 0.5 * sign] {
        rect(g, x - 0.18, x + 0.18, y - 0.17, y + 0.17, z - 0.12, EDGE);
    }
}
fn boiler_roof(g: &mut Geo, ceiling: f32) {
    let z = roof_height(ceiling, 8.15);
    canopy(g, 19., 103., 51.7, -36., z);
    for x in [32., 54., 76., 94.] {
        if cfg!(feature = "preview") {
            gusset(g, x, 16., 33., z);
            rect(g, x - 0.39, x + 0.39, 33., 49., z - 0.10, BLACK);
        } else {
            g.slab([x, 32.2, 8.23], [0.76, 33.6, 0.9], 0., BLACK);
            cord(g, [x, 16., 4.7], [x, 33., 8.14], 0.7, DUSK);
        }
    }
}
fn boiler(g: &mut Geo, map: &Map) {
    // Cold floor to the right of the roofline, skin of light on the left.
    rect(g, 20., 102., 16., 43., 0.003, SHADE);
    boiler_roof(g, map.sectors[0].ceiling_height);
    edge(g, 20., 102., 56., -1., 0.);
    rect(g, 20., 102., 79.1, 79.7, 0.021, MOON);
    rect(g, 20., 102., 45.6, 45.72, 0.022, DUSK);
    // The receding line of current collectors belongs to the lower track.
    overhead(g, Vec3::new(29., 86., -2.), Vec3::X, 6);
    overhead(g, Vec3::new(104., 55., 0.), Vec3::Y, 4);
    let mut cars = Geo::default();
    for i in 0..2 {
        cars.mount(
            metal::coach(),
            Vec3::new((i as f32 - 0.5) * 29.8, 0., 0.),
            Quat::IDENTITY,
            1.,
        );
    }
    g.mount(
        cars,
        Vec3::new(78., 85.45, -0.45),
        Quat::from_rotation_x(FRAC_PI_2),
        1.2,
    );
    for x in [30., 52., 74., 96.] {
        // Half-buried boiler shells along the solid southern wall.
        g.slab([x, 14.1, 5.6], [13., 3.92, 11.3], 0.84, BLACK);
        for j in 0..6 {
            let k = x - 4.9 + j as f32 * 1.96;
            g.slab(
                [k, 16.125, 2.1],
                [1.04, 0.075, 2.1],
                0.16,
                if j % 3 == 1 { LIGHT } else { SHADE },
            );
        }
        for z in [0.76, 4.1, 10.3] {
            g.slab([x, 16.12, z], [13.2, 0.14, 0.19], 0., LIVERY);
        }
    }
}
fn gallery(g: &mut Geo) {
    for start in [34.0_f32, 94.] {
        let end = if start < 90. { 66. } else { 132. };
        let mut x = start;
        while x < end - 2. {
            let b = (x + 4.4).min(end);
            // Hard pools from the clerestory are trapezoids in the paving.
            for y in [29., 48., 66.] {
                rect(g, x, b, y - 2.2, y + 2.2, 10.95, MOON);
                let x = x + 0.4;
                g.poly(
                    &[
                        [x, y + 3.1],
                        [b - 0.25, y + 3.1],
                        [b - 1.8, y - 4.2],
                        [x - 1.8, y - 4.2],
                    ],
                    0.003,
                    MIST,
                );
            }
            x += 7.;
        }
        for y in [25., 41., 59., 72.] {
            g.slab(
                [(start + end) * 0.5, y, 10.68],
                [end - start, 0.56, 0.6],
                0.,
                DUSK,
            );
        }
    }
    edge(g, 34., 66., 55., -1., 0.);
    edge(g, 94., 130., 55., -1., 0.);
    edge(g, 34., 66., 27., 1., 0.);
    edge(g, 94., 124., 27., 1., 0.);
    clock(g, Vec3::new(65.48, 50., 9.15), 1.65);
    g.slab([65.70, 50., 10.4], [0.55, 9., 1.16], 0., BLACK);
    for x in [70., 85.] {
        rect(g, x, x + 5., 26.5, 37.5, 5.84, MOON);
    }
    for y in [31.5, 67.] {
        g.mount(
            metal::badge(MOON),
            Vec3::new(131.88, y, 3.8),
            super::rig::basis(PI),
            2.6,
        );
    }
}
fn platform_roof(g: &mut Geo, west: bool, ceiling: f32) {
    let (a, b, y, depth, original) = if west {
        (33., 74., 50.6, 22.4, 8.15)
    } else {
        (98., 151., 55.5, 19.5, 10.65)
    };
    let z = roof_height(ceiling, original);
    canopy(g, a, b, y, depth, z);
    for x in if west { [39., 67.] } else { [103., 143.] } {
        if cfg!(feature = "preview") {
            gusset(g, x, 69., 56., z);
        } else {
            cord(
                g,
                [x, 69., 5.9],
                [x, 56., if west { 8.24 } else { 10.81 }],
                0.69,
                BLACK,
            );
        }
    }
}
fn platform(g: &mut Geo, map: &Map) {
    platform_roof(g, true, map.sectors[0].ceiling_height);
    platform_roof(g, false, map.sectors[2].ceiling_height);
    for (a, b) in [(34., 74.), (98., 150.)] {
        edge(g, a, b, 44., 1., 0.);
        edge(g, a, b, 66., -1., 0.);
    }
    overhead(g, Vec3::new(21., 24., -1.2), Vec3::X, 8);
    overhead(g, Vec3::new(154., 81., -1.2), -Vec3::Y, 5);
    g.mount(
        metal::coach(),
        Vec3::new(55., 25., -0.4),
        Quat::from_rotation_z(PI) * Quat::from_rotation_x(FRAC_PI_2),
        1.16,
    );
    g.mount(
        metal::coach(),
        Vec3::new(117., 77., -0.4),
        Quat::from_rotation_x(FRAC_PI_2),
        1.3,
    );
    clock(g, Vec3::new(149.5, 50., 9.), 2.2);
    g.slab([150., 50., 10.61], [0.42, 14., 0.55], 0., BLACK);
}
// The siding has its own rail bed and semaphore. The white broken rail always
// leads back to the yard. All upright scenery is either behind the collision
// line, above head height, or planted in a solid from the authored map.
fn siding(g: &mut Geo) {
    for y in [47.8, 52.2] {
        rect(g, 36., 113.8, y - 0.21, y + 0.21, 0.014, BLACK);
        rect(g, 36., 113.8, y - 0.06, y + 0.06, 0.021, EDGE);
        for x in 0..30 {
            let at = 37. + 2.6 * x as f32;
            rect(g, at, at + 0.20, y - 0.42, y + 0.42, 0.009, SHADE);
        }
    }
    for (x, sign) in [(61., 1.), (95., -1.)] {
        for j in 0..7 {
            let y = 56. + j as f32 * 4.;
            for s in [-1., 1.] {
                g.bar(
                    [x + 1.05 * s, y - 0.54 * sign, 0.028],
                    [x, y + 0.36 * sign, 0.028],
                    0.30,
                    0.01,
                    if j % 3 == 0 { MOON } else { LIGHT },
                );
            }
        }
        // Split-feather crosshead, visible from both ends of each passage.
        for y in [65.6, 80.4] {
            g.slab([x, y, 5.3], [10.45, 0.56, 1.14], 0.1, BLACK);
            g.slab([x, y, 4.76], [10.1, 0.63, 0.13], 0.02, SIGNAL);
            for k in -2..=2 {
                let x0 = x + k as f32 * 0.91;
                for face in [-1., 1.] {
                    let y0 = y + face * 0.29;
                    g.facet(
                        [
                            [x0 - 0.35, y0, 5.02],
                            [x0 + 0.01, y0, 5.02],
                            [x0 + 0.36, y0, 5.67],
                            [x0 - 0.15, y0, 5.43],
                        ],
                        if k == 0 { SUN } else { BONE },
                    );
                }
            }
        }
    }
    // A row of paired stacks and a gantry across the eastern skyline.
    for (i, y) in [36., 40., 70., 77., 88., 99.].into_iter().enumerate() {
        let h = if i % 2 == 0 { 17. } else { 22. };
        g.slab([123., y, 0.5 * h - 2.], [3.3, 3.3, h + 4.], 0.7, BLACK);
        for z in [h - 2.4, h - 1.6] {
            g.slab([123., y, z], [3.36, 3.36, 0.48], 0.7, LIVERY);
        }
        g.slab([123., y, h + 0.14], [3.75, 3.75, 0.3], 0.6, SHADE);
    }
    for y in [39., 57., 74., 91.] {
        g.slab([117., y, 2.4], [0.68, 0.78, 15.2], 0.08, BLACK);
        capital(g, Vec3::new(117., y, 7.8), Vec2::Y, 1.65, 2.4);
    }
    for z in [7.6, 10.5] {
        g.slab([117., 65., z], [0.52, 65., 0.46], 0.07, BLACK);
    }
    for i in 0..14 {
        let y = 32.5 + i as f32 * 4.6;
        let edge = if i % 2 == 0 { 7.6 } else { 10.5 };
        g.facet(
            [
                [116.83, y, edge],
                [116.83, y + 0.43, edge],
                [116.83, y + 4.94, 18.1 - edge],
                [116.83, y + 4.51, 18.1 - edge],
            ],
            BLACK,
        );
    }
    for y in [46., 54.] {
        rect(g, 104., 112., y - 0.18, y + 0.18, 0.03, MOON);
    }
}
fn architecture(map: &Map, room: Option<usize>) -> Geo {
    let mut g = Geo::default();
    envelope(&mut g, map, room);
    #[cfg(feature = "preview")]
    super::lintel::detail(&mut g, map);
    match room {
        Some(0) => boiler(&mut g, map),
        Some(1) => gallery(&mut g),
        Some(2) => platform(&mut g, map),
        Some(3) => siding(&mut g),
        #[cfg(feature = "preview")]
        Some(i @ 4..=6) => yards::build(&mut g, i),
        _ => {}
    }
    g
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "preview")]
    #[test]
    fn canopy_ribs_leave_the_full_jump_and_case_path_clear() {
        for (station, sector) in [(0, 0), (2, 0), (2, 2)] {
            let (map, _) = episode::level(episode::CHAPTERS[station], 0.).unwrap();
            let ceiling = map.sectors[sector].ceiling_height;
            let mut roof = Geo::default();
            if station == 0 {
                boiler_roof(&mut roof, ceiling);
            } else {
                platform_roof(&mut roof, sector == 0, ceiling);
            }
            roof.verify();
            let lowest = roof
                .triangles()
                .flatten()
                .map(|p| p.z)
                .fold(f32::INFINITY, f32::min);
            assert!(
                (ceiling + 0.26..ceiling + 0.4).contains(&lowest),
                "station {station} sector {sector}: lowest trim at {lowest}, ceiling at {ceiling}"
            );
        }
    }

    #[test]
    fn prepared_light_is_exact_and_modified_geometry_is_always_baked_locally() {
        let fields = Fields::default();
        for (i, name) in episode::CHAPTERS.iter().chain([&drill::SIDING]).enumerate() {
            let (mut map, _) = episode::level(name, 0.).unwrap();
            let which = dressing(&map);
            assert_eq!(which, Some(i));
            let hall = architecture(&map, which);
            let fresh = ground_light::bake(&map, &hall, horizon(&map, which).moon().xy());
            fields.0[i].get_or_init(|| planned_field(i));
            let cached = fields.for_map(&map, &hall, which);
            assert_eq!(cached.1, fresh.1);
            assert_eq!(cached.0.data, fresh.0.data);

            if i == 3 {
                map.vertices[0].x += 0.125;
                let edited = dressing(&map);
                assert!(edited.is_none());
                let bare = architecture(&map, edited);
                let actual = fields.for_map(&map, &bare, edited);
                let expected = ground_light::bake(&map, &bare, horizon(&map, edited).moon().xy());
                assert_eq!(actual.1, expected.1);
                assert_eq!(actual.0.data, expected.0.data);
                assert_ne!(actual.0.data, cached.0.data);
            }
        }
    }

    #[test]
    fn renamed_workshop_yards_keep_the_sky_until_the_floor_plan_changes() {
        let (mut map, mut f) = episode::level(drill::SIDING, 0.).unwrap();
        for name in ["preview", "brakespur"] {
            f.route.sheet.map = name.to_string();
            f.route.sheet.vent.as_mut().unwrap().warning = 120;
            assert_eq!(dressing(&map), Some(3));
            assert_eq!(f.route.sheet.ordinal(), None);
            assert!(f.route.sheet.next().is_none());
        }
        let stock = map.vertices[0];
        map.vertices[0].x += 0.125;
        assert_eq!(dressing(&map), None);
        map.vertices[0] = stock;
        map.sectors[0].ceiling_height += 1.;
        assert_eq!(dressing(&map), None);
        map.sectors[0].ceiling_height -= 1.;
        let seam = map.sectors[0]
            .walls
            .iter_mut()
            .find(|w| w.back_side_def.is_some())
            .unwrap();
        seam.back_side_def = None;
        assert_eq!(dressing(&map), None);
    }
    #[test]
    fn skyline_and_all_station_plates_are_finite() {
        for (i, name) in episode::CHAPTERS.iter().chain([&drill::SIDING]).enumerate() {
            let (map, _) = episode::level(name, 0.).unwrap();
            assert_eq!(dressing(&map), Some(i));
            let world = architecture(&map, Some(i));
            world.verify();
            horizon(&map, Some(i)).landscape().verify();
            assert!(world.pos.len() < 150_000);
        }
    }
}
