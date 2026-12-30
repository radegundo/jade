//! Quiet Courtyard. Hit testing and paint share the original art coordinates.
use super::{END, FIRST_LEVEL, lettering::glyph, levels};
use bevy::{
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
};

pub(super) const WIDTH: usize = 1672;
pub(super) const HEIGHT: usize = 941;
pub(super) const LEFT: usize = 231;
pub(super) const ROW_WIDTH: usize = 554;
const CENTER: usize = LEFT + ROW_WIDTH / 2;

pub(super) fn row_height(paused: bool) -> usize {
    if paused { 49 } else { 61 }
}

pub(super) fn row_top(index: usize, paused: bool) -> Option<usize> {
    let first = if paused { 0 } else { FIRST_LEVEL };
    index
        .checked_sub(first)
        .map(|i| (if paused { 323 } else { 338 }) + i * row_height(paused))
}

pub(super) struct Art {
    pub garden: Image,
}

impl Default for Art {
    fn default() -> Self {
        let garden = Image::from_buffer(
            include_bytes!("courtyard.png"),
            ImageType::Extension("png"),
            CompressedImageFormats::empty(),
            true,
            ImageSampler::nearest(),
            default(),
        )
        .expect("built-in courtyard art");
        assert_eq!(
            (garden.width(), garden.height()),
            (WIDTH as u32, HEIGHT as u32)
        );
        Self { garden }
    }
}

type Ink = [u8; 3];
const IVORY: Ink = [245, 237, 208];
const SHADOW: Ink = [17, 22, 23];
const BRONZE: Ink = [163, 152, 119];

struct Canvas<'a>(&'a mut [u8]);

impl Canvas<'_> {
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, color: Ink) {
        for row in y..y + h {
            let at = (row * WIDTH + x) * 4;
            for pixel in self.0[at..at + 4 * w].as_chunks_mut::<4>().0 {
                pixel[..3].copy_from_slice(&color);
            }
        }
    }

    fn text(&mut self, name: &str, x: usize, y: usize, scale: usize, ink: Ink) {
        for (i, c) in name.chars().enumerate() {
            for (v, bits) in glyph(c).into_iter().enumerate() {
                for u in 0..7 {
                    if bits & (64 >> u) != 0 {
                        let px = x + (i * 9 + u) * scale;
                        let py = y + v * scale;
                        self.fill(px, py + scale, scale, scale, SHADOW);
                        self.fill(px, py, scale, scale, ink);
                    }
                }
            }
        }
    }

    fn centered(&mut self, name: &str, y: usize, scale: usize, max: usize) {
        let clipped;
        let mut count = name.chars().count();
        let name = if count > max {
            clipped = format!("{}...", name.chars().take(max - 3).collect::<String>());
            count = max;
            &clipped
        } else {
            name
        };
        let x = CENTER - (count * 9).saturating_sub(2) * scale / 2;
        self.text(name, x, y, scale, IVORY);
    }

    fn diamond(&mut self, x: usize, y: usize, size: usize) {
        for i in 0..=size * 2 {
            let r = size - size.abs_diff(i);
            let top = i < size;
            let py = y + i - size;
            self.fill(x - r - 3, py, 2 * r + 7, 1, SHADOW);
            self.fill(x - r, py, r, 1, if top { IVORY } else { [196, 183, 152] });
            self.fill(x, py, r + 1, 1, if top { [219, 211, 182] } else { BRONZE });
            self.fill(x, py, 1, 1, IVORY);
        }
        self.fill(x - size, y, size * 2 + 1, 1, IVORY);
    }

    fn button(&mut self, y: usize, height: usize, active: bool, hover: bool) {
        let (face, edge) = if active {
            ([83, 108, 80], [167, 184, 137])
        } else if hover {
            ([57, 76, 69], [128, 148, 125])
        } else {
            ([39, 47, 50], [65, 75, 74])
        };
        // Bevel the edges, then let the underlying slate grain show through.
        for dy in 0..height {
            let corner = 3usize.saturating_sub(dy.min(height - 1 - dy) / 3) * 3;
            let x = LEFT + corner;
            let width = ROW_WIDTH - 2 * corner;
            self.fill(x, y + dy, 4, 1, SHADOW);
            self.fill(x + width - 4, y + dy, 4, 1, SHADOW);
            if (6..height - 5).contains(&dy) {
                let at = ((y + dy) * WIDTH + x + 4) * 4;
                for pixel in self.0[at..at + (width - 8) * 4].as_chunks_mut::<4>().0 {
                    let grain = pixel[1].saturating_sub(17).min(30);
                    for (dst, base) in pixel.iter_mut().zip(face) {
                        *dst = base + grain - 8;
                    }
                }
            } else {
                self.fill(
                    x,
                    y + dy,
                    width,
                    1,
                    if (3..6).contains(&dy) { edge } else { SHADOW },
                );
            }
        }
        if active {
            self.diamond(LEFT + 5, y + height / 2, height / 2 - 5);
        }
    }
}

impl Art {
    pub(super) fn render(
        &self,
        image: &mut Image,
        paused: bool,
        selected: usize,
        hovered: Option<usize>,
        level: &str,
        status: &str,
    ) {
        let pixels = image.data.as_deref_mut().unwrap();
        pixels.copy_from_slice(self.garden.data.as_deref().unwrap());
        let mut c = Canvas(pixels);
        let entries = levels();
        let header = if paused {
            format!("Paused / {level}")
        } else {
            "Select a level".to_owned()
        };
        c.centered(&header, if paused { 272 } else { 275 }, 3, 17);
        if !paused {
            for (left, tip) in [(243, 298), (718, 718)] {
                c.fill(left, 286, 55, 3, BRONZE);
                c.diamond(tip, 287, 7);
            }
        }
        let height = row_height(paused);
        for i in 0..END {
            let Some(y) = row_top(i, paused) else {
                continue;
            };
            let name = match i {
                0 => "Resume",
                1 => "Restart",
                _ => entries[i - FIRST_LEVEL].0,
            };
            let active = selected == i;
            c.button(y, height, active, hovered == Some(i));
            let scale = if paused { 3 } else { 4 };
            c.text(
                name,
                LEFT + 80,
                y + (height - 8 * scale) / 2 - 2,
                scale,
                if active { [255, 250, 222] } else { IVORY },
            );
        }
        if status.is_empty() {
            let hint = if paused {
                match selected {
                    0 => "Esc / Return to play",
                    1 => "Restart in free walk",
                    _ => entries[selected - FIRST_LEVEL].1,
                }
            } else {
                "Up/Down  Move   Enter  Select"
            };
            c.centered(hint, 842, 2, 34);
        } else {
            let (title, action) = status.split_once("   /").unwrap_or((status, ""));
            c.centered(title.trim(), 831, 2, 34);
            c.centered(action.trim(), 854, 2, 34);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_menus_fit_the_portal_and_follow_selection() {
        let art = Art::default();
        let mut frame = art.garden.clone();
        for paused in [false, true] {
            let mut bottom = 314;
            for i in 0..END {
                assert_eq!(row_top(i, paused).is_some(), paused || i >= FIRST_LEVEL);
                if let Some(y) = row_top(i, paused) {
                    assert!(y >= bottom);
                    bottom = y + row_height(paused);
                    art.render(&mut frame, paused, i, None, &"X".repeat(256), "");
                    let p = ((y + row_height(paused) / 2) * WIDTH + LEFT + 5) * 4;
                    assert_eq!(&frame.data.as_ref().unwrap()[p..p + 3], &IVORY);
                }
            }
            assert!(bottom < 780);
        }
        for (name, _) in levels() {
            assert!(80 + name.len() * 36 < ROW_WIDTH);
        }
    }
}
