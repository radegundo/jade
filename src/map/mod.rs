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

/// Start on the correct floor on the very first frame, even in maps
/// whose entrance is below the origin. Normal walking eases down steps.
pub(crate) fn spawn_eye(map: &Map) -> f32 {
    find_player_sector(crate::SPAWN, map)
        .map_or(EYE_OFFSET, |i| map.sectors[i].floor_height + EYE_OFFSET)
}

pub fn update_eye_height(
    player_cache: Res<PlayerCameraCache>,
    map: Res<Map>,
    mut view_info: ResMut<ViewInfo>,
    time: Res<Time>,
    fight: Option<Res<crate::nightfall::Fight>>,
) {
    let pos = player_cache.transform.translation.truncate();
    if let Some((target_eye_height, ceiling, on_flight)) = eye_target(pos, &map) {
        let blend = if on_flight || fight.is_some() {
            1.
        } else {
            (8. * time.delta_secs()).min(1.)
        };
        // Do not interpolate through a raised floor or a lowered ceiling.
        view_info.eye_height =
            (view_info.eye_height + (target_eye_height - view_info.eye_height) * blend).clamp(
                target_eye_height,
                // At high elevations the normal margin can round away.
                (ceiling - 0.2)
                    .min(ceiling.next_down())
                    .max(target_eye_height),
            );
    }
}

// Combat uses the exact ramp position at every tick and every draw. The
// original courses retain their time-based damping when descending a step.
pub(crate) fn combat_eye(pos: Vec2, map: &Map) -> Option<f32> {
    eye_target(pos, map).map(|(height, _, _)| height)
}
fn eye_target(pos: Vec2, map: &Map) -> Option<(f32, f32, bool)> {
    let sector_idx = find_player_sector(pos, map)?;
    let sector = &map.sectors[sector_idx];
    // Blend up a virtual ramp *before* an upward crossing. Otherwise the
    // camera can look underneath the next room for a frame when the
    // near plane has passed the riser but the player has not. Keep the
    // collision position and the actual Relay gate crossing unchanged.
    let mut target_eye_height = sector.floor_height + EYE_OFFSET;
    let mut ceiling = sector.ceiling_height;
    let mut on_flight = false;
    for wall in &sector.walls {
        let Some(to) = crate::collision::passage(map, sector, wall) else {
            continue;
        };
        let peer = &map.sectors[to];
        let a = *wall.start(&map.vertices);
        let edge = *wall.end(&map.vertices) - a;
        let along = (pos - a).dot(edge) / edge.length_squared();
        // Distance to the finite doorway gives a continuous lead-in when
        // strafing along a solid wall past either end of a raised room.
        let distance = pos.distance(a + along.clamp(0., 1.) * edge);
        let rise = peer.floor_height - sector.floor_height;
        if distance < 0.25 {
            ceiling = ceiling.min(peer.ceiling_height);
        }
        if rise > 0.
            && let Some(f) = crate::stairs::Flight::at(map, sector, wall)
        {
            // Guarded stairs have no ramp outside their side rails.
            if !(0.0..=1.0).contains(&along) {
                continue;
            }
            // Follow the line joining the nosings instead of the short
            // virtual ramp. A quarter-step lead gives clearance looking
            // down; do not float over the descent at running speed.
            let run = f.run.length();
            let h = (rise * (1. - distance / run) + 0.2).clamp(0., rise);
            target_eye_height = target_eye_height.max(sector.floor_height + h + EYE_OFFSET);
            on_flight |= distance <= run + 1.;
        } else if rise > 0. {
            let ramp = (3. * rise).clamp(3., 12.);
            let x = (1. - (distance - 0.25) / ramp).clamp(0., 1.);
            // Fade out beside the jamb. A tall step's long approach must
            // not lift the player in front of the adjacent solid wall.
            let side = (along - along.clamp(0., 1.)).abs() * edge.length();
            let fade = (1. - side / 4.).clamp(0., 1.);
            let smooth = x * x * (3. - 2. * x) * fade * fade * (3. - 2. * fade);
            target_eye_height =
                target_eye_height.max(sector.floor_height + rise * smooth + EYE_OFFSET);
        }
    }
    Some((target_eye_height, ceiling, on_flight))
}
