//! A 16:9 panel floats over the native view. Its drawings and mouse use
//! the same transform, even on a taller monitor. The camera fills the window.
use super::*;
use bevy::window::{Monitor, MonitorSelection, PrimaryMonitor, WindowMode, WindowPosition};

const SIZES: [(u32, u32); 5] = [
    (960, 540),
    (1280, 720),
    (1280, 800),
    (1600, 900),
    (1920, 1080),
];
const PANEL: Vec2 = Vec2::new(640., 360.);
#[derive(Debug, Clone, Copy)]
struct Fit {
    origin: Vec2,
    scale: f32,
}
impl Fit {
    fn new(size: Vec2) -> Self {
        let scale = (size / PANEL).min_element().max(0.001);
        let origin = ((size - scale * PANEL) * 0.5).round();
        Self { origin, scale }
    }
    fn pick(self, at: Vec2) -> Option<Vec2> {
        let p = (at - self.origin) / self.scale;
        (p.cmpge(Vec2::ZERO).all() && p.cmplt(PANEL).all()).then_some(p)
    }
}
pub(super) fn pointer(window: &Window) -> Option<Vec2> {
    let p = window.cursor_position()?;
    Fit::new(window.size()).pick(p)
}
#[derive(Component)]
pub(super) struct Overlay;
#[derive(Component)]
pub(super) struct Backdrop;
pub(super) fn fit(
    w: Single<Ref<Window>, With<PrimaryWindow>>,
    mut panel: Single<&mut Node, With<Overlay>>,
    mut matte: Single<&mut Visibility, With<Backdrop>>,
    b: Res<profile::Book>,
) {
    matte.set_if_neq(if b.title {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if w.is_changed() {
        let size = w.size().max(Vec2::ONE);
        let frame = Fit::new(size);
        let shift = frame.origin * 100. / size;
        panel.width = percent(100. - 2. * shift.x);
        panel.height = percent(100. - 2. * shift.y);
        panel.left = percent(shift.x);
        panel.top = percent(shift.y);
    }
}
#[derive(Default)]
pub(super) struct Screen {
    loaded: bool,
    pending: Option<u8>,
    rollback: Option<(WindowMode, UVec2, WindowPosition)>,
    pub stop_input: bool,
    pub seconds: f32,
    pub actual: UVec2,
}
impl Screen {
    pub(super) fn preview(&self) -> bool {
        self.pending.is_some()
    }
}
fn fits(w: u32, h: u32, monitor: UVec2) -> bool {
    w <= monitor.x && h + 40 <= monitor.y
}
fn size(id: u8, monitor: UVec2) -> (u32, u32) {
    let safe = SIZES
        .iter()
        .copied()
        .rev()
        .find(|&(w, h)| fits(w, h, monitor))
        .unwrap_or((
            monitor.x.clamp(640, 960),
            monitor.y.saturating_sub(40).clamp(360, 540),
        ));
    id.checked_sub(1)
        .and_then(|i| SIZES.get(i as usize).copied())
        .filter(|&(w, h)| fits(w, h, monitor))
        .unwrap_or(safe)
}
fn centered(origin: IVec2, monitor: UVec2, extent: UVec2) -> WindowPosition {
    WindowPosition::At(origin + (monitor.as_ivec2() - extent.as_ivec2()).max(IVec2::ZERO) / 2)
}
fn set(w: &mut Window, id: u8, monitor: UVec2, origin: IVec2) {
    if id == 6 {
        w.mode = WindowMode::BorderlessFullscreen(MonitorSelection::Current);
    } else {
        w.mode = WindowMode::Windowed;
        let (x, y) = size(id, monitor);
        w.resolution.set_physical_resolution(x, y);
        w.position = centered(origin, monitor, UVec2::new(x, y));
    }
}
pub(super) fn handle(
    mut book: ResMut<profile::Book>,
    mut opt: ResMut<Options>,
    mut w: Single<&mut Window, With<PrimaryWindow>>,
    monitors: Query<(&Monitor, Has<PrimaryMonitor>)>,
    clock: Res<Time<Real>>,
    k: Res<ButtonInput<KeyCode>>,
    f: Res<Fight>,
) {
    let point = match w.position {
        WindowPosition::At(top) => Some(top + w.physical_size().as_ivec2() / 2),
        _ => None,
    };
    let (screen_corner, desktop) = monitors
        .iter()
        .max_by_key(|(m, primary)| {
            let extent = IVec2::new(m.physical_width as i32, m.physical_height as i32);
            if point.is_some_and(|p| {
                p.cmpge(m.physical_position).all() && p.cmplt(m.physical_position + extent).all()
            }) {
                2
            } else {
                u8::from(*primary)
            }
        })
        .map_or((IVec2::ZERO, UVec2::new(2048, 1200)), |(m, _)| {
            (
                m.physical_position,
                UVec2::new(m.physical_width, m.physical_height),
            )
        });
    let can_change = (book.title || f.paused || f.ended())
        && !book.restoring
        && !book.desk.binding
        && !book.desk.reset
        && book.desk.conflict.is_none();
    let screen = &mut book.screen;
    screen.stop_input = false;
    screen.actual = w.physical_size();
    if !screen.loaded {
        screen.loaded = true;
        let choice = opt.prefs.display;
        if choice != 0 || !fits(w.physical_width(), w.physical_height(), desktop) {
            set(&mut w, choice, desktop, screen_corner);
        }
    }
    let resize = k.just_pressed(KeyCode::F10);
    let fill = k.just_pressed(KeyCode::F11);
    if let Some(id) = screen.pending {
        screen.stop_input = true;
        screen.seconds -= clock.delta_secs();
        if screen.seconds <= 0. || k.just_pressed(KeyCode::Escape) || !w.focused {
            if let Some((mode, dims, pos)) = screen.rollback.take() {
                w.mode = mode;
                w.resolution.set_physical_resolution(dims.x, dims.y);
                w.position = match pos {
                    WindowPosition::At(p) => WindowPosition::At(p),
                    _ => centered(screen_corner, desktop, dims),
                };
            }
            screen.pending = None;
            return;
        } else if k.just_pressed(KeyCode::Enter) {
            opt.prefs.display = id;
            screen.pending = None;
            screen.rollback = None;
            return;
        }
    }
    if !w.focused || !can_change || !(resize || fill) {
        return;
    }
    let current = screen.pending.unwrap_or(opt.prefs.display);
    let next = if fill {
        if matches!(w.mode, WindowMode::Windowed) {
            6
        } else {
            0
        }
    } else {
        (1..=5)
            .map(|d| 1 + ((current % 6 + d + 4) % 5))
            .find(|&id| {
                let (x, y) = SIZES[id as usize - 1];
                fits(x, y, desktop)
                    && (x != w.physical_width()
                        || y != w.physical_height()
                        || !matches!(w.mode, WindowMode::Windowed))
            })
            .unwrap_or(0)
    };
    screen
        .rollback
        .get_or_insert((w.mode, w.physical_size(), w.position));
    screen.stop_input = true;
    screen.pending = Some(next);
    screen.seconds = 10.;
    set(&mut w, next, desktop, screen_corner);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sight_pointer_and_panel_share_one_center_at_every_target_size() {
        for (x, y) in [
            (640, 360),
            (960, 540),
            (1280, 720),
            (1280, 800),
            (1600, 900),
            (1920, 1080),
            (2560, 1080),
            (3840, 2160),
            (1333, 768),
        ] {
            let dim = Vec2::new(x as f32, y as f32);
            let f = Fit::new(dim);
            assert!(f.pick(dim * 0.5).unwrap().distance(PANEL * 0.5) < 1.);
            assert!(f.pick(Vec2::splat(-1.)).is_none());
            for at in [
                Vec2::new(33., 286.),
                Vec2::new(355., 143.),
                Vec2::new(503., 267.),
            ] {
                assert!(f.pick(f.origin + at * f.scale).unwrap().distance(at) < 0.001);
            }
            if (x, y) == (1280, 800) {
                assert!(f.pick(Vec2::new(60., 27.)).is_none());
            }
        }
    }
    #[test]
    fn changing_monitors_never_restores_an_oversize_window() {
        assert_eq!(
            centered(IVec2::ZERO, UVec2::new(2048, 1200), UVec2::new(1920, 1080)),
            WindowPosition::At(IVec2::new(64, 60))
        );
        assert_eq!(size(5, UVec2::new(1440, 900)), (1280, 800));
        assert_eq!(size(0, UVec2::new(1920, 1080)), (1600, 900));
        assert_eq!(size(0, UVec2::new(2048, 1200)), (1920, 1080));
        assert_eq!(size(2, UVec2::new(1920, 1080)), (1280, 720));
    }
}
