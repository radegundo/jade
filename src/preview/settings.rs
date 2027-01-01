//! Controls and equipment panel. Escape always works as a way out. Conflicts
//! are explicit swaps, so assigning a key can never leave an action orphaned.
use super::*;
use KeyCode::*;
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Support {
    pub longer_tells: bool,
    pub extra_time: bool,
}
impl Support {
    pub(super) fn affects(self, timed: bool) -> bool {
        self.longer_tells || (timed && self.extra_time)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Forward,
    Back,
    Left,
    Right,
    Fire,
    Dash,
    Swap,
    Primary,
    Secondary,
    Use,
    Retry,
    Pause,
    DrawBlade,
    Riveter,
    Furnace,
    Dynamo,
    Sawbill,
    Trestle,
    Kestrel,
    Hook,
    Reload,
    Ability,
    Jump,
    Slide,
}
use Action::*;
pub(super) const ACTIONS: [Action; 24] = [
    Forward,
    Back,
    Left,
    Right,
    Fire,
    Dash,
    Swap,
    Primary,
    Secondary,
    Use,
    Retry,
    Action::Pause,
    DrawBlade,
    Riveter,
    Furnace,
    Dynamo,
    Sawbill,
    Trestle,
    Kestrel,
    Hook,
    Reload,
    Ability,
    Jump,
    Slide,
];
// The order on disk predates the armory. Keep pointer and keyboard navigation
// independent of it so the two groups can stay together.
pub(super) const SLOTS: [Action; 8] = [
    Primary, Secondary, Riveter, Furnace, Dynamo, Sawbill, Trestle, Kestrel,
];
// Clockwise from the top, in zero-based player slots. Keep every profile
// binding in SLOTS, including the three guns currently out of rotation.
pub(super) const PLAYABLE: [usize; 5] = [0, 1, 3, 6, 7];
const HANDS: [Action; 12] = [
    Forward,
    Back,
    Left,
    Right,
    Jump,
    Dash,
    Slide,
    Fire,
    Reload,
    DrawBlade,
    Use,
    Action::Pause,
];
const ARMORY: [Action; PLAYABLE.len() + 4] = {
    let mut rows = [Swap; PLAYABLE.len() + 4];
    let mut i = 0;
    while i < PLAYABLE.len() {
        rows[1 + i] = SLOTS[PLAYABLE[i]];
        i += 1;
    }
    rows[1 + i] = Hook;
    rows[2 + i] = Ability;
    rows[3 + i] = Retry;
    rows
};
const COLUMNS: [&[Action]; 2] = [&HANDS, &ARMORY];
pub(super) fn key_cell(row: usize) -> (usize, usize) {
    COLUMNS
        .iter()
        .enumerate()
        .find_map(|(column, list)| {
            list.iter()
                .position(|&a| a as usize == row)
                .map(|r| (column, r))
        })
        .expect("every bind has a cell")
}
pub(super) fn key_left(row: usize) -> i32 {
    62 + 264 * key_cell(row).0 as i32
}
pub(super) const KEY_WIDTH: i32 = 252;
pub(super) const KEY_ROW_HEIGHT: i32 = 15;
// Persisted bind numbers are append-only. They are distinct from action rows.
const R: u8 = 10;
const ESC: u8 = 11;
const E: u8 = 12;
const F: u8 = 13;
const RMB: u8 = 45;
const MB4: u8 = 47;
const BKSP: u8 = 50;
const SPACE: u8 = 5;
const SHIFT: u8 = 29;
const CTRL: u8 = 31;
const EXTRA_DEFAULTS: [u8; 6] = [37, 38, 39, 40, 41, 42];

const DEFAULT_KEYS: [u8; 12] = [0, 1, 2, 3, 4, SHIFT, 6, 7, 8, 9, BKSP, ESC];
impl Action {
    pub(super) fn name(self) -> &'static str {
        [
            "FORWARD",
            "BACK",
            "LEFT",
            "RIGHT",
            "ATTACK",
            "DASH",
            "SWAP / WHEEL",
            "SHRIKE",
            "GRAPNEL",
            "NEXT TRAIN",
            "RETRY",
            "PAUSE",
            "DRAW BLADE",
            "RIVETER",
            "FURNACE",
            "DYNAMO",
            "SAWBILL",
            "TRESTLE",
            "KESTREL",
            "HOOK",
            "RELOAD",
            "ALT / PARRY",
            "JUMP",
            "SLIDE",
        ][self as usize]
    }
}
#[derive(Copy, Clone)]
enum Bind {
    K(KeyCode),
    B(MouseButton),
}
use Bind::*;
const BINDS: &[(Bind, &str)] = &[
    (K(KeyW), "W"),
    (K(KeyS), "S"),
    (K(KeyA), "A"),
    (K(KeyD), "D"),
    (B(MouseButton::Left), "LMB"),
    (K(Space), "SPACE"),
    (K(KeyQ), "Q"),
    (K(Digit1), "1"),
    (K(Digit2), "2"),
    (K(Enter), "ENTER"),
    (K(KeyR), "R"),
    (K(Escape), "ESC"),
    (K(KeyE), "E"),
    (K(KeyF), "F"),
    (K(KeyG), "G"),
    (K(KeyH), "H"),
    (K(KeyI), "I"),
    (K(KeyJ), "J"),
    (K(KeyK), "K"),
    (K(KeyL), "L"),
    (K(KeyN), "N"),
    (K(KeyO), "O"),
    (K(KeyP), "P"),
    (K(KeyU), "U"),
    (K(KeyX), "X"),
    (K(KeyY), "Y"),
    (K(KeyZ), "Z"),
    (K(KeyB), "B"),
    (K(KeyC), "C"),
    (K(ShiftLeft), "LSHIFT"),
    (K(ShiftRight), "RSHIFT"),
    (K(ControlLeft), "LCTRL"),
    (K(ControlRight), "RCTRL"),
    (K(ArrowUp), "UP"),
    (K(ArrowDown), "DOWN"),
    (K(ArrowLeft), "LEFT"),
    (K(ArrowRight), "RIGHT"),
    (K(Digit3), "3"),
    (K(Digit4), "4"),
    (K(Digit5), "5"),
    (K(Digit6), "6"),
    (K(Digit7), "7"),
    (K(Digit8), "8"),
    (K(Digit9), "9"),
    (K(Digit0), "0"),
    (B(MouseButton::Right), "RMB"),
    (B(MouseButton::Middle), "MMB"),
    (B(MouseButton::Back), "MB4"),
    (B(MouseButton::Forward), "MB5"),
    (K(Tab), "TAB"),
    (K(Backspace), "BKSP"),
];
impl Bind {
    fn state(
        self,
        keys: &ButtonInput<KeyCode>,
        buttons: &ButtonInput<MouseButton>,
        edge: bool,
    ) -> bool {
        match self {
            K(k) => {
                if edge {
                    keys.just_pressed(k)
                } else {
                    keys.pressed(k)
                }
            }
            B(b) => {
                if edge {
                    buttons.just_pressed(b)
                } else {
                    buttons.pressed(b)
                }
            }
        }
    }
}
fn enabled() -> bool {
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Prefs {
    pub version: u8,
    pub levels: sound::Levels,
    pub sensitivity: u8,
    pub invert: bool,
    pub flashes: bool,
    pub bob: bool,
    pub kick: bool,
    pub lens: bool,
    pub streaks: bool,
    #[serde(default = "enabled")]
    pub blur: bool,
    #[serde(default = "enabled")]
    pub ink_shading: bool,
    pub captions: bool,
    pub large_sight: bool,
    pub tutorial: bool,
    #[serde(default)]
    pub support: Support,
    #[serde(default)]
    pub bigger: bool,
    #[serde(default)]
    pub display: u8,
    keys: [u8; 12],
    // Keep the twelve v1 slots in place, including the original pause binding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    counter_key: Option<u8>,
    // Omit defaults so an untouched v1 file keeps exactly its old shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    armory: Option<[u8; 6]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hook_key: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reload_key: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ability_key: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    movement: Option<[u8; 2]>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            version: 1,
            levels: default(),
            sensitivity: 100,
            invert: false,
            flashes: true,
            bob: true,
            kick: true,
            lens: true,
            streaks: true,
            blur: true,
            ink_shading: true,
            captions: false,
            large_sight: false,
            tutorial: true,
            support: default(),
            bigger: false,
            display: 0,
            keys: DEFAULT_KEYS,
            counter_key: None,
            armory: None,
            hook_key: None,
            reload_key: None,
            ability_key: None,
            movement: None,
        }
    }
}
impl Prefs {
    pub(super) fn stores_movement(&self) -> bool {
        self.movement.is_some()
    }
    fn explicit(&self) -> [Option<u8>; ACTIONS.len()] {
        let mut keys = [None; ACTIONS.len()];
        keys[..self.keys.len()].copy_from_slice(&self.keys.map(Some));
        keys[DrawBlade as usize] = self.counter_key;
        if let Some(weapons) = self.armory {
            keys[Riveter as usize..=Kestrel as usize].copy_from_slice(&weapons.map(Some));
        }
        keys[Hook as usize] = self.hook_key;
        keys[Reload as usize] = self.reload_key;
        keys[Ability as usize] = self.ability_key;
        if let Some([lift, skid]) = self.movement {
            keys[Jump as usize] = Some(lift);
            keys[Slide as usize] = Some(skid);
        }
        keys
    }
    pub(super) fn valid(&self) -> bool {
        // Check the stored values before migration so a duplicated R cannot
        // turn a damaged profile into an apparently valid one.
        let keys = self.explicit();
        self.version == 1
            && self.display <= 6
            && self.levels.valid()
            && (10..=250).contains(&self.sensitivity)
            && keys.iter().enumerate().all(|(i, &binding)| {
                binding.is_none_or(|k| {
                    (k as usize) < BINDS.len()
                        && (k != ESC || ACTIONS[i] == Action::Pause)
                        && !keys[..i].contains(&Some(k))
                })
            })
    }
    fn bindings(&self) -> [u8; ACTIONS.len()] {
        let mut keys = self.explicit();
        // Pre-reload profiles used R for Retry. Backspace was never bindable
        // there. A deliberate new swap back to R has an explicit reload_key.
        if self.reload_key.is_none()
            && keys[Retry as usize] == Some(R)
            && !keys.contains(&Some(BKSP))
        {
            keys[Retry as usize] = Some(BKSP);
        }
        // Older profiles used Space for the dash. Never steal an existing
        // Shift binding or undo a deliberate swap in a newer profile.
        if self.movement.is_none()
            && keys[Dash as usize] == Some(SPACE)
            && !keys.contains(&Some(SHIFT))
        {
            keys[Dash as usize] = Some(SHIFT);
        }
        // Reserve every free default before choosing fallbacks. In particular
        // an explicitly saved E hook wins over the draw shortcut.
        let weapon_keys = SLOTS[2..].iter().copied().zip(EXTRA_DEFAULTS);
        for (action, key) in [
            (DrawBlade, E),
            (Hook, F),
            (Reload, R),
            (Ability, RMB),
            (Jump, SPACE),
            (Slide, CTRL),
        ]
        .into_iter()
        .chain(weapon_keys)
        {
            if keys[action as usize].is_none() && !keys.contains(&Some(key)) {
                keys[action as usize] = Some(key);
            }
        }
        let mut available = (13..37).filter(|&k| !keys.contains(&Some(k)));
        keys.map(|k| {
            k.or_else(|| available.next())
                .expect("more fallback keys than actions")
        })
    }
    fn key(&self, a: Action) -> u8 {
        if (a as usize) < self.keys.len() && !matches!(a, Retry | Dash) {
            self.keys[a as usize]
        } else {
            self.bindings()[a as usize]
        }
    }
    fn mb4_draw(&self) -> bool {
        self.counter_key.is_none() && !self.bindings().contains(&MB4)
    }
    pub(super) fn label(&self, a: Action) -> &'static str {
        BINDS[self.key(a) as usize].1
    }
    pub(super) fn read(
        &self,
        a: Action,
        k: &ButtonInput<KeyCode>,
        b: &ButtonInput<MouseButton>,
        edge: bool,
    ) -> bool {
        BINDS[self.key(a) as usize].0.state(k, b, edge)
            || (a == DrawBlade && self.mb4_draw() && B(MouseButton::Back).state(k, b, edge))
    }
    fn change(&mut self, row: usize, key: u8, other: Option<usize>) {
        // Freeze inferred bindings once before swapping. Freeing a default
        // must never move a third action onto the vacated key.
        let mut resolved = self.bindings();
        if let Some(other) = other {
            resolved[other] = resolved[row];
        }
        resolved[row] = key;
        self.keys.copy_from_slice(&resolved[..DEFAULT_KEYS.len()]);
        self.armory = Some(
            resolved[Riveter as usize..=Kestrel as usize]
                .try_into()
                .unwrap(),
        );
        self.hook_key = Some(resolved[Hook as usize]);
        self.reload_key = Some(resolved[Reload as usize]);
        self.ability_key = Some(resolved[Ability as usize]);
        self.movement = Some([resolved[Jump as usize], resolved[Slide as usize]]);
        let draw = resolved[DrawBlade as usize];
        if self.counter_key.is_some()
            || ACTIONS[row] == DrawBlade
            || other == Some(DrawBlade as usize)
            || self.key(DrawBlade) != draw
        {
            self.counter_key = Some(draw);
        }
        debug_assert!(self.valid());
    }
    pub(super) fn swap_keys(&mut self, row: usize, other: usize) {
        self.change(row, self.key(ACTIONS[other]), Some(other));
    }
    fn owner(&self, key: u8) -> Option<usize> {
        self.bindings().iter().position(|&k| k == key)
    }
    fn assign(&mut self, row: usize, key: u8) -> Option<usize> {
        match self.owner(key) {
            Some(other) if other != row => return Some(other),
            None => self.change(row, key, None),
            _ => {}
        }
        None
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum Page {
    #[default]
    Audio,
    Motion,
    Mouse,
    Keys,
    Practice,
    Credits,
    Quit,
}
use Page::*;
pub(super) const FIRST_RIFF: usize = 7;
pub(super) const AUDITIONS: [&str; FIRST_RIFF + 3] = [
    "LEFT RIGHT",
    "KESTREL",
    "GRAPNEL",
    "REPAIR",
    "LAST CALL",
    "TRAIN",
    "RELAY",
    "BOILER RIFF",
    "GALLERY RIFF",
    "LAST RIFF",
];
pub(super) const TEST_ROW: usize = 7;
pub(super) const BLUR_ROW: usize = 8;
pub(super) const LIGHT_ROW: usize = 9;
const VIEW_ROW_HEIGHT: i32 = 19;
const VIEW_LABELS: [&str; 10] = [
    "LOW MOTION",
    "FLASHES",
    "WEAPON BOB",
    "RECOIL",
    "DASH LENS",
    "SPEED LINES",
    "SIGHT",
    "INK",
    "MOTION BLUR",
    "STATION LIGHT",
];
pub(super) const TABS: [Page; 4] = [Audio, Motion, Mouse, Keys];
impl Page {
    pub(super) fn name(self) -> &'static str {
        match self {
            Audio => "AUDIO",
            Motion => "VIEW",
            Mouse => "PLAY",
            Keys => "CONTROLS",
            Practice => "PRACTICE",
            Credits => "CREDITS",
            Quit => "LEAVE NIGHTFALL",
        }
    }
    pub(super) fn title(self) -> bool {
        matches!(self, Practice | Credits | Quit)
    }
    pub(super) fn count(self) -> usize {
        match self {
            Audio => TEST_ROW + 1,
            Motion => VIEW_LABELS.len(),
            Mouse => 6,
            Keys => HANDS.len() + ARMORY.len(),
            Practice => drill::HIGH + highline::NAMES.len(),
            Credits => 0,
            Quit => 2,
        }
    }
    // Control rows retain their action IDs for binding and conflict dialogs.
    // Painting, hit testing and navigation must all visit the same subset.
    pub(super) fn rows(self) -> impl DoubleEndedIterator<Item = usize> {
        (0..self.count()).map(move |i| {
            if self == Keys {
                HANDS.into_iter().chain(ARMORY).nth(i).unwrap() as usize
            } else {
                i
            }
        })
    }
    pub(super) fn y(self, r: usize) -> i32 {
        match self {
            Keys => 90 + KEY_ROW_HEIGHT * key_cell(r).1 as i32,
            Motion => 88 + VIEW_ROW_HEIGHT * r as i32,
            Audio => 92 + 23 * r as i32,
            Mouse => 92 + 29 * r as i32,
            Practice => 84 + 23 * r as i32,
            Quit => 157 + 40 * r as i32,
            Credits => 0,
        }
    }
    pub(super) fn label(self, k: usize) -> &'static str {
        match self {
            Audio => [
                "MASTER", "EFFECTS", "MUSIC", "STATION", "OUTPUT", "MUTE", "CAPTIONS", "TEST MIX",
            ][k],
            Motion => VIEW_LABELS[k],
            Mouse => [
                "SENSITIVITY",
                "INVERT Y",
                "TUTORIAL",
                "LARGE TYPE",
                "SLOW WARNINGS",
                "MORE TIME",
            ][k],
            Keys => ACTIONS[k].name(),
            Practice => [
                "BOILER FLOOR",
                "TRANSFER GALLERY",
                "LAST PLATFORM",
                "SIGNAL DRILL",
                "STEAM SIDING",
                "FREIGHT YARD",
                "SPILLWAY",
                "VIADUCT",
            ][k],
            Quit => ["BACK TO TITLE", "QUIT GAME"][k],
            Credits => "",
        }
    }
    pub(super) fn motion_locked(self, row: usize, calm: bool) -> bool {
        self == Motion && calm && matches!(row, 1..=5 | BLUR_ROW)
    }
    pub(super) fn meter(self, i: usize) -> Option<(u8, u8)> {
        match (self, i) {
            (Audio, 0..=3) => Some((0, 100)),
            (Mouse, 0) => Some((10, 250)),
            _ => None,
        }
    }
    pub(super) fn value(self, row: usize, opt: &Options) -> String {
        let pref = opt.prefs;
        let a = pref.levels;
        let flag = |x: bool| if x { "ON" } else { "OFF" };
        match self {
            Audio => match row {
                0 => a.master.to_string(),
                1 => a.effects.to_string(),
                2 => a.music.to_string(),
                3 => a.ambience.to_string(),
                4 => if a.mono { "MONO" } else { "STEREO" }.into(),
                5 => flag(opt.muted).into(),
                6 => flag(pref.captions).into(),
                _ => String::new(),
            },
            Motion => match row {
                0 => flag(opt.calm),
                BLUR_ROW if opt.calm => "OFF / LOW MOTION",
                1..=5 if opt.calm => "LOW",
                1..=5 => {
                    flag([pref.flashes, pref.bob, pref.kick, pref.lens, pref.streaks][row - 1])
                }
                BLUR_ROW => flag(pref.blur),
                LIGHT_ROW => flag(pref.ink_shading),
                6 => {
                    if pref.large_sight {
                        "LARGE"
                    } else {
                        "NORMAL"
                    }
                }
                _ => press::EDITIONS[opt.edition].name,
            }
            .into(),
            Mouse => match row {
                0 => pref.sensitivity.to_string(),
                1 => flag(pref.invert).into(),
                2 => flag(pref.tutorial).into(),
                3 => flag(pref.bigger).into(),
                4 => flag(pref.support.longer_tells).into(),
                _ => flag(pref.support.extra_time).into(),
            },
            Keys if ACTIONS[row] == DrawBlade && pref.mb4_draw() => {
                format!("{} / MB4", pref.label(DrawBlade))
            }
            Keys => pref.label(ACTIONS[row]).into(),
            _ => String::new(),
        }
    }
}
#[derive(Default)]
pub(super) struct Desk {
    pub open: bool,
    pub page: Page,
    pub row: usize,
    pub binding: bool,
    pub conflict: Option<usize>,
    pub reserved: bool,
    pub mb4_alias: bool,
    pub quarry: u8,
    pub limited: bool,
    pub changed: bool,
    pub reset: bool,
    prev: Option<Vec2>,
    pub dragging: bool,
    pub audition: usize,
    pub preview: bool,
}
impl Desk {
    pub(super) fn selection(&self) -> Option<(usize, usize)> {
        self.open.then_some((self.page as usize, self.row))
    }
    pub(super) fn show(&mut self, page: Page, mouse: Option<Vec2>) {
        *self = Self {
            page,
            prev: mouse,
            quarry: self.quarry,
            limited: self.limited,
            open: true,
            ..default()
        };
    }
    pub(super) fn cancel_edit(&mut self) {
        self.binding = false;
        self.conflict = None;
        self.mb4_alias = false;
        self.changed = false;
        self.reserved = false;
        self.reset = false;
        self.dragging = false;
    }
    fn defaults(&self, opt: &mut Options) {
        let p = &mut opt.prefs;
        let d = Prefs::default();
        match self.page {
            Audio => {
                p.levels = d.levels;
                p.captions = d.captions;
                opt.muted = false;
            }
            Motion => {
                p.flashes = true;
                p.kick = true;
                p.lens = true;
                p.streaks = true;
                p.blur = d.blur;
                p.ink_shading = d.ink_shading;
                p.bob = true;
                p.large_sight = false;
                opt.calm = false;
                opt.edition = press::DEFAULT;
            }
            Mouse => {
                p.invert = false;
                p.sensitivity = d.sensitivity;
                p.support = default();
                p.bigger = false;
                p.tutorial = true;
            }
            Keys => {
                p.keys = DEFAULT_KEYS;
                p.counter_key = None;
                p.armory = None;
                p.hook_key = None;
                p.reload_key = None;
                p.ability_key = None;
                p.movement = None;
            }
            _ => {}
        }
    }
    fn adjust(&self, opt: &mut Options, dir: i32, at: Option<f32>) {
        let r = self.row;
        if self.page.motion_locked(r, opt.calm) {
            return;
        }
        let p = &mut opt.prefs;
        if let Some((lo, hi)) = self.page.meter(r) {
            let v = if self.page == Mouse {
                &mut p.sensitivity
            } else {
                let a = &mut p.levels;
                match r {
                    0 => &mut a.master,
                    1 => &mut a.effects,
                    2 => &mut a.music,
                    _ => &mut a.ambience,
                }
            };
            let next = if let Some(x) = at {
                let frac = ((x - 314.) / 143.).clamp(0., 1.);
                i32::from(lo) + 5 * (frac * f32::from(hi - lo) / 5.).round() as i32
            } else {
                i32::from(*v) + dir * 5
            };
            *v = next.clamp(lo as i32, hi as i32) as u8;
            return;
        }
        match (self.page, r) {
            (Audio, 4) => p.levels.mono ^= true,
            (Audio, 5) => opt.muted ^= true,
            (Audio, 6) => p.captions ^= true,
            (Motion, 0) => opt.calm ^= true,
            (Motion, 1..=5) => {
                let v = match r {
                    1 => &mut p.flashes,
                    2 => &mut p.bob,
                    3 => &mut p.kick,
                    4 => &mut p.lens,
                    _ => &mut p.streaks,
                };
                *v ^= true;
            }
            (Motion, BLUR_ROW) => p.blur ^= true,
            (Motion, LIGHT_ROW) => p.ink_shading ^= true,
            (Motion, 6) => p.large_sight ^= true,
            (Motion, 7) => {
                opt.edition =
                    (opt.edition as i32 + dir).rem_euclid(press::EDITIONS.len() as i32) as usize
            }
            (Mouse, 1) => p.invert ^= true,
            (Mouse, 2) => p.tutorial ^= true,
            (Mouse, 3) => p.bigger ^= true,
            (Mouse, 4) => p.support.longer_tells ^= true,
            (Mouse, 5) => p.support.extra_time ^= true,
            _ => {}
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum MenuResult {
    Stay,
    Back,
    Start(usize),
    Exit,
}
impl Desk {
    pub(super) fn editing(&self) -> bool {
        self.binding || self.conflict.is_some() || self.reset
    }
    fn move_row(&mut self, step: i32, horizontal: bool) {
        if self.page != Keys {
            self.row = (self.row as i32 + step).rem_euclid(self.page.count() as i32) as usize;
            return;
        }
        let (col, row) = key_cell(self.row);
        if horizontal {
            let other = COLUMNS[1 - col];
            self.row = other[row.min(other.len() - 1)] as usize;
        } else {
            let current = if col == 0 { row } else { HANDS.len() + row };
            let next = (current as i32 + step).rem_euclid(Keys.count() as i32);
            self.row = Keys.rows().nth(next as usize).unwrap();
        }
    }
    pub(super) fn take(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        buttons: &ButtonInput<MouseButton>,
        pointer: Option<Vec2>,
        opt: &mut Options,
    ) -> MenuResult {
        use MenuResult::*;
        let tap = |key| keys.just_pressed(key);
        let click = buttons.just_pressed(MouseButton::Left);
        let inside = |x1: f32, y1: f32, x2: f32, y2: f32| {
            pointer.is_some_and(|p| (x1..x2).contains(&p.x) && (y1..y2).contains(&p.y))
        };
        let back = tap(Escape)
            || tap(F2)
            || buttons.just_pressed(MouseButton::Right) && !self.binding
            || click && inside(100., 292., 199., 328.)
            || self.editing() && click && inside(136., 194., 290., 224.);
        if back {
            if self.editing() {
                self.cancel_edit();
                self.prev = pointer;
                return Stay;
            }
            self.cancel_edit();
            self.open = false;
            return Back;
        }
        if self.binding {
            if let Some(key) = BINDS.iter().position(|(b, _)| b.state(keys, buttons, true)) {
                if self.row == Action::Pause as usize
                    && opt.prefs.keys[self.row] == ESC
                    && opt.prefs.owner(key as u8).is_some()
                {
                    self.reserved = true;
                    return Stay;
                }
                // Moving the optional MB4 shortcut leaves the primary draw
                // binding in place. RMB is a regular, swappable ability bind.
                self.mb4_alias =
                    key as u8 == MB4 && opt.prefs.mb4_draw() && ACTIONS[self.row] != DrawBlade;
                self.conflict = if self.mb4_alias {
                    Some(DrawBlade as usize)
                } else {
                    opt.prefs.assign(self.row, key as u8)
                };
                self.binding = false;
                self.reserved = false;
                self.changed = self.conflict.is_none();
                self.prev = pointer;
            } else if keys.get_just_pressed().next().is_some()
                || buttons.get_just_pressed().next().is_some()
            {
                self.reserved = true;
            }
            return Stay;
        }
        if self.conflict.is_some() || self.reset {
            if tap(Enter) || click && inside(304., 194., 504., 224.) {
                let key_change = self.conflict.is_some();
                if self.reset {
                    self.defaults(opt);
                }
                if let Some(j) = self.conflict {
                    if self.mb4_alias {
                        opt.prefs.change(self.row, MB4, None);
                    } else {
                        opt.prefs.swap_keys(self.row, j);
                    }
                }
                self.cancel_edit();
                self.prev = pointer;
                self.changed = key_change;
            }
            return Stay;
        }
        let moved = pointer != self.prev;
        self.prev = pointer;
        if !buttons.pressed(MouseButton::Left) {
            self.dragging = false;
        }
        if self.dragging {
            if let Some(p) = pointer {
                self.adjust(opt, 0, Some(p.x));
            }
            return Stay;
        }
        if self.page == Practice && self.row != drill::ROW {
            let crew = click && inside(204., 292., 402., 322.);
            if crew || tap(ArrowLeft) || tap(ArrowRight) {
                let left = tap(ArrowLeft) || crew && pointer.is_some_and(|p| p.x < 253.);
                let n = hunt::COUNT + 2;
                self.quarry = (self.quarry + if left { n - 1 } else { 1 }) % n;
                return Stay;
            }
            if tap(Tab) || click && inside(404., 292., 538., 322.) {
                self.limited ^= true;
                return Stay;
            }
            for (j, key) in [Digit1, Digit2, Digit3, Digit4].iter().enumerate() {
                if tap(*key) && (j as u8) * 4 < hunt::COUNT {
                    self.quarry = (j * 4 + 2) as u8;
                    return Stay;
                }
            }
        }
        if !self.page.title() {
            if tap(F5) {
                self.show(Keys, pointer);
                return Stay;
            }
            if tap(Tab) {
                let delta = if keys.pressed(ShiftLeft) || keys.pressed(ShiftRight) {
                    3
                } else {
                    1
                };
                self.show(TABS[(self.page as usize + delta) % 4], pointer);
                return Stay;
            }
            if click && inside(104., 43., 536., 79.) {
                let next = ((pointer.unwrap().x - 104.) / 108.) as usize;
                self.show(TABS[next.min(3)], pointer);
                return Stay;
            }
            if tap(Backspace) || click && inside(449., 294., 541., 325.) {
                self.reset = true;
                return Stay;
            }
        }
        if self.page == Credits {
            if tap(Enter) {
                self.open = false;
                return Back;
            }
            return Stay;
        }
        let before = self.row;
        let hit = self.page.rows().find(|r| {
            let y = self.page.y(*r) as f32;
            if self.page == Keys {
                let x = key_left(*r) as f32;
                return inside(
                    x,
                    y - 5.,
                    x + KEY_WIDTH as f32,
                    y - 5. + KEY_ROW_HEIGHT as f32,
                );
            }
            let h = if self.page == Motion {
                VIEW_ROW_HEIGHT as f32
            } else if self.page == Practice {
                23.
            } else if self.page.title() {
                30.
            } else {
                21.
            };
            inside(112., y - 5., 527., y + h - 5.)
        });
        if (moved || click)
            && let Some(i) = hit
        {
            self.row = i;
        }
        if !click {
            if tap(ArrowUp) || tap(KeyW) {
                self.move_row(-1, false);
            } else if tap(ArrowDown) || tap(KeyS) {
                self.move_row(1, false);
            } else if self.page == Keys && (tap(ArrowLeft) || tap(ArrowRight)) {
                self.move_row(1, true);
            } else if tap(Home) {
                self.row = 0;
            } else if tap(End) {
                self.row = self.page.rows().next_back().unwrap();
            }
        }
        self.changed &= self.row == before;
        let activate = tap(Enter) || tap(Space) || click && hit.is_some();
        if self.page == Audio && self.row == TEST_ROW {
            let arrow =
                click && hit.is_some() && pointer.is_some_and(|p| (295.0..382.0).contains(&p.x));
            if arrow || tap(ArrowLeft) || tap(ArrowRight) {
                let shift = if tap(ArrowLeft) || arrow && pointer.is_some_and(|p| p.x < 339.) {
                    AUDITIONS.len() - 1
                } else {
                    1
                };
                self.audition = (self.audition + shift) % AUDITIONS.len();
            }
            self.preview = activate;
            return Stay;
        }
        if activate {
            match self.page {
                Quit => {
                    self.open = false;
                    return if self.row == 0 { Back } else { Exit };
                }
                Practice => {
                    self.open = false;
                    return Start(self.row);
                }
                Keys => {
                    self.changed = false;
                    self.binding = true;
                    return Stay;
                }
                _ => {}
            }
        }
        if self.page.title() || self.page == Keys {
            return Stay;
        }
        if click && hit.is_some() && self.page.meter(self.row).is_some() {
            if let Some(p) = pointer
                && p.x >= 300.
            {
                self.dragging = true;
                self.adjust(opt, 0, Some(p.x));
            }
        } else if activate || tap(ArrowLeft) || tap(ArrowRight) {
            self.adjust(opt, if tap(ArrowLeft) { -1 } else { 1 }, None);
        }
        Stay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_view_preferences_gain_only_the_two_new_defaults() {
        let saved = Prefs {
            sensitivity: 165,
            bob: false,
            large_sight: true,
            display: 3,
            counter_key: Some(12),
            ..default()
        };
        let mut old = serde_json::to_value(saved).unwrap();
        let fields = old.as_object_mut().unwrap();
        fields.remove("blur").unwrap();
        fields.remove("ink_shading").unwrap();
        let migrated: Prefs = serde_json::from_value(old).unwrap();
        assert!(migrated.valid());
        assert_eq!(migrated, saved);
        assert!(migrated.blur && migrated.ink_shading);
        for (blur, ink_shading) in [(false, true), (true, false), (false, false)] {
            let changed = Prefs {
                blur,
                ink_shading,
                ..migrated
            };
            let bytes = serde_json::to_vec(&changed).unwrap();
            assert_eq!(serde_json::from_slice::<Prefs>(&bytes).unwrap(), changed);
        }
    }

    #[test]
    fn all_view_rows_take_keyboard_and_pointer_input_at_both_edges() {
        let mut d = Desk::default();
        let mut o = Options::default();
        d.show(Audio, None);
        let mut tab = ButtonInput::default();
        tab.press(Tab);
        d.take(&tab, &default(), None, &mut o);
        assert_eq!(d.page, Motion);
        let mut down = ButtonInput::default();
        down.press(ArrowDown);
        for i in 0..Motion.count() {
            assert_eq!(d.row, i);
            d.take(&down, &default(), None, &mut o);
        }
        assert_eq!(d.row, 0);
        for i in 0..Motion.count() {
            for y in [Motion.y(i) - 5, Motion.y(i) - 6 + VIEW_ROW_HEIGHT] {
                d.take(
                    &default(),
                    &default(),
                    Some(Vec2::new(480., y as f32)),
                    &mut o,
                );
                assert_eq!(d.row, i);
            }
        }
        assert!(Motion.y(0) - 5 >= 79);
        assert!(Motion.y(Motion.count() - 1) - 5 + VIEW_ROW_HEIGHT <= 273);
    }

    #[test]
    fn low_motion_holds_the_blur_preference_and_leaves_station_light_editable() {
        let mut d = Desk::default();
        let mut o = Options::default();
        o.prefs.sensitivity = 160;
        d.show(Motion, None);
        let mut enter = ButtonInput::default();
        enter.press(Enter);
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        let point = |row| Some(Vec2::new(145., Motion.y(row) as f32));
        let click_row =
            |d: &mut Desk, o: &mut Options, row| d.take(&default(), &mouse, point(row), o);
        d.take(&enter, &default(), None, &mut o);
        assert!(o.calm);
        click_row(&mut d, &mut o, BLUR_ROW);
        assert_eq!(Motion.value(BLUR_ROW, &o), "OFF / LOW MOTION");
        assert!(o.prefs.blur);
        click_row(&mut d, &mut o, LIGHT_ROW);
        assert!(!o.prefs.ink_shading);
        click_row(&mut d, &mut o, 0);
        assert_eq!(Motion.value(BLUR_ROW, &o), "ON");
        click_row(&mut d, &mut o, BLUR_ROW);
        assert!(!o.prefs.blur);
        click_row(&mut d, &mut o, 0);
        click_row(&mut d, &mut o, BLUR_ROW);
        assert!(!o.prefs.blur);
        click_row(&mut d, &mut o, 0);
        assert_eq!(Motion.value(BLUR_ROW, &o), "OFF");
        assert_eq!(Motion.value(LIGHT_ROW, &o), "OFF");
        d.take(&default(), &mouse, Some(Vec2::new(490., 305.)), &mut o);
        assert!(d.reset);
        d.take(&enter, &default(), None, &mut o);
        assert!(o.prefs.blur && o.prefs.ink_shading);
        assert_eq!(o.prefs.sensitivity, 160);
        assert!(!d.reset);
    }

    #[test]
    fn old_bindings_keep_their_keys_and_never_steal_a_counter() {
        let mut p = Prefs::default();
        assert_eq!(p.label(DrawBlade), "E");
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Back);
        assert!(p.read(DrawBlade, &default(), &mouse, true));
        let index = |name| BINDS.iter().position(|&(_, s)| s == name).unwrap() as u8;
        p.keys[Swap as usize] = index("E");
        p.keys[Fire as usize] = index("MB4");
        let legacy = serde_json::to_string(&p).unwrap();
        assert!(!legacy.contains("counter_key"));
        let old: Prefs = serde_json::from_str(&legacy).unwrap();
        assert!(old.valid());
        assert_eq!(old.label(Swap), "E");
        assert_ne!(old.label(DrawBlade), "E");
        assert!(old.read(Fire, &default(), &mouse, true));
        assert!(!old.read(DrawBlade, &default(), &mouse, true));
        assert_eq!(serde_json::to_string(&old).unwrap(), legacy);
    }
    #[test]
    fn remap_swap_save_and_reset_include_the_counter() {
        let mut p = Prefs::default();
        let other = p.assign(DrawBlade as usize, p.key(Dash)).unwrap();
        assert_eq!(other, Dash as usize);
        p.swap_keys(DrawBlade as usize, other);
        assert_eq!((p.label(DrawBlade), p.label(Dash)), ("LSHIFT", "E"));
        assert!(!p.mb4_draw());
        assert!(p.valid());
        let reload = serde_json::from_str::<Prefs>(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(reload, p);
        let mut opt = Options {
            prefs: reload,
            ..default()
        };
        Desk {
            page: Keys,
            ..default()
        }
        .defaults(&mut opt);
        assert_eq!(opt.prefs, Prefs::default());
        for bad in [11, 0, u8::MAX] {
            p.counter_key = Some(bad);
            assert!(!p.valid());
        }
    }
    #[test]
    fn every_default_action_is_unique_and_escape_is_protected() {
        let mut p = Prefs::default();
        assert!(p.valid());
        assert_eq!(p.assign(0, 1), Some(1));
        assert_eq!(p.label(Forward), "W");
        p.keys.swap(0, 1);
        assert!(p.valid());
        assert_eq!(p.label(Forward), "S");
        p.keys.swap(11, 0);
        assert!(!p.valid());
        p = Prefs::default();
        p.levels.master = 101;
        assert!(!p.valid());
        p = Prefs::default();
        p.keys[2] = u8::MAX;
        assert!(!p.valid());
    }
    #[test]
    fn low_motion_overrides_individual_changes_without_disturbing_preferences() {
        let mut o = Options {
            calm: true,
            ..default()
        };
        o.prefs.kick = false;
        let before = o.prefs;
        let mut d = Desk::default();
        d.show(Motion, None);
        for r in 1..=5 {
            d.row = r;
            d.adjust(&mut o, 1, None);
            assert!(o.calm);
            assert_eq!(o.prefs, before);
        }
        d.row = 0;
        d.adjust(&mut o, 1, None);
        assert!(!o.calm);
        assert_eq!(o.prefs, before);
        for &(bind, _) in BINDS {
            assert!(!matches!(
                bind,
                K(KeyM | KeyT | KeyV | F2 | F3 | F4 | F6 | F7)
            ));
        }
    }

    #[test]
    fn remap_confirm_cancel_and_reset() {
        let mut o = Options::default();
        let mut d = Desk::default();
        d.show(Keys, None);
        let mut send = |keys: &[KeyCode], o: &mut Options| {
            let mut input = ButtonInput::default();
            for k in keys {
                input.press(*k);
            }
            d.take(&input, &default(), None, o)
        };
        send(&[Enter], &mut o);
        send(&[KeyS], &mut o);
        send(&[Escape], &mut o);
        assert_eq!(o.prefs.label(Forward), "W");
        send(&[Enter], &mut o);
        send(&[KeyS], &mut o);
        send(&[Enter], &mut o);
        assert_eq!(o.prefs.label(Forward), "S");
        assert_eq!(o.prefs.label(Back), "W");
        send(&[Backspace], &mut o);
        send(&[Enter], &mut o);
        assert_eq!(o.prefs, Prefs::default());
        assert_eq!(send(&[Escape], &mut o), MenuResult::Back);
    }
}
#[cfg(test)]
mod audition_tests {
    use super::*;
    #[test]
    fn arrows_and_mouse_audition_all_controls_without_remapping_gameplay() {
        let mut d = Desk::default();
        d.show(Page::Audio, None);
        let mut o = Options::default();
        let original = o.prefs;
        let mut up = ButtonInput::default();
        up.press(ArrowUp);
        d.take(&up, &default(), None, &mut o);
        assert_eq!(d.row, TEST_ROW);
        let y = Page::Audio.y(TEST_ROW) as f32;
        let mut buttons = ButtonInput::default();
        buttons.press(MouseButton::Left);
        for i in 1..=AUDITIONS.len() {
            d.take(&default(), &buttons, Some(Vec2::new(360., y)), &mut o);
            assert!(d.preview);
            assert_eq!(d.audition, i % AUDITIONS.len());
        }
        d.take(&default(), &buttons, Some(Vec2::new(310., y)), &mut o);
        assert_eq!(d.audition, AUDITIONS.len() - 1);
        let mut key = ButtonInput::default();
        key.press(ArrowRight);
        d.take(&key, &default(), None, &mut o);
        assert!(!d.preview);
        assert_eq!(d.audition, 0);
        let mut test = ButtonInput::default();
        test.press(Enter);
        d.take(&test, &default(), None, &mut o);
        assert!(d.preview);
        assert_eq!(o.prefs, original);
        assert!(d.open);
    }
}

#[cfg(test)]
mod armory_tests {
    use super::*;
    #[test]
    fn mobility_defaults_upgrade_old_dash_without_stealing_custom_keys() {
        let mut p = Prefs::default();
        p.keys[Dash as usize] = SPACE;
        assert_eq!(
            [Jump, Dash, Slide].map(|a| p.label(a)),
            ["SPACE", "LSHIFT", "LCTRL"]
        );
        let previous = serde_json::to_string(&p).unwrap();
        assert!(!previous.contains("movement"));
        p.keys[Right as usize] = SHIFT;
        assert_eq!((p.label(Dash), p.label(Right)), ("SPACE", "LSHIFT"));
        assert_bijection(p);
        let mut p = Prefs::default();
        p.swap_keys(Jump as usize, Dash as usize);
        p.swap_keys(Slide as usize, Fire as usize);
        let copy: Prefs = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(
            [Jump, Dash, Slide, Fire].map(|a| copy.label(a)),
            ["LSHIFT", "SPACE", "LMB", "LCTRL"]
        );
        assert_bijection(copy);
    }
    fn assert_bijection(p: Prefs) {
        assert!(p.valid());
        for (i, &action) in ACTIONS.iter().enumerate() {
            assert_eq!(action as usize, i);
            assert_eq!(p.owner(p.key(action)), Some(i));
            let (mut k, mut b) = (ButtonInput::default(), ButtonInput::default());
            match BINDS[p.key(action) as usize].0 {
                K(code) => k.press(code),
                B(button) => b.press(button),
            }
            for &a in &ACTIONS {
                assert_eq!(
                    p.read(a, &k, &b, true),
                    a == action,
                    "{action:?} also matched {a:?}"
                );
            }
        }
        let stored = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Prefs>(&stored).unwrap(), p);
    }
    #[test]
    fn old_number_and_hook_assignments_survive_and_do_not_steal_another_bind() {
        let p = Prefs::default();
        assert_eq!(p.label(Hook), "F");
        assert_eq!(p.label(Swap), "Q");
        assert_eq!(
            SLOTS.map(|a| p.label(a)),
            ["1", "2", "3", "4", "5", "6", "7", "8"]
        );
        let mut old = p;
        old.keys[..6].copy_from_slice(&EXTRA_DEFAULTS);
        old.keys[6] = 12;
        old.keys[7] = 13;
        old.keys[8] = 14;
        let bytes = serde_json::to_string(&old).unwrap();
        assert!(!bytes.contains("armory") && !bytes.contains("hook_key"));
        assert_eq!(old.label(Swap), "E");
        assert!(!["E", "F", "G"].contains(&old.label(Hook)));
        assert_bijection(old);
        for original in [p, old] {
            for i in 0..ACTIONS.len() {
                if i == Action::Pause as usize {
                    continue;
                }
                for j in i + 1..ACTIONS.len() {
                    if j == Action::Pause as usize {
                        continue;
                    }
                    let mut expected = ACTIONS.map(|a| original.key(a));
                    expected.swap(i, j);
                    let mut copy = original;
                    copy.swap_keys(i, j);
                    assert_eq!(ACTIONS.map(|a| copy.key(a)), expected);
                    assert_bijection(copy);
                }
            }
        }
    }
    #[test]
    fn old_defaults_gain_reload_without_turning_a_later_swap_back_into_retry() {
        let fresh = Prefs::default();
        assert_eq!(
            Keys.value(DrawBlade as usize, &Options::default()),
            "E / MB4"
        );
        assert_eq!(
            [Hook, Ability, Reload, Retry].map(|a| fresh.label(a)),
            ["F", "RMB", "R", "BKSP"]
        );
        let mut bytes = serde_json::to_value(fresh).unwrap();
        bytes["keys"][Retry as usize] = R.into();
        let mut p: Prefs = serde_json::from_value(bytes).unwrap();
        assert_bijection(p);
        assert_eq!(p.bindings(), fresh.bindings());
        let mut key = ButtonInput::default();
        key.press(KeyR);
        assert!(p.read(Reload, &key, &default(), true));
        assert!(!p.read(Retry, &key, &default(), true));
        p.swap_keys(Retry as usize, Reload as usize);
        assert_eq!((p.label(Retry), p.label(Reload)), ("R", "BKSP"));
        assert_bijection(p);
        let mut o = Options {
            prefs: p,
            ..default()
        };
        Desk {
            page: Keys,
            ..default()
        }
        .defaults(&mut o);
        assert_eq!(o.prefs, fresh);
    }
    #[test]
    fn explicit_legacy_hook_and_conflicting_custom_keys_keep_their_owners() {
        let mut p = Prefs {
            hook_key: Some(E),
            ..default()
        };
        p.keys[Retry as usize] = R;
        assert_eq!((p.label(Hook), p.label(DrawBlade)), ("E", "F"));
        assert_bijection(p);
        p.keys[Retry as usize] = 14;
        p.keys[Dash as usize] = R;
        p.keys[Fire as usize] = RMB;
        p.counter_key = Some(F);
        assert_eq!(
            [Retry, Dash, Fire, Hook, DrawBlade].map(|a| p.label(a)),
            ["G", "R", "RMB", "E", "F"]
        );
        assert_ne!(p.label(Ability), "RMB");
        assert_ne!(p.label(Reload), "R");
        assert_bijection(p);
        let before = p.bindings();
        p.swap_keys(Ability as usize, Reload as usize);
        let mut expected = before;
        expected.swap(Ability as usize, Reload as usize);
        assert_eq!(p.bindings(), expected);
        assert_bijection(p);
    }
    #[test]
    fn right_click_now_swaps_the_ability_and_leaves_the_parry_shortcut_alone() {
        let mut desk = Desk::default();
        desk.show(Keys, None);
        desk.row = Reload as usize;
        let mut o = Options::default();
        let mut enter = ButtonInput::default();
        enter.press(Enter);
        let mut right = ButtonInput::default();
        right.press(MouseButton::Right);
        desk.take(&enter, &default(), None, &mut o);
        desk.take(&default(), &right, None, &mut o);
        assert_eq!(desk.conflict, Some(Ability as usize));
        assert!(!desk.mb4_alias);
        desk.take(&enter, &default(), None, &mut o);
        assert_eq!(
            (o.prefs.label(Ability), o.prefs.label(Reload)),
            ("R", "RMB")
        );
        assert!(o.prefs.mb4_draw());
        assert_bijection(o.prefs);
    }
    #[test]
    fn corrupt_extra_keys_are_rejected() {
        let mut duplicate = Prefs::default();
        duplicate.keys[Retry as usize] = R;
        duplicate.keys[Fire as usize] = R;
        assert!(!duplicate.valid());
        assert!(
            !Prefs {
                ability_key: Some(MB4),
                reload_key: Some(MB4),
                ..default()
            }
            .valid()
        );
        for key in [0, 11, 38, u8::MAX] {
            for prefs in [
                Prefs {
                    armory: Some(EXTRA_DEFAULTS),
                    ability_key: Some(key),
                    ..default()
                },
                Prefs {
                    armory: Some(EXTRA_DEFAULTS),
                    reload_key: Some(key),
                    ..default()
                },
            ] {
                assert!(!prefs.valid());
            }
            let mut armory = EXTRA_DEFAULTS;
            armory[0] = key;
            assert!(
                !Prefs {
                    armory: Some(armory),
                    ..default()
                }
                .valid()
            );
            assert!(
                !Prefs {
                    armory: Some(EXTRA_DEFAULTS),
                    hook_key: Some(key),
                    ..default()
                }
                .valid()
            );
        }
    }
    #[test]
    fn keyboard_and_pointer_both_reach_every_cell() {
        let mut d = Desk::default();
        let mut o = Options::default();
        d.show(Keys, None);
        let mut down = ButtonInput::default();
        down.press(ArrowDown);
        assert_eq!(Keys.count(), 21);
        assert_eq!(
            ARMORY,
            [
                Swap, Primary, Secondary, Furnace, Trestle, Kestrel, Hook, Ability, Retry
            ]
        );
        assert_eq!(
            PLAYABLE.map(|s| o.prefs.label(SLOTS[s])),
            ["1", "2", "4", "7", "8"]
        );
        for a in HANDS.into_iter().chain(ARMORY) {
            assert_eq!(ACTIONS[d.row], a);
            d.take(&down, &default(), None, &mut o);
        }
        assert_eq!(d.row, 0);
        d.move_row(-1, false);
        assert_eq!(d.row, Retry as usize);
        d.move_row(1, false);
        assert_eq!(d.row, 0);
        let mut click = ButtonInput::default();
        click.press(MouseButton::Left);
        for i in Keys.rows() {
            let top = Keys.y(i) - 5;
            assert!(top >= 85 && top + KEY_ROW_HEIGHT <= 273);
            let text = Keys.label(i).len() + Keys.value(i, &o).len();
            assert!(8 * text as i32 + 32 <= KEY_WIDTH);
            for y in [top, top + KEY_ROW_HEIGHT - 1] {
                let point = Vec2::new((key_left(i) + KEY_WIDTH - 1) as f32, y as f32);
                d.take(&default(), &click, Some(point), &mut o);
                assert_eq!(d.row, i);
                assert!(d.binding);
                d.cancel_edit();
            }
        }
        for row in ARMORY.len()..HANDS.len() {
            let point = Vec2::new(500., (90 + KEY_ROW_HEIGHT * row as i32) as f32);
            d.take(&default(), &click, Some(point), &mut o);
            assert!(!d.binding);
        }
    }
    #[test]
    fn stored_weapon_remaps_survive_other_edits_and_need_explicit_swap_confirmation() {
        let mut o = Options::default();
        o.prefs.swap_keys(Riveter as usize, Trestle as usize);
        o.prefs.swap_keys(Reload as usize, Hook as usize);
        let before = o.prefs;
        assert_eq!(before.label(Riveter), "7");
        let mut d = Desk::default();
        d.show(Keys, None);
        d.row = Kestrel as usize;
        let press = |d: &mut Desk, o: &mut Options, code| {
            let mut keys = ButtonInput::default();
            keys.press(code);
            d.take(&keys, &default(), None, o);
        };
        for confirm in [false, true] {
            press(&mut d, &mut o, Enter);
            press(&mut d, &mut o, Digit7);
            assert_eq!(d.conflict, Some(Riveter as usize));
            assert_eq!(o.prefs, before);
            press(&mut d, &mut o, if confirm { Enter } else { Escape });
            assert_eq!(o.prefs.label(Kestrel), if confirm { "7" } else { "8" });
            assert_eq!(o.prefs.label(Riveter), if confirm { "8" } else { "7" });
            assert_eq!(o.prefs.label(Trestle), "3");
            assert_bijection(o.prefs);
        }
    }
    #[test]
    fn alias_and_swap_dialogs_can_be_cancelled_or_confirmed_with_pointer() {
        let mut d = Desk::default();
        let mut o = Options::default();
        d.show(Keys, None);
        let mut left = ButtonInput::default();
        left.press(MouseButton::Left);
        let mut side = ButtonInput::default();
        side.press(MouseButton::Back);
        let cell = Some(Vec2::new(500., Keys.y(Hook as usize) as f32));
        for confirm in [false, true] {
            d.take(&default(), &left, cell, &mut o);
            d.take(&default(), &side, cell, &mut o);
            assert!(d.mb4_alias && d.conflict.is_some());
            let x = if confirm { 400. } else { 200. };
            d.take(&default(), &left, Some(Vec2::new(x, 207.)), &mut o);
            assert!(!d.editing());
            assert_eq!(o.prefs.label(Hook), if confirm { "MB4" } else { "F" });
            assert_eq!(o.prefs.label(DrawBlade), "E");
            assert_eq!(o.prefs.mb4_draw(), !confirm);
            assert_bijection(o.prefs);
        }
        d.take(&default(), &left, cell, &mut o);
        let mut q = ButtonInput::default();
        q.press(KeyQ);
        d.take(&q, &default(), None, &mut o);
        assert_eq!(d.conflict, Some(Swap as usize));
        d.take(&default(), &left, Some(Vec2::new(400., 207.)), &mut o);
        assert_eq!(o.prefs.label(Swap), "MB4");
        assert_eq!(o.prefs.label(Hook), "Q");
        assert_bijection(o.prefs);
        d.take(&default(), &left, Some(Vec2::new(480., 305.)), &mut o);
        d.take(&default(), &left, Some(Vec2::new(400., 207.)), &mut o);
        assert_eq!(o.prefs, Prefs::default());
    }
}
