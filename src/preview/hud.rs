//! One nearest-sampled, transparent 640 x 360 overlay. The centre mark always
//! brackets the same two middle pixels. Only the four outer hit ticks travel.
use super::*;
#[path = "compass.rs"]
mod compass;
#[path = "desk.rs"]
mod desk;
#[path = "dial.rs"]
mod dial;
#[path = "guide.rs"]
mod guide;
#[path = "optic.rs"]
mod optic;
#[path = "reward.rs"]
mod reward;
#[path = "title.rs"]
mod title;
use crate::menu::lettering::glyph;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use settings::Action::*;
pub(super) use title::title_pick;

// Show the longest outstanding lock, rounded up to tenths. A tap during
// the last combat tick is still too early, even at a high display rate.
fn fan_wait(f: &Fight) -> f32 {
    let remaining = f.supply.alt_cool[0]
        .max(f.fire)
        .max(f32::from(f.supply.loading) * DT)
        .max(tool::LOCK - f.swap_age);
    ((remaining - 1e-5) * 10.).ceil().max(0.) / 10.
}

// Only advertise a live, forward crossing in the approach lane. Use the
// viewer's heading, never a hard-coded screen direction for the waking eye.
pub(super) fn gate_hint(f: &Fight, player: &Transform) -> Option<(&'static str, bool)> {
    let pos = player.translation.xy();
    let front = (player.rotation * Vec3::X).xy();
    if front.x < 0.44 {
        return None;
    }
    for (i, g) in f.route.sheet.gates.iter().enumerate() {
        let d = g.x - pos.x;
        if f.route.opened[i]
            || !(0.0..=19.).contains(&d)
            || !(g.from_y - 0.8..=g.to_y + 0.8).contains(&pos.y)
        {
            continue;
        }
        let Some(j) = f.route.sheet.actors.iter().position(|a| a.wake == Some(i)) else {
            return Some(("", false));
        };
        let angle = front.angle_to(f.centers[j].xy() - pos);
        return Some((
            if angle.abs() > 2.62 {
                "BEHIND"
            } else if angle > 0.16 {
                "LEFT"
            } else if angle < -0.16 {
                "RIGHT"
            } else {
                "AHEAD"
            },
            true,
        ));
    }
    None
}
// A bend matters when it changes the player's course. A nearby grid
// sample inside the boarding ring is still a direction to the train.
// In a straight lane keep the distance tied to the train, not each post.
fn boarding_label(player: &Transform, mark: Vec2, exit: Vec2) -> String {
    const AHEAD: f32 = 0.17;
    let here = player.translation.xy();
    let route = mark - here;
    let goal = exit - here;
    let a = (player.rotation * Vec3::X).xy().angle_to(route);
    let guide = if a.abs() > 2.74 {
        "TURN BACK"
    } else if a > AHEAD {
        "LEFT"
    } else if a < -AHEAD {
        "RIGHT"
    } else {
        "AHEAD"
    };
    // A small correction can change the arrow. Only a turn into another
    // eighth of the compass should swap the destination on the sign.
    let bend = mark.distance(exit) > episode::BOARD_RADIUS
        && goal.angle_to(route).abs() > std::f32::consts::FRAC_PI_8;
    if bend {
        format!(
            "TO TRAIN  /  {guide}  /  {:.0} M TO BEND",
            route.length().ceil()
        )
    } else {
        format!(
            "BOARD  /  {guide}  /  {:.0} M",
            // Boarding happens on entry. Never count down to zero while
            // the player still needs to take a step.
            (goal.length() - episode::BOARD_RADIUS).max(1.)
        )
    }
}
fn bearing(player: &Transform, source: Vec3) -> &'static str {
    let front = (player.rotation * Vec3::X).xy();
    let d = source.xy() - player.translation.xy();
    if d.dot(front) < -d.length() * 0.72 {
        "BEHIND"
    } else if front.angle_to(d).abs() < 0.20 {
        "AHEAD"
    } else if d.dot(front.perp()) > 0. {
        "LEFT"
    } else {
        "RIGHT"
    }
}

fn crew_line(f: &Fight, player: &Transform, i: usize, action: &str) -> String {
    // The bearing belongs to the source, not a mortar mark left on the floor.
    let name = hunt::NAMES[f.hunt.id[i] as usize];
    let dir = bearing(player, f.centers[i]);
    format!("{name} {dir}  /  {action}")
}

fn hunt_notice(f: &Fight) -> Option<(usize, &'static str)> {
    // Protect the last fifth of a second before a strike. A new release
    // outranks an early tell, which in turn outranks a lingering hazard.
    let (_, _, i) = (0..MAX_FOES)
        .filter(|&i| f.active(i) && f.supply.pin[i] <= 0.)
        .filter_map(|i| {
            if f.timers[i] <= 0.60 {
                let left = f.timers[i] * if f.route.support.longer_tells { 2. } else { 1. };
                Some((if left <= 0.20 { 0 } else { 2 }, left, i))
            } else {
                f.attack_age(i)
                    .map(|age| (if age < 0.32 { 1 } else { 3 }, age, i))
            }
        })
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)))?;
    let warning = f.timers[i] <= 0.60;
    // The round counter increments on release. Odd rounds are rams.
    let round = f.hunt.actors[i].rounds.wrapping_add(u16::from(warning));
    let (tell, release) = match f.hunt.id[i] {
        1 => ("SET TO LUNGE", "LUNGES"),
        2 => ("SET TO RUSH", "RUSHES"),
        3 => ("WAVE BUILDING", "GROUND WAVE"),
        4 => ("BLADES RAISED", "BLADES SWEEP"),
        5 => ("SPARKS SPLIT", "FIRES PAIR"),
        13..=15 => ("LINES UP SHOT", "FIRES BOLT"),
        6 => ("SET TO DIVE", "DIVES"),
        7 => ("MARKS FLOOR", "ASH ON FLOOR"),
        9 if f.hunt.actors[i].locked => ("BEAM LOCKED", "BEAM FIRED"),
        9 => ("TRACKING", "BEAM FIRED"),
        10 => ("TORCH HEATING", "TORCH SWEEPS"),
        11 => ("CHAIN READY", "THROWS CHAIN"),
        12 => ("AIMS MORTAR", "MORTAR STRIKE"),
        16 if !round.is_multiple_of(2) => ("SET TO RAM", "RAMS"),
        8 | 16 => ("VOLLEY READY", "FIRES VOLLEY"),
        _ => return None,
    };
    Some((i, if warning { tell } else { release }))
}

fn split(t: f32, previous: Option<f32>) -> String {
    let Some(last) = previous else {
        return "FIRST CLEAR   /   ROOM TIME SAVED".to_string();
    };
    let d = ((t - last) * 120.).round() as i32;
    if d == 0 {
        "MATCHED YOUR BEST".to_string()
    } else if d < 0 {
        format!("NEW BEST   /   {:.2} S FASTER", -(d as f32) / 120.)
    } else {
        format!("BEST {last:.2} S   /   +{:.2} S", d as f32 / 120.)
    }
}
const W: i32 = 640;
const H: i32 = 360;
use super::press::{
    BLACK, BONE, DUSK, EDGE, EDITIONS, Ink, LIGHT, MIST, MOON, Palette, SHADE, SIGNAL,
};
#[derive(Resource)]
pub(super) struct Panel(Handle<Image>);
pub(super) fn setup(mut cmds: Commands, mut images: ResMut<Assets<Image>>) {
    let mut canvas = Image::new_fill(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    canvas.sampler = ImageSampler::nearest();
    let image = images.add(canvas);
    cmds.spawn((
        screen::Backdrop,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgb_u8(12, 12, 16)),
        BorderColor::all(Color::srgb_u8(12, 12, 16)),
        GlobalZIndex(-2),
    ));
    cmds.spawn((
        screen::Overlay,
        ImageNode::new(image.clone()),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
    ));
    cmds.insert_resource(Panel(image));
}
struct Draw<'a>(&'a mut [u8], Palette, bool);
impl Draw<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, ink: Ink) {
        let ink = self.1.rgba(ink);
        for y in y.max(0)..(y + h).min(H) {
            for x in x.max(0)..(x + w).min(W) {
                let k = ((y * W + x) * 4) as usize;
                self.0[k..k + 4].copy_from_slice(&ink);
            }
        }
    }
    fn line(&mut self, a: IVec2, b: IVec2, ink: Ink) {
        let delta = b - a;
        let n = delta.abs().max_element().max(1);
        for j in 0..=n {
            let p = a + delta * j / n;
            self.rect(p.x, p.y, 1, 1, ink);
        }
    }
    fn print(&mut self, x: i32, y: i32, s: &str, k: i32, c: Ink) {
        for (i, ch) in s.chars().enumerate() {
            let letter = match ch {
                '+' => [0, 8, 8, 62, 8, 8, 0, 0],
                '>' => [0, 32, 16, 8, 4, 8, 16, 32],
                '<' => [0, 4, 8, 16, 32, 16, 8, 4],
                _ => glyph(ch),
            };
            for (row, line) in letter.iter().enumerate() {
                for col in 0..7 {
                    if (line & (64 >> col)) != 0 {
                        // Letter cells stay eight pixels wide. Larger type uses
                        // eleven rows, so a custom key never changes the column.
                        let scale = |r: i32| {
                            if self.2 && k == 1 {
                                (r * 11 + 4) / 8 - 2
                            } else {
                                r * k
                            }
                        };
                        let top = scale(row as i32);
                        self.rect(
                            x + (i as i32 * 8 + col) * k,
                            y + top,
                            k,
                            scale(row as i32 + 1) - top,
                            c,
                        );
                    }
                }
            }
        }
    }
    fn centered(&mut self, y: i32, s: &str, k: i32, c: Ink) {
        let x = W / 2 - (s.len() as i32 * 4 * k);
        self.print(x + 1, y + 1, s, k, BLACK);
        self.print(x, y, s, k, c);
    }

    fn label(&mut self, y: i32, s: &str, c: Ink) {
        let half = (s.len() as i32 * 4) + 7;
        for dy in 0..16 {
            self.rect(320 - half + (15 - dy) / 3, y - 4 + dy, half * 2, 1, BLACK);
        }
        self.centered(y, s, 1, c);
    }
    // Eight miniature engravings. The silhouettes remain distinct even with
    // alternate inks: cylinder, claw, rack, fins, coils, saw, rails and horn.
    fn engraving(&mut self, slot: usize, at: IVec2, face: Ink, metal: Ink) {
        let (x, y) = (at.x, at.y);
        let point = |dx, dy| (x + dx, y + dy);
        let pt = |dx, dy| IVec2::new(x + dx, y + dy);
        match slot {
            7 => {
                self.cut(
                    &[point(-15, -4), point(-6, -1), point(-13, 10), point(-21, 9)],
                    face,
                );
                self.rect(x - 12, y - 6, 29, 6, face);
                self.rect(x + 11, y - 8, 4, 2, metal);
                self.rect(x + 16, y - 6, 4, 7, metal);
                self.disk(x - 6, y - 2, 7, BLACK);
                self.disk(x - 6, y - 2, 6, metal);
                self.disk(x - 6, y - 2, 2, BLACK);
                self.line(pt(-17, 7), pt(-13, 2), BLACK);
                self.rect(x + 1, y - 4, 14, 1, BLACK);
            }
            1 => {
                self.cut(
                    &[point(-22, 1), point(-7, -5), point(-2, -1), point(-20, 8)],
                    face,
                );
                self.rect(x - 10, y - 5, 26, 6, face);
                self.rect(x + 1, y + 2, 13, 3, metal);
                self.rect(x - 6, y - 6, 7, 7, metal);
                self.line(pt(-4, -5), pt(-4, -1), BLACK);
                self.rect(x + 17, y - 5, 3, 11, metal);
                self.cut(
                    &[point(20, 5), point(13, 10), point(9, 5), point(14, 7)],
                    metal,
                );
            }
            2 => {
                self.rect(x - 19, y - 5, 25, 7, face);
                self.rect(x + 5, y - 3, 13, 3, metal);
                self.cut(&[point(15, -5), point(23, -2), point(15, 1)], face);
                self.cut(
                    &[point(-15, 1), point(-8, 1), point(-12, 9), point(-18, 9)],
                    face,
                );
                for dx in [-7, -3, 1, 5] {
                    self.rect(x + dx, y + 2, 2, 6, metal);
                    self.rect(x + dx, y - 9, 2, 4, metal);
                    self.rect(x + dx, y - 4, 1, 4, BLACK);
                }
            }
            3 => {
                self.cut(
                    &[
                        point(-20, -10),
                        point(-7, -4),
                        point(-7, 4),
                        point(-20, 10),
                        point(-17, 0),
                    ],
                    metal,
                );
                self.rect(x - 14, y - 5, 25, 11, face);
                self.cut(&[point(10, -6), point(22, 0), point(10, 6)], metal);
                for dx in [-11, 7] {
                    self.rect(x + dx, y - 5, 2, 11, BLACK);
                }
                self.rect(x - 7, y + 2, 12, 2, metal);
            }
            4 => {
                self.rect(x - 22, y - 1, 33, 3, face);
                for (dx, r) in [(-15, 4), (-9, 6), (-2, 9), (5, 6)] {
                    self.rect(x + dx - 1, y - r, 4, r * 2 + 1, metal);
                    self.rect(x + dx, y - r + 2, 1, 2, face);
                }
                self.cut(
                    &[
                        point(18, -10),
                        point(10, 1),
                        point(16, 1),
                        point(12, 10),
                        point(23, -2),
                        point(17, -2),
                    ],
                    face,
                );
            }
            5 => {
                self.rect(x - 21, y - 3, 17, 7, face);
                self.rect(x - 16, y - 6, 10, 2, metal);
                self.disk(x + 4, y, 9, face);
                for j in 0..8 {
                    let (dx, dy) = (j as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                    let radial = Vec2::new(dx, -dy);
                    let tooth = |r: f32, w: f32| {
                        let v = pt(4, 0) + (radial * r + radial.perp() * w).round().as_ivec2();
                        (v.x, v.y)
                    };
                    self.cut(&[tooth(7., -3.), tooth(12., 2.), tooth(7., 2.)], face);
                }
                self.disk(x + 4, y, 6, BLACK);
                self.disk(x + 4, y, 4, metal);
                self.disk(x + 4, y, 1, BLACK);
            }
            6 => {
                self.cut(
                    &[point(-22, 5), point(-14, -4), point(-9, -4), point(-13, 6)],
                    metal,
                );
                for dy in [-5, 3] {
                    self.rect(x - 12, y + dy, 33, 3, face);
                    self.rect(x + 17, y + dy, 2, 3, metal);
                }
                self.rect(x - 11, y - 6, 7, 13, metal);
                self.rect(x - 3, y, 23, 1, metal);
                self.rect(x - 9, y - 4, 2, 9, BLACK);
            }
            _ => {
                self.cut(
                    &[
                        point(-11, 1),
                        point(14, -11),
                        point(23, -9),
                        point(19, -4),
                        point(-9, 8),
                    ],
                    face,
                );
                self.cut(
                    &[point(-9, 5), point(22, -9), point(19, -4), point(-9, 8)],
                    metal,
                );
                self.line(pt(-8, 2), pt(13, -8), BLACK);
                self.cut(
                    &[point(-16, -1), point(-12, -2), point(-5, 9), point(-8, 11)],
                    metal,
                );
                self.cut(
                    &[point(-22, 7), point(-13, 3), point(-11, 6), point(-20, 11)],
                    face,
                );
                self.rect(x - 13, y + 3, 4, 3, BLACK);
            }
        }
    }

    fn keycap(&mut self, x: i32, y: i32, label: &str, lit: bool) {
        let w = 8 * label.len() as i32;
        self.rect(
            x - w / 2 - 4,
            y - 4,
            w + 8,
            15,
            if lit { BONE } else { BLACK },
        );
        self.print(x - w / 2, y, label, 1, if lit { BLACK } else { BONE });
    }
    fn equipped(&mut self, slot: usize, pref: &settings::Prefs) {
        let action = settings::SLOTS[slot];
        let key = pref.label(action);
        let left = 628 - (action.name().len() + key.len()) as i32 * 8 - 25;
        self.cut(
            &[(left, 327), (632, 327), (632, 352), (left - 10, 352)],
            BLACK,
        );
        self.rect(left, 327, 632 - left, 1, press::BRONZE);
        self.keycap(left + 7 + 4 * key.len() as i32, 336, key, true);
        self.print(
            622 - 8 * action.name().len() as i32,
            336,
            action.name(),
            1,
            BONE,
        );
    }
    // Keep the entire receipt over the dash feathers, outside the
    // scope and the ejection path. A crate can pay out mid-reload.
    fn supply_ticket(&mut self, flash: supply::Flash, gain: u8) {
        use supply::Flash;
        let (title, line) = match flash {
            Flash::Dodge if gain == 0 => ("PERFECT DODGE", "AMMO FULL".to_owned()),
            Flash::Dodge => ("PERFECT DODGE", format!("+{gain} AMMO")),
            Flash::Pickup => ("SUPPLY", format!("+{gain} AMMO")),
            Flash::Empty => ("EMPTY", "DODGE OR CRATE".to_owned()),
            Flash::Latch => ("HOOKED", String::new()),
            Flash::Parry => return,
        };
        let w = 22 + 8 * title.len().max(line.len()) as i32;
        let y = if line.is_empty() { 268 } else { 253 };
        self.cut(&[(7, y), (w + 7, y), (w, 286), (7, 286)], BLACK);
        self.rect(7, y, 2, 286 - y, press::HONEY);
        self.print(14, y + 5, title, 1, MOON);
        self.print(14, 273, &line, 1, press::HONEY);
    }

    fn ammunition(&mut self, f: &Fight, opt: &Options) {
        use supply::Flash;
        let s = &f.supply;
        let i = f.weapon_slot();
        let k = |a| opt.prefs.label(a);
        let action = settings::SLOTS[sword::slot(i)];
        let clip = if i == SHRIKE {
            format!("{} CUT", k(Fire))
        } else if s.held_loading(i) > 0 {
            format!("LOAD {:02}", (s.phase(i) * 100.) as u8)
        } else if s.seated > 0. {
            format!("READY  {}", s.ammo(i))
        } else if s.mag[i] == 0 && s.limited && s.reserve[i] == 0 {
            "EMPTY".into()
        } else if s.mag[i] == 0 {
            format!("{} LOAD", k(Reload))
        } else {
            s.ammo(i)
        };
        let x = 622 - (action.name().len() + k(action).len()) as i32 * 8 - 40;
        let left = x - 8 * clip.len() as i32 - 14;
        self.cut(
            &[(left, 327), (x, 327), (x - 10, 352), (left - 10, 352)],
            BLACK,
        );
        self.print(
            left + 3,
            336,
            &clip,
            1,
            if s.mag[i] == 0 { SIGNAL } else { press::HONEY },
        );
        if s.held_loading(i) > 0 {
            self.rect(
                left - 5,
                348,
                ((x - left - 8) as f32 * s.phase(i)) as i32,
                2,
                press::HONEY,
            )
        }
        let status = |key, what: &str, t: f32| {
            if t <= 0. {
                format!("{} {}", k(key), what)
            } else {
                format!("{} {:.1}", k(key), t)
            }
        };
        let hook = if f.rack.casting() {
            format!("{} CUT", k(Hook))
        } else {
            status(Hook, "HOOK", f.rack.hook_cool)
        };
        // The small brass ratchet follows the left wrist. It disappears
        // once the normal HOOK label and the latch confirm readiness.
        if f.rack.casting() || f.rack.hook_cool > 0. {
            let filled = (f.rack.spool() * 30.).round() as i32;
            self.rect(170, 298, 39, 7, BLACK);
            for j in 0..6 {
                let x = 172 + 6 * j;
                self.rect(x, 300, 5, 3, DUSK);
                if filled > 5 * j {
                    self.rect(x, 300, (filled - 5 * j).min(5), 3, press::HONEY);
                }
            }
        }
        let cooldown = if i == SHRIKE {
            f32::from(f.guard.cooldown) * DT
        } else if i == 0 {
            fan_wait(f)
        } else {
            s.alt_cool[i]
        };
        let empty = i == 0 && s.mag[0] == 0 && s.loading == 0;
        let ability = if empty {
            format!("{} EMPTY", k(Ability))
        } else {
            status(Ability, rack::MOVES[i], cooldown)
        };
        let x = 622 - 8 * (ability.len() + hook.len()) as i32 - 18;
        self.rect(x - 7, 304, 639 - x, 19, BLACK);
        self.print(
            x,
            310,
            &hook,
            1,
            if f.rack.hook_cool > 0. { MOON } else { LIGHT },
        );
        self.print(
            622 - 8 * ability.len() as i32,
            310,
            &ability,
            1,
            if empty || cooldown > 0. {
                MOON
            } else {
                press::HONEY
            },
        );
        if s.age < 0.7 && s.flash != Flash::Parry {
            self.supply_ticket(s.flash, s.gain);
            if !opt.calm
                && opt.prefs.streaks
                && s.age < 0.24
                && matches!(s.flash, Flash::Dodge | Flash::Latch)
            {
                let t = ease(s.age / 0.24);
                for side in [-1, 1] {
                    for j in 0..3 {
                        let x = 320 + side * (38 + j * 12 + (t * 102.) as i32);
                        let y = 179 - 9 * j;
                        let n = (16. * (1. - t)) as i32;
                        self.cut(
                            &[(x, y), (x + side * n, y - 7), (x + side * 2, y + 5)],
                            if j == 0 { press::HONEY } else { BONE },
                        );
                    }
                }
            }
        }
    }
    fn large_sight(&mut self, opt: &Options) {
        if opt.prefs.large_sight {
            for dx in [-1, 1] {
                self.rect(318 + dx * 13, 178, 5, 4, BLACK);
                self.rect(319 + dx * 13, 179, 3, 2, BONE);
            }
            self.rect(318, 178, 4, 4, BONE);
        }
    }
    fn aim(&mut self, f: &Fight, calm: bool) {
        let (x, y) = (319, 179);
        self.rect(x - 1, y - 1, 4, 4, BLACK);
        self.rect(x, y, 2, 2, BONE);
        let pull = if calm {
            0
        } else {
            (tail(f.fire_age, 0.12) * 2.).round() as i32
        };
        let focal = H as f32 * 0.5 / (0.5 * PerspectiveProjection::default().fov).tan();
        let gap = pull + (f.rifle_spread() * focal).round() as i32;
        for s in [-1, 1] {
            let r = if s < 0 { 312 - gap } else { 325 + gap };
            self.rect(r - 1, y - 1, 5, 3, BLACK);
            self.rect(r, y, 3, 1, MOON);
        }
        self.hit_ticks(f, calm);
    }
    fn hit_ticks(&mut self, f: &Fight, calm: bool) {
        let (x, y) = (319, 179);
        // Brass tabs under the sight mirror the number of cases a shot
        // can reach. Leave the centre dot and both scope axes untouched.
        for i in 0..i32::from(f.choir.aligned) {
            let at = x + 7 * i - if f.choir.aligned == 2 { 5 } else { 2 };
            self.rect(at - 1, y + 12, 7, 5, BLACK);
            self.rect(at, y + 13, 5, 3, press::HONEY);
            self.rect(at + 1, y + 13, 3, 1, BONE);
        }
        if f.choir.notice > 0. {
            self.label(137, f.choir.trick.name(), press::HONEY);
        }
        if f.hit > 0. {
            for s in [-1, 1] {
                let offset = if calm {
                    5
                } else {
                    (5. + (0.13 - f.hit) * 38.) as i32
                };
                for v in [-1, 1] {
                    for j in offset..offset + 5 {
                        self.rect(
                            x + s * j,
                            y + v * j,
                            2,
                            2,
                            if f.hit > 0.03 { BONE } else { LIGHT },
                        );
                    }
                }
            }
        }
    }
    fn guard_sight(&mut self, f: &Fight, opt: &Options) {
        use counter::Signal::*;
        let g = &f.guard;
        let caught = g
            .contact
            .is_some_and(|(t, _)| f.age - t < 0.29 && g.raised_at.is_none_or(|a| t >= a));
        if g.signal == Quiet && g.cooldown == 0 && !caught {
            if f.rack.obstructed && f.mechanism_age() < 0.52 && !f.drill {
                self.label(210, "BARREL BLOCKED", press::HONEY);
            }
            return;
        }
        let open = g.open > 0;
        let bright = caught || open || g.signal == Now;
        let ink = if caught {
            BONE
        } else if bright {
            press::SUN
        } else {
            MOON
        };
        // Paired cut feathers pinch inward on the first useful press. There
        // is always clear space for the large reticle, even at full extension.
        let reach = if opt.calm {
            22
        } else if caught {
            28
        } else if bright {
            19
        } else {
            26
        };
        for s in [-1, 1] {
            let at = |r| if s < 0 { 319 - r } else { 320 + r };
            if g.signal != Quiet || caught || open {
                let x = at(reach);
                self.cut(
                    &[
                        (x - s * 2, 182),
                        (x + s * 3, 174),
                        (x + s * 14, 170),
                        (x + s * 6, 181),
                    ],
                    BLACK,
                );
                self.cut(
                    &[
                        (x, 180),
                        (x + s * 4, 175),
                        (x + s * 11, 173),
                        (x + s * 4, 180),
                    ],
                    ink,
                );
                if bright {
                    self.line(IVec2::new(x + s, 183), IVec2::new(x + s * 7, 182), BONE);
                }
            }
            if g.cooldown > 0 && !caught {
                let frac = if open {
                    f32::from(g.open) / f32::from(counter::OPEN)
                } else {
                    1. - f32::from(g.cooldown) / f32::from(counter::RECOVER - counter::OPEN)
                };
                let width = (frac * 16.).round() as i32;
                self.rect(at(2).min(at(17)) - 1, 198, 18, 4, BLACK);
                if width > 0 {
                    self.rect(at(2).min(at(1 + width)), 199, width, 2, ink);
                }
            }
        }
        if caught {
            self.label(210, "RETURN", BONE);
        } else if (f.drill || opt.prefs.tutorial) && g.signal == Now {
            let prompt = if f.holding_blade() {
                format!("{}  PARRY", opt.prefs.label(Ability))
            } else {
                format!("{}  DRAW", opt.prefs.label(Primary))
            };
            self.label(210, &prompt, SIGNAL);
        }
    }

    fn title_plate(&mut self, s: &screen::Screen) {
        self.rect(116, 109, 408, 1, MOON);
        self.rect(116, 239, 408, 1, MOON);
        self.feather(130, 131, 1.);
        self.feather(487, 131, 1.);
        self.centered(134, &format!("{} X {}", s.actual.x, s.actual.y), 2, BONE);
        self.button(152, 318, 173, "ENTER KEEP", true);
        self.button(322, 488, 173, "ESC UNDO", false);
        self.print(196, 194, "F10 SIZE", 1, MOON);
        self.print(336, 194, "F11 FULL SCREEN", 1, MOON);
        self.centered(
            219,
            &format!("RESTORING IN {} S", s.seconds.ceil() as i32),
            1,
            SIGNAL,
        );
    }
    fn number(&mut self, mut x: i32, y: i32, s: &str, c: Ink) {
        // Compressed station numerals, with a square counter at the waist.
        const NUM: [[u8; 9]; 10] = [
            [14, 27, 27, 27, 27, 27, 27, 27, 14],
            [6, 14, 6, 6, 6, 6, 6, 6, 15],
            [14, 27, 3, 3, 6, 12, 24, 24, 31],
            [30, 3, 3, 3, 14, 3, 3, 3, 30],
            [3, 7, 15, 27, 27, 31, 3, 3, 3],
            [31, 24, 24, 24, 30, 3, 3, 3, 30],
            [14, 24, 24, 24, 30, 27, 27, 27, 14],
            [31, 3, 3, 6, 6, 12, 12, 12, 12],
            [14, 27, 27, 27, 14, 27, 27, 27, 14],
            [14, 27, 27, 27, 15, 3, 3, 3, 14],
        ];
        for digit in s.bytes() {
            for (j, &mask) in NUM[(digit - b'0') as usize].iter().enumerate() {
                for k in 0..5 {
                    if mask & (16 >> k) != 0 {
                        self.rect(x + 2 * k, y + 2 * j as i32, 2, 2, c)
                    }
                }
            }
            x += 13;
        }
    }
    fn feather(&mut self, x: i32, y: i32, fill: f32) {
        let tip = IVec2::new(x + 19, y);
        for layer in 0..2 {
            let at = IVec2::new(x + layer, y + layer);
            for k in 0..19 {
                let p = at + IVec2::new(18 - k, k);
                let w = if k < 4 { k + 1 } else { (15 - k).clamp(0, 5) };
                let c = if (k as f32) >= 19. * (1. - fill) {
                    MOON
                } else {
                    MIST
                };
                self.line(p, p - IVec2::new(w, 0), c);
                if ![7, 8, 11, 12].contains(&k) {
                    self.line(p, p + IVec2::new(w, 0), c);
                }
            }
        }
        self.line(
            tip - IVec2::new(19, -20),
            tip - IVec2::new(6, -6),
            if fill > 0.05 { MOON } else { MIST },
        );
    }
    fn vitals(&mut self, f: &Fight) {
        if f.drill {
            self.cut(&[(0, 309), (158, 309), (135, 360), (0, 360)], BLACK);
            self.print(14, 318, "SIGNAL DRILL", 1, MOON);
            for k in 0..3 {
                self.feather(
                    13 + k * 23,
                    331,
                    if f.hp[k as usize] == 0 { 1. } else { 0. },
                );
            }
            self.print(95, 337, &format!("{}/3", f.guard.hits), 1, BONE);
            return;
        }
        let hp = f.hull.to_string();
        let hue = if f.hull <= 20 {
            SIGNAL
        } else if f.repair_age < 0.7 {
            LIGHT
        } else {
            MOON
        };
        // A clipped ticket keeps the dial and sleeve from reading as charge.
        // Anchor both feathers even when the hull loses a digit.
        self.cut(
            &[(7, 328), (11, 324), (112, 324), (86, 353), (7, 353)],
            BLACK,
        );
        self.number(53 - 13 * hp.len() as i32, 330, &hp, hue);
        let x = 59;
        // Two blades make one dash symbol. The charge fills from left to right.
        let charge = 2. * sat(1. - f.dash / DASH);
        self.feather(x, 328, sat(charge));
        self.feather(x + 21, 328, sat(charge - 1.));
        if f.repair_age < 1.38 {
            let y = 315 - (ease(f.repair_age / 0.55) * 7.) as i32;
            let s = format!("+{} REPAIR", f.repairs);
            self.print(15, y + 1, &s, 1, BLACK);
            self.print(14, y, &s, 1, LIGHT);
        }
    }
    fn direction(&mut self, f: &Fight, front: Vec2, calm: bool) {
        let alert = |d: Vec2| Vec2::new(-d.dot(front.perp()), -d.dot(front)).normalize_or_zero();
        let mut mark = |d: Vec2, r: Vec2, w: f32, size: i32| {
            let p = IVec2::new(320, 180) + (d * r).as_ivec2();
            let wing = (d.perp() * w).as_ivec2();
            for j in 0..=size {
                let q = p + (d * (w - j as f32)).as_ivec2();
                self.line(p - wing, q, SIGNAL);
                self.line(p + wing, q, SIGNAL);
            }
        };
        if f.damage > 0. {
            // A pressure vent has no horizontal bearing. Point down to the
            // grate underfoot instead of painting a red point over the sight.
            let direction = if f.hit_dir == Vec2::ZERO {
                Vec2::Y
            } else {
                alert(f.hit_dir)
            };
            mark(direction, Vec2::new(91., 65.), 11., 4);
        }
        if !f.started || f.ended() {
            return;
        }
        for i in 0..MAX_FOES {
            if !f.active(i) || f.timers[i] > 0.60 {
                continue;
            }
            let dir = alert(-Vec2::from_angle(f.facing[i]));
            if dir.y < -0.78 {
                continue;
            }
            let scale = if calm {
                1.
            } else {
                0.7 + 0.38 * rig::windup(f, i)
            };
            mark(dir, Vec2::new(151., 103.), 7. * scale, 2)
        }
    }
    // Tapered lines stay outside the sight, with their vanishing point biased
    // toward travel. The outgoing fan is light. Damage comes IN from its source.
    fn sliver(&mut self, tip: Vec2, base: Vec2, w: f32, c: Ink) {
        let n = (base - tip).perp().normalize_or_zero() * w;
        let points = [tip, base + n, base - n].map(|v| v.round().as_ivec2().into());
        self.cut(&points, c);
    }
    // Broken ink along the struck edge. The grain is fixed on the paper:
    // only the width of the band recedes, with no cycling noise or full flash.
    fn bruise(&mut self, f: &Fight, front: Vec2, opt: &Options) {
        if f.damage <= 0. || opt.calm || !opt.prefs.flashes || f.paused || f.ended() {
            return;
        }
        let source = if f.hit_dir == Vec2::ZERO {
            Vec2::Y
        } else {
            Vec2::new(-f.hit_dir.dot(front.perp()), -f.hit_dir.dot(front))
        };
        let pressure = ease(f.damage / 0.38);
        for (face, span) in [
            (Vec2::NEG_Y, W),
            (Vec2::Y, W),
            (Vec2::NEG_X, H),
            (Vec2::X, H),
        ] {
            let force = face.dot(source).max(0.);
            if force < 0.01 {
                continue;
            }
            for a in 0..span {
                let along = (a as f32 + 0.5) * 2. / span as f32 - 1.;
                let bias = if span == W { source.x } else { source.y };
                let falloff = (1. - (along - bias).abs() * 0.72).max(0.);
                let nick = ((a / 7 * 37 + a / 13 * 19).rem_euclid(17)) as f32;
                let extent = (15. + nick) * pressure * force * falloff;
                for z in 0..extent as i32 {
                    let hatch = (a + z * 2).rem_euclid(11);
                    let grain = ((a * 39 + z * 71 + (a ^ (z * 5)) * 11).rem_euclid(29)) as f32;
                    let density = 1. - z as f32 / extent;
                    if grain > 28. * density || hatch == 0 {
                        continue;
                    }
                    let ink = if z < 2 || hatch < 4 {
                        BLACK
                    } else if hatch < 7 {
                        press::SUN
                    } else {
                        press::LIVERY
                    };
                    let (x, y) = if span == W {
                        (a, if face.y < 0. { z } else { H - 1 - z })
                    } else {
                        (if face.x < 0. { z } else { W - 1 - z }, a)
                    };
                    self.rect(x, y, 1, 1, ink);
                }
            }
        }
    }

    fn speed(&mut self, f: &Fight, front: Vec2, flashes: bool) {
        let c = Vec2::new(319.5, 179.5);
        let edge = |a: f32| {
            let u = Vec2::from_angle(a);
            u / u.abs().max_element() * Vec2::new(321., 181.)
        };
        if f.flight.wall != Vec2::ZERO {
            // A few hot filings on the contact side. Never cover the crosshair.
            let side = f.flight.wall.dot(front.perp());
            let flip = if side.abs() < 0.15 { 1. } else { side.signum() };
            for i in 0..7 {
                let t = (f.age * 4.2 + i as f32 * 0.37).fract();
                let base = Vec2::new(
                    319.5 + flip * (318. - t * (18. + (i * 7 % 25) as f32)),
                    282. - (i * 31 % 88) as f32 - t * 54.,
                );
                let end = base + Vec2::new(-flip * (3. + i as f32), -7.) * (1. - t);
                self.sliver(
                    end,
                    base,
                    1.8 * (1. - t),
                    if i % 3 == 0 { press::HONEY } else { MOON },
                );
            }
        }
        if f.dash_age < 0.249 {
            let time = f.dash_age;
            let turn = -front.perp().dot(f.dash_dir);
            let vanishing = c + Vec2::new(turn * 96., 0.);
            let weight = 0.29 + 0.71 * ease(time / 0.038);
            for k in 0..44 {
                let end = c + edge(2.399963 * k as f32 + 0.12 * turn);
                let u = tail(
                    (time - 0.032).max(0.),
                    0.161 + ((k * 17) % 7) as f32 * 0.009,
                );
                let length = (0.105 + 0.022 * ((k * 17) % 14) as f32) * u * weight;
                if length < 0.015 {
                    continue;
                }
                let a = end.lerp(vanishing, length);
                let b = end.lerp(vanishing, 0.013 * (k % 5) as f32);
                if (b - a).dot(end - vanishing) < 0. {
                    continue;
                }
                let w = (1.61 + (k % 4) as f32 * 1.17) * weight * u;
                let ink = match k % 6 {
                    0 => press::LIVERY,
                    1 | 3 => MOON,
                    2 => EDGE,
                    _ => DUSK,
                };
                self.sliver(a, b, w, ink);
                if k % 4 == 0 {
                    let off = (end - c).perp().normalize_or_zero() * 5.;
                    self.line((a + off).as_ivec2(), (b + off).as_ivec2(), MOON);
                }
            }
        }
        if flashes && f.damage > 0. {
            let d = if f.hit_dir == Vec2::ZERO {
                Vec2::Y
            } else {
                Vec2::new(-f.hit_dir.dot(front.perp()), -f.hit_dir.dot(front))
            };
            let age = 0.38 - f.damage;
            let off = d.to_angle();
            let strength = tail(age, 0.38);
            for k in -9i32..=9 {
                let r = k as f32 / 9.;
                let jitter = ((k * 19).rem_euclid(11) as f32 / 10.).powi(2);
                let dir = edge(off + r * 1.19);
                let length = (0.046 + 0.18 * jitter) * strength * (1. - r * r * 0.62);
                let a = c + dir * (1. - length);
                let b = c + dir * 1.09;
                let w = (4. + jitter * 10.) * strength;
                self.sliver(
                    a,
                    b,
                    w,
                    if k % 3 == 0 {
                        press::SUN
                    } else {
                        press::LIVERY
                    },
                );
                if k % 3 == 1 {
                    self.sliver(a.lerp(b, 0.25), b, w * 0.55, BLACK);
                }
            }
        }
        if (0.214..0.69).contains(&f.repair_age) {
            let t = (f.repair_age - 0.214) / 0.476;
            for k in 0..9 {
                let u = ease((t - 0.039 * k as f32) / 0.69);
                let goal = Vec2::new(41., 337.);
                let start = Vec2::new(-6. + 16. * k as f32, 259. + 13. * k as f32);
                let tip = start.lerp(goal, u);
                let len = (std::f32::consts::PI * u).sin() * 23.;
                let base = tip + (start - goal).normalize_or_zero() * len;
                if len > 0.5 {
                    self.sliver(
                        tip,
                        base,
                        2.4,
                        if k % 3 == 0 { press::LIVERY } else { BONE },
                    );
                }
            }
        }
    }

    fn tally(&mut self, f: &Fight, calm: bool) {
        let size = f.crew_size();
        let since = (0..size)
            .filter(|&i| f.hp[i] == 0)
            .map(|i| f.busted[i])
            .fold(f32::INFINITY, f32::min);
        if since > 1.17 {
            return;
        }
        let count = f.hp[..size].iter().filter(|&&hp| hp == 0).count();
        let arrive = if calm {
            1.
        } else {
            ease(since / 0.096) * tail((since - 0.93).max(0.), 0.24)
        };
        let width = (size as i32 - 3) * 12;
        let x = 572 - width + ((1. - arrive) * (77 + width) as f32) as i32;
        for j in 0..size {
            let d = if !calm && j + 1 == count {
                (tail(since, 0.23) * 8.) as i32
            } else {
                0
            };
            let k = x + 12 * j as i32;
            let y = 63 - d;
            self.cut(
                &[
                    (k - 2, y + 7),
                    (k + 9, y - 12),
                    (k + 20, y - 12),
                    (k + 7, y + 7),
                ],
                BLACK,
            );
            self.cut(
                &[
                    (k + 1, y + 5),
                    (k + 11, y - 10),
                    (k + 17, y - 10),
                    (k + 6, y + 5),
                ],
                if j < count { LIGHT } else { press::DECK },
            );
            if j + 1 == count {
                self.cut(
                    &[(k + 1, y + 5), (k + 9, y - 2), (k + 6, y + 5)],
                    press::SUN,
                );
            }
        }
    }
    fn route(&mut self, f: &Fight, player: &Transform, pref: &settings::Prefs, words: bool) {
        let s = &f.route.sheet;
        if f.drill {
            let Some(i) = (0..3).find(|&i| f.active(i)) else {
                return;
            };
            let front = (player.rotation * Vec3::X).xy();
            let angle = front.angle_to(f.centers[i].xy() - player.translation.xy());
            let g = &f.guard;
            let hint = if g.late_on_pad() {
                "TOO LATE   /   PRESS AS THE WINGS CLOSE".into()
            } else if f.damage > 0. {
                "MISSED   /   THE NEXT SHOT IS SAFE".into()
            } else if !g.darts.is_empty() {
                "RETURN IN FLIGHT".into()
            } else if angle.abs() > 0.25 {
                format!("FACE THE {} EYE", if angle > 0. { "LEFT" } else { "RIGHT" })
            } else if g.open > 0 {
                "WING OPEN".into()
            } else if g.cooldown > 0
                && g.raised_at
                    .is_some_and(|t| g.contact.is_none_or(|(c, _)| c < t))
            {
                "TOO EARLY   /   WAIT FOR THE SIGNAL".into()
            } else {
                format!("TAP {} WHEN THE WINGS CLOSE", pref.label(Ability))
            };
            self.label(18, &hint, BONE);
            self.label(
                314,
                &format!(
                    "{}  RETRY    ESC  PAUSE    /    {}",
                    pref.label(Retry),
                    if f.pad_paced { "SLOW PAD" } else { "FIXED PAD" }
                ),
                MOON,
            );
            return;
        }
        if let Some(run) = &f.route.run {
            let at = if f.express().is_some() {
                let count = if f.ready_to_leave() {
                    "CLEAR".to_owned()
                } else {
                    format!("{} LEFT", f.left())
                };
                format!("{} {}/8 {count}", s.title, run.crew + 1)
            } else {
                format!("{}   CREW {}/8", s.title, run.crew + 1)
            };
            let wide = 8 * at.len() as i32 + 17;
            self.rect(12, 9, wide, 19, BLACK);
            self.print(19, 15, &at, 1, BONE);
            let step = wide / 8;
            for j in 0..8 {
                self.rect(
                    12 + j * step,
                    28,
                    step - 2,
                    2,
                    if (j as usize) < run.crew || (j as usize == run.crew && f.ready_to_leave()) {
                        press::HONEY
                    } else if j as usize == run.crew {
                        press::LIVERY
                    } else {
                        SHADE
                    },
                );
            }
        }
        if s.deadline > 0. {
            let time = (f.deadline() - f.elapsed).max(0.);
            let clock = format!("{time:04.1} S");
            if time <= 7.0 {
                for i in 0..7 {
                    self.rect(569 + i * 8, 26, 6, 3, BLACK);
                    if (i as f32) < time {
                        self.rect(570 + i * 8, 26, 4, 2, if time < 3. { SIGNAL } else { BONE });
                    }
                }
            }
            self.print(571, 15, &clock, 1, BLACK);
            self.print(570, 14, &clock, 1, if time < 7.0 { SIGNAL } else { BONE });
        }
        let approach = gate_hint(f, player);
        let y = if f.ready_to_leave() {
            if f.route.run.is_some() { 36 } else { 28 }
        } else {
            18
        };
        if let Some(v) = s.vent
            && v.proximity(player.translation.xy()) > 0.
        {
            let (notice, ink) = match v.phase(f.steam.clock) {
                _ if !f.steam.armed => ("COLD VENT  /  ATTACK TO OPEN THE VALVE", MOON),
                vent::Phase::Idle => ("VENT QUIET  /  WATCH THE NEEDLE", LIGHT),
                vent::Phase::Warning => ("PRESSURE RISING  /  CLEAR THE GRATE", MOON),
                vent::Phase::Blast => ("STEAM  /  KEEP CLEAR", BONE),
                vent::Phase::Cooling => ("COOLING  /  CROSS NOW", BONE),
            };
            self.label(y, notice, ink);
        } else if let Some((bearing, wakes)) = approach
            && words
            && f.age > 0.38
        {
            let text = if !wakes {
                String::from("RELAY  /  DASH REFILL")
            } else if !f.started && s.ordinal() == Some(1) {
                String::from("DASH REFILL + GUARD  /  BYPASS ON THE RIGHT")
            } else {
                format!("DASH REFILL  /  WAKES GUARD {bearing}")
            };
            self.label(y, &text, if wakes { SIGNAL } else { BONE });
        } else if f.ready_to_leave() {
            if (words || f.route.run.is_some())
                && let Some(q) = s.exit
            {
                let name = if f.relay() { "RELAY" } else { "TRAIN" };
                if let Some(turn) = f.boarding_hint() {
                    let guide = boarding_label(player, turn, q);
                    if f.flight.deck > 0. {
                        self.label(
                            y,
                            &format!("DROP {}  /  TO {name}", bearing(player, turn.extend(0.))),
                            press::HONEY,
                        );
                    } else if f.relay() {
                        self.label(
                            y,
                            &guide
                                .replace("TO TRAIN", "TO RELAY")
                                .replace("BOARD  /", "RELAY  /"),
                            press::HONEY,
                        );
                    } else {
                        self.label(y, &guide, BONE);
                    }
                } else if f.boarding_blocked() {
                    self.label(
                        y,
                        &format!("{name} {}  /  FIND A GAP", bearing(player, q.extend(0.))),
                        BONE,
                    );
                }
            }
        } else if f.route.pulse.iter().copied().any(|a| a < 1.10) {
            self.label(
                18,
                if f.dash <= 1e-5 {
                    "RELAY  /  DASH READY"
                } else {
                    "RELAY USED"
                },
                LIGHT,
            );
        } else if f.weapon_slot() == f.target_slot() && f.swap_age < 0.92 {
            let slot = sword::slot(f.weapon_slot());
            self.label(
                18,
                &format!(
                    "{}  /  {}",
                    settings::SLOTS[slot].name(),
                    wheel::ROLES[slot]
                ),
                MOON,
            );
        } else if !f.started && pref.tutorial && f.age > 0.38 {
            match s.ordinal() {
                _ if f.route.run.is_some() => {
                    self.label(18, "JUMP TO THE LIT EDGE", BONE);
                    self.label(
                        38,
                        &format!(
                            "{} TWICE TO CLIMB    {} HOOK    {} DASH",
                            pref.label(Jump),
                            pref.label(Hook),
                            pref.label(Dash)
                        ),
                        MOON,
                    );
                }
                Some(1 | 2) if !words => {}
                None if s.map == drill::SIDING && !words => {}
                Some(1) => self.label(18, "LOWER PASSAGE  /  COVERED ROUTE", BONE),
                None if s.map == drill::SIDING => {
                    self.label(18, "NORTH SPUR ON LEFT  /  BOARD AT FAR END", BONE)
                }
                Some(2) => self.label(
                    18,
                    &format!("BOARD IN {:.0} S  /  CHAIN RELAYS TO DASH", f.deadline()),
                    BONE,
                ),
                _ => {
                    let k = |a| pref.label(a);
                    let moves = format!("{} {} {} {}", k(Forward), k(Left), k(Back), k(Right));
                    self.label(
                        18,
                        &format!("{moves} MOVE    {} ATTACK    {} DASH", k(Fire), k(Dash)),
                        BONE,
                    );
                    self.label(
                        35,
                        &format!(
                            "{} JUMP   {} SLIDE   HOLD {} WHEEL",
                            k(Jump),
                            k(Slide),
                            k(Swap)
                        ),
                        MOON,
                    );
                }
            }
        }
        if f.hull < 100
            && f.damage == 0.
            && f.repair_age > 1.38
            && pref.tutorial
            && !f.ready_to_leave()
            && f.route.sheet.ordinal() == Some(0)
        {
            let near = f.centers.iter().enumerate().any(|(i, c)| {
                f.active(i)
                    && (f.hunt.id[i] == 0 || f.supply.pin[i] > 0.)
                    && player.translation.xy().distance(c.xy()) < 15. + RADIUS
            });
            self.label(
                273,
                if near && !f.supply.limited {
                    "PARRY OR CLOSE FINISH   /   REPAIR 20"
                } else {
                    "PARRY TO REPAIR   /   DODGE FOR AMMO"
                },
                LIGHT,
            );
        }
    }
    fn captions(&mut self, f: &Fight, player: &Transform, y: i32) {
        if !f.started || f.paused || f.ended() {
            return;
        }
        let last_call = f.route.sheet.deadline > 0. && f.deadline() - f.elapsed <= 7.;
        let ready = f.dash < 0.00001 && f.dash_age > DASH && f.dash_age < DASH + 0.38;
        if f.hunt.id != [0; MAX_FOES] {
            if let Some((i, action)) = hunt_notice(f) {
                self.label(y, &crew_line(f, player, i, action), SIGNAL);
                return;
            }
        } else if let Some(i) = (0..MAX_FOES)
            .filter(|&i| f.active(i) && (f.timers[i] <= 0.60 || f.sent[i] < 0.32))
            .min_by(|&a, &b| f.timers[a].total_cmp(&f.timers[b]))
        {
            let phase = if f.sent[i] < 0.32 {
                "BOLT"
            } else if f.flanker(i) {
                "FLANKER CHARGING"
            } else {
                "SENTRY CHARGING"
            };
            let dir = bearing(player, f.centers[i]);
            self.label(y, &format!("{phase}   /   {dir}"), SIGNAL);
            return;
        }
        if last_call {
            self.label(y, "LAST CALL", SIGNAL);
        } else if ready {
            self.label(y, "DASH READY", LIGHT);
        } else if let Some(i) = (0..MAX_FOES).find(|&i| {
            f.hunt.id[i] == 13
                && f.active(i)
                && f.supply.pin[i] <= 0.
                && (f.cable_age(i).is_some() || f.just_repaired(i))
        }) {
            let action = if f.just_repaired(i) {
                "ALLY REPAIRED"
            } else {
                "REPAIRING ALLY"
            };
            self.label(y, &crew_line(f, player, i, action), LIGHT);
        }
    }
    fn button(&mut self, left: i32, right: i32, y: i32, label: &str, primary: bool) {
        self.rect(
            left,
            y - 8,
            right - left,
            23,
            if primary { press::WINE } else { DUSK },
        );
        self.print(
            (left + right) / 2 - 4 * label.len() as i32,
            y,
            label,
            1,
            BONE,
        );
    }
    fn end_actions(&mut self, f: &Fight, opt: &Options, book: &profile::Book) {
        let k = |a| opt.prefs.label(a);
        let win = f.stage() == Stage::Cleared;
        if book.practice {
            self.button(124, 516, 247, &format!("{}  PRACTICE AGAIN", k(Use)), true);
        } else if win && (f.route.sheet.ordinal().is_some() || f.express().is_some()) {
            let destination = if f.route.sheet.next().is_some()
                || f.express().is_some_and(|n| n + 1 < highline::NAMES.len())
            {
                "NEXT STATION"
            } else {
                "NEW RUN"
            };
            self.button(124, 343, 247, &format!("{}  {destination}", k(Use)), true);
            self.button(346, 516, 247, &format!("{}  RETRY", k(Retry)), false);
        } else {
            self.button(124, 516, 247, &format!("{}  RETRY ROOM", k(Retry)), true);
        }
        let (left, right) = if book.enabled() {
            ("F3 PRACTICE", "T TITLE")
        } else {
            ("F2 SETTINGS", "ESC EXIT")
        };
        self.button(124, 318, 269, left, false);
        self.button(322, 516, 269, right, false);
    }
    fn banner(&mut self, f: &Fight, opt: &Options, book: &profile::Book, silent: bool) {
        let win = f.stage() == Stage::Cleared;
        let s = &f.route.sheet;
        let paused = f.paused;
        let tally = if paused {
            "PAUSED"
        } else if f.drill && win {
            if f.guard.attempts == 3 && f.taken == 0 {
                "CLEAN RETURN"
            } else {
                "DRILL CLEAR"
            }
        } else if win {
            if f.express() == Some(highline::NAMES.len() - 1) {
                "LINE CLEAR"
            } else if s.next().is_none() && s.ordinal().is_some() {
                "ON BOARD"
            } else {
                "ALL CLEAR"
            }
        } else if f.steam.fatal {
            "STEAM BURN"
        } else if f.route.timeout {
            "TRAIN MISSED"
        } else {
            "SIGNAL LOST"
        };
        let a = if opt.calm || paused {
            1.
        } else {
            ease((f.ending - 0.42) / 0.28)
        };
        if a <= 0. {
            return;
        }
        let y = if paused { 75 } else { 68 };
        let h = 360 - 2 * y;
        let w = ((if paused { 232. } else { 212. }) * a) as i32;
        // An enamel wayboard with cropped corners, two hanging cables and
        // four light cuts. The exit animation is allowed to play behind it.
        for sign in [-1, 1] {
            let x = 320 + sign * (w - 21);
            self.rect(x, 0, 2, y, BLACK);
            self.rect(x - 1, y - 7, 4, 8, DUSK);
        }
        for j in 0..h {
            let notch = (10 - j.min(h - j - 1)).max(0).min(w);
            self.rect(320 - w + notch, y + j, 2 * (w - notch), 1, BLACK);
        }
        if a < 0.98 {
            return;
        }
        for k in 0..2 {
            self.rect(320 - w + 12, y + 5 + k * (h - 11), 2 * w - 24, 1, MOON);
        }
        self.feather(334 - w, y + 14, 1.);
        self.feather(284 + w, y + 14, 1.);
        let at = match s.ordinal() {
            Some(0) => "BOILER FLOOR",
            Some(1) => "TRANSFER GALLERY",
            Some(2) => "LAST PLATFORM",
            _ => &s.title,
        };
        let mode = if f.drill {
            "SIGNAL DRILL"
        } else if book.practice {
            "PRACTICE"
        } else if f.express().is_some() {
            "HIGH LINE"
        } else if book.continued {
            "CONTINUED"
        } else if f.assisted() || f.route.prior_help {
            "ASSISTED"
        } else {
            "NIGHTFALL"
        };
        self.centered(y + 19, &format!("{mode}   /   {at}"), 1, MOON);
        self.centered(y + 41, tally, 2, if win || paused { BONE } else { SIGNAL });
        let k = |a| opt.prefs.label(a);
        if paused {
            if f.drill {
                self.centered(
                    145,
                    &format!("{} PARRY   /   FACE THE LIT EYE", k(Ability)),
                    1,
                    BONE,
                );
                self.centered(166, "RETURN THREE SHOTS FROM THE FIXED PAD", 1, LIGHT);
                self.centered(187, "HULL AND CHECKPOINT ARE SAFE", 1, MOON);
            } else {
                self.centered(
                    142,
                    &format!(
                        "{} {} {} {} MOVE   {} DASH   {} ATTACK",
                        k(Forward),
                        k(Left),
                        k(Back),
                        k(Right),
                        k(Dash),
                        k(Fire)
                    ),
                    1,
                    BONE,
                );
                self.centered(
                    160,
                    &format!(
                        "{} DRAW   {} PARRY   HOLD {} WHEEL",
                        k(DrawBlade),
                        k(Ability),
                        k(Swap)
                    ),
                    1,
                    BONE,
                );
                let note = if f.route.support != opt.prefs.support {
                    "ASSIST CHANGE   /   RETRY TO APPLY"
                } else if f.assisted()
                    && f.route.support.longer_tells
                    && f.route.support.extra_time
                    && f.route.sheet.deadline > 0.
                {
                    "ASSIST   /   SLOW WARNINGS AND 20 S"
                } else if f.assisted() && f.route.support.longer_tells {
                    "ASSIST   /   DOUBLE CHARGE TIME"
                } else if f.assisted() {
                    "ASSIST   /   EXTRA 20 SECONDS"
                } else {
                    "PARRY FOR LIFE   /   PERFECT DODGE FOR AMMO"
                };
                self.centered(179, note, 1, press::HONEY);
                self.centered(
                    197,
                    &format!(
                        "V MOTION {}   M SOUND {}   HOLD F1 ROUTE",
                        if opt.calm { "LOW" } else { "FULL" },
                        opt.audio_status(silent)
                    ),
                    1,
                    MOON,
                );
            }
            self.button(112, 318, 222, "F2  SETTINGS", false);
            self.button(322, 528, 222, "F5  CONTROLS", false);
            self.button(112, 248, 252, "ESC RESUME", true);
            self.button(252, 388, 252, &format!("{} RETRY", k(Retry)), false);
            if book.enabled() {
                self.button(392, 528, 252, "T TITLE", false);
            }
        } else if f.drill {
            self.rect(128, y + 68, 384, 1, SHADE);
            self.centered(
                y + 82,
                &format!(
                    "COUNTERS {}/{}     RETURN HITS {}",
                    f.guard.caught, f.guard.attempts, f.guard.hits
                ),
                1,
                BONE,
            );
            self.centered(
                y + 104,
                &format!("HITS TAKEN {}    /    TIME {:.2} S", f.taken, f.elapsed),
                1,
                MOON,
            );
            self.centered(y + 135, "DRILL   /   CAMPAIGN RECORDS UNCHANGED", 1, MOON);
            self.rect(128, y + 163, 384, 1, SHADE);
            self.end_actions(f, opt, book);
        } else {
            // Punched ticket. The time row, per-shot tally and the retained
            // split use separate rules so the retry line never changes position.
            for x in [125, 513] {
                self.rect(x, y + 47, 5, 6, press::SHADE);
            }
            self.rect(128, y + 68, 384, 1, SHADE);
            self.centered(
                y + 79,
                &format!(
                    "ROOM {:.2} S    ROUTE {:.2} S    HULL {}",
                    f.elapsed,
                    f.elapsed + f.route.prior,
                    f.hull
                ),
                1,
                BONE,
            );
            self.centered(
                y + 99,
                &format!(
                    "HITS {}/{}     TAKEN {}     REPAIR +{}",
                    f.landed, f.serial, f.taken, f.repair_total
                ),
                1,
                MOON,
            );
            for i in 0..38 {
                self.rect(130 + 10 * i, y + 118, 5, 1, EDGE);
            }
            let (line, ink) = if f.route.error {
                ("CHECK MAP AND ENCOUNTER FILES".to_string(), SIGNAL)
            } else if !win {
                (
                    (if f.steam.fatal {
                        "WAIT FOR THE NEEDLE TO DROP"
                    } else if f.route.timeout {
                        "CHAIN THE LIT GATES TO REFILL DASH"
                    } else {
                        "DASH WHEN THE LIGHTNING STRIKES"
                    })
                    .to_string(),
                    SIGNAL,
                )
            } else if let Some(n) = f.express() {
                (format!("HIGH LINE   /   {} OF 3 STATIONS", n + 1), BONE)
            } else if book.practice {
                ("PRACTICE   /   RECORDS UNCHANGED".to_string(), MOON)
            } else if book.error {
                ("SAVE UNAVAILABLE   /   SESSION ONLY".to_string(), SIGNAL)
            } else if !book.enabled() && f.route.sheet.gates.is_empty() {
                (
                    format!(
                        "{}  /  SHOTS ON TARGET",
                        if f.serial > 0 {
                            format!(
                                "{} PERCENT",
                                100u64 * u64::from(f.landed) / u64::from(f.serial)
                            )
                        } else {
                            "NO SHOTS".into()
                        }
                    ),
                    MOON,
                )
            } else if !book.enabled() {
                let n = f.route.opened.iter().filter(|x| **x).count();
                (
                    format!(
                        "DASH RELAYS {} / {}   /   {}",
                        n,
                        f.route.sheet.gates.len(),
                        if n == 0 {
                            "COVERED ROUTE"
                        } else {
                            "EXPRESS ROUTE"
                        }
                    ),
                    MOON,
                )
            } else {
                (split(f.elapsed, book.previous), BONE)
            };
            self.centered(y + 130, &line, 1, ink);
            let detail = if f.express().is_some() {
                "CAMPAIGN SAVE UNCHANGED"
            } else if book.continued {
                "CONTINUED   /   ROOM TIMES ONLY"
            } else if f.assisted() || f.route.prior_help {
                "ASSISTED JOURNEY   /   SEPARATE TIMES"
            } else if book.backup {
                "F8 AT TITLE TO RESTORE PROGRESS"
            } else if win && s.next().is_some() && book.enabled() && !book.error && !book.practice {
                "CHECKPOINT SAVED"
            } else if win && f.route.extracted {
                "THE HERON LINE"
            } else if win {
                "TRANSFER READY"
            } else {
                "F2 SETTINGS   /   PLAY FOR ASSISTS"
            };
            if f.guard.attempts > 0 {
                self.centered(
                    y + 146,
                    &format!(
                        "COUNTERS {}/{}     RETURN HITS {}",
                        f.guard.caught, f.guard.attempts, f.guard.hits
                    ),
                    1,
                    LIGHT,
                );
                self.centered(y + 159, detail, 1, MOON);
            } else {
                self.centered(y + 149, detail, 1, MOON);
            }
            self.rect(128, y + 169, 384, 1, SHADE);
            self.end_actions(f, opt, book);
        }
    }
    fn shutter(&mut self, f: &Fight, calm: bool) {
        if calm {
            return;
        }
        let t = if f.route.travel_to.is_some() {
            ease(f.route.transfer / 0.454)
        } else if f.route.prior > 0. {
            tail(f.age, 0.28)
        } else {
            0.
        };
        if t <= 0. {
            return;
        }
        let n = (t * 320.).round() as i32;
        self.rect(0, 0, n, H, BLACK);
        self.rect(W - n, 0, n, H, BLACK);
        if n > 8 {
            self.rect(n - 6, 0, 2, H, MOON);
            self.rect(W - n + 4, 0, 2, H, MOON);
        }
    }
}
pub(super) fn paint(
    (p, mut images, mut focus): (Res<Panel>, ResMut<Assets<Image>>, Local<guide::Focus>),
    (keys, map, view): (Res<ButtonInput<KeyCode>>, Res<Map>, Res<ViewInfo>),
    f: Res<Fight>,
    opt: Res<Options>,
    book: Res<profile::Book>,
    player: Single<&Transform, With<Player>>,
    audio: Res<sound::Bus>,
) {
    let Some(mut im) = images.get_mut(&p.0) else {
        return;
    };
    let Some(bytes) = im.data.as_mut() else {
        return;
    };
    let mut d = Draw(bytes, EDITIONS[opt.edition], opt.prefs.bigger);
    d.0.fill(0);
    if book.screen.preview() {
        d.rect(0, 0, W, H, BLACK);
        d.title_plate(&book.screen);
        return;
    }
    if book.title {
        d.title(&book, &opt);
        if book.desk.open {
            d.desk(&book, &opt, audio.silent());
        } else if audio.silent() && !book.restoring {
            d.rect(32, 329, 264, 14, BLACK);
            d.print(33, 332, "NO AUDIO DEVICE   /   F2 HELP", 1, SIGNAL);
        }
        return;
    }
    if book.desk.open {
        d.desk(&book, &opt, audio.silent());
        return;
    }
    if f.paused || f.ended() {
        d.banner(&f, &opt, &book, audio.silent());
    } else if book.wheel.active() && !f.drill {
        d.gain_rim(&f, &opt);
        d.armory(&book.wheel, sword::slot(f.weapon_slot()), &opt.prefs);
        d.dial_help(&book.wheel, sword::slot(f.weapon_slot()), &opt.prefs);
        d.vitals(&f);
        d.aim(&f, opt.calm);
        d.large_sight(&opt);
        d.guard_sight(&f, &opt);
        if opt.prefs.captions || opt.needs_captions(audio.silent()) {
            d.captions(&f, &player, 11);
        }
    } else {
        let front = (player.rotation * Vec3::X).xy();
        let scoped = f.scoped();
        if scoped {
            d.optic(&f, &opt);
        }
        d.gain_rim(&f, &opt);
        d.bruise(&f, front, &opt);
        if !opt.calm && opt.prefs.streaks {
            d.speed(&f, front, opt.prefs.flashes);
        }
        d.tally(&f, opt.calm);
        d.vitals(&f);
        if f.assisted() {
            d.print(16, 292, "ASSIST", 1, MOON);
        }
        if !scoped {
            d.aim(&f, opt.calm);
            // A small open notch predicts the next fanned round without
            // moving the camera or covering the shot with a second dot.
            if let Some(&rise) = f.supply.fan.first() {
                let lens = H as f32 * 0.5 / (0.5 * vfx::camera_fov(&f, &opt)).tan();
                let y = 179 - (rise * lens).round() as i32;
                for x in [314, 322] {
                    d.rect(x - 1, y - 1, 6, 4, BLACK);
                    d.rect(x, y, 4, 2, press::HONEY);
                }
            }
            // Two copper prongs point at the actual catch, including
            // the small correction onto a nearby overhead wire.
            if let Some(offset) = f.rack.anchor_sight {
                let lens = H as f32 * 0.5 / (0.5 * vfx::camera_fov(&f, &opt)).tan();
                let p = (offset * lens).round().as_ivec2() + IVec2::new(319, 179);
                for side in [-1, 1] {
                    let x = p.x + side * 4;
                    d.rect(x - 1, p.y - 8, 4, 5, BLACK);
                    d.rect(x, p.y - 7, 2, 3, press::HONEY);
                    d.rect(x - side * 2, p.y - 5, 2, 1, BONE);
                }
            }
        }
        d.direction(&f, front, opt.calm);
        if !scoped {
            d.large_sight(&opt);
        }
        d.guard_sight(&f, &opt);
        if !f.drill {
            let eye = f.player_eye(&map, player.translation.xy(), view.eye_height);
            d.compass(&f, &player, eye.z, vfx::camera_fov(&f, &opt));
        }
        let words = keys.pressed(KeyCode::F1);
        d.route(&f, &player, &opt.prefs, words);
        if !f.drill && (opt.prefs.tutorial || words) && f.hunt.id != [0; MAX_FOES] {
            focus.draw(&mut d, &f, &map, &player, &view, words);
        }
        if !f.drill {
            let slot = sword::slot(f.weapon_slot());
            d.equipped(slot, &opt.prefs);
            d.ammunition(&f, &opt);
        }
        if opt.prefs.captions || opt.needs_captions(audio.silent()) {
            d.captions(&f, &player, 52);
        }
    }
    d.shutter(&f, opt.calm);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;
    #[test]
    fn fan_label_waits_for_the_slowest_lock_and_never_advertises_zero_early() {
        let mut f = Fight::default();
        assert_eq!(fan_wait(&f), 0.);
        f.supply.alt_cool[0] = DT;
        assert_eq!(fan_wait(&f), 0.1);
        f.swap_age = 0.;
        assert_eq!(fan_wait(&f), 0.4);
        f.fire = 60. * DT;
        assert_eq!(fan_wait(&f), 0.5);
        f.supply.loading = supply::LOAD[0];
        assert_eq!(fan_wait(&f), 0.6);
        f.supply.alt_cool[0] = 150. * DT;
        assert_eq!(fan_wait(&f), 1.3);
    }

    #[test]
    fn boarding_distance_stays_on_the_train_in_a_straight_lane() {
        let player = Transform::default();
        for mark in [
            Vec2::new(30., 0.),
            Vec2::new(28., 2.),
            Vec2::new(13., -1.95),
            Vec2::new(8., 0.),
        ] {
            assert_eq!(
                boarding_label(&player, mark, Vec2::new(30., 0.)),
                "BOARD  /  AHEAD  /  26 M"
            );
        }
        let p = Vec2::new(123.1, 42.6);
        let player =
            Transform::from_translation(p.extend(1.6)).with_rotation(Quat::from_rotation_z(0.30));
        assert_eq!(
            boarding_label(&player, Vec2::new(135.4, 45.), Vec2::new(144., 50.)),
            "BOARD  /  AHEAD  /  18 M"
        );
    }
    #[test]
    fn platform_sign_counts_down_as_a_shallow_waypoint_expires() {
        // Seven consecutive poses. The old sign advertised a bend for
        // just one frame before the next route refresh.
        let train = Vec2::new(144., 50.);
        let waypoint = Vec2::new(135.38, 44.98);
        for (x, y, yaw, mark, left) in [
            (123.1036, 42.6362, 0.2792, waypoint, 18),
            (123.5862, 42.7672, 0.2652, waypoint, 18),
            (124.071, 42.8895, 0.2472, waypoint, 17),
            (124.5577, 43.0041, 0.2312, waypoint, 17),
            (125.0457, 43.1128, 0.2192, waypoint, 16),
            (125.5348, 43.2166, 0.2092, waypoint, 16),
            (126.0247, 43.3166, 0.2012, train, 15),
        ] {
            let at = Transform::from_xyz(x, y, 1.6).with_rotation(Quat::from_rotation_z(yaw));
            assert_eq!(
                boarding_label(&at, mark, train),
                format!("BOARD  /  AHEAD  /  {left} M")
            );
        }
    }
    #[test]
    fn the_last_step_is_still_outside_the_train() {
        let player = Transform::default();
        for left in [0.12, 0.15, 0.40, 0.57, 1.] {
            let train = Vec2::X * (episode::BOARD_RADIUS + left);
            assert_eq!(
                boarding_label(&player, train, train),
                "BOARD  /  AHEAD  /  1 M"
            );
        }
    }
    #[test]
    fn a_real_corner_calls_the_turn_and_gives_distance_to_it() {
        let player = Transform::default();
        let train = Vec2::new(30., 0.);
        for (turn, name) in [
            (Vec2::Y, "LEFT"),
            (Vec2::NEG_Y, "RIGHT"),
            (Vec2::NEG_X, "TURN BACK"),
        ] {
            assert_eq!(
                boarding_label(&player, turn * 2.35, train),
                format!("TO TRAIN  /  {name}  /  3 M TO BEND")
            );
        }
        assert_eq!(
            boarding_label(&player, Vec2::new(6., 0.), Vec2::new(24., 18.)),
            "TO TRAIN  /  AHEAD  /  6 M TO BEND"
        );
    }
    #[test]
    fn movement_hints_never_paint_over_the_station_counter() {
        for name in highline::NAMES {
            let (map, mut f) = episode::level(name, 0.).unwrap();
            assert!(f.board_line(&map, None));
            let player = Transform::from_translation(f.route.sheet.spawn.extend(0.));
            f.age = 1.;
            f.swap_age = 2.;
            for big in [false, true] {
                let draw = |tutorial| {
                    let mut image = vec![0; (W * H * 4) as usize];
                    let mut controls = Options::default();
                    controls.prefs.tutorial = tutorial;
                    let prefs = controls.prefs;
                    Draw(&mut image, EDITIONS[0], big).route(&f, &player, &prefs, false);
                    image
                };
                let base = draw(false);
                let intro = draw(true);
                assert!(base != intro);
                for y in 9..31 {
                    let start = (y * W * 4) as usize;
                    let end = start + 198 * 4;
                    assert!(intro[start..end] == base[start..end], "{name} row {y}");
                }
            }
        }
    }

    #[test]
    fn high_line_captions_use_the_machine_and_the_current_lock() {
        let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
        assert!(f.board_line(&m, None));
        f.timers[..LEADS].copy_from_slice(&[0.1, 2., 3.]);
        f.hunt.id[0] = 9;
        assert_eq!(hunt_notice(&f), Some((0, "TRACKING")));
        f.hunt.actors[0].locked = true;
        assert_eq!(hunt_notice(&f), Some((0, "BEAM LOCKED")));
    }

    #[test]
    fn cover_notice_is_short_and_never_takes_the_parry_prompt() {
        let mut opt = Options::default();
        opt.prefs.tutorial = true;
        let mut f = Fight {
            fire_age: 0.1,
            ..default()
        };
        f.rack.obstructed = true;
        let image = |f: &Fight, opt: &Options| {
            let mut bytes = vec![0; (W * H * 4) as usize];
            Draw(&mut bytes, EDITIONS[0], opt.prefs.bigger).guard_sight(f, opt);
            bytes
        };
        let mut reference = vec![0; (W * H * 4) as usize];
        for (calm, bigger) in [(false, false), (true, false), (false, true), (true, true)] {
            opt.calm = calm;
            opt.prefs.bigger = bigger;
            reference.fill(0);
            Draw(&mut reference, EDITIONS[0], bigger).label(210, "BARREL BLOCKED", press::HONEY);
            assert!(reference.iter().any(|b| *b != 0));
            assert!(
                image(&f, &opt) == reference,
                "calm {calm}, large print {bigger}"
            );
        }
        f.guard.signal = counter::Signal::Now;
        let urgent = image(&f, &opt);
        f.rack.obstructed = false;
        assert!(urgent == image(&f, &opt) && urgent != reference);
        f.guard.signal = counter::Signal::Quiet;
        f.rack.obstructed = true;
        f.fire_age = 0.52;
        assert!(image(&f, &opt).iter().all(|v| *v == 0));
    }
    fn check_caption(f: &Fight, player: &Transform, expected: Option<(&str, Ink)>) {
        for (y, bigger) in [(11, true), (42, false)] {
            let mut reference = vec![0; (W * H * 4) as usize];
            if let Some((line, ink)) = expected {
                Draw(&mut reference, EDITIONS[0], bigger).label(y, line, ink);
            }
            let mut actual = vec![0; reference.len()];
            Draw(&mut actual, EDITIONS[0], bigger).captions(f, player, y);
            assert!(actual == reference, "expected {expected:?} at row {y}");
        }
    }
    #[test]
    fn each_crew_names_the_live_attack_before_and_after_release() {
        let eye = SPAWN.extend(crate::EYE_OFFSET);
        let player = Transform::from_translation(eye).with_rotation(Quat::from_rotation_z(PI));
        for id in 1..=hunt::COUNT {
            let (m, mut f) = episode::level("nightfall", 0.).unwrap();
            f.set_hunt(&m, id + 1);
            f.hp[1..].fill(0);
            f.started = true;
            f.centers[0] = eye + Vec3::new(12., 0., 0.4);
            f.facing[0] = PI;
            let rounds = if id == 16 { 2 } else { 1 };
            for round in 1..=rounds {
                f.sent[0] = 4.;
                f.timers[0] = DT;
                f.hunt_move(&m, eye, Vec2::X);
                let (i, tell) = hunt_notice(&f).unwrap();
                f.hunt_attack(0, &m, eye, Vec2::X);
                assert_eq!(f.hunt.actors[0].rounds, round, "crew {id}");
                let (j, release) = hunt_notice(&f).unwrap();
                assert_eq!((i, j), (0, 0));
                assert_ne!(tell, release);
                if id == 16 {
                    let pair = if round == 1 {
                        ("SET TO RAM", "RAMS")
                    } else {
                        ("VOLLEY READY", "FIRES VOLLEY")
                    };
                    assert_eq!((tell, release), pair);
                }
                for phase in [tell, release] {
                    let line = crew_line(&f, &player, i, phase);
                    assert!(line.starts_with(hunt::NAMES[id as usize]));
                    assert!(line.contains(" BEHIND ") && line.len() <= 38, "{line}");
                    assert!(
                        line.chars()
                            .all(|c| c.is_ascii_uppercase() || matches!(c, ' ' | '/'))
                    );
                }
            }
        }
    }
    #[test]
    fn captions_follow_the_urgent_wingman_and_yield_to_pause() {
        let mut f = Fight::default();
        f.hunt.mode = 2;
        f.hunt.id = trio([1, 2, 3]);
        f.started = true;
        f.route.sheet.actors[2].wake = Some(0);
        f.centers = trio([Vec3::NEG_X, Vec3::Y, Vec3::X]);
        f.timers = trio([1.84, 0.15, 0.01]);
        f.sent[0] = 0.10;
        let mut player = Transform::default();
        check_caption(&f, &player, Some(("SPUR LEFT  /  SET TO RUSH", SIGNAL)));
        f.route.support.longer_tells = true;
        check_caption(&f, &player, Some(("STILT BEHIND  /  LUNGES", SIGNAL)));
        f.hunt.actors[0].hit = true;
        player.rotation = Quat::from_rotation_z(PI);
        check_caption(&f, &player, Some(("SPUR RIGHT  /  SET TO RUSH", SIGNAL)));
        f.paused = true;
        check_caption(&f, &player, None);
        f.paused = false;
        f.supply.pin[1] = 0.2;
        f.dash_age = DASH + 0.1;
        f.route.sheet.deadline = 6.;
        check_caption(&f, &player, Some(("LAST CALL", SIGNAL)));
        f.route.support.extra_time = true;
        check_caption(&f, &player, Some(("DASH READY", LIGHT)));
        f.started = false;
        check_caption(&f, &player, None);
    }
    #[test]
    fn a_tender_cable_and_its_completion_are_not_bolts() {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&m, 14);
        f.started = true;
        f.hp[1] = 1;
        let eye = SPAWN.extend(crate::EYE_OFFSET);
        let player = Transform::from_translation(eye);
        f.centers[0] = eye + Vec3::X * 12.;
        f.centers[1] = f.centers[0] + Vec3::Y * 7.;
        f.hunt_attack(0, &m, eye, Vec2::X);
        check_caption(
            &f,
            &player,
            Some(("TENDER AHEAD  /  REPAIRING ALLY", LIGHT)),
        );
        f.timers[1] = 0.40;
        check_caption(
            &f,
            &player,
            Some(("LATTICE LEFT  /  LINES UP SHOT", SIGNAL)),
        );
        f.timers[1] = 2.;
        for _ in 0..96 {
            f.hunt_attack(0, &m, eye, Vec2::X);
        }
        check_caption(&f, &player, Some(("TENDER AHEAD  /  ALLY REPAIRED", LIGHT)));
        assert!(f.shots.is_empty());
        f.sent[0] = 2.;
        // End the repair and supply the sight acquisition normally sampled
        // in hunt_move. The cable alone must never authorize this shot.
        f.hunt.actors[0].seen = true;
        f.timers[0] = DT;
        f.hunt_attack(0, &m, eye, Vec2::X);
        check_caption(&f, &player, Some(("TENDER AHEAD  /  FIRES BOLT", SIGNAL)));
    }

    #[test]
    fn both_vent_warnings_are_readable_at_the_audible_grate_with_captions_off() {
        let mut f = Fight::default();
        let grate = vent::Vent {
            at: Vec2::new(77., 88.),
            quarter: 1,
            idle: 180,
            warning: 108,
            blast: 54,
            cooldown: 120,
        };
        f.route.sheet.vent = Some(grate);
        f.steam.armed = true;
        let mut opt = Options::default();
        opt.prefs.captions = false;
        opt.prefs.tutorial = false;
        for (tick, text, ink) in [
            (180, "PRESSURE RISING  /  CLEAR THE GRATE", MOON),
            (288, "STEAM  /  KEEP CLEAR", BONE),
        ] {
            f.steam.clock = tick;
            let mut reference = vec![0; (W * H * 4) as usize];
            Draw(&mut reference, EDITIONS[0], false).label(18, text, ink);
            for x in [grate.half().x + 11.9, grate.half().x + 12.] {
                let pos = grate.at + x * Vec2::X;
                let player = Transform::from_translation(pos.extend(1.6));
                let mut pixels = vec![0; reference.len()];
                Draw(&mut pixels, EDITIONS[0], false).route(&f, &player, &opt.prefs, false);
                let matches = (14..30).all(|y| {
                    let row = y * W as usize * 4;
                    let span = row + 100 * 4..row + 540 * 4;
                    pixels[span.clone()] == reference[span]
                });
                assert_eq!(matches, grate.proximity(pos) > 0.);
            }
        }
    }

    #[test]
    fn supply_notices_leave_the_scope_and_flying_cases_clear() {
        use supply::Flash::*;
        for large in [false, true] {
            for (event, gain) in [
                (Dodge, 0),
                (Dodge, 2),
                (Pickup, u8::MAX),
                (Latch, 0),
                (Empty, 0),
            ] {
                let mut pixels = vec![0; (W * H * 4) as usize];
                let ink = EDITIONS[0];
                Draw(&mut pixels, ink, large).supply_ticket(event, gain);
                let mut title = 0;
                let mut amount = 0;
                for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                    if pixel[3] == 0 {
                        continue;
                    }
                    let (x, y) = (i as i32 % W, i as i32 / W);
                    assert!((7..150).contains(&x) && (253..=286).contains(&y));
                    title += usize::from(*pixel == ink.rgba(MOON));
                    amount += usize::from(x >= 14 && *pixel == ink.rgba(press::HONEY));
                }
                assert!(title > 10);
                assert_eq!(amount > 10, event != Latch);
            }
        }
    }

    #[test]
    fn charge_has_opaque_backing_and_stays_put_across_hull_damage() {
        for ink in EDITIONS {
            let draw = |hull, dash| {
                let mut pixels = vec![0; (W * H * 4) as usize];
                let f = Fight {
                    hull,
                    dash,
                    ..default()
                };
                Draw(&mut pixels, ink, false).vitals(&f);
                let mut strip = Vec::new();
                for y in 326..351 {
                    for x in 56..(108 - (y - 326) * 9 / 10) {
                        let at = ((y * W + x) * 4) as usize;
                        assert_eq!(pixels[at + 3], 255);
                        strip.extend_from_slice(&pixels[at..at + 4]);
                    }
                }
                strip
            };
            let empty = draw(100, DASH);
            let one = draw(80, DASH * 0.5);
            let both = draw(9, 0.);
            assert_eq!(empty, draw(9, DASH));
            assert_eq!(one, draw(100, DASH * 0.5));
            assert_eq!(both, draw(80, 0.));
            let lit = |data: &[u8]| {
                data.as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| **p == ink.rgba(MOON))
                    .count()
            };
            assert_eq!(lit(&empty), 0);
            assert!(lit(&one) > 85);
            assert_eq!(lit(&both), 2 * lit(&one));
        }
    }

    #[test]
    fn damage_stays_on_the_incoming_edge_and_vent_marks_point_below_the_sight() {
        let mut pixels = vec![0; (W * H * 4) as usize];
        let mut d = Draw(&mut pixels, EDITIONS[0], false);
        let mut f = Fight {
            damage: 0.38,
            hit_dir: Vec2::Y,
            ..default()
        };
        let mut opt = Options::default();
        for (dir, side) in [
            (Vec2::Y, 0),
            (-Vec2::Y, 1),
            (Vec2::X, 2),
            (Vec2::NEG_X, 3),
            (Vec2::ZERO, 3),
        ] {
            d.0.fill(0);
            f.hit_dir = dir;
            d.bruise(&f, Vec2::X, &opt);
            let mut n = 0;
            for (p, colour) in d.0.as_chunks::<4>().0.iter().enumerate() {
                if colour[3] == 0 {
                    continue;
                }
                let (x, y) = (p as i32 % W, p as i32 / W);
                assert!([x < 32, x >= W - 32, y < 32, y >= H - 32][side]);
                n += 1;
            }
            assert!(n > 300);
        }
        d.0.fill(0);
        opt.prefs.flashes = false;
        d.bruise(&f, Vec2::X, &opt);
        opt.prefs.flashes = true;
        opt.calm = true;
        d.bruise(&f, Vec2::X, &opt);
        assert!(d.0.iter().all(|v| *v == 0));
        d.direction(&f, Vec2::X, true);
        assert!(d.0[..(W * 204 * 4) as usize].iter().all(|v| *v == 0));
        assert!(d.0.iter().any(|v| *v != 0));
    }

    #[test]
    fn the_centre_is_fixed_during_ten_shots() {
        let mut pixels = vec![0; (W * H * 4) as usize];
        let mut d = Draw(&mut pixels, EDITIONS[0], false);
        let mut f = Fight::default();
        for i in 0..100 {
            f.fire_age = (i % 10) as f32 / 60.;
            f.hit = if i % 3 == 0 { 0.12 } else { 0. };
            d.0.fill(0);
            d.aim(&f, false);
            for (x, y) in [(319, 179), (320, 180), (319, 180), (320, 179)] {
                assert_eq!(d.0[((y * W + x) * 4 + 3) as usize], 255);
            }
        }
    }
}

#[cfg(test)]
mod ticket_tests {
    use super::*;
    #[test]
    fn splits_use_game_ticks_to_distinguish_ties_from_improvements() {
        assert!(split(10., None).contains("FIRST"));
        assert!(split(10.00001, Some(10.)).contains("MATCHED"));
        assert!(split(10. - DT, Some(10.)).contains("FASTER"));
        assert!(split(10. + DT, Some(10.)).contains("+0.01"));
    }
}

#[cfg(test)]
mod dial_tests {
    use super::*;
    #[test]
    fn engravings_have_distinct_opaque_silhouettes_and_all_inks_fit() {
        let mut pixels = vec![0; (W * H * 4) as usize];
        let mut shapes = Vec::new();
        for i in 0..8 {
            pixels.fill(0);
            Draw(&mut pixels, EDITIONS[0], false).engraving(
                i,
                IVec2::new(32, 32),
                BONE,
                press::HONEY,
            );
            let shape: Vec<_> = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter_map(|(j, px)| (px[3] > 0).then_some(j))
                .collect();
            assert!(
                shape.len() > 100
                    && shape.iter().all(|&j| {
                        let x = j % W as usize;
                        let y = j / W as usize;
                        (8..57).contains(&x) && (19..46).contains(&y)
                    })
            );
            assert!(!shapes.contains(&shape));
            shapes.push(shape);
        }
    }
}
