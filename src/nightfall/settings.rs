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
    Counter,
}
use Action::*;
pub(super) const ACTIONS: [Action; 13] = [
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
    Counter,
];
const DEFAULT_KEYS: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
impl Action {
    pub(super) fn name(self) -> &'static str {
        [
            "FORWARD",
            "BACK",
            "LEFT",
            "RIGHT",
            "FIRE",
            "DASH",
            "SWAP WEAPONS",
            "KESTREL",
            "KILN",
            "NEXT TRAIN",
            "RETRY",
            "PAUSE",
            "COUNTER",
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
        }
    }
}
impl Prefs {
    pub(super) fn valid(&self) -> bool {
        self.version == 1
            && self.display <= 6
            && self.levels.valid()
            && (10..=250).contains(&self.sensitivity)
            && self.counter_key.is_none_or(|key| {
                key != 11 && (key as usize) < BINDS.len() && !self.keys.contains(&key)
            })
            && self.keys.iter().enumerate().all(|(i, &k)| {
                (k as usize) < BINDS.len()
                    && !self.keys[..i].contains(&k)
                    && (k != 11 || i == Action::Pause as usize)
            })
    }
    fn key(&self, a: Action) -> u8 {
        if a != Counter {
            return self.keys[a as usize];
        }
        // A pre-counter profile might already use F, right click or both.
        self.counter_key.unwrap_or_else(|| {
            let free = |i: &usize| !self.keys.contains(&(*i as u8));
            (13..BINDS.len())
                .chain(0..11)
                .find(|&i| matches!(BINDS[i].0, K(_)) && free(&i))
                .expect("more bindable keys than actions") as u8
        })
    }
    fn right_counter(&self) -> bool {
        self.counter_key.is_none()
            && !self
                .keys
                .iter()
                .any(|&i| matches!(BINDS[i as usize].0, B(MouseButton::Right)))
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
            || (a == Counter && self.right_counter() && B(MouseButton::Right).state(k, b, edge))
    }
    fn set_key(&mut self, row: usize, key: u8) {
        if ACTIONS[row] == Counter {
            self.counter_key = Some(key);
        } else {
            self.keys[row] = key;
        }
    }
    fn swap_keys(&mut self, row: usize, other: usize) {
        let a = self.key(ACTIONS[row]);
        let b = self.key(ACTIONS[other]);
        self.set_key(row, b);
        self.set_key(other, a);
    }
    fn owner(&self, key: u8) -> Option<usize> {
        ACTIONS.iter().position(|&a| self.key(a) == key)
    }
    fn assign(&mut self, row: usize, key: u8) -> Option<usize> {
        match self.owner(key) {
            Some(other) if other != row => return Some(other),
            None => self.set_key(row, key),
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
    "KILN",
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
            Keys => "KEYS",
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
            Keys => ACTIONS.len(),
            Practice => drill::YARD + 1,
            Credits => 0,
            Quit => 2,
        }
    }
    pub(super) fn y(self, r: usize) -> i32 {
        match self {
            Keys => 85 + 14 * r as i32,
            Motion => 88 + VIEW_ROW_HEIGHT * r as i32,
            Audio => 92 + 23 * r as i32,
            Mouse => 92 + 29 * r as i32,
            Practice => 89 + 36 * r as i32,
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
            Keys if ACTIONS[row] == Counter && pref.right_counter() => {
                format!("{} / RMB", pref.label(Counter))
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
            open: true,
            ..default()
        };
    }
    pub(super) fn cancel_edit(&mut self) {
        self.binding = false;
        self.conflict = None;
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
            || click && inside(100., 292., 199., 328.);
        if back {
            if self.binding || self.conflict.is_some() || self.reset {
                self.cancel_edit();
                return Stay;
            }
            self.open = false;
            return Back;
        }
        if self.binding {
            if let Some(key) = BINDS.iter().position(|(b, _)| b.state(keys, buttons, true)) {
                if self.row == Action::Pause as usize
                    && opt.prefs.keys[self.row] == 11
                    && opt.prefs.owner(key as u8).is_some()
                {
                    self.reserved = true;
                    return Stay;
                }
                self.conflict = opt.prefs.assign(self.row, key as u8);
                self.binding = false;
                self.reserved = false;
            } else if keys.get_just_pressed().next().is_some() {
                self.reserved = true;
            }
            return Stay;
        }
        if self.conflict.is_some() || self.reset {
            if tap(Enter) || click && inside(204., 283., 535., 328.) {
                if self.reset {
                    self.defaults(opt);
                }
                if let Some(j) = self.conflict {
                    opt.prefs.swap_keys(self.row, j);
                }
                self.cancel_edit();
            }
            return Stay;
        }
        let moved = pointer != self.prev;
        self.prev = pointer;
        if !self.page.title() {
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
        let total = self.page.count();
        if tap(ArrowUp) {
            self.row = (self.row + total - 1) % total;
        }
        if tap(ArrowDown) {
            self.row = (self.row + 1) % total;
        }
        if !buttons.pressed(MouseButton::Left) {
            self.dragging = false;
        }
        if self.dragging {
            if let Some(p) = pointer {
                self.adjust(opt, 0, Some(p.x));
            }
            return Stay;
        }
        let hit = (0..total).find(|r| {
            let y = self.page.y(*r) as f32;
            let h = if self.page == Keys {
                14.
            } else if self.page == Motion {
                VIEW_ROW_HEIGHT as f32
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
        let activate = tap(Enter) || click && hit.is_some();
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
        assert_eq!(p.label(Counter), "F");
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Right);
        assert!(p.read(Counter, &default(), &mouse, true));
        let index = |name| BINDS.iter().position(|&(_, s)| s == name).unwrap() as u8;
        p.keys[Swap as usize] = index("F");
        p.keys[Fire as usize] = index("RMB");
        let legacy = serde_json::to_string(&p).unwrap();
        assert!(!legacy.contains("counter_key"));
        let old: Prefs = serde_json::from_str(&legacy).unwrap();
        assert!(old.valid());
        assert_eq!(old.label(Swap), "F");
        assert_ne!(old.label(Counter), "F");
        assert!(old.read(Fire, &default(), &mouse, true));
        assert!(!old.read(Counter, &default(), &mouse, true));
        assert_eq!(serde_json::to_string(&old).unwrap(), legacy);
    }
    #[test]
    fn remap_swap_save_and_reset_include_the_counter() {
        let mut p = Prefs::default();
        let other = p.assign(Counter as usize, p.key(Dash)).unwrap();
        assert_eq!(other, Dash as usize);
        p.swap_keys(Counter as usize, other);
        assert_eq!((p.label(Counter), p.label(Dash)), ("SPACE", "F"));
        assert!(!p.right_counter());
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
            assert!(!matches!(bind, K(KeyM | KeyT | KeyV | F2 | F3 | F4 | F6)));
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
