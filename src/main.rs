use bevy::{
    camera::{Viewport, visibility::RenderLayers},
    prelude::*,
    window::{PresentMode, WindowResolution},
};

use crate::{input::OwnInputPlugin, map::MapPlugin, render::RenderPlugin};

mod cli;
mod collision;
mod input;
mod map;
mod menu;
mod ray;
mod render;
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
        .add_plugins(RenderPlugin)
        .add_plugins(MapPlugin)
        .add_plugins(OwnInputPlugin)
        .insert_resource(ViewInfo::default())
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
        .add_systems(Update, update_hud.after(input::input));
    let map = map::save::from_save(save, app.world().resource::<AssetServer>());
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
        let eye_height = 1.8;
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
    commands.spawn((Camera3d::default(), IsDefaultUiCamera));

    let minimap_size = UVec2::new(250, 250);
    let margin = 20;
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

fn update_hud(
    time: Res<Time>,
    mut state: ResMut<FpsState>,
    level: Res<LevelName>,
    controls: Res<input::Controls>,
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
    if !refresh && !controls.is_changed() {
        return;
    }
    minimap.is_active = controls.captured && controls.minimap;
    let (text, visibility) = &mut *hud;
    **visibility = if controls.hud && controls.captured {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    let status = if controls.reset > 0. {
        "RESET  /  Back at spawn"
    } else if controls.sprint {
        "SPRINT"
    } else {
        "WALK"
    };
    let radar = if controls.minimap { "on" } else { "off" };
    text.0 = format!(
        "JADE   /   {}     {status}     {:.0} FPS\nWASD move   Shift sprint   R reset   M map: {radar}   F1 HUD   Esc pause",
        level.0, state.display_value
    );
}
