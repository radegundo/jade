use bevy::{prelude::*, window::PrimaryWindow};

use crate::{
    LevelName, Player, SPAWN, ViewInfo,
    map::{Map, save},
};

const MINT: Color = Color::srgb(0.42, 1., 0.79);
const MIST: Color = Color::srgb(0.72, 0.83, 0.85);
const LEVELS: [(&str, &str, Color); 7] = [
    ("atrium", "Nine-room loop", Color::srgb(0.17, 0.93, 0.81)),
    ("foundry", "Furnace zigzag", Color::srgb(1., 0.55, 0.22)),
    ("tidal", "Forked docks", Color::srgb(0.36, 0.69, 1.)),
    ("test", "Test grounds", MIST),
    ("sample", "Sample map", MIST),
    (
        "observatory",
        "The Hanging Sun",
        Color::srgb(1., 0.79, 0.42),
    ),
    ("cloister", "Sunken Cloister", MINT),
];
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

#[derive(Component)]
pub(crate) struct Overlay;
#[derive(Component)]
pub(crate) struct Heading;
#[derive(Component)]
pub(crate) struct Hint;
#[derive(Component)]
pub(crate) struct Row(usize);

fn label(value: &str, size: f32, color: Color) -> impl Bundle + use<> {
    (
        Text::new(value),
        TextFont::from_font_size(Val::VMin(size)),
        TextColor(color),
    )
}

pub(crate) fn setup(mut commands: Commands) {
    commands
        .spawn((
            Overlay,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::VMin(0.8),
                ..default()
            },
            BackgroundColor(Color::srgba(0.008, 0.025, 0.045, 0.89)),
        ))
        .with_children(|panel| {
            panel.spawn(label("J A D E", 6., MINT));
            panel.spawn((Heading, label("", 2.6, MIST)));
            for i in 0..END {
                let (name, detail, accent) = match i {
                    0 => ("resume", "Esc", MINT),
                    1 => ("restart", "Free walk from spawn", MINT),
                    _ => LEVELS[i - FIRST_LEVEL],
                };
                panel.spawn((
                    Button,
                    Row(i),
                    Node {
                        width: Val::VMin(76.),
                        height: Val::VMin(6.),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::horizontal(Val::VMin(2.5)),
                        border: UiRect::left(Val::VMin(0.7)),
                        border_radius: BorderRadius::all(px(5)),
                        ..default()
                    },
                    BorderColor::all(accent),
                    BackgroundColor::default(),
                    children![
                        label(&name.to_uppercase(), 3., accent),
                        label(detail, 2.4, Color::WHITE)
                    ],
                ));
            }
            panel.spawn(label(
                "Free walk by default    /    In play: T starts Relay",
                2.5,
                MINT,
            ));
            panel.spawn(label(
                "Cross the marked doors in order, then return to spawn.",
                2.2,
                Color::WHITE,
            ));
            panel.spawn((Hint, label("", 2.2, MIST)));
        });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn navigate(
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    interactions: Query<(&Row, &Interaction), Changed<Interaction>>,
    mut menu: ResMut<Menu>,
    server: Res<AssetServer>,
    mut map: ResMut<Map>,
    mut level: ResMut<LevelName>,
    mut player: Single<&mut Transform, With<Player>>,
    mut view: ResMut<ViewInfo>,
    mut course: ResMut<crate::course::Course>,
) {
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
        let name = LEVELS[*selected - FIRST_LEVEL].0;
        match save::read_map(name) {
            Ok(next) => {
                *map = save::from_save(next, &server);
                level.0 = name.into();
            }
            Err(_) if name == "sample" => {
                *map = save::from_save(save::fallback(), &server);
                level.0 = "sample (embedded)".into();
            }
            Err(reason) => {
                eprintln!("jade: {reason}");
                *error =
                    format!("Cannot load {name}   /   Check assets/maps or choose another level");
                return;
            }
        }
    }
    if *selected != 0 {
        course.run.clear();
        **player = Transform::from_translation(SPAWN.extend(0.));
        *view = ViewInfo::default();
    }
    *menu = Menu::Playing;
}

#[allow(clippy::type_complexity)]
pub(crate) fn paint(
    menu: Res<Menu>,
    level: Res<LevelName>,
    mut overlay: Single<&mut Node, With<Overlay>>,
    mut rows: Query<(&Row, &Interaction, &mut Node, &mut BackgroundColor), Without<Overlay>>,
    mut heading: Single<&mut Text, With<Heading>>,
    mut hint: Single<&mut Text, (With<Hint>, Without<Heading>)>,
) {
    let Menu::Open {
        paused,
        selected,
        error,
    } = &*menu
    else {
        if menu.is_changed() {
            overlay.display = Display::None;
        }
        return;
    };
    if menu.is_changed() {
        overlay.display = Display::Flex;
        heading.0 = if *paused {
            format!("PAUSED    /    {}", level.0)
        } else {
            "SELECT A LEVEL".into()
        };
        hint.0 = if error.is_empty() {
            "Up / Down    Navigate         Enter or click    Select".into()
        } else {
            error.clone()
        };
    }
    for (row, interaction, mut node, mut color) in &mut rows {
        let active = row.0 == *selected;
        if menu.is_changed() {
            node.display = if *paused || row.0 >= FIRST_LEVEL {
                Display::Flex
            } else {
                Display::None
            };
            node.width = Val::VMin(if active { 80. } else { 76. });
        }
        let fill = if active {
            Color::srgb(0.08, 0.28, 0.31)
        } else if *interaction == Interaction::Hovered {
            Color::srgb(0.12, 0.19, 0.25)
        } else {
            Color::srgb(0.045, 0.09, 0.14)
        };
        color.set_if_neq(BackgroundColor(fill));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
