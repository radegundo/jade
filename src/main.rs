use bevy::{
    camera::{Viewport, visibility::RenderLayers},
    prelude::*,
    window::{PresentMode, WindowResolution},
};

use crate::{input::OwnInputPlugin, map::MapPlugin, render::RenderPlugin};

mod cli;
mod collision;
mod course;
mod input;
mod lighting;
mod map;
mod menu;
mod ray;
mod relay;
mod render;
mod stairs;
mod surface;
mod systems;

const WINDOW_WIDTH: usize = 1920;
const WINDOW_HEIGHT: u32 = 1080;

const SPAWN: Vec2 = Vec2::new(50.0, 50.0);
const EYE_OFFSET: f32 = 1.6;

const RAY_COUNT: usize = WINDOW_WIDTH;

#[derive(Resource)]
struct LevelName(String);

fn main() {
    let args = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let (name, save) = match cli::select(&args) {
        Ok(Some(level)) => level,
        Ok(None) => return,
        Err(reason) => {
            eprintln!("jade: {reason}");
            std::process::exit(1);
        }
    };
    let mut app = App::new();
    app.insert_resource(LevelName(name))
        .add_plugins(
            DefaultPlugins
                .set(bevy::render::RenderPlugin {
                    // Prepare the first frame before presenting a swapchain image.
                    synchronous_pipeline_compilation: true,
                    render_creation: bevy::render::settings::WgpuSettings {
                        priority: bevy::render::settings::WgpuSettingsPriority::WebGPU,
                        ..default()
                    }
                    .into(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Jade".into(),
                        resolution: WindowResolution::new(WINDOW_WIDTH as u32, WINDOW_HEIGHT),
                        present_mode: PresentMode::AutoVsync,
                        resizable: false,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(menu::Menu::new(args.is_empty()))
        .add_systems(Startup, (setup, menu::setup))
        .add_systems(Update, menu::paint.after(menu::navigate))
        .add_plugins(surface::install)
        .add_plugins(RenderPlugin)
        .add_plugins(MapPlugin)
        .add_plugins(OwnInputPlugin)
        .insert_resource(PlayerCameraCache::default())
        .insert_resource(FpsState::default())
        .add_systems(
            Update,
            (
                update_player_cache,
                map::update_eye_height,
                sync_camera_to_player,
            )
                .chain()
                .after(input::input),
        )
        .add_systems(Update, update_hud.after(update_player_cache));
    let map = map::save::from_save(save, app.world().resource::<AssetServer>());
    app.insert_resource(ViewInfo {
        eye_height: map::spawn_eye(&map),
        ..default()
    });
    app.insert_resource(map).run();
}

#[derive(Component)]
pub struct Player;

#[derive(Component)]
struct FpsCounterMarker;

#[derive(Resource, Default)]
struct FpsState {
    frame_count: u32,
    elapsed: f32,
    display_value: f32,
}

#[derive(Resource)]
pub struct ViewInfo {
    pub fov: f32,
    pub max_distance: f32,
    pub eye_height: f32,
    pub pitch: f32,
}

impl Default for ViewInfo {
    fn default() -> Self {
        let fov: f32 = 90.0;
        let eye_height = EYE_OFFSET;
        let pitch = 0.0;
        ViewInfo {
            fov,
            max_distance: 300.0,
            eye_height,
            pitch,
        }
    }
}

#[derive(Resource, Default)]
pub struct PlayerCameraCache {
    pub transform: Transform,
}

fn update_player_cache(
    mut player_cache: ResMut<PlayerCameraCache>,
    transform_query: Query<&Transform, With<Player>>,
) {
    let transform = transform_query.single().unwrap();
    player_cache.transform = *transform;
}

fn setup(mut commands: Commands) {
    commands.spawn((Camera3d::default(), lighting::air(), IsDefaultUiCamera));

    let minimap_size = UVec2::new(250, 250);
    let margin = 20;
    // Draw the chart on its own layer. Even against a bright mural, its
    // walls and gate marker remain legible. Hiding the inset hides both.
    commands.spawn((
        Sprite::from_color(
            Color::srgba(0.025, 0.065, 0.105, 0.94),
            minimap_size.as_vec2(),
        ),
        Transform::from_xyz(0., 0., -1.),
        RenderLayers::layer(1),
    ));
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            viewport: Some(Viewport {
                physical_position: UVec2::new(
                    WINDOW_WIDTH as u32 - minimap_size.x - margin,
                    margin,
                ),
                physical_size: minimap_size,
                ..default()
            }),
            ..default()
        },
        RenderLayers::layer(1),
    ));

    commands.spawn((
        Text::new("Jade"),
        BackgroundColor(Color::srgba(0.01, 0.04, 0.05, 0.86)),
        TextFont::from_font_size(18.0),
        TextColor(Color::srgb(0.6, 1.0, 0.85)),
        Node {
            position_type: PositionType::Absolute,
            padding: UiRect::all(Val::Px(12.0)),
            bottom: Val::Px(16.0),
            left: Val::Px(10.0),
            ..default()
        },
        FpsCounterMarker,
    ));

    commands.spawn((Player, Transform::from_translation(SPAWN.extend(0.0))));
}

#[test]
fn minimap_has_its_own_dark_backing_over_bright_wall_art() {
    let mut app = App::new();
    app.add_systems(Startup, setup);
    app.update();
    let world = app.world_mut();
    let (radar, layers) = world
        .query_filtered::<(&Camera, &RenderLayers), With<Camera2d>>()
        .single(world)
        .unwrap();
    let size = radar.viewport.as_ref().unwrap().physical_size.as_vec2();
    let layers = layers.clone();
    let backings = world
        .query::<(&Sprite, &RenderLayers, &Transform)>()
        .iter(world)
        .filter(|(sprite, layer, transform)| {
            let ink = sprite.color.to_srgba();
            layer.intersects(&layers)
                && !layer.intersects(&RenderLayers::default())
                && transform.translation.xy() == Vec2::ZERO
                && transform.translation.z < 0.
                && sprite.custom_size.is_some_and(|s| s.cmpge(size).all())
                && ink.alpha >= 0.85
                && ink.red.max(ink.green).max(ink.blue) < 0.2
        })
        .count();
    assert_eq!(
        backings, 1,
        "map outlines wash out against the Cloister sun disk"
    );
}

fn sync_camera_to_player(
    player_query: Query<&Transform, With<Player>>,
    mut camera_query: Query<&mut Transform, (With<Camera3d>, Without<Player>)>,
    view_info: Res<ViewInfo>,
) {
    if let (Ok(player), Ok(mut camera)) = (player_query.single(), camera_query.single_mut()) {
        let pos = player.translation;
        let angle = player.rotation.to_euler(EulerRot::XYZ).2;

        camera.translation = Vec3::new(pos.x, pos.y, view_info.eye_height);

        let look_target = Vec3::new(
            pos.x + angle.cos(),
            pos.y + angle.sin(),
            view_info.eye_height + view_info.pitch,
        );
        camera.look_at(look_target, Vec3::Z);
    }
}

#[allow(clippy::too_many_arguments)]
fn update_hud(
    time: Res<Time>,
    mut state: ResMut<FpsState>,
    level: Res<LevelName>,
    controls: Res<input::Controls>,
    course: Res<course::Course>,
    map: Res<map::Map>,
    player: Res<PlayerCameraCache>,
    mut hud: Single<(&mut Text, &mut Visibility), With<FpsCounterMarker>>,
    mut minimap: Single<&mut Camera, With<Camera2d>>,
) {
    state.frame_count += 1;
    state.elapsed += time.delta_secs();
    let refresh = state.elapsed >= 0.4;
    if refresh {
        state.display_value = state.frame_count as f32 / state.elapsed;
        state.frame_count = 0;
        state.elapsed = 0.;
    }
    if !refresh && !controls.is_changed() && !course.is_changed() {
        return;
    }
    let show_map = controls.captured && controls.minimap;
    if minimap.is_active != show_map {
        minimap.is_active = show_map;
    }
    let (text, visibility) = &mut *hud;
    visibility.set_if_neq(if controls.hud && controls.captured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    });
    if !controls.hud || !controls.captured {
        return;
    }
    let status = if controls.reset > 0. {
        "RESET  /  Back at spawn"
    } else if controls.sprint {
        "SPRINT"
    } else {
        "WALK"
    };
    let radar = if controls.minimap { "on" } else { "off" };
    let run = &course.run;
    let best = run
        .best(&level.0)
        .map_or_else(|| "--:--.--".into(), relay::clock);
    let line = match run.phase {
        relay::Phase::Free => format!(
            "T  Start Relay    /    Cross marked doors and return to spawn    /    Best {best}"
        ),
        relay::Phase::Unavailable => {
            "Free walk    /    No reachable doors for Relay on this map    /    C dismiss".into()
        }
        relay::Phase::Finished => format!(
            "RELAY COMPLETE    {}    /    Best {best}    /    T retry    C free walk",
            relay::clock(run.elapsed)
        ),
        relay::Phase::Running => {
            let goal = course
                .target(&map)
                .expect("a running course has a connected target");
            let offset = systems::get_relative_coords(&player.transform, goal.point);
            // At a turnaround the same doorway is now behind the player.
            // Aim through it, not at a point coincident with the camera.
            let aim = if offset.length() < 3. {
                systems::get_relative_coords(&player.transform, goal.point + goal.through * 3.)
            } else {
                offset
            };
            let bearing = aim.x.atan2(aim.y).to_degrees();
            let turn = if bearing.abs() > 170. {
                "Turn around".into()
            } else if bearing.abs() < 8. {
                "Straight ahead".into()
            } else if bearing > 0. {
                format!("Right {bearing:.0} deg")
            } else {
                format!("Left {:.0} deg", -bearing)
            };
            format!(
                "RELAY    {} / {} doors    {}    /    Best {best}    /    T restart    C cancel\n{}    /    {turn}    /    {:.0} units",
                run.step,
                run.gates(),
                relay::clock(run.elapsed),
                goal.label,
                offset.length()
            )
        }
    };
    let message = format!(
        "JADE   /   {}     {status}     {:.0} FPS\n{line}\nWASD move   Shift sprint   R reset   M map: {radar}   F1 HUD   Esc pause",
        level.0, state.display_value
    );
    if text.0 != message {
        text.0 = message;
    }
}
