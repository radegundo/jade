//! The pointer stays at the sight. This instrument only reports its direction.
use super::*;
use press::{BRONZE, HONEY, WINE};
use std::sync::LazyLock;

// The centre is two thirds across and three quarters up the visible viewport.
// All measurements are HUD pixels. The image scales with the letterboxed game.
pub(super) const AT: IVec2 = IVec2::new((2 * W + 1) / 3, H / 4);
pub(super) const R: i32 = 64;
const SIGIL: usize = 24 * 13;

// Cut a small, indexed stamp from each engraving once. Half-covered cells
// survive as solid pixels, so the teeth, rails and hammer stay sharp.
static STAMPS: LazyLock<[[u8; SIGIL]; 8]> = LazyLock::new(|| {
    let mut scratch = vec![0; (32 * W * 4) as usize];
    let palette = EDITIONS[0];
    std::array::from_fn(|slot| {
        scratch.fill(0);
        Draw(&mut scratch, palette, false).engraving(slot, IVec2::new(24, 13), BONE, HONEY);
        let pixels = scratch.as_chunks::<4>().0;
        std::array::from_fn(|i| {
            let at = (i / 24 * W as usize + i % 24) * 2;
            let mut face = 0;
            let mut brass = 0;
            for k in [at, at + 1, at + W as usize, at + W as usize + 1] {
                face += usize::from(pixels[k] == palette.rgba(BONE));
                brass += usize::from(pixels[k] == palette.rgba(HONEY));
            }
            if face + brass < 2 {
                0
            } else if brass > face {
                2
            } else {
                1
            }
        })
    })
});

impl Draw<'_> {
    fn stamp(&mut self, slot: usize, pos: IVec2, lit: bool) {
        let tones = [BLACK, if lit { BONE } else { MOON }, HONEY];
        for shadow in [true, false] {
            for (i, &v) in STAMPS[slot].iter().enumerate() {
                if v == 0 {
                    continue;
                }
                let x = pos.x + (i % 24) as i32 - 12;
                let y = pos.y + (i / 24) as i32 - 6;
                if shadow {
                    self.rect(x - 1, y, 3, 1, BLACK);
                    self.rect(x, y - 1, 1, 3, BLACK);
                } else {
                    self.rect(x, y, 1, 1, tones[v as usize]);
                }
            }
        }
    }

    fn dial_label(&mut self, x: i32, y: i32, text: &str, ink: Ink) {
        let left = x - text.len() as i32 * 4;
        for (u, v) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            self.print(left + u, y + v, text, 1, BLACK);
        }
        self.print(left, y, text, 1, ink);
    }

    pub(super) fn armory(&mut self, w: &wheel::Wheel, current: usize, pref: &settings::Prefs) {
        let choice = w.preview.unwrap_or(current);
        let action = settings::SLOTS[choice];
        // No full-screen scrim. Only the small dial contributes any pixels.
        // Leave the gaps between slices transparent, including the outer edge.
        for dy in -R..=R {
            for dx in -R..=R {
                let rr = dx * dx + dy * dy;
                if rr > R * R {
                    continue;
                }
                let (ink, opacity) = if rr < 30 * 30 {
                    (BLACK, 116)
                } else {
                    let p = Vec2::new(dx as f32, dy as f32);
                    let (sector, edge) = wheel::sector(p);
                    if edge > 0.467 {
                        continue;
                    }
                    let selected = sector == choice;
                    if rr >= 62 * 62 {
                        if selected { (BONE, 249) } else { (BRONZE, 173) }
                    } else if rr < 32 * 32 {
                        if selected { (HONEY, 236) } else { (EDGE, 136) }
                    } else if selected {
                        (WINE, 166)
                    } else {
                        (DUSK, 99)
                    }
                };
                let k = (((AT.y + dy) * W + AT.x + dx) * 4) as usize;
                let mut color = self.1.rgba(ink);
                color[3] = opacity;
                self.0[k..k + 4].copy_from_slice(&color);
            }
        }
        for i in settings::PLAYABLE {
            let item = settings::SLOTS[i];
            let axis = wheel::vector(i);
            let xy = |r: f32| AT + (axis * r).round().as_ivec2();
            let at = xy(47.);
            if i == choice {
                let tip = xy(28.);
                let a = xy(34.);
                let cross = (axis.perp() * 3.).round().as_ivec2();
                let (l, r) = (a + cross, a - cross);
                self.cut(&[(l.x, l.y), (tip.x, tip.y), (r.x, r.y)], BONE);
            }
            if i == current {
                let m = xy(62.);
                self.cut(
                    &[
                        (m.x - 3, m.y),
                        (m.x, m.y - 3),
                        (m.x + 3, m.y),
                        (m.x, m.y + 3),
                    ],
                    HONEY,
                );
            }
            let key = pref.label(item);
            let short = key.len() == 1;
            self.stamp(
                i,
                at - IVec2::new(0, if short { 4 } else { 0 }),
                i == choice,
            );
            if short {
                self.dial_label(at.x, at.y + 4, key, if i == choice { BONE } else { HONEY });
            }
        }
        // The hub always shows the actual binding, including long remapped keys.
        self.dial_label(AT.x, AT.y - 18, pref.label(action), HONEY);
        self.dial_label(AT.x, AT.y - 4, action.name(), BONE);
        self.dial_label(
            AT.x,
            AT.y + 10,
            if choice == current { "KEEP" } else { "DRAW" },
            HONEY,
        );
    }

    pub(super) fn dial_help(&mut self, w: &wheel::Wheel, current: usize, pref: &settings::Prefs) {
        let choice = w.preview.unwrap_or(current);
        let role = wheel::ROLES[choice];
        let hint = format!("RELEASE {}   ESC BACK", pref.label(Swap));
        // Reuse the equipped-weapon corner. Keep text away from moving targets.
        let x = 624 - 8 * role.len() as i32;
        self.dial_label(
            (624 + x) / 2,
            if pref.tutorial { 316 } else { 336 },
            role,
            BONE,
        );
        if pref.tutorial {
            self.dial_label(624 - 4 * hint.len() as i32, 336, &hint, HONEY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_stamp_still_identifies_all_eight_tools() {
        for (i, shape) in STAMPS.iter().enumerate() {
            assert!(shape.iter().filter(|&&v| v != 0).count() >= 35);
            for other in &STAMPS[..i] {
                assert!(
                    shape
                        .iter()
                        .zip(other)
                        .filter(|(a, b)| (**a == 0) != (**b == 0))
                        .count()
                        > 15
                );
            }
        }
    }
    #[test]
    fn the_dial_never_dims_the_sight_or_the_view_outside_its_ring() {
        assert_eq!(AT, IVec2::new(427, 90));
        let mut pixels = vec![0; (W * H * 4) as usize];
        let mut wheel = wheel::Wheel::default();
        for palette in EDITIONS {
            for big in [false, true] {
                for (n, slot) in settings::PLAYABLE.into_iter().enumerate() {
                    pixels.fill(0);
                    wheel.preview = Some(slot);
                    let current = settings::PLAYABLE[(n + 1) % settings::PLAYABLE.len()];
                    Draw(&mut pixels, palette, big).armory(&wheel, current, &default());
                    let pix = pixels.as_chunks::<4>().0;
                    let mut area = 0;
                    let mut clear = 0;
                    for (n, p) in pix.iter().enumerate().filter(|(_, p)| p[3] != 0) {
                        area += 1;
                        clear += i32::from(p[3] <= 120);
                        let pos = IVec2::new(n as i32 % W, n as i32 / W);
                        assert!(
                            (pos - AT).length_squared() <= (R + 2) * (R + 2),
                            "{pos} / {slot}"
                        );
                        assert!(pos.x > W / 2 + 36 && pos.y < H / 2 - 20);
                    }
                    assert!(area <= W * H * 6 / 100 && area > 11000);
                    assert!(clear * 100 > area * 54, "{area} covered, {clear} clear");
                    for i in settings::PLAYABLE {
                        let spot = AT
                            + (wheel::vector(i) * 52. + wheel::vector(i).perp() * 17.)
                                .round()
                                .as_ivec2();
                        let cell = pix[(spot.y * W + spot.x) as usize];
                        assert_eq!(cell[3], if i == slot { 166 } else { 99 });
                    }
                }
            }
        }
    }
}
