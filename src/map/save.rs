//! Load maps saved by the **jade-ed** editor.
//!
//! Maps live in `assets/maps/<name>.json`, produced by `jade-ed`'s `save.rs`.
//! The `Save*` structs below are a byte-for-byte copy of that project's disk
//! model — the JSON is the shared contract, so keep the two files in sync.
//!
//! Explicit selections and headless checks use the same validated disk model.

use bevy::math::Vec2;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::{LineDef, Map, Obstacle, Sector, SideDef, SideDefTextures, WallId};

//------------------------------CONFIG--------------------------------

/// Folder (relative to the crate root) maps are read from.
pub const MAPS_DIR: &str = "assets/maps";

/// Name of the map to load at startup, e.g. `"sample"` → `assets/maps/sample.json`.
/// Invalid or missing maps produce a warning and use the embedded sample.
pub const MAP_NAME: &str = "test";

//------------------------------DISK MODEL---------------------------

/// Current save-format version. Must match `jade-ed`'s `SAVE_VERSION`.
pub const SAVE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveMap {
    /// `#[serde(default)]` lets files saved before versioning load as v0.
    #[serde(default)]
    pub version: u32,
    pub vertices: Vec<Vec2>,
    pub sectors: Vec<SaveSector>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveSector {
    pub walls: Vec<SaveLine>,
    pub obstacles: Vec<SaveObstacle>,
    pub floor_height: f32,
    pub ceiling_height: f32,
    pub floor_texture: String,
    pub ceiling_texture: String,
    pub id: usize,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveLine {
    pub start_idx: usize,
    pub end_idx: usize,
    pub front: SaveSide,
    pub back: Option<SaveSide>, // Some => this line is a portal
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveSide {
    pub upper: Option<String>,
    pub middle: Option<String>,
    pub lower: Option<String>,
    pub facing: usize, // the sector id this side belongs to
}

#[derive(Serialize, Deserialize, Clone)]
pub struct SaveObstacle {
    pub id: usize,
    pub edges: Vec<SaveLine>,
    pub bottom: f32,
    pub top: f32,
    pub side_texture: String,
    pub top_texture: String,
    pub bottom_texture: String,
}

//------------------------------LOADING------------------------------

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

pub fn read_map(name: &str) -> Result<SaveMap, String> {
    if !valid_name(name) {
        return Err("expected a map name using only A-Z, a-z, 0-9, _ or -".into());
    }
    let path = format!("{MAPS_DIR}/{name}.json");
    let json = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    parse_map(&json).map_err(|e| format!("{path}: {e}"))
}

// World-space surfaces repeat; use the same sampler as the editor preview.
fn load_repeat(server: &AssetServer, path: &str) -> Handle<Image> {
    use bevy::image::{
        ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
    };
    server
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path.to_owned())
}

/// Disk model → renderer `Map` (path strings become handles). The server
/// deduplicates by path, so shared textures stay shared, including in the embedded sample.
pub(crate) fn from_save(save: SaveMap, server: &AssetServer) -> Map {
    assemble(save, &|path| load_repeat(server, path))
}

/// Nightfall builds its own ink atlas and lights. Keep every edge, portal
/// and material slot, but skip loading sector images that will never draw.
pub(crate) fn geometry(save: SaveMap) -> Map {
    assemble(save, &|_| Handle::default())
}

fn assemble(save: SaveMap, image: &impl Fn(&str) -> Handle<Image>) -> Map {
    let vertices = save.vertices;
    let sectors = save
        .sectors
        .into_iter()
        .map(|s| Sector {
            walls: s
                .walls
                .into_iter()
                .enumerate()
                .map(|(i, w)| line_from_save(w, WallId::new(s.id, i), image))
                .collect(),
            obstacles: s
                .obstacles
                .into_iter()
                .map(|o| obstacle_from_save(o, s.id, image))
                .collect(),
            floor_height: s.floor_height,
            ceiling_height: s.ceiling_height,
            floor_texture: image(&s.floor_texture),
            ceiling_texture: image(&s.ceiling_texture),
            id: s.id,
        })
        .collect();

    Map { vertices, sectors }
}

fn line_from_save(w: SaveLine, id: WallId, image: &impl Fn(&str) -> Handle<Image>) -> LineDef {
    let side = |s: SaveSide| {
        SideDef::new(
            SideDefTextures {
                upper: s.upper.map(|t| image(&t)),
                middle: s.middle.map(|t| image(&t)),
                lower: s.lower.map(|t| image(&t)),
            },
            s.facing,
        )
    };

    LineDef {
        start_idx: w.start_idx,
        end_idx: w.end_idx,
        front_side_def: side(w.front),
        back_side_def: w.back.map(side),
        id,
    }
}

fn obstacle_from_save(
    o: SaveObstacle,
    sector_id: usize,
    image: &impl Fn(&str) -> Handle<Image>,
) -> Obstacle {
    let edges = o
        .edges
        .into_iter()
        .enumerate()
        .map(|(i, w)| line_from_save(w, WallId::new(sector_id, i), image))
        .collect();

    Obstacle {
        id: o.id,
        edges,
        bottom: o.bottom,
        top: o.top,
        side_texture: image(&o.side_texture),
        top_texture: image(&o.top_texture),
        bottom_texture: image(&o.bottom_texture),
    }
}

#[cfg(test)]
pub fn load_map(name: &str, server: &AssetServer) -> Result<Map, String> {
    Ok(from_save(read_map(name)?, server))
}

pub fn fallback() -> SaveMap {
    parse_map(include_str!("../../assets/maps/sample.json")).expect("embedded sample must be valid")
}

fn parse_map(json: &str) -> Result<SaveMap, String> {
    let save: SaveMap = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if save.version > SAVE_VERSION {
        return Err(format!("unsupported map version {}", save.version));
    }
    if save.vertices.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite vertex".into());
    }
    let texture = |name: &str| -> Result<(), String> {
        if name.contains([':', '#', '\\', '\0'])
            || name.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Err("expected a relative texture path under assets/".into());
        }
        Ok(())
    };
    let mut spawn_ok = false;
    for (index, sector) in save.sectors.iter().enumerate() {
        if !sector.floor_height.is_finite()
            || !sector.ceiling_height.is_finite()
            || sector.id != index
            || !super::headroom(sector.floor_height, sector.ceiling_height)
        {
            return Err(format!("sector {index}: invalid id or headroom"));
        }
        texture(&sector.floor_texture)?;
        texture(&sector.ceiling_texture)?;
        for wall in &sector.walls {
            if let Some(back) = &wall.back
                && !save.sectors.get(back.facing).is_some_and(|other| {
                    other.walls.iter().any(|w| {
                        w.start_idx == wall.end_idx
                            && w.end_idx == wall.start_idx
                            && w.back.as_ref().is_some_and(|s| s.facing == index)
                    })
                })
            {
                return Err(format!("sector {index}: missing return portal"));
            }
        }
        let check_loop = |lines: &[SaveLine]| -> Result<bool, String> {
            if lines.len() < 3 {
                return Err(format!("sector {index}: incomplete polygon"));
            }
            let mut inside = false;
            let point = crate::SPAWN;
            for (i, line) in lines.iter().enumerate() {
                for side in std::iter::once(&line.front).chain(line.back.as_ref()) {
                    for path in [&side.upper, &side.middle, &side.lower]
                        .into_iter()
                        .flatten()
                    {
                        texture(path)?;
                    }
                }
                let error = || format!("sector {index}, edge {i}: invalid vertex, loop or portal");
                let a = save.vertices.get(line.start_idx).ok_or_else(error)?;
                let b = save.vertices.get(line.end_idx).ok_or_else(error)?;
                if a == b
                    || line.end_idx != lines[(i + 1) % lines.len()].start_idx
                    || line.back.as_ref().is_some_and(|side| {
                        side.facing >= save.sectors.len() || side.facing == index
                    })
                {
                    return Err(error());
                }
                inside ^= super::crosses_ray(point.as_dvec2(), a.as_dvec2(), b.as_dvec2());
            }
            Ok(inside)
        };
        let contains_spawn = check_loop(&sector.walls)?;
        // Check every incident sector, not just the half-open owner. At t=0
        // collision permits departure; only a passable seam is unambiguous.
        for wall in &sector.walls {
            let a = save.vertices[wall.start_idx].as_dvec2();
            let b = save.vertices[wall.end_idx].as_dvec2();
            let p = crate::SPAWN.as_dvec2();
            if (b - a).perp_dot(p - a) == 0.
                && (p - a).dot(p - b) <= 0.
                && !wall.back.as_ref().is_some_and(|back| {
                    let other = &save.sectors[back.facing];
                    super::headroom(
                        sector.floor_height.max(other.floor_height),
                        sector.ceiling_height.min(other.ceiling_height),
                    )
                })
            {
                return Err(format!("sector {index}: spawn on blocking wall"));
            }
        }
        let mut ids = std::collections::HashSet::new();
        for obstacle in &sector.obstacles {
            texture(&obstacle.side_texture)?;
            texture(&obstacle.top_texture)?;
            texture(&obstacle.bottom_texture)?;
            if !obstacle.top.is_finite()
                || !obstacle.bottom.is_finite()
                || obstacle.id == usize::MAX
                || obstacle.edges.iter().any(|w| w.back.is_some())
                || !ids.insert(obstacle.id)
                || obstacle.top <= obstacle.bottom
            {
                return Err(format!("sector {index}: invalid obstacle"));
            }
            if check_loop(&obstacle.edges)?
                && contains_spawn
                && obstacle.bottom < sector.floor_height + crate::EYE_OFFSET
                && obstacle.top > sector.floor_height
            {
                return Err(format!("sector {index}: spawn inside obstacle"));
            }
        }
        spawn_ok |= contains_spawn;
    }
    if !spawn_ok {
        return Err("spawn outside level".into());
    }
    Ok(save)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_preserves_the_floor_plan_without_requesting_course_art() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>();
        for name in [
            "nightfall",
            "nf_gallery",
            "nf_platform",
            "nf_siding",
            "test",
        ] {
            let save = read_map(name).unwrap();
            let plain = geometry(save.clone());
            let textured = from_save(save, server);
            assert_eq!(plain.vertices, textured.vertices);
            assert_eq!(plain.sectors.len(), textured.sectors.len());
            for (p, t) in plain.sectors.iter().zip(&textured.sectors) {
                assert_eq!(p.floor_texture, Handle::default());
                assert_eq!(p.ceiling_texture, Handle::default());
                assert!(t.floor_texture.path().is_some() && t.ceiling_texture.path().is_some());
                assert_eq!(p.id, t.id);
                assert_eq!(
                    (p.floor_height, p.ceiling_height),
                    (t.floor_height, t.ceiling_height)
                );
                assert_eq!(p.walls.len(), t.walls.len());
                for (u, v) in p.walls.iter().zip(&t.walls) {
                    assert_eq!((u.start_idx, u.end_idx), (v.start_idx, v.end_idx));
                    assert_eq!(
                        u.back_side_def.as_ref().map(|s| s.facing),
                        v.back_side_def.as_ref().map(|s| s.facing)
                    );
                    let a = &u.front_side_def.textures;
                    let b = &v.front_side_def.textures;
                    for (left, right) in [
                        (&a.lower, &b.lower),
                        (&a.middle, &b.middle),
                        (&a.upper, &b.upper),
                    ] {
                        assert_eq!(left.is_some(), right.is_some());
                        if let Some(texture) = left {
                            assert_eq!(*texture, Handle::default());
                            assert!(right.as_ref().unwrap().path().is_some());
                        }
                    }
                }
                assert_eq!(p.obstacles.len(), t.obstacles.len());
                for (u, v) in p.obstacles.iter().zip(&t.obstacles) {
                    assert_eq!((u.bottom, u.top), (v.bottom, v.top));
                    assert_eq!(u.side_texture, Handle::default());
                    assert!(v.side_texture.path().is_some());
                }
            }
        }
    }

    #[test]
    fn test_grounds_distinguishes_the_raised_landing_and_overhead_platform() {
        let level = read_map("test").unwrap();
        let [hall, landing] = level.sectors.as_slice() else {
            panic!("two-room practice track")
        };
        assert_eq!(landing.floor_height - hall.floor_height, 7.);
        assert_ne!(
            hall.floor_texture, landing.floor_texture,
            "mark the landing even when the step is hidden"
        );
        let (low, high) = (&hall.obstacles[0], &hall.obstacles[1]);
        assert!(low.bottom <= hall.floor_height && low.top > crate::EYE_OFFSET);
        assert!(high.bottom > crate::EYE_OFFSET && high.top < hall.ceiling_height);
        assert_ne!(
            low.side_texture, high.side_texture,
            "blocked box and walk-under platform need different finishes"
        );
        assert!(
            hall.obstacles
                .iter()
                .skip(2)
                .all(|o| o.bottom > crate::EYE_OFFSET),
            "keep the practice floor clear"
        );
    }

    #[test]
    fn embedded_sample_marks_the_balcony_and_both_sides_of_the_drop() {
        let map = fallback();
        let [lobby, balcony, auditorium] = map.sectors.as_slice() else {
            panic!("three rooms")
        };
        let mut finishes = std::collections::HashSet::new();
        for (s, height, exits) in [
            (lobby, 0., &[1][..]),
            (balcony, 10., &[2, 0][..]),
            (auditorium, 0., &[1][..]),
        ] {
            assert_eq!(s.floor_height, height);
            let dest: Vec<_> = s
                .walls
                .iter()
                .filter_map(|w| w.back.as_ref().map(|b| b.facing))
                .collect();
            assert_eq!(dest, exits);
            finishes.insert(&s.floor_texture);
        }
        assert_eq!(
            finishes.len(),
            3,
            "each view on the two-way drop needs a recognizable landing"
        );
        assert!(lobby.obstacles[1].bottom > crate::EYE_OFFSET);
        assert_ne!(
            lobby.obstacles[0].side_texture,
            lobby.obstacles[1].side_texture
        );
        let disk = read_map("sample").unwrap();
        assert_eq!(
            serde_json::to_value(map).unwrap(),
            serde_json::to_value(disk).unwrap()
        );
    }

    #[test]
    fn play_spawn_requires_an_open_seam_or_room_interior() {
        let mut m = read_map("test").unwrap();
        m.sectors[0].obstacles.clear();
        for v in &mut m.vertices {
            v.x -= 50.;
        }
        let loads = |m: &SaveMap| parse_map(&serde_json::to_string(m).unwrap()).is_ok();
        assert!(loads(&m));
        m.sectors[0].ceiling_height = m.sectors[1].floor_height + crate::EYE_OFFSET;
        assert!(!loads(&m));
        for x in [50_f32.next_down(), 50_f32.next_up()] {
            m.vertices[2].x = x;
            m.vertices[3].x = x;
            assert!(loads(&m));
        }
        m.vertices[2].x = 50.;
        m.vertices[3].x = 50.;
        m.sectors[0].ceiling_height = 20.;
        m.vertices[2].y = 50.; // portal jamb: also touches solid
        assert!(!loads(&m));
        m.vertices[2].y = 40.;
        for v in &mut m.vertices {
            v.x += 100.;
        }
        assert!(!loads(&m)); // solid west wall, even though half-open containment says inside
    }

    #[test]
    fn room_eye_must_be_representable_between_surfaces() {
        let mut m = read_map("test").unwrap();
        for floor in [0., 7., 10., 67_108_864.] {
            let eye = floor + crate::EYE_OFFSET;
            m.sectors[1].floor_height = floor;
            for ceiling in [eye, eye.next_up()] {
                m.sectors[1].ceiling_height = ceiling;
                let loaded = parse_map(&serde_json::to_string(&m).unwrap()).is_ok();
                assert_eq!(loaded, floor < eye && eye < ceiling);
            }
        }
    }

    #[test]
    fn bundled_maps_load_but_invalid_references_are_rejected() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let server = app.world().resource::<AssetServer>();
        for name in ["test", "sample"] {
            assert!(load_map(name, server).is_ok());
        }
        let original: SaveMap =
            serde_json::from_str(include_str!("../../assets/maps/test.json")).unwrap();
        let rejected = |map: SaveMap| parse_map(&serde_json::to_string(&map).unwrap()).is_err();
        let mut map = original.clone();
        map.sectors[0].walls[0].start_idx = map.vertices.len();
        assert!(rejected(map), "wall vertex");
        let mut map = original.clone();
        map.sectors[0].obstacles[0].edges[0].end_idx = map.vertices.len();
        assert!(rejected(map), "obstacle vertex");
        let mut map = original.clone();
        let portal = map.sectors[0]
            .walls
            .iter_mut()
            .find_map(|wall| wall.back.as_mut())
            .unwrap();
        portal.facing = usize::MAX;
        assert!(rejected(map), "portal target");
        let mut map = original.clone();
        map.sectors[0].id = 1;
        assert!(rejected(map), "sector id");
        let mut map = original;
        map.version = SAVE_VERSION + 1;
        assert!(rejected(map), "future version");
    }
}
#[test]
fn reject_degenerate_and_unreachable_maps() {
    let mut map: SaveMap =
        serde_json::from_str(include_str!("../../assets/maps/test.json")).unwrap();
    let mut bad = map.clone();
    bad.sectors[0].walls[0].end_idx = 0;
    assert!(parse_map(&serde_json::to_string(&bad).unwrap()).is_err());
    for vertex in &mut map.vertices {
        vertex.x += 500.;
    }
    assert!(parse_map(&serde_json::to_string(&map).unwrap()).is_err());
}
#[test]
fn reject_one_way_portals_and_unsafe_texture_names() {
    let mut map: SaveMap =
        serde_json::from_str(include_str!("../../assets/maps/test.json")).unwrap();
    let mut bad = map.clone();
    bad.sectors[1].walls[3].back = None;
    assert!(parse_map(&serde_json::to_string(&bad).unwrap()).is_err());
    map.sectors[0].floor_texture = "../private.png".into();
    assert!(parse_map(&serde_json::to_string(&map).unwrap()).is_err());
}

#[test]
fn atrium_all_portals_are_walkable_in_both_directions() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    let map = load_map("atrium", app.world().resource::<AssetServer>()).unwrap();
    let center = |i: usize| Vec2::new(10.0 + 40.0 * (i % 3) as f32, 10.0 + 40.0 * (i / 3) as f32);
    assert_eq!(map.sectors.len(), 9);
    let mut traversed = 0;
    for (i, s) in map.sectors.iter().enumerate() {
        for wall in &s.walls {
            let Some(back) = &wall.back_side_def else {
                continue;
            };
            let start = center(i);
            let end = center(back.facing);
            let step = (end - start) / 8.0;
            let mut pos = start;
            for _ in 0..8 {
                pos = crate::collision::walk(&map, pos, step);
            }
            assert_eq!(pos, end, "sector {i} to {}", back.facing);
            traversed += 1;
        }
    }
    assert_eq!(traversed, 24);
}

#[test]
fn reject_overflowing_map_numbers() {
    let source = include_str!("../../assets/maps/test.json");
    for key in ["ceiling_height", "floor_height", "top", "bottom"] {
        let mut value: serde_json::Value = serde_json::from_str(source).unwrap();
        let sector = &mut value["sectors"][0];
        let obj = if key.ends_with("height") {
            sector
        } else {
            &mut sector["obstacles"][0]
        };
        obj[key] = serde_json::json!(1e100);
        assert!(parse_map(&value.to_string()).is_err(), "accepted {key}");
    }
    let mut value: serde_json::Value = serde_json::from_str(source).unwrap();
    value["vertices"][0][0] = serde_json::json!(1e100);
    assert!(parse_map(&value.to_string()).is_err());
}

#[test]
fn gallery_routes_reach_every_room_in_both_directions() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>();
    for (name, n) in [("foundry", 8), ("tidal", 10)] {
        let map = load_map(name, app.world().resource::<AssetServer>()).unwrap();
        assert_eq!(map.sectors.len(), n);
        let centers: Vec<_> = map
            .sectors
            .iter()
            .map(|s| {
                let mut low = Vec2::splat(f32::INFINITY);
                let mut high = -low;
                for wall in &s.walls {
                    let p = map.vertices[wall.start_idx];
                    low = low.min(p);
                    high = high.max(p);
                }
                (low + high) * 0.5
            })
            .collect();
        assert_eq!(centers[0], crate::SPAWN);
        let mut seen = std::collections::HashSet::new();
        let mut queue = vec![0];
        while let Some(i) = queue.pop() {
            if !seen.insert(i) {
                continue;
            }
            for wall in &map.sectors[i].walls {
                if let Some(back) = &wall.back_side_def {
                    let j = back.facing;
                    let mut pos = centers[i];
                    for _ in 0..8 {
                        pos = crate::collision::walk(&map, pos, (centers[j] - centers[i]) / 8.);
                    }
                    assert_eq!(pos, centers[j], "{name}: {i} to {j}");
                    queue.push(j);
                }
            }
        }
        assert_eq!(seen.len(), n);
    }
}
