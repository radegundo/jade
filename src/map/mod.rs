use crate::{EYE_OFFSET, PlayerCameraCache, ViewInfo, map::relative_map::RelativeMapPlugin};
use bevy::{camera::visibility::RenderLayers, math::DVec2, prelude::*};

pub mod relative_map;
pub mod save;

//------------------------------MAP PLUGIN-------------------------
pub struct MapPlugin;
impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_gizmo_layers)
            .init_gizmo_group::<MapGizmos>()
            .add_plugins(RelativeMapPlugin);
    }
}

//------------------------------MAP DATA STRUCTURES-----------------

#[derive(Resource)]
pub struct Map {
    pub vertices: Vec<Vec2>,
    pub sectors: Vec<Sector>,
}

#[derive(Clone)]
pub struct Sector {
    pub walls: Vec<LineDef>,
    pub obstacles: Vec<Obstacle>,
    pub floor_height: f32,
    pub ceiling_height: f32,
    pub floor_texture: Handle<Image>,
    pub ceiling_texture: Handle<Image>,
    pub id: usize,
}

#[derive(Clone)]
pub struct Obstacle {
    pub id: usize,
    pub edges: Vec<LineDef>,
    pub bottom: f32,
    pub top: f32,
    pub side_texture: Handle<Image>,
    pub top_texture: Handle<Image>,
    pub bottom_texture: Handle<Image>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WallId {
    pub sector: usize,
    pub index: usize,
}

impl WallId {
    pub fn new(sector: usize, index: usize) -> Self {
        Self { sector, index }
    }
}

#[derive(Clone)]
pub struct LineDef {
    pub start_idx: usize,
    pub end_idx: usize,
    pub front_side_def: SideDef,
    pub back_side_def: Option<SideDef>,
    pub id: WallId,
}

impl LineDef {
    /// Resolve start position from vertex pool
    pub fn start<'a>(&self, vertices: &'a [Vec2]) -> &'a Vec2 {
        &vertices[self.start_idx]
    }
    /// Resolve end position from vertex pool
    pub fn end<'a>(&self, vertices: &'a [Vec2]) -> &'a Vec2 {
        &vertices[self.end_idx]
    }
}

#[derive(Clone)]
pub struct SideDef {
    pub textures: SideDefTextures,
    pub facing: usize,
}

#[derive(Clone)]
pub struct SideDefTextures {
    pub upper: Option<Handle<Image>>,
    pub middle: Option<Handle<Image>>,
    pub lower: Option<Handle<Image>>,
}

//-----------------------------GIZMO CONFIGS--------------------------------

#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct MapGizmos;

fn setup_gizmo_layers(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<MapGizmos>();
    config.render_layers = RenderLayers::layer(1);
}

impl SideDef {
    pub fn new(textures: SideDefTextures, facing: usize) -> Self {
        Self { textures, facing }
    }
}

// Test the rounded height that the camera can actually occupy.
pub(crate) fn headroom(floor: f32, ceiling: f32) -> bool {
    let eye = floor + EYE_OFFSET;
    floor < eye && eye < ceiling
}

// Half-open containment for both the loader and the player. Promote before
// subtracting: a point between adjacent f32 positions must not round to a wall.
fn crosses_ray(point: DVec2, a: DVec2, b: DVec2) -> bool {
    if (a.y > point.y) == (b.y > point.y) {
        return false;
    }
    let side = (b - a).perp_dot(point - a);
    if b.y > a.y { side > 0. } else { side < 0. }
}

pub(crate) fn inside_loop64(point: DVec2, walls: &[LineDef], vertices: &[Vec2]) -> bool {
    let mut inside = false;
    for wall in walls {
        inside ^= crosses_ray(
            point,
            wall.start(vertices).as_dvec2(),
            wall.end(vertices).as_dvec2(),
        );
    }
    inside
}

pub fn inside_loop(point: Vec2, walls: &[LineDef], vertices: &[Vec2]) -> bool {
    inside_loop64(point.as_dvec2(), walls, vertices)
}

pub fn find_player_sector(player_pos: Vec2, map: &Map) -> Option<usize> {
    for (i, sector) in map.sectors.iter().enumerate() {
        if inside_loop(player_pos, &sector.walls, &map.vertices) {
            return Some(i);
        }
    }
    None
}

pub fn update_eye_height(
    player_cache: Res<PlayerCameraCache>,
    map: Res<Map>,
    mut view_info: ResMut<ViewInfo>,
    time: Res<Time>,
) {
    let pos = player_cache.transform.translation.truncate();
    if let Some(sector_idx) = find_player_sector(pos, &map) {
        let sector = &map.sectors[sector_idx];
        let target_eye_height = sector.floor_height + EYE_OFFSET;
        let speed = 8.0;
        // Do not interpolate through a raised floor or a lowered ceiling.
        view_info.eye_height = (view_info.eye_height
            + (target_eye_height - view_info.eye_height) * (speed * time.delta_secs()).min(1.0))
        .clamp(
            target_eye_height,
            // At high elevations the normal margin can round away.
            (sector.ceiling_height - 0.01)
                .min(sector.ceiling_height.next_down())
                .max(target_eye_height),
        );
    }
}
