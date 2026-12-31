//! A rocket jump puts the player level with the top of a passage.
//! Recessed steel bays carry the station's split, downward clearance mark.
use super::{geo::*, *};

pub(super) fn detail(g: &mut Geo, map: &Map) {
    for s in &map.sectors {
        for w in &s.walls {
            let Some(to) = collision::passage(map, s, w) else {
                continue;
            };
            let bottom = map.sectors[to].ceiling_height;
            let h = s.ceiling_height - bottom;
            let a = *w.start(&map.vertices);
            let b = *w.end(&map.vertices);
            let width = a.distance(b);
            // Each doorway has two definitions. Only the tall side sees steel.
            if width < 1.6 || h < 0.7 {
                continue;
            }
            let t = (b - a) / width;
            let mut n = t.perp();
            if !crate::map::inside_loop((a + b) * 0.5 + n * 0.02, &s.walls, &map.vertices) {
                n = -n;
            }
            let origin = (a + b) * 0.5;
            let at = |x: f32, z: f32, d: f32| (origin + t * x + n * d).extend(bottom + z);
            let mut face = |x: f32, y: f32, r: f32, slope: f32, thick: f32, d: f32, color: Ink| {
                g.face(
                    &[
                        at(x, y, d),
                        at(r, y + slope, d),
                        at(r, y + slope + thick, d),
                        at(x, y + thick, d),
                    ],
                    color,
                );
            };
            let half = width * 0.5;
            let bays = (width / 2.1).ceil().clamp(2., 16.) as i32;
            let span = width / bays as f32;
            let rows = (h / 1.26).ceil().clamp(1., 8.) as i32;
            let rise = h / rows as f32;
            // Unequal flange edges put the highlight on top and the gap below.
            for j in 0..bays {
                let left = -half + j as f32 * span;
                let right = left + span;
                for i in 0..rows {
                    let z = i as f32 * rise;
                    let mid = if (j + 2 * i) % 4 == 0 { DECK } else { SHADE };
                    face(
                        left + 0.02,
                        z + 0.02,
                        right - 0.02,
                        0.,
                        rise - 0.045,
                        0.010,
                        mid,
                    );
                    face(
                        left + 0.03,
                        z + rise - 0.067,
                        right - 0.03,
                        0.,
                        0.033,
                        0.020,
                        EDGE,
                    );
                    face(left + 0.03, z + 0.04, right - 0.03, 0., 0.066, 0.021, DUSK);
                    // Square rivet heads, two pixels of underside.
                    for x in [left + 0.11, right - 0.16] {
                        face(x, z + 0.135, x + 0.05, 0., 0.063, 0.030, BLACK);
                        face(x, z + 0.155, x + 0.05, 0., 0.043, 0.037, BRONZE);
                    }
                }
            }
            let rail = (h * 0.22).min(0.52);
            face(-half, 0., half, 0., rail, 0.046, WINE);
            face(-half, rail * 0.83, half, 0., rail * 0.17, 0.054, BRONZE);
            let count = (half / 0.64).floor().min(22.) as i32;
            for k in -count..count {
                let x = k as f32 * 0.64;
                let y = if k < 0 { rail * 0.55 } else { rail * 0.1 };
                let d = if k < 0 { -rail * 0.45 } else { rail * 0.45 };
                face(x + 0.04, y, x + 0.46, d, rail * 0.21, 0.062, HONEY);
            }
            // Two painted Vs. The centre seam remains legible at arm's length.
            let r = (h * 0.30).min(1.05).min(half * 0.66);
            for (i, color) in [BONE, BRONZE].into_iter().enumerate() {
                let z = rail + r * (0.28 + i as f32 * 0.48);
                for side in [-1., 1.] {
                    face(
                        side * 0.035,
                        z - 0.035,
                        side * r,
                        0.49 * r,
                        0.28 * r,
                        0.070,
                        BLACK,
                    );
                    face(
                        side * 0.055,
                        z,
                        side * r * 0.96,
                        0.475 * r,
                        0.18 * r,
                        0.078,
                        color,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery_clearance_paint_stays_above_the_opening_and_within_the_wall_skin() {
        let (map, _) = episode::level("nf_gallery", 0.).unwrap();
        let mut g = Geo::default();
        detail(&mut g, &map);
        let bay: Vec<_> = g
            .pos
            .iter()
            .filter(|v| v[0] > 65.5 && v[0] < 66. && (26.0..=38.).contains(&v[1]))
            .collect();
        assert!(
            bay.len() > 100 && g.pos.len() < 18_000,
            "{} {}",
            bay.len(),
            g.pos.len()
        );
        assert!(
            bay.iter()
                .all(|v| v[0] > 65.91 && v[2] >= 5.899 && v[2] <= 11.001)
        );
        let (boiler, _) = episode::level("nightfall", 0.).unwrap();
        let mut blank = Geo::default();
        detail(&mut blank, &boiler);
        assert!(blank.pos.is_empty());
    }
}
