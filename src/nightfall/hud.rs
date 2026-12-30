//! One nearest-sampled, transparent 640 x 360 overlay. The centre mark always
//! brackets the same two middle pixels. Only the four outer hit ticks travel.
use super::*;
#[path = "desk.rs"]
mod desk;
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
    fn aim(&mut self, f: &Fight, calm: bool) {
        let (x, y) = (319, 179);
        self.rect(x - 1, y - 1, 4, 4, BLACK);
        self.rect(x, y, 2, 2, BONE);
        let pull = if calm {
            0
        } else {
            (tail(f.fire_age, 0.12) * 2.).round() as i32
        };
        for s in [-1, 1] {
            let r = if s < 0 { 312 - pull } else { 325 + pull };
            self.rect(r - 1, y - 1, 5, 3, BLACK);
            self.rect(r, y, 3, 1, MOON);
            if f.hit > 0. {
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
            self.label(
                210,
                &format!("{}  COUNTER", opt.prefs.label(Counter)),
                SIGNAL,
            );
        }
    }

    fn title_plate(&mut self, s: &screen::Screen) {
        self.rect(116, 109, 408, 1, MOON);
        self.rect(116, 239, 408, 1, MOON);
        self.feather(130, 131, 1.);
        self.feather(487, 131, 1.);
        self.centered(134, &format!("{} X {}", s.actual.x, s.actual.y), 2, BONE);
        self.centered(173, "ENTER KEEP   /   ESC UNDO", 1, LIGHT);
        self.centered(193, "F10 SIZE   /   F11 FULL SCREEN", 1, MOON);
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
        for i in 0..3 {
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
        let since = (0..3)
            .filter(|&i| f.hp[i] == 0)
            .map(|i| f.busted[i])
            .fold(f32::INFINITY, f32::min);
        if since > 1.17 {
            return;
        }
        let count = f.hp.iter().filter(|&&hp| hp == 0).count();
        let arrive = if calm {
            1.
        } else {
            ease(since / 0.096) * tail((since - 0.93).max(0.), 0.24)
        };
        let x = 572 + ((1. - arrive) * 77.) as i32;
        // A fly-by of three notched quills records actual shutdowns in this room.
        for j in 0..3 {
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
    fn route(&mut self, f: &Fight, player: &Transform, pref: &settings::Prefs) {
        let s = &f.route.sheet;
        if f.drill {
            let Some(i) = (0..3).find(|&i| f.active(i)) else {
                return;
            };
            let front = (player.rotation * Vec3::X).xy();
            let angle = front.angle_to(f.centers[i].xy() - player.translation.xy());
            let g = &f.guard;
            let hint = if f.damage > 0. {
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
                format!("TAP {} WHEN THE WINGS CLOSE", pref.label(Counter))
            };
            self.label(18, &hint, BONE);
            self.label(
                314,
                &format!(
                    "{}  RETRY    ESC  PAUSE    /    FIXED PAD",
                    pref.label(Retry)
                ),
                MOON,
            );
            return;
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
        if let Some(v) = s.vent
            && v.proximity(player.translation.xy()) > 0.
        {
            let (notice, ink) = match v.phase(f.steam.clock) {
                _ if !f.steam.armed => ("COLD VENT  /  FIRST SHOT OPENS THE VALVE", MOON),
                vent::Phase::Idle => ("VENT QUIET  /  WATCH THE NEEDLE", LIGHT),
                vent::Phase::Warning => ("PRESSURE RISING  /  CLEAR THE GRATE", MOON),
                vent::Phase::Blast => ("STEAM  /  KEEP CLEAR", BONE),
                vent::Phase::Cooling => ("COOLING  /  CROSS NOW", BONE),
            };
            self.label(18, notice, ink);
        } else if let Some((bearing, wakes)) = approach
            && pref.tutorial
            && f.age > 0.38
        {
            let text = if !wakes {
                String::from("RELAY  /  DASH REFILL")
            } else if !f.started && s.ordinal() == Some(1) {
                String::from("DASH REFILL + GUARD  /  BYPASS ON THE RIGHT")
            } else {
                format!("DASH REFILL  /  WAKES GUARD {bearing}")
            };
            self.label(18, &text, if wakes { SIGNAL } else { BONE });
        } else if f.ready_to_leave() {
            if let Some(q) = s.exit {
                let d = q - player.translation.xy();
                let forward = (player.rotation * Vec3::X).xy();
                let a = forward.angle_to(d);
                let guide = if a.abs() > 2.74 {
                    "TURN BACK"
                } else if a > 0.17 {
                    "LEFT"
                } else if a < -0.17 {
                    "RIGHT"
                } else {
                    "AHEAD"
                };
                self.label(
                    18,
                    &format!(
                        "BOARD  /  {guide}  /  {:.0} M",
                        (d.length() - episode::BOARD_RADIUS).max(0.)
                    ),
                    BONE,
                );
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
        } else if f.burst == f.want && f.swap_age < 0.92 {
            self.label(
                18,
                if f.burst {
                    "KILN  /  CLOSE"
                } else {
                    "KESTREL  /  RAIL"
                },
                MOON,
            );
        } else if !f.started && pref.tutorial && f.age > 0.38 {
            match s.ordinal() {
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
                        &format!(
                            "{moves} MOVE    {} FIRE    {} DASH    {} SWAP",
                            k(Fire),
                            k(Dash),
                            k(Swap)
                        ),
                        BONE,
                    );
                    self.label(
                        35,
                        &format!("HOLD {} THROUGH LANDING TO SLIDE", k(Dash)),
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
                f.active(i) && player.translation.xy().distance(c.xy()) < 15. + RADIUS
            });
            self.label(
                273,
                if near {
                    "CLOSE FINISH   /   REPAIR UP TO 20"
                } else {
                    "GET CLOSE FOR A REPAIR"
                },
                LIGHT,
            );
        }
    }
    fn captions(&mut self, f: &Fight, player: &Transform) {
        if !f.started {
            return;
        }
        let front = (player.rotation * Vec3::X).xy();
        let threat = (0..3)
            .filter(|&i| f.active(i) && (f.timers[i] <= 0.60 || f.sent[i] < 0.32))
            .min_by(|&a, &b| f.timers[a].total_cmp(&f.timers[b]));
        if let Some(i) = threat {
            let d = f.centers[i].xy() - player.translation.xy();
            let phase = if f.sent[i] < 0.32 {
                "BOLT"
            } else if f.flanker(i) {
                "FLANKER CHARGING"
            } else {
                "SENTRY CHARGING"
            };
            let dir = if d.dot(front) < -d.length() * 0.72 {
                "BEHIND"
            } else if front.angle_to(d).abs() < 0.20 {
                "AHEAD"
            } else if d.dot(front.perp()) > 0. {
                "LEFT"
            } else {
                "RIGHT"
            };
            self.label(42, &format!("{phase}   /   {dir}"), SIGNAL);
        } else if f.route.sheet.deadline > 0. && f.deadline() - f.elapsed <= 7. {
            self.label(42, "LAST CALL", SIGNAL);
        } else if f.dash < 0.00001 && f.dash_age > DASH && f.dash_age < DASH + 0.38 {
            self.label(42, "DASH READY", LIGHT);
        }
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
            if s.next().is_none() && s.ordinal().is_some() {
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
        if paused && f.drill {
            self.centered(
                y + 72,
                &format!("{}  COUNTER   /   FACE THE LIT EYE", k(Counter)),
                1,
                BONE,
            );
            self.centered(y + 93, "RETURN THREE SHOTS FROM THE FIXED PAD", 1, LIGHT);
            self.centered(y + 113, "HULL AND CHECKPOINT ARE SAFE", 1, MOON);
            self.centered(y + 147, "F2  SETTINGS    /    AUDIO AND CONTROLS", 1, LIGHT);
            self.centered(
                y + 177,
                &format!("ESC RESUME    {} RETRY    T TITLE", k(Retry)),
                1,
                LIGHT,
            );
        } else if paused {
            self.centered(
                y + 72,
                &format!(
                    "{} {} {} {} MOVE   {} DASH   {} FIRE",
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
                y + 88,
                &format!(
                    "{} KESTREL   {} KILN   {} SWAP   {} COUNTER",
                    k(Primary),
                    k(Secondary),
                    k(Swap),
                    k(Counter)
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
                "A CLOSE KILL REPAIRS UP TO 20 HULL"
            };
            self.centered(y + 109, note, 1, LIGHT);
            self.centered(
                y + 126,
                &format!(
                    "V  MOTION {}    M  SOUND {}",
                    if opt.calm { "LOW" } else { "FULL" },
                    opt.audio_status(silent)
                ),
                1,
                MOON,
            );
            self.centered(y + 147, "F2  SETTINGS    /    AUDIO AND CONTROLS", 1, LIGHT);
            self.centered(
                y + 177,
                &format!(
                    "ESC RESUME   {} RETRY{}",
                    k(Retry),
                    if book.enabled() { "   T TITLE" } else { "" }
                ),
                1,
                LIGHT,
            );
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
            self.centered(
                y + 178,
                &format!("{}  TRY AGAIN    T  EXIT TO TITLE", k(Use)),
                1,
                LIGHT,
            );
            self.centered(
                y + 199,
                &format!("{}  COUNTER    /    F2  SETTINGS", k(Counter)),
                1,
                MOON,
            );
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
            let detail = if book.continued {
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
                self.centered(y + 161, detail, 1, MOON);
            } else {
                self.centered(y + 149, detail, 1, MOON);
            }
            self.rect(128, y + 172, 384, 1, SHADE);
            let again = if book.practice && win {
                format!("{}  PRACTICE AGAIN", k(Use))
            } else if !win || s.ordinal().is_none() {
                format!("{}  RETRY ROOM", k(Retry))
            } else {
                format!(
                    "{} {}     {} RETRY",
                    k(Use),
                    if s.next().is_some() {
                        "NEXT STATION"
                    } else {
                        "NEW RUN"
                    },
                    k(Retry)
                )
            };
            self.centered(y + 179, &again, 1, LIGHT);
            self.centered(
                y + 199,
                if book.enabled() {
                    "F3  PRACTICE      T  TITLE"
                } else {
                    "F2  SETTINGS      ESC  EXIT"
                },
                1,
                MOON,
            );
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
    p: Res<Panel>,
    mut images: ResMut<Assets<Image>>,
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
    } else {
        let front = (player.rotation * Vec3::X).xy();
        d.bruise(&f, front, &opt);
        if !opt.calm && opt.prefs.streaks {
            d.speed(&f, front, opt.prefs.flashes);
        }
        d.tally(&f, opt.calm);
        d.vitals(&f);
        if f.assisted() {
            d.print(16, 292, "ASSIST", 1, MOON);
        }
        d.aim(&f, opt.calm);
        d.direction(&f, front, opt.calm);
        if opt.prefs.large_sight {
            for dx in [-1, 1] {
                d.rect(318 + dx * 13, 178, 5, 4, BLACK);
                d.rect(319 + dx * 13, 179, 3, 2, BONE);
            }
            d.rect(318, 178, 4, 4, BONE);
        }
        d.guard_sight(&f, &opt);
        d.route(&f, &player, &opt.prefs);
        if opt.prefs.captions || opt.needs_captions(audio.silent()) {
            d.captions(&f, &player);
        }
    }
    d.shutter(&f, opt.calm);
}

#[cfg(test)]
mod tests {
    use super::*;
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
                Draw(&mut pixels, EDITIONS[0], false).route(&f, &player, &opt.prefs);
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
