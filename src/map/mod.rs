use crate::{EYE_OFFSET, PlayerCameraCache, ViewInfo, map::relative_map::RelativeMapPlugin};
use bevy::{camera::visibility::RenderLayers, prelude::*};

pub mod relative_map;
pub mod save;

//------------------------------MAP PLUGIN-------------------------
pub struct MapPlugin;
impl Plugin for MapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_gizmo_layers)
            .add_systems(Startup, setup_map)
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

//-----------------------------MAP SETUP--------------------------------

fn setup_map(mut commands: Commands, asset_server: Res<AssetServer>) {
    let map = match save::load_map(save::MAP_NAME, &asset_server) {
        Ok(map) => map,
        Err(reason) => {
            warn!(
                "{}: {reason}; loading embedded sample instead",
                save::map_path(save::MAP_NAME)
            );
            save::fallback(&asset_server)
        }
    };
    commands.insert_resource(map);
}

impl SideDef {
    pub fn new(textures: SideDefTextures, facing: usize) -> Self {
        Self { textures, facing }
    }
}

pub fn inside_loop(point: Vec2, walls: &[LineDef], vertices: &[Vec2]) -> bool {
    let mut inside = false;
    for wall in walls {
        let start = wall.start(vertices);
        let end = wall.end(vertices);
        let (x1, y1) = (start.x, start.y);
        let (x2, y2) = (end.x, end.y);
        let crosses = (y1 > point.y) != (y2 > point.y);
        if crosses {
            let x_intersect = x1 + ((point.y - y1) / (y2 - y1)) * (x2 - x1);
            if point.x < x_intersect {
                inside = !inside;
            }
        }
    }
    inside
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
            (sector.ceiling_height - 0.01).max(target_eye_height),
        );
    }
}
