//! Grapnel scars are presentation only. Recover the local plane at a real
//! trace endpoint without extending the shot or changing hit resolution.
use super::{geo::*, *};
use crate::map::{LineDef, inside_loop};

pub(super) const CAPACITY: usize = 18;
const LIFE: u16 = (3. / DT + 0.5) as u16;
const EPS: f32 = 0.001;

#[derive(Default)]
pub(super) struct Marks {
    slots: [Option<(Transform, u16)>; CAPACITY],
    next: usize,
}

impl Marks {
    pub(super) fn impact(&mut self, map: &Map, from: Vec3, point: Vec3, seed: u32) {
        let sight = from - point;
        let range = sight.length();
        if !range.is_finite() || range < 0.35 {
            return;
        }
        let Some((normal, lift)) = plane(map, point, sight / range) else {
            return;
        };
        // At 180 lines this gives a roughly three-pixel chip, small enough
        // for the close pairs of the tight pattern. Remain fixed in world
        // space afterwards. A separate depth per slot prevents flicker on
        // repeat shots into the same puncture.
        let radius = (range * 0.0067).min(0.21);
        let turn = Quat::from_rotation_z((seed % 89) as f32 * 2.4);
        let offset = lift + self.next as f32 * 0.0004;
        let pose = Transform::from_translation(point + normal * offset)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, normal) * turn)
            .with_scale(Vec3::splat(radius));
        self.slots[self.next] = Some((pose, LIFE));
        self.next = (self.next + 1) % CAPACITY;
    }

    pub(super) fn tick(&mut self) {
        for slot in &mut self.slots {
            if let Some((_, ticks)) = slot {
                *ticks -= 1;
                if *ticks == 0 {
                    *slot = None;
                }
            }
        }
    }

    pub(super) fn pose(&self, index: usize) -> Option<Transform> {
        self.slots.get(index)?.map(|(pose, _)| pose)
    }
}

fn edge_normal(map: &Map, p: Vec2, w: &LineDef) -> Option<Vec3> {
    let a = *w.start(&map.vertices);
    let ab = *w.end(&map.vertices) - a;
    let axis = ab.try_normalize()?;
    let along = (p - a).dot(axis);
    let normal = axis.perp();
    ((-EPS..=ab.length() + EPS).contains(&along) && (p - a).dot(normal).abs() <= EPS)
        .then_some(normal.extend(0.))
}

pub(super) fn solid_face(map: &Map, p: Vec3, view: Vec3) -> bool {
    plane(map, p, view).is_some()
}

fn plane(map: &Map, p: Vec3, view: Vec3) -> Option<(Vec3, f32)> {
    let room = station::dressing(map);
    let mut result = None;
    let mut incidence = 0.;
    // At a shared corner choose the more face-on surface. Edges can be
    // stored in either order. The face must look back toward the shot.
    let mut offer = |normal: Vec3, lift: f32| {
        let dot = view.dot(normal);
        if dot.abs() > incidence {
            incidence = dot.abs();
            result = Some((normal * dot.signum(), lift));
        }
    };
    for s in &map.sectors {
        if p.z < s.floor_height - EPS || p.z > s.ceiling_height + EPS {
            continue;
        }
        // Floor paint rises to 0.03. Open-air sectors still have a trace
        // ceiling, and the outdoor railings have invisible collision above.
        if (p.z - s.floor_height).abs() <= EPS && inside_loop(p.xy(), &s.walls, &map.vertices) {
            offer(Vec3::Z, 0.037);
        }
        if (p.z - s.ceiling_height).abs() <= EPS && inside_loop(p.xy(), &s.walls, &map.vertices) {
            let (lo, hi) =
                s.walls
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), w| {
                        let y = w.start(&map.vertices).y;
                        (lo.min(y), hi.max(y))
                    });
            if station::has_roof(room, hi - lo) {
                offer(Vec3::Z, 0.037);
            }
        }
        for w in &s.walls {
            if let Some(flight) = crate::stairs::Flight::from_below(map, s, w) {
                for (lo, hi) in flight.solid_steps() {
                    if p.distance_squared(p.clamp(lo, hi)) <= EPS * EPS {
                        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                            if (p - lo).dot(axis).abs().min((p - hi).dot(axis).abs()) <= EPS {
                                offer(axis, 0.006);
                            }
                        }
                    }
                }
            }
            let Some(normal) = edge_normal(map, p.xy(), w) else {
                continue;
            };
            if let Some(back) = &w.back_side_def {
                let other = &map.sectors[back.facing];
                if p.z <= s.floor_height.max(other.floor_height)
                    || p.z >= s.ceiling_height.min(other.ceiling_height)
                {
                    offer(normal, 0.006);
                }
            } else if !station::open_side(room, *w.start(&map.vertices), *w.end(&map.vertices)) {
                // Three two-centimetre layers of station panelling.
                offer(normal, 0.066);
            }
        }
        for o in &s.obstacles {
            if p.z < o.bottom - EPS || p.z > o.top + EPS {
                continue;
            }
            if (p.z - o.bottom).abs().min((p.z - o.top).abs()) <= EPS
                && inside_loop(p.xy(), &o.edges, &map.vertices)
            {
                offer(Vec3::Z, 0.006);
            }
            for w in &o.edges {
                if let Some(normal) = edge_normal(map, p.xy(), w) {
                    offer(normal, 0.037);
                }
            }
        }
    }
    result
}

pub(super) fn mesh() -> Mesh {
    // One jagged punched hole. Worn steel on the broken upper lip, a
    // warm reflection along the lower edge. Facets share each boundary.
    let chips = [
        (0.90, EDGE),
        (0.69, MOON),
        (1.00, EDGE),
        (0.78, SHADE),
        (0.88, BRONZE),
        (0.73, HONEY),
        (1.00, HONEY),
        (0.81, EDGE),
    ];
    let mut g = Geo::default();
    let ray = |i: usize| Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4).extend(0.);
    for (i, &(radius, ink)) in chips.iter().enumerate() {
        let j = (i + 1) % chips.len();
        let a = ray(i);
        let b = ray(j);
        g.face(&[Vec3::ZERO, a * 0.57, b * 0.57], BLACK);
        g.face(&[a * 0.57, a * radius, b * chips[j].0, b * 0.57], ink);
    }
    g.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::save;

    fn cast(map: &Map, from: Vec3, to: Vec3, expected: Vec3) {
        let p = from.lerp(to, trace::surface(map, from, to).unwrap());
        let mut marks = Marks::default();
        marks.impact(map, from, p, 17);
        let pose = marks.pose(0).unwrap();
        assert!((pose.rotation * Vec3::Z).distance(expected) < EPS);
        assert!((pose.translation - p).normalize().distance(expected) < EPS);
    }

    #[test]
    fn actual_trace_finds_a_slanted_wall_floor_and_cover() {
        let mut map = save::geometry(save::read_map("nightfall").unwrap());
        cast(&map, SPAWN.extend(1.6), SPAWN.extend(-2.), Vec3::Z);
        cast(
            &map,
            Vec3::new(52., 29., 1.),
            Vec3::new(62., 29., 2.),
            Vec3::NEG_X,
        );
        map.vertices[0].y += 4.;
        let a = map.vertices[0];
        let b = map.vertices[1];
        let n = (b - a).normalize().perp().extend(0.);
        let mid = a.midpoint(b).extend(1.);
        cast(&map, mid + n * 2. + Vec3::X, mid - n * 2. - Vec3::X, n);
    }

    #[test]
    fn real_stair_treads_risers_and_sides_have_different_normals() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let m = save::load_map("test", app.world().resource::<AssetServer>()).unwrap();
        cast(
            &m,
            Vec3::new(89., 50., 3.25),
            Vec3::new(95., 50., 3.25),
            Vec3::NEG_X,
        );
        cast(
            &m,
            Vec3::new(92.5, 50., 6.),
            Vec3::new(92.5, 50., 1.),
            Vec3::Z,
        );
        cast(
            &m,
            Vec3::new(95., 38., 2.),
            Vec3::new(95., 43., 2.),
            Vec3::NEG_Y,
        );
    }

    #[test]
    fn skip_the_sky_and_point_blank_contacts() {
        let map = save::geometry(save::read_map("nightfall").unwrap());
        let mut marks = Marks::default();
        marks.impact(&map, SPAWN.extend(1.6), SPAWN.extend(12.), 1);
        marks.impact(&map, Vec3::new(97., 50., 4.), Vec3::new(102., 50., 4.), 2);
        marks.impact(&map, SPAWN.extend(0.1), SPAWN.extend(0.), 3);
        assert!(marks.pose(0).is_none());
    }

    #[test]
    fn repeated_contacts_have_separate_depths_and_the_oldest_expires_first() {
        let m = save::geometry(save::read_map("nightfall").unwrap());
        let mut marks = Marks::default();
        let stamp = |marks: &mut Marks| marks.impact(&m, SPAWN.extend(1.6), SPAWN.extend(0.), 0);
        for _ in 0..CAPACITY {
            stamp(&mut marks);
        }
        let first = marks.pose(0).unwrap();
        assert!(first.translation.z > 0.03);
        assert!(marks.pose(1).unwrap().translation.z > first.translation.z);
        marks.tick();
        marks.impact(&m, SPAWN.extend(2.), SPAWN.extend(0.), 8);
        assert_ne!(marks.pose(0).unwrap().scale, first.scale);
        for _ in 1..360 {
            marks.tick();
        }
        assert!(marks.pose(0).is_some());
        assert!((1..CAPACITY).all(|i| marks.pose(i).is_none()));
        marks.tick();
        assert!(marks.pose(0).is_none());
    }
}
