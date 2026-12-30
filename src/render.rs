#[cfg(test)]
mod tests;

use crate::map::*;
use crate::ray::*;
use crate::*;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::{HashMap, HashSet};

//------------------PLUGIN---------------------------------------

pub struct RenderPlugin;
impl Plugin for RenderPlugin {
    fn build(&self, app: &mut App) {
        use bevy::render::{Render, RenderApp, RenderSystems};
        app.sub_app_mut(RenderApp).add_systems(
            Render,
            clear_during_warmup
                .after(RenderSystems::PrepareViews)
                .before(RenderSystems::Render),
        );
        app.add_systems(Update, render.after(map::update_eye_height))
            .add_systems(
                Update,
                (
                    clear_geometry,
                    spawn_obstacle_entities,
                    spawn_viss_entities,
                    spawn_wall_entities,
                )
                    .chain()
                    .after(map::update_eye_height)
                    .before(render)
                    .run_if(resource_changed::<Map>),
            )
            .insert_resource(VissEntities::default())
            .insert_resource(ObstacleEntities::default())
            .insert_resource(WallEntities::default())
            .insert_resource(MaterialCache::default());
    }
}

// First frame and successful level changes only. Flush commands before culling.
fn clear_geometry(
    mut commands: Commands,
    mut obstacles: ResMut<ObstacleEntities>,
    mut walls: ResMut<WallEntities>,
    mut planes: ResMut<VissEntities>,
    mut materials: ResMut<MaterialCache>,
) {
    // Opposite sides of a portal share a single frame entity.
    let old: HashSet<Entity> = obstacles
        .edges
        .drain()
        .map(|(_, e)| e)
        .chain(walls.by_key.drain().map(|(_, e)| e))
        .chain(planes.by_key.drain().map(|(_, e)| e))
        .collect();
    for entity in old {
        commands.entity(entity).despawn();
    }
    materials.by_texture.clear();
}

//------------------OBSTACLE STARTUP SPAWNING--------------------

/// Identifies one renderable surface of an obstacle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ObstacleSurface {
    /// One of the vertical side edges, identified by index in obstacle.edges
    Side(usize),
    /// The horizontal top cap
    Top,
    /// The horizontal bottom cap
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ObstacleEdgeKey {
    pub(crate) sector_id: usize,
    pub(crate) obstacle_id: usize,
    pub(crate) surface: ObstacleSurface,
}

// Resource that holds the pre-spawned entity for every obstacle edge.
// Built once per level.
#[derive(Resource, Default)]
pub(crate) struct ObstacleEntities {
    pub(crate) edges: HashMap<ObstacleEdgeKey, Entity>,
}

// Runs once per level.
// For every obstacle edge in the map, builds the full mesh and spawns
// a Hidden entity. Each entity is stored by ObstacleEdgeKey.
// The render system only toggles Visibility — no mesh work at runtime.
fn spawn_obstacle_entities(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<Map>,
    mut obstacle_entities: ResMut<ObstacleEntities>,
) {
    for sector in &map.sectors {
        let light = crate::lighting::LightField::new(sector, &map.vertices, false);
        for obstacle in &sector.obstacles {
            // The outside of a prop faces the opposite way to the inside of a room.
            let outside_left = surface::clockwise(&obstacle.edges, &map.vertices);
            for (edge_index, edge) in obstacle.edges.iter().enumerate() {
                let mesh = build_obstacle_edge_mesh(
                    &surface::facing(edge, outside_left),
                    obstacle.bottom,
                    obstacle.top,
                    &map.vertices,
                );
                let material = StandardMaterial {
                    base_color_texture: Some(obstacle.side_texture.clone()),
                    unlit: true,
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                };
                let entity = commands
                    .spawn((
                        Visibility::Hidden,
                        Mesh3d(meshes.add(light.bake(mesh, Some(&obstacle.side_texture)))),
                        MeshMaterial3d(materials.add(material)),
                        Transform::default(),
                    ))
                    .id();

                obstacle_entities.edges.insert(
                    ObstacleEdgeKey {
                        sector_id: sector.id,
                        obstacle_id: obstacle.id,
                        surface: ObstacleSurface::Side(edge_index),
                    },
                    entity,
                );
            }

            // A cap flush with its room plane is not an exposed surface.
            for (surface, height, image, exposed) in [
                (
                    ObstacleSurface::Top,
                    obstacle.top,
                    &obstacle.top_texture,
                    obstacle.top < sector.ceiling_height,
                ),
                (
                    ObstacleSurface::Bottom,
                    obstacle.bottom,
                    &obstacle.bottom_texture,
                    obstacle.bottom > sector.floor_height,
                ),
            ] {
                if !exposed {
                    continue;
                }
                let mesh = build_obstacle_cap_mesh(
                    &obstacle.edges,
                    height,
                    surface == ObstacleSurface::Top,
                    &map.vertices,
                );
                let material = StandardMaterial {
                    base_color_texture: Some(image.clone()),
                    unlit: true,
                    cull_mode: None,
                    double_sided: true,
                    ..default()
                };
                let entity = commands
                    .spawn((
                        Visibility::Hidden,
                        Mesh3d(meshes.add(light.bake(mesh, Some(image)))),
                        MeshMaterial3d(materials.add(material)),
                        Transform::default(),
                    ))
                    .id();
                obstacle_entities.edges.insert(
                    ObstacleEdgeKey {
                        sector_id: sector.id,
                        obstacle_id: obstacle.id,
                        surface,
                    },
                    entity,
                );
            }
        }
    }
}

//------------------WALL STARTUP SPAWNING--------------------

/// One renderable surface of a wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum WallSurface {
    /// A solid wall, spanning its sector's full floor..ceiling.
    Solid,
    /// The upper step frame of a portal (gap between two ceiling heights).
    Upper,
    /// The lower step frame of a portal (gap between two floor heights).
    Lower,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WallKey {
    pub(crate) sector_id: usize,
    pub(crate) wall_index: usize,
    pub(crate) surface: WallSurface,
}

// Resource that holds the pre-spawned entity for every wall.
// Built once per level.
#[derive(Resource, Default)]
pub(crate) struct WallEntities {
    pub(crate) by_key: HashMap<WallKey, Entity>,
}

// Runs once per level. For every wall in the map, builds the full mesh and
// spawns a Hidden entity. The render system only toggles Visibility.
fn spawn_wall_entities(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<Map>,
    mut wall_entities: ResMut<WallEntities>,
    mut material_cache: ResMut<MaterialCache>,
) {
    // Each portal appears in both sectors' wall lists (same vertices, opposite
    // direction). Dedupe by the unordered vertex pair so the step frame is
    // only spawned once.
    let mut spawned_portals: HashSet<(usize, usize)> = HashSet::new();
    let jambs = crate::lighting::Jambs::new(&map);

    for sector in &map.sectors {
        let light = crate::lighting::LightField::new(sector, &map.vertices, false);
        let inside_left = !surface::clockwise(&sector.walls, &map.vertices);
        for (wall_index, wall) in sector.walls.iter().enumerate() {
            let key = |surface| WallKey {
                sector_id: sector.id,
                wall_index,
                surface,
            };

            let (lo, hi) = (
                wall.start_idx.min(wall.end_idx),
                wall.start_idx.max(wall.end_idx),
            );

            match &wall.back_side_def {
                None => {
                    let partition = surface::partition(&map, sector, wall);
                    let edge = surface::facing(wall, inside_left);
                    let mesh = build_obstacle_edge_mesh(
                        &edge,
                        sector.floor_height,
                        sector.ceiling_height,
                        &map.vertices,
                    );
                    let mat = material_cache.material(
                        &mut materials,
                        wall.front_side_def.textures.middle.clone(),
                        partition,
                    );
                    let entity = commands
                        .spawn((
                            Visibility::Hidden,
                            Mesh3d(meshes.add(light.bake_wall(
                                mesh,
                                wall.front_side_def.textures.middle.as_ref(),
                                &jambs,
                            ))),
                            MeshMaterial3d(mat),
                            Transform::default(),
                        ))
                        .id();
                    wall_entities.by_key.insert(key(WallSurface::Solid), entity);
                }
                Some(back) => {
                    if !spawned_portals.insert((lo, hi)) {
                        continue;
                    }
                    let back_sector = &map.sectors[back.facing];
                    let back_sector_id = back.facing;

                    // Find the matching wall index in the back sector so the step
                    // frame can be keyed under both sectors — it's visible from
                    // either side of the portal.
                    let back_wall_index = back_sector.walls.iter().position(|w| {
                        let (blo, bhi) = (w.start_idx.min(w.end_idx), w.start_idx.max(w.end_idx));
                        (blo, bhi) == (lo, hi)
                    });

                    let mut register = |surface: WallSurface, entity: Entity| {
                        wall_entities.by_key.insert(
                            WallKey {
                                sector_id: sector.id,
                                wall_index,
                                surface,
                            },
                            entity,
                        );
                        if let Some(bwi) = back_wall_index {
                            wall_entities.by_key.insert(
                                WallKey {
                                    sector_id: back_sector_id,
                                    wall_index: bwi,
                                    surface,
                                },
                                entity,
                            );
                        }
                    };

                    // Upper step frame spans between the two ceiling heights.
                    if (sector.ceiling_height - back_sector.ceiling_height).abs() > 0.001 {
                        let bottom = sector.ceiling_height.min(back_sector.ceiling_height);
                        let top = sector.ceiling_height.max(back_sector.ceiling_height);
                        let edge = surface::facing(
                            wall,
                            inside_left == (sector.ceiling_height > back_sector.ceiling_height),
                        );
                        let mesh = build_obstacle_edge_mesh(&edge, bottom, top, &map.vertices);
                        let mat = material_cache.get_or_create(
                            &mut materials,
                            wall.front_side_def.textures.upper.clone(),
                        );
                        let entity = commands
                            .spawn((
                                Visibility::Hidden,
                                Mesh3d(meshes.add(light.bake_wall(
                                    mesh,
                                    wall.front_side_def.textures.upper.as_ref(),
                                    &jambs,
                                ))),
                                MeshMaterial3d(mat),
                                Transform::default(),
                            ))
                            .id();
                        register(WallSurface::Upper, entity);
                    }

                    // Lower step frame spans between the two floor heights.
                    if (sector.floor_height - back_sector.floor_height).abs() > 0.001 {
                        let bottom = sector.floor_height.min(back_sector.floor_height);
                        let top = sector.floor_height.max(back_sector.floor_height);
                        let edge = surface::facing(
                            wall,
                            inside_left == (sector.floor_height < back_sector.floor_height),
                        );
                        let mesh =
                            if let Some(flight) = crate::stairs::Flight::at(&map, sector, wall) {
                                flight.mesh(false)
                            } else {
                                build_obstacle_edge_mesh(&edge, bottom, top, &map.vertices)
                            };
                        let mat = material_cache.get_or_create(
                            &mut materials,
                            wall.front_side_def.textures.lower.clone(),
                        );
                        let entity = commands
                            .spawn((
                                Visibility::Hidden,
                                Mesh3d(meshes.add(light.bake_wall(
                                    mesh,
                                    wall.front_side_def.textures.lower.as_ref(),
                                    &jambs,
                                ))),
                                MeshMaterial3d(mat),
                                Transform::default(),
                            ))
                            .id();
                        register(WallSurface::Lower, entity);
                    }
                }
            }
        }
    }
}

//------------------VISS STARTUP SPAWNING--------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum VissSurface {
    Floor,
    Ceiling,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct VissKey {
    pub(crate) sector_id: usize,
    pub(crate) surface: VissSurface,
}

// Resource that holds the pre-spawned floor/ceiling entity for every sector.
// Built once per level.
#[derive(Resource, Default)]
pub(crate) struct VissEntities {
    pub(crate) by_key: HashMap<VissKey, Entity>,
}

// Runs once per level. Floor/ceiling geometry is static, so meshes and
// materials are built once. The render system only toggles Visibility.
fn spawn_viss_entities(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    map: Res<Map>,
    mut viss_entities: ResMut<VissEntities>,
    mut material_cache: ResMut<MaterialCache>,
) {
    for sector in &map.sectors {
        let light = crate::lighting::LightField::new(sector, &map.vertices, false);
        let floor_mesh = build_viss_mesh(sector, sector.floor_height, true, &map.vertices);
        let floor_mat =
            material_cache.get_or_create(&mut materials, Some(sector.floor_texture.clone()));
        let floor_entity = commands
            .spawn((
                Visibility::Hidden,
                Mesh3d(meshes.add(light.bake(floor_mesh, Some(&sector.floor_texture)))),
                MeshMaterial3d(floor_mat),
                Transform::default(),
            ))
            .id();
        viss_entities.by_key.insert(
            VissKey {
                sector_id: sector.id,
                surface: VissSurface::Floor,
            },
            floor_entity,
        );

        let ceil_mesh = build_viss_mesh(sector, sector.ceiling_height, false, &map.vertices);
        let ceil_mat =
            material_cache.get_or_create(&mut materials, Some(sector.ceiling_texture.clone()));
        let ceil_entity = commands
            .spawn((
                Visibility::Hidden,
                Mesh3d(meshes.add(light.bake(ceil_mesh, Some(&sector.ceiling_texture)))),
                MeshMaterial3d(ceil_mat),
                Transform::default(),
            ))
            .id();
        viss_entities.by_key.insert(
            VissKey {
                sector_id: sector.id,
                surface: VissSurface::Ceiling,
            },
            ceil_entity,
        );
    }
}

//------------------MAIN RENDER FUNCTIONS------------------------

// Visibility depends on the horizontal view frustum, not interpolated eye height.
// Compare values rather than resource ticks: the camera cache is updated every frame.
#[derive(PartialEq)]
struct FrustumKey {
    position: Vec2,
    rotation: Quat,
    width: f32,
    range: f32,
}

fn render(
    player_cache: Res<PlayerCameraCache>,
    map: Res<Map>,
    view_info: Res<ViewInfo>,
    entities: (Res<VissEntities>, Res<ObstacleEntities>, Res<WallEntities>),
    mut previous: Local<Option<FrustumKey>>,
    mut query: Query<&mut Visibility>,
) {
    let transform = &player_cache.transform;
    let (viss_entities, obstacle_entities, wall_entities) = entities;
    let start = transform.translation.truncate();
    let width = effective_fov(&view_info).to_radians();
    let key = FrustumKey {
        position: start,
        rotation: transform.rotation,
        width,
        range: view_info.max_distance,
    };
    if previous.as_ref() == Some(&key)
        && !map.is_changed()
        && !viss_entities.is_changed()
        && !obstacle_entities.is_changed()
        && !wall_entities.is_changed()
    {
        return;
    }
    *previous = Some(key);
    let mut visible = Visible::default();
    if let Some(sector) = find_player_sector(start, &map) {
        let yaw = transform.rotation.to_euler(EulerRot::XYZ).2;
        let step = width / (RAY_COUNT - 1) as f32;
        // Cull closed blocks by distance once per frame, not once per ray.
        let blocks: Vec<_> = map
            .sectors
            .iter()
            .filter(|s| s.walls.iter().all(|w| w.back_side_def.is_none()))
            .flat_map(|s| &s.walls)
            .filter(|w| {
                let a = *w.start(&map.vertices);
                let b = *w.end(&map.vertices);
                start.distance_squared(start.clamp(a.min(b), a.max(b)))
                    <= view_info.max_distance.powi(2)
            })
            .collect();
        let mut visits = vec![0; map.sectors.len()];
        for index in 0..RAY_COUNT {
            let delta =
                Vec2::from_angle(yaw - width * 0.5 + index as f32 * step) * view_info.max_distance;
            let mut ray = Trace {
                start,
                delta,
                map: &map,
                blocks: &blocks,
                visits: &mut visits,
                stamp: index + 1,
            };
            ray.cast(sector, &mut visible);
        }
    }
    let Visible {
        obstacles: visible_obstacles,
        floors: visited_sectors,
        walls: wall_visible_sectors,
    } = visible;

    // Toggle floor/ceiling visibility — no mesh work, just Visible/Hidden
    for (key, &entity) in viss_entities.by_key.iter() {
        if let Ok(mut vis) = query.get_mut(entity) {
            *vis = if visited_sectors.contains(&key.sector_id) {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }

    // A shared portal frame belongs to both sectors. Combine before writing.
    let mut walls = HashMap::<Entity, bool>::new();
    for (key, &entity) in &wall_entities.by_key {
        *walls.entry(entity).or_default() |= wall_visible_sectors.contains(&key.sector_id);
    }
    for (entity, visible) in walls {
        if let Ok(mut vis) = query.get_mut(entity) {
            *vis = if visible {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }

    // Toggle obstacle visibility — no mesh work, just Visible/Hidden
    for (key, &entity) in obstacle_entities.edges.iter() {
        if let Ok(mut vis) = query.get_mut(entity) {
            *vis = if visible_obstacles.contains(key) {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

//------------------RAY TABLE-----------------------------

#[derive(Default)]
struct Visible {
    obstacles: HashSet<ObstacleEdgeKey>,
    floors: HashSet<usize>,
    walls: HashSet<usize>,
}

struct Trace<'a> {
    start: Vec2,
    delta: Vec2,
    map: &'a Map,
    blocks: &'a [&'a LineDef],
    visits: &'a mut [usize],
    stamp: usize,
}

impl Trace<'_> {
    // Each crossing advances along the original finite ray; portals never reset range.
    fn cast(&mut self, mut index: usize, visible: &mut Visible) {
        let mut after = -1.0;
        while self.visits[index] != self.stamp {
            let sector = &self.map.sectors[index];
            let hit = |edge: &LineDef| {
                edge_hit(self.start, self.delta, edge, self.map)
                    .filter(|&t| t > after || (after == 0.0 && edge.back_side_def.is_none()))
            };
            let nearest = sector
                .walls
                .iter()
                .chain(
                    self.blocks
                        .iter()
                        .copied()
                        .filter(|edge| edge.id.sector != index),
                )
                .filter_map(|edge| hit(edge).map(|t| (t, edge)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some(forward) = portal_start_sector(self.start, self.delta, self.map, nearest) {
                index = forward;
                after = 0.0;
                continue;
            }
            self.visits[index] = self.stamp;
            // A narrow reveal through a jamb may fit between two rays.
            // Submit complete props once per reached room and let the depth
            // buffer resolve their silhouettes, including the horizontal caps.
            if visible.floors.insert(index) {
                for obstacle in &sector.obstacles {
                    let key = |surface| ObstacleEdgeKey {
                        sector_id: index,
                        obstacle_id: obstacle.id,
                        surface,
                    };
                    for i in 0..obstacle.edges.len() {
                        visible.obstacles.insert(key(ObstacleSurface::Side(i)));
                    }
                    visible.obstacles.insert(key(ObstacleSurface::Top));
                    visible.obstacles.insert(key(ObstacleSurface::Bottom));
                }
            }
            let Some((t, edge)) = nearest else { break };
            visible.walls.insert(edge.id.sector);
            let Some(back) = &edge.back_side_def else {
                break;
            };
            if t >= 1.0 {
                break;
            }
            after = t + f32::EPSILON;
            index = back.facing;
        }
    }
}

//------------------WALL RENDERING---------------------

//------------------RESOURCES-------------------------------

// Caches StandardMaterials by texture handle so surfaces don't allocate
// a fresh material asset every frame. Materials depend only on a texture.
#[derive(Resource, Default)]
pub struct MaterialCache {
    by_texture: HashMap<(Option<Handle<Image>>, bool), Handle<StandardMaterial>>,
}

impl MaterialCache {
    pub fn get_or_create(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        texture: Option<Handle<Image>>,
    ) -> Handle<StandardMaterial> {
        self.material(materials, texture, false)
    }

    fn material(
        &mut self,
        materials: &mut Assets<StandardMaterial>,
        texture: Option<Handle<Image>>,
        one_sided: bool,
    ) -> Handle<StandardMaterial> {
        self.by_texture
            .entry((texture.clone(), one_sided))
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color_texture: texture,
                    unlit: true,
                    cull_mode: one_sided.then_some(bevy::render::render_resource::Face::Back),
                    double_sided: !one_sided,
                    ..default()
                })
            })
            .clone()
    }
}

//------------------MESH BUILDERS------------------------------

// Obstacle mesh is built from the full LineDef geometry (not ray hits).
// Built once at startup and never rebuilt.
// Snap UVs to whole panels at both ends of a wall.
pub fn build_obstacle_edge_mesh(edge: &LineDef, bottom: f32, top: f32, vertices: &[Vec2]) -> Mesh {
    let p0 = *edge.start(vertices);
    let p1 = *edge.end(vertices);

    let positions = vec![
        [p0.x, p0.y, bottom],
        [p1.x, p1.y, bottom],
        [p1.x, p1.y, top],
        [p0.x, p0.y, top],
    ];

    let normal = wall_normal(edge, vertices).extend(0.0);
    let normals = vec![[normal.x, normal.y, normal.z]; 4];
    let uvs = surface::wall_uv(p0, p1, bottom, top).to_vec();

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

// Viss mesh triangulates the sector polygon at a given height.
// facing_up controls normal direction and triangle winding.
pub fn build_viss_mesh(sector: &Sector, height: f32, facing_up: bool, vertices: &[Vec2]) -> Mesh {
    let verts: Vec<Vec2> = sector
        .walls
        .iter()
        .map(|wall| *wall.start(vertices))
        .collect();

    let vertex_count = verts.len();
    if vertex_count < 3 {
        return Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
    }

    let positions: Vec<[f32; 3]> = verts.iter().map(|v| [v.x, v.y, height]).collect();
    let normal = if facing_up {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 0.0, -1.0]
    };
    let normals: Vec<[f32; 3]> = vec![normal; vertex_count];

    let uvs = verts
        .iter()
        .copied()
        .map(surface::plane_uv)
        .collect::<Vec<_>>();
    let indices = surface::triangulate_polygon(&verts, facing_up);

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

/// Builds a horizontal cap mesh (top or bottom face) for an obstacle.
/// Uses the obstacle edge start points to form the polygon outline,
/// then triangulates it exactly like a viss plane.
/// facing_up: true = top cap (normal +Z), false = bottom cap (normal -Z)
pub fn build_obstacle_cap_mesh(
    edges: &[LineDef],
    height: f32,
    facing_up: bool,
    vertices: &[Vec2],
) -> Mesh {
    // Collect polygon vertices from edge start points
    let verts: Vec<Vec2> = edges.iter().map(|e| *e.start(vertices)).collect();

    let vertex_count = verts.len();
    if vertex_count < 3 {
        return Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
    }

    let positions: Vec<[f32; 3]> = verts.iter().map(|v| [v.x, v.y, height]).collect();

    let normal = if facing_up {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 0.0, -1.0]
    };
    let normals: Vec<[f32; 3]> = vec![normal; vertex_count];

    let uvs = verts
        .iter()
        .copied()
        .map(surface::plane_uv)
        .collect::<Vec<_>>();
    let indices = surface::triangulate_polygon(&verts, facing_up);

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

//------------------GEOMETRY HELPERS------------------------------

fn wall_normal(line_def: &LineDef, vertices: &[Vec2]) -> Vec2 {
    let start = *line_def.start(vertices);
    let end = *line_def.end(vertices);
    let dir = (end - start).normalize_or_zero();
    Vec2::new(dir.y, -dir.x)
}

/// A camera can request presentation before its output pipeline is compiled.
/// Clear acquired images until the pipeline queue has settled across both
/// the extraction and render frames. This avoids presenting undefined images.
fn clear_during_warmup(
    windows: Res<bevy::render::view::window::ExtractedWindows>,
    device: Res<bevy::render::renderer::RenderDevice>,
    queue: Res<bevy::render::renderer::RenderQueue>,
    pipelines: Res<bevy::render::render_resource::PipelineCache>,
    mut settled: Local<u8>,
) {
    use bevy::render::render_resource::{
        LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor, StoreOp,
    };
    if *settled >= 2 {
        return;
    }
    let Some(view) = windows
        .primary
        .and_then(|id| windows.get(&id))
        .and_then(|w| w.swap_chain_texture_view.as_ref())
    else {
        return;
    };
    let mut encoder = device.create_command_encoder(&default());
    drop(encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("Jade startup clear"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: Operations {
                load: LoadOp::Clear(default()),
                store: StoreOp::Store,
            },
        })],
        ..default()
    }));
    queue.submit([encoder.finish()]);
    if pipelines.pipelines().next().is_some() && pipelines.waiting_pipelines().next().is_none() {
        *settled += 1;
    } else {
        *settled = 0;
    }
}
