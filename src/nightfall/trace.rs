//! Sights, projectiles and tracer endpoints use the same finite 3D segment.
//! A portal's aperture and an obstacle's caps matter as much as its footprint.
use super::*;
use crate::map::{find_player_sector, inside_loop};

// Clip a finite segment to three pairs of parallel planes. A start inside
// the volume is an immediate contact; a parallel ray must stay in the slab.
fn box_contact(p: Vec3, delta: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let (mut near, mut far) = (0.0_f32, 1.0_f32);
    for axis in 0..3 {
        if delta[axis] == 0. {
            if p[axis] < lo[axis] || p[axis] > hi[axis] {
                return None;
            }
        } else {
            let a = (lo[axis] - p[axis]) / delta[axis];
            let b = (hi[axis] - p[axis]) / delta[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
    }
    (near <= far).then_some(near)
}

pub(super) fn surface(map: &Map, p: Vec3, q: Vec3) -> Option<f32> {
    // A trace may start inside solid matter after a near-wall shot or a
    // floor change. Its first obstruction is the origin, not the exit face.
    let Some(id) = find_player_sector(p.xy(), map) else {
        return Some(0.);
    };
    let room = &map.sectors[id];
    if p.z < room.floor_height
        || p.z > room.ceiling_height
        || room.obstacles.iter().any(|o| {
            (o.bottom..=o.top).contains(&p.z) && inside_loop(p.xy(), &o.edges, &map.vertices)
        })
    {
        return Some(0.);
    }
    let delta = q - p;
    let mut first = 2.0_f32;
    let mut cap = |z: f32, edges: &[crate::map::LineDef]| {
        if delta.z != 0. {
            let t = (z - p.z) / delta.z;
            if (0.0..=1.0).contains(&t) && inside_loop((p + delta * t).xy(), edges, &map.vertices) {
                first = first.min(t)
            }
        }
    };
    for s in &map.sectors {
        cap(s.floor_height, &s.walls);
        cap(s.ceiling_height, &s.walls);
        for o in &s.obstacles {
            cap(o.bottom, &o.edges);
            cap(o.top, &o.edges);
        }
    }
    for s in &map.sectors {
        for w in &s.walls {
            if let Some(flight) = crate::stairs::Flight::from_below(map, s, w) {
                for (lo, hi) in flight.solid_steps() {
                    if let Some(t) = box_contact(p, delta, lo, hi) {
                        first = first.min(t);
                    }
                }
            }
            if let Some(t) = ray::edge_hit(p.xy(), delta.xy(), w, map) {
                let h = p.z + delta.z * t;
                if let Some(back) = &w.back_side_def {
                    let o = &map.sectors[back.facing];
                    if h > s.floor_height.max(o.floor_height)
                        && h < s.ceiling_height.min(o.ceiling_height)
                    {
                        continue;
                    }
                }
                first = first.min(t);
            }
        }
        for o in &s.obstacles {
            for e in &o.edges {
                if let Some(t) = ray::edge_hit(p.xy(), delta.xy(), e, map)
                    && (o.bottom..=o.top).contains(&(p.z + delta.z * t))
                {
                    first = first.min(t)
                }
            }
        }
    }
    (first <= 1.).then_some(first)
}
// A hit sphere can extend past a thin wall even while its owner is on the
// protected side. Check that the contact shares open space with its owner.
pub(super) fn body_exposed(map: &Map, contact: Vec3, center: Vec3) -> bool {
    surface(map, contact, center).is_none()
}
pub(super) fn ground(map: &Map, p: Vec2) -> f32 {
    find_player_sector(p, map)
        .map(|k| map.sectors[k].floor_height)
        .unwrap_or(0.)
}
pub(super) fn sphere(start: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let delta = center - start;
    let along = delta.dot(dir);
    // Measure the perpendicular offset directly so long grazing rays retain precision.
    let off = (delta - dir * along).length_squared();
    if off > radius * radius {
        return None;
    }
    let chord = (radius * radius - off).sqrt();
    (along + chord >= 0.).then_some((along - chord).max(0.))
}
#[cfg(test)]
mod tests {
    use super::*;
    fn trial() -> Map {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        crate::map::save::load_map("nightfall", app.world().resource::<AssetServer>()).unwrap()
    }
    #[test]
    fn low_cover_stops_low_shots_but_not_high_shots() {
        let mut m = trial();
        let a = Vec2::new(52., 29.);
        let b = Vec2::new(63., 29.);
        assert!(surface(&m, a.extend(1.), b.extend(1.)).is_some());
        m.sectors[0].obstacles[0].top = 0.8;
        assert!(surface(&m, a.extend(1.), b.extend(1.)).is_none());
        assert!((surface(&m, a.extend(1.), b.extend(0.)).unwrap() - 4. / 11.).abs() < 1e-5);
        assert!(
            (surface(&m, Vec3::new(58., 29., 2.), Vec3::new(58., 29., 0.)).unwrap() - 0.6).abs()
                < 1e-5
        );
    }
    #[test]
    fn floor_and_ceiling_are_finite() {
        let m = trial();
        assert!((surface(&m, SPAWN.extend(1.6), SPAWN.extend(-1.6)).unwrap() - 0.5).abs() < 1e-5);
        assert!(surface(&m, SPAWN.extend(2.), SPAWN.extend(13.)).is_some());
        assert!(surface(&m, SPAWN.extend(1.), SPAWN.extend(5.)).is_none());
    }
    #[test]
    fn nearer_contact_beats_the_wall() {
        let m = trial();
        let a = Vec3::new(52., 29., 1.6);
        let end = a + Vec3::X * 21.;
        let wall = surface(&m, a, end).unwrap() * 21.;
        let d = |x| sphere(a, Vec3::X, a + Vec3::X * x, 1.).unwrap();
        assert!(d(3.) < wall && d(9.) > wall);
        assert_eq!(d(0.5), 0.);
    }
}
