use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    LevelName, Player, SPAWN, ViewInfo,
    map::{Map, save},
};

const LEVELS: [(&str, &str); 7] = [
    ("atrium", "Nine-room loop"),
    ("foundry", "Furnace zigzag"),
    ("tidal", "Forked docks"),
    ("test", "Platform 07"),
    ("sample", "Midnight Matinee"),
    ("observatory", "The Hanging Sun"),
    ("cloister", "Sunken Cloister"),
];
// Jade-ed keeps its older practice file as test.json. Only its playtest
// launcher switches the picker to station.json; a custom station.json in
// the game's own folder must not replace the ordinary Test entry.
fn catalogue(editor: bool) -> [(&'static str, &'static str); LEVELS.len()] {
    let mut entries = LEVELS;
    if editor {
        for (name, _) in &mut entries {
            if *name == "test" {
                *name = "station";
            }
        }
    }
    entries
}

fn levels() -> [(&'static str, &'static str); LEVELS.len()] {
    catalogue(std::env::var_os("JADE_EDITOR_CATALOG").is_some_and(|v| v == "1"))
}

const FIRST_LEVEL: usize = 2;
const END: usize = FIRST_LEVEL + LEVELS.len();

#[derive(Resource)]
pub(crate) enum Menu {
    Playing,
    Open {
        paused: bool,
        selected: usize,
        error: String,
    },
}

impl Menu {
    pub fn new(picker: bool) -> Self {
        if picker {
            Self::Open {
                paused: false,
                selected: FIRST_LEVEL,
                error: String::new(),
            }
        } else {
            Self::Playing
        }
    }

    pub fn playing(&self) -> bool {
        matches!(self, Self::Playing)
    }

    fn escape(&mut self) {
        match self {
            Self::Playing => {
                *self = Self::Open {
                    paused: true,
                    selected: 0,
                    error: String::new(),
                }
            }
            Self::Open { paused: true, .. } => *self = Self::Playing,
            Self::Open { paused: false, .. } => {}
        }
    }

    fn step(&mut self, down: bool) {
        if let Self::Open {
            paused,
            selected,
            error,
        } = self
        {
            let first = if *paused { 0 } else { FIRST_LEVEL };
            *selected = match (down, *selected) {
                (true, n) if n + 1 == END => first,
                (false, n) if n == first => END - 1,
                (true, n) => n + 1,
                (false, n) => n - 1,
            };
            error.clear();
        }
    }
}

mod art;
pub(crate) mod lettering;

#[derive(Component)]
pub(crate) struct Overlay;
#[derive(Component)]
pub(crate) struct Row(usize);

pub(crate) fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let art = art::Art::default();
    let handle = images.add(art.garden.clone());
    commands.insert_resource(MenuArt(art));
    commands
        .spawn((
            Overlay,
            GlobalZIndex(10),
            ImageNode::new(handle),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|panel| {
            let entries = levels();
            for i in 0..END {
                let name = match i {
                    0 => "Resume",
                    1 => "Restart",
                    _ => entries[i - FIRST_LEVEL].0,
                };
                panel.spawn((
                    Name::new(name),
                    Button,
                    Row(i),
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(100. * art::LEFT as f32 / art::WIDTH as f32),
                        width: percent(100. * art::ROW_WIDTH as f32 / art::WIDTH as f32),

                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ));
            }
        });
}

#[derive(Resource)]
pub(crate) struct MenuArt(art::Art);

// Map decoding only starts the asynchronous image loads. Keep rendering the
// previous scene and its menu until all of the new finishes have reached
// PostUpdate (mip generation and render extraction). No global preload.
pub(crate) struct PendingLevel {
    name: &'static str,
    map: Map,
    textures: bevy::platform::collections::HashSet<AssetId<Image>>,
    prepared: bool,
}

impl PendingLevel {
    fn new(name: &'static str, map: Map) -> Self {
        let mut textures = bevy::platform::collections::HashSet::default();
        for room in &map.sectors {
            textures.extend([room.floor_texture.id(), room.ceiling_texture.id()]);
            for prop in &room.obstacles {
                textures.extend([
                    prop.side_texture.id(),
                    prop.top_texture.id(),
                    prop.bottom_texture.id(),
                ]);
            }
            for edge in room
                .walls
                .iter()
                .chain(room.obstacles.iter().flat_map(|o| &o.edges))
            {
                for side in std::iter::once(&edge.front_side_def).chain(&edge.back_side_def) {
                    let t = &side.textures;
                    textures.extend(
                        [&t.upper, &t.middle, &t.lower]
                            .into_iter()
                            .flatten()
                            .map(Handle::id),
                    );
                }
            }
        }
        Self {
            name,
            map,
            textures,
            prepared: false,
        }
    }

    fn ready(&mut self, server: &AssetServer) -> Result<bool, String> {
        let mut loaded = true;
        for &id in &self.textures {
            match server.load_state(id) {
                bevy::asset::LoadState::Loaded => (),
                bevy::asset::LoadState::Failed(reason) => return Err(reason.to_string()),
                _ => loaded = false,
            }
        }
        let ready = loaded && self.prepared;
        self.prepared = loaded;
        Ok(ready)
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn navigate(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    interactions: Query<(&Row, &Interaction), Changed<Interaction>>,
    mut menu: ResMut<Menu>,
    server: Res<AssetServer>,
    mut loading: Local<Option<PendingLevel>>,
    mut map: ResMut<Map>,
    mut level: ResMut<LevelName>,
    mut player: Single<&mut Transform, With<Player>>,
    mut view: ResMut<ViewInfo>,
    mut course: ResMut<crate::course::Course>,
) {
    if let Some(next) = loading.as_mut() {
        let Menu::Open { error, .. } = &mut *menu else {
            *loading = None;
            return;
        };
        if !window.focused || keys.just_pressed(KeyCode::Escape) {
            *loading = None;
            error.clear();
            return;
        }
        match next.ready(&server) {
            Ok(false) => return,
            Err(reason) => {
                eprintln!("jade: {reason}");
                *error = format!(
                    "Cannot load {}   /   Check textures or pick again",
                    next.name
                );
                *loading = None;
                return;
            }
            Ok(true) => {
                let next = loading.take().unwrap();
                *map = next.map;
                level.0 = next.name.into();
                restart(&map, &mut course, &mut player, &mut view);
                *menu = Menu::Playing;
                return;
            }
        }
    }
    if !window.focused {
        if menu.playing() {
            menu.escape();
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        menu.escape();
        return;
    }
    if menu.playing() {
        return;
    }
    let mut activate = keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter);
    for (row, interaction) in &interactions {
        if *interaction == Interaction::Pressed {
            if let Menu::Open { selected, .. } = &mut *menu {
                *selected = row.0;
            }
            activate = true;
        }
    }
    if !activate {
        if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
            menu.step(true);
        } else if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
            menu.step(false);
        }
        return;
    }
    let Menu::Open {
        selected, error, ..
    } = &mut *menu
    else {
        return;
    };
    if *selected >= FIRST_LEVEL {
        let name = levels()[*selected - FIRST_LEVEL].0;
        let (name, data) = match save::read_map(name) {
            Ok(next) => (name, next),
            Err(_) if name == "sample" => ("sample (embedded)", save::fallback()),
            Err(reason) => {
                eprintln!("jade: {reason}");
                *error = format!("Cannot load {name}   /   Check maps or pick another level");
                return;
            }
        };
        *loading = Some(PendingLevel::new(name, save::from_save(data, &server)));
        *error = format!("Opening {name}    /    Esc to cancel");
        return;
    }
    if *selected != 0 {
        restart(&map, &mut course, &mut player, &mut view);
    }
    *menu = Menu::Playing;
}

fn restart(
    map: &Map,
    course: &mut crate::course::Course,
    player: &mut Transform,
    view: &mut ViewInfo,
) {
    course.run.clear();
    *player = Transform::from_translation(SPAWN.extend(0.));
    *view = ViewInfo {
        eye_height: crate::map::spawn_eye(map),
        ..default()
    };
}

// The menu is a single nearest-sampled image. Bevy still owns focus and
// pointer hit testing. Only upload another frame when its contents change.
#[allow(clippy::type_complexity)]
pub(crate) fn paint(
    menu: Res<Menu>,
    level: Res<LevelName>,
    mut overlay: Single<(&mut Node, &ImageNode), With<Overlay>>,
    mut rows: Query<(&Row, Ref<Interaction>, &mut Node), Without<Overlay>>,
    art: Res<MenuArt>,
    mut images: ResMut<Assets<Image>>,
) {
    let Menu::Open {
        paused,
        selected,
        error,
    } = &*menu
    else {
        if menu.is_changed() {
            overlay.0.display = Display::None;
        }
        return;
    };
    let mut redraw = menu.is_changed() || level.is_changed();
    let mut hovered = None;
    for (row, interaction, mut node) in &mut rows {
        if menu.is_changed() {
            if let Some(y) = art::row_top(row.0, *paused) {
                node.display = Display::Flex;
                node.height = percent(100. * art::row_height(*paused) as f32 / art::HEIGHT as f32);
                node.top = percent(100. * y as f32 / art::HEIGHT as f32);
            } else {
                node.display = Display::None;
            }
        }
        redraw |= interaction.is_changed();
        if *interaction == Interaction::Hovered {
            hovered = Some(row.0);
        }
    }
    if redraw {
        overlay.0.display = Display::Flex;
        if let Some(mut image) = images.get_mut(&overlay.1.image) {
            art.0
                .render(&mut image, *paused, *selected, hovered, &level.0, error);
        }
    }
}

#[cfg(test)]
pub(crate) fn wait_for_selection(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    let start = std::time::Instant::now();
    while !app.world().resource::<Menu>().playing() {
        app.update();
        assert!(
            start.elapsed().as_secs() < 10,
            "map selection did not finish"
        );
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Selecting a cold map must not drop the scene before its images load.
    fn cold_picker(root: &str) -> App {
        use bevy::image::{CompressedImageFormats, ImageLoader};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin {
                file_path: root.to_owned(),
                ..default()
            },
        ))
        .init_asset::<Image>()
        .register_asset_loader(ImageLoader::new(CompressedImageFormats::empty()))
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ViewInfo>()
        .init_resource::<crate::course::Course>()
        .insert_resource(Menu::new(true))
        .insert_resource(LevelName("test".into()))
        .add_systems(Update, navigate);
        let old = save::load_map("test", app.world().resource::<AssetServer>()).unwrap();
        app.insert_resource(old);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.world_mut()
            .spawn((Player, Transform::from_xyz(68., 50., 0.)));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app
    }

    #[test]
    fn picker_retains_the_scene_until_new_map_textures_are_ready() {
        let mut app = cold_picker("assets");
        let start = std::time::Instant::now();
        assert!(
            !app.world().resource::<Menu>().playing(),
            "picker hid while new materials were still loading"
        );
        while !app.world().resource::<Menu>().playing() {
            assert_eq!(app.world().resource::<LevelName>().0, "test");
            assert_eq!(app.world().resource::<Map>().sectors.len(), 2);
            app.update();
            assert!(
                start.elapsed().as_secs() < 10,
                "picker never opened the level"
            );
            std::thread::yield_now();
        }
        assert_eq!(app.world().resource::<LevelName>().0, "atrium");
        let map = app.world().resource::<Map>();
        let images = app.world().resource::<Assets<Image>>();
        for room in &map.sectors {
            assert!(images.contains(&room.floor_texture) && images.contains(&room.ceiling_texture));
            for block in &room.obstacles {
                assert!(images.contains(&block.side_texture));
            }
            for side in room.walls.iter().map(|w| &w.front_side_def.textures) {
                for handle in [&side.middle, &side.upper, &side.lower]
                    .into_iter()
                    .flatten()
                {
                    assert!(images.contains(handle));
                }
            }
        }
    }

    #[test]
    fn escape_during_a_level_change_cancels_the_selection() {
        let mut app = cold_picker("assets");
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        for _ in 0..5 {
            app.update();
        }
        assert!(!app.world().resource::<Menu>().playing());
        assert_eq!(app.world().resource::<LevelName>().0, "test");
        let world = app.world_mut();
        assert_eq!(
            world
                .query_filtered::<&Transform, With<Player>>()
                .single(world)
                .unwrap()
                .translation
                .x,
            68.
        );
    }

    #[test]
    fn failed_image_keeps_the_level_and_reports_the_error() {
        // The JSON files are still valid, but this asset root has no materials.
        let mut app = cold_picker("assets/maps");
        let start = std::time::Instant::now();
        loop {
            assert_eq!(
                app.world().resource::<LevelName>().0,
                "test",
                "committed a level with missing images"
            );
            if let Menu::Open { error, .. } = app.world().resource::<Menu>()
                && error.contains("Cannot load atrium")
            {
                break;
            }
            app.update();
            assert!(start.elapsed().as_secs() < 10, "no visible load error");
            std::thread::yield_now();
        }
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::ArrowDown);
        app.update();
        assert_eq!(selection(app.world().resource::<Menu>()), FIRST_LEVEL + 1);
    }

    fn selection(menu: &Menu) -> usize {
        let Menu::Open { selected, .. } = menu else {
            panic!("expected menu")
        };
        *selected
    }

    #[test]
    fn picker_and_direct_play_share_the_same_names() {
        for (name, rooms) in [("observatory", 8), ("cloister", 10)] {
            assert_eq!(LEVELS.iter().filter(|row| row.0 == name).count(), 1);
            let (selected, map) = crate::cli::select(&["--map".into(), name.into()])
                .unwrap()
                .unwrap();
            assert_eq!(selected, name);
            assert_eq!(map.sectors.len(), rooms);
        }
    }

    #[test]
    fn practice_titles_point_to_their_playable_landmarks() {
        for (name, title, rooms) in [
            ("test", "Platform 07", 2),
            ("sample", "Midnight Matinee", 3),
        ] {
            let matches: Vec<_> = LEVELS
                .iter()
                .filter(|row| row.0 == name)
                .map(|row| row.1)
                .collect();
            assert_eq!(matches, [title]);
            assert_eq!(save::read_map(name).unwrap().sectors.len(), rooms);
        }
    }

    #[test]
    fn editor_picker_keeps_the_station_and_skips_legacy_test() {
        assert_eq!(catalogue(false), LEVELS);
        let editor = catalogue(true);
        assert_eq!(
            editor.map(|row| row.0),
            [
                "atrium",
                "foundry",
                "tidal",
                "station",
                "sample",
                "observatory",
                "cloister"
            ]
        );
        for ((_, title), (_, editor_title)) in LEVELS.into_iter().zip(editor) {
            assert_eq!(title, editor_title);
        }
        assert_eq!(editor[3].1, "Platform 07");
    }

    #[test]
    fn picker_wraps_without_exposing_pause_actions() {
        let mut menu = Menu::new(true);
        menu.escape();
        assert_eq!(LEVELS[selection(&menu) - FIRST_LEVEL].0, "atrium");
        menu.step(false);
        assert_eq!(selection(&menu), END - 1);
        menu.step(true);
        assert_eq!(selection(&menu), FIRST_LEVEL);
    }

    #[test]
    fn direct_play_can_pause_restart_or_resume() {
        let mut menu = Menu::new(false);
        assert!(menu.playing());
        menu.escape();
        assert_eq!(selection(&menu), 0);
        menu.step(true);
        assert_eq!(selection(&menu), 1);
        menu.step(true);
        assert_eq!(selection(&menu), FIRST_LEVEL);
        menu.escape();
        assert!(menu.playing());
    }
}
