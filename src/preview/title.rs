//! Pixel title sequence. The illustration uses the live inks. The train rolls
//! behind the bridge while the clockwork heron settles on the upper wire.
use super::*;
use crate::nightfall::press::{LIVERY, MIST, SUN};
// The upper departure ticket and the existing High Line row share one
// destination. Keep the order, key handling and restore dialog in play().
const FEATURE: &str = "HIGH LINE / LATEST CAMPAIGN";
const DISTANCE: &str = "3 STATIONS / 192 MACHINES";
const NAV: &str = "ARROWS MOVE / ENTER OR CLICK";
pub(in crate::nightfall) fn title_pick(p: Vec2, resumable: bool) -> Option<usize> {
    if !(28.0..289.0).contains(&p.x) {
        return None;
    }
    if (157.0..184.0).contains(&p.y) {
        Some(0)
    } else if (8.0..40.0).contains(&p.y) || (185.0..211.0).contains(&p.y) {
        Some(7)
    } else if resumable && (212.0..238.0).contains(&p.y) {
        Some(1)
    } else if (273.0..301.0).contains(&p.y) {
        Some(if p.x < 119. {
            2
        } else if p.x < 214. {
            3
        } else {
            4
        })
    } else if (301.0..323.0).contains(&p.y) {
        Some(if p.x < 170. { 5 } else { 6 })
    } else {
        None
    }
}
impl Draw<'_> {
    pub(super) fn cut(&mut self, pts: &[(i32, i32)], ink: Ink) {
        let Some((_, top)) = pts.iter().min_by_key(|a| a.1) else {
            return;
        };
        let bottom = pts.iter().map(|a| a.1).max().unwrap_or(*top);
        for y in (*top).max(0)..bottom.min(H) {
            let mut spans = [0; 20];
            let mut k = 0;
            for (&(x1, y1), &(x2, y2)) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                if (y1 > y) != (y2 > y) {
                    spans[k] = x1 + (x2 - x1) * (y - y1) / (y2 - y1);
                    k += 1;
                }
            }
            spans[..k].sort_unstable();
            for p in spans[..k].as_chunks::<2>().0 {
                self.rect(p[0], y, (p[1] - p[0]).max(1), 1, ink);
            }
        }
    }
    pub(super) fn disk(&mut self, x: i32, y: i32, r: i32, ink: Ink) {
        for j in -r..=r {
            let dx = (((r * r - j * j) as f32).sqrt().round()) as i32;
            self.rect(x - dx, y + j, 2 * dx + 1, 1, ink)
        }
    }
    fn poster(&mut self, t: f32) {
        self.rect(0, 0, W, H, press::SKY);
        self.disk(493, 128, 100, SUN);
        self.cut(
            &[
                (236, 214),
                (329, 138),
                (390, 177),
                (411, 172),
                (486, 210),
                (594, 162),
                (642, 187),
                (641, 287),
                (233, 310),
            ],
            MIST,
        );
        self.cut(
            &[
                (236, 265),
                (397, 219),
                (435, 231),
                (477, 220),
                (514, 223),
                (554, 208),
                (604, 211),
                (643, 200),
                (643, 335),
                (249, 335),
            ],
            SHADE,
        );
        // Arches have a second shadow on the inner lip.
        for x in (267..660).step_by(46) {
            self.rect(x, 233, 8, 90, DUSK);
            for i in 0..=38 {
                let h = (19. - (361. - ((i - 19) * (i - 19)) as f32).max(0.).sqrt()).round() as i32;
                self.rect(x + 8 + i, 233, 1, h + 6, DUSK);
            }
        }
        self.rect(253, 229, 390, 5, BLACK);
        for i in 0..7 {
            let x = 676 - ((t * 33.) as i32 + 83 * i + 33).rem_euclid(581);
            self.cut(
                &[
                    (x - 79, 208),
                    (x - 74, 203),
                    (x - 12, 203),
                    (x - 5, 207),
                    (x, 218),
                    (x, 227),
                    (x - 79, 227),
                ],
                BLACK,
            );
            for j in 0..6 {
                self.rect(x - 73 + j * 10, 208, 7, 8, LIGHT);
            }
            self.rect(x - 79, 220, 79, 2, LIVERY);
            for dx in [-70, -61, -19, -10] {
                self.disk(x + dx, 226, 3, BLACK);
            }
        }
        for (x, y) in [(592, 181), (306, 174), (365, 184)] {
            self.rect(x, y, 3, 51, BLACK);
            self.rect(x - 16, y + 5, 23, 2, BLACK);
            self.line(IVec2::new(x - 12, y + 6), IVec2::new(x, y + 15), BLACK);
        }
        self.line(IVec2::new(286, 179), IVec2::new(355, 189), BLACK);
        self.line(IVec2::new(355, 189), IVec2::new(583, 186), BLACK);
        self.line(IVec2::new(583, 186), IVec2::new(640, 181), BLACK);
        for (x, y, w) in [
            (610, 157, 24),
            (637, 122, 29),
            (337, 173, 22),
            (366, 241, 16),
            (558, 263, 18),
        ] {
            self.rect(x - 2, y + 26, 5, 120, BLACK);
            for j in 0..5 {
                let h = y + j * 18;
                let r = w * (j + 3) / 6;
                self.cut(
                    &[
                        (x - r, h + 35),
                        (x, h),
                        (x + r, h + 35),
                        (x + r / 3, h + 32),
                        (x + r - 2, h + 41),
                        (x - r + 2, h + 41),
                        (x - r / 3, h + 32),
                    ],
                    BLACK,
                )
            }
        }
        self.cut(
            &[
                (278, 251),
                (342, 273),
                (376, 269),
                (420, 293),
                (475, 298),
                (552, 270),
                (618, 245),
                (642, 245),
                (642, 361),
                (278, 361),
            ],
            DUSK,
        );
        // Near overhead carrier.
        self.cut(&[(341, 0), (352, 0), (361, 360), (342, 360)], BLACK);
        self.cut(&[(344, 14), (449, 5), (448, 10), (344, 22)], BLACK);
        self.cut(&[(344, 18), (302, 20), (302, 26), (344, 23)], BLACK);
        self.cut(&[(347, 56), (353, 57), (393, 16), (384, 15)], BLACK);
        for x in [404, 433] {
            self.rect(x, 10, 3, 21, BLACK);
            for y in [14, 19, 24] {
                self.rect(x - 4, y, 11, 2, BLACK);
            }
        }
        self.rect(403, 29, 33, 3, BLACK);
        for j in 0..2 {
            self.line(IVec2::new(435, 30 + j), IVec2::new(641, 59 + j), BLACK);
            self.line(IVec2::new(351, 18 + j), IVec2::new(640, 3 + j), BLACK);
            self.line(IVec2::new(340, 102 + j), IVec2::new(640, 64 + j), BLACK);
        }
        self.heron(t);
        self.cut(&[(314, 306), (641, 280), (641, 360), (280, 360)], BLACK);
        for j in 0..3 {
            self.line(IVec2::new(311, 316 + j), IVec2::new(642, 290 + j), LIVERY);
        }
    }
    fn heron(&mut self, t: f32) {
        let lift = ((2.05 * t).sin() * 3.).round() as i32;
        let fan = (((t * 1.35).sin() + 0.4).max(0.).powi(3) * 4.) as i32;
        let head = ((t * 1.45).cos() * 3.) as i32;
        let blink = (t % 5.1 - 3.85).abs() < 0.071;
        let y = lift;
        // Two articulated legs hook over the cable.
        for (i, s) in [(0, 0), (21, 4)] {
            self.cut(
                &[
                    (445 + i, 145 + y),
                    (451 + i, 149 + y),
                    (424 + i, 168 + s),
                    (432 + i, 184),
                    (426 + i, 186),
                    (414 + i, 165 + s),
                ],
                BLACK,
            );
            for j in 0..3 {
                let x = 422 + i + j * 5;
                self.cut(
                    &[(x, 182), (x + 6, 182), (x + 7, 189), (x, 194), (x + 3, 187)],
                    BLACK,
                );
            }
        }
        self.cut(
            &[
                (381, 171 + y),
                (443, 127 + y),
                (492, 131 + y),
                (476, 151 + y),
                (450, 164 + y),
                (426, 159 + y),
            ],
            BLACK,
        );
        self.cut(
            &[
                (446, 97 + y),
                (508, 127 + y),
                (521, 143 + y),
                (471, 151 + y),
            ],
            BLACK,
        );
        self.cut(&[(448, 100 + y), (500, 127 + y), (475, 122 + y)], MIST);
        self.cut(
            &[
                (476, 114 + y),
                (491, 87 + y + head),
                (535, 109 + y + head),
                (551, 145 + y + head),
                (492, 125 + y),
            ],
            BLACK,
        );
        self.cut(
            &[
                (490, 87 + y + head),
                (535, 108 + y + head),
                (540, 116 + y + head),
                (491, 91 + y + head),
            ],
            MOON,
        );
        self.cut(
            &[
                (513, 122 + y + head),
                (547, 138 + y + head),
                (584, 182 + y + head),
                (540, 156 + y + head),
            ],
            BLACK,
        );
        self.cut(
            &[
                (524, 133 + y + head),
                (548, 141 + y + head),
                (582, 180 + y + head),
            ],
            MOON,
        );
        if !blink {
            self.cut(
                &[
                    (499, 104 + y + head),
                    (525, 116 + y + head),
                    (529, 124 + y + head),
                    (505, 113 + y + head),
                ],
                SIGNAL,
            );
        }
        // Split primary tips flex only at the lower hinge.
        self.cut(
            &[
                (477, 146 + y),
                (432, 95 + y - fan),
                (405, 88 + y - fan),
                (423, 134 + y),
                (458, 152 + y),
            ],
            BLACK,
        );
        self.cut(&[(471, 144 + y), (423, 113 + y), (452, 141 + y)], SHADE);
        for j in 0..3 {
            let k = j * 19;
            let flutter = (j - 1) * fan;
            self.cut(
                &[
                    (425, 100 + k / 2 + y),
                    (368 + j * 6, 60 + k + flutter + y),
                    (374 + j * 6, 73 + k + flutter + y),
                    (436, 124 + k / 2 + y),
                ],
                BLACK,
            );
            self.cut(
                &[
                    (424, 100 + k / 2 + y),
                    (368 + j * 6, 60 + k + flutter + y),
                    (373 + j * 6, 61 + k + flutter + y),
                ],
                MOON,
            );
        }
    }

    fn wordmark(&mut self) {
        // Narrow hand-cut capitals on a single 7-degree rake.
        let mut x = 28;
        for ch in "NIGHTFALL".chars() {
            let w = match ch {
                'I' => 12,
                'L' => 25,
                _ => 30,
            };
            for row in 0_i32..64 {
                for col in 0..w {
                    let left = col < 10;
                    let right = col >= w - 10;
                    let end = !(9..55).contains(&row);
                    let chamfer = col.min(w - 1 - col) + row.min(63 - row) >= 5;
                    let solid = match ch {
                        'N' => left || right || (col * 3 - row - 12).abs() < 11,
                        'I' => true,
                        'G' => {
                            (left
                                || end
                                || right && !(17..31).contains(&row)
                                || col >= 15 && (31..40).contains(&row))
                                && chamfer
                        }
                        'H' => left || right || (28..37).contains(&row),
                        'T' => row < 10 || (10..20).contains(&col),
                        'F' => left || row < 10 || col < 25 && (27..37).contains(&row),
                        'A' => {
                            (left || right || row < 10 || (32..41).contains(&row))
                                && (row > 12 || chamfer)
                        }
                        _ => left || row >= 54,
                    };
                    if solid {
                        let shift = (63 - row) / 8;
                        self.rect(x + col + shift, 86 + row, 1, 1, BONE);
                    }
                }
            }
            x += w + 4;
        }
    }
    fn high_line_ticket(&mut self, selected: bool) {
        let paper = if selected { press::WINE } else { DUSK };
        self.rect(28, 8, 261, 32, paper);
        self.rect(28, 8, 39, 32, press::HONEY);
        for y in [8, 39] {
            self.disk(67, y, 3, BLACK);
        }
        for y in (14..36).step_by(4) {
            self.rect(67, y, 1, 2, press::HONEY);
        }
        self.print(32, 16, "F7", 2, BLACK);
        self.print(72, 13, FEATURE, 1, BONE);
        self.print(72, 27, DISTANCE, 1, press::HONEY);
    }
    pub(super) fn title(&mut self, b: &profile::Book, opt: &Options) {
        self.poster(if opt.calm { 0. } else { b.clock });
        self.cut(&[(0, 0), (344, 0), (298, 360), (0, 360)], BLACK);
        self.cut(&[(342, 0), (347, 0), (301, 360), (296, 360)], LIVERY);
        self.cut(&[(353, 0), (354, 0), (308, 360), (307, 360)], MOON);
        if b.desk.open {
            // Keep the landscape and the paper cut. No cropped words behind the panel.
            self.rect(0, 0, 97, 360, press::SHADE);
            for (j, x) in [36, 44, 52].into_iter().enumerate() {
                let y = 110 - j as i32 * 3;
                self.cut(
                    &[(x, y + 118), (x + 3, y + 118), (x + 25, y), (x + 22, y)],
                    if j == 0 { LIVERY } else { BLACK },
                );
            }
            return;
        }
        if !b.restoring {
            self.high_line_ticket(b.row == 7);
        }
        self.print(38, 51, "J A D E", 2, MOON);
        for j in 0..3 {
            let x = 169 + 7 * j;
            self.cut(&[(x, 67), (x + 6, 51), (x + 10, 51), (x + 4, 67)], LIVERY);
        }
        self.rect(210, 58, 77, 2, LIVERY);
        self.wordmark();
        let checkpoint = b.checkpoint();
        for (row, y, label) in [
            (0, 163, "NEW RUN"),
            (7, 191, "HIGH LINE"),
            (1, 218, "CONTINUE"),
        ] {
            if row == 1 && checkpoint.is_none() {
                continue;
            }
            let selected = row == b.row;
            if selected {
                self.cut(
                    &[(28, y - 6), (287, y - 6), (278, y + 22), (28, y + 22)],
                    press::WINE,
                );
                self.rect(28, y - 6, 3, 28, press::HONEY);
                self.feather(36, y - 2, 1.);
            }
            self.print(67, y, label, 2, if selected { BONE } else { MOON });
            if row == 7 {
                self.print(248, y + 4, "F7", 1, press::HONEY);
            } else {
                self.print(214, y + 4, "CLASSIC", 1, MOON);
            }
        }
        if b.restoring {
            self.rect(20, 178, 275, 166, BLACK);
            self.print(30, 194, "RESTORE SAVE", 2, BONE);
            self.print(32, 231, "KEEP A COPY OF THE DAMAGED FILE", 1, MOON);
            self.print(32, 253, "USE THE LAST GOOD SAVE", 1, MOON);
            self.rect(28, 282, 116, 36, SHADE);
            self.rect(148, 282, 141, 36, press::WINE);
            self.print(53, 296, "ESC BACK", 1, LIGHT);
            self.print(166, 296, "ENTER RESTORE", 1, BONE);
            return;
        }
        // The Continue row occupies the usual help line with a checkpoint.
        // Leave the sound warning its own line on silent devices.
        self.print(
            33,
            if checkpoint.is_some() { 346 } else { 221 },
            NAV,
            1,
            MOON,
        );
        if b.content_changed {
            self.print(33, 251, "STATIONS CHANGED / SAVE SAFE", 1, SIGNAL);
        } else if b.backup {
            self.rect(28, 244, 261, 23, press::WINE);
            self.print(35, 251, "BACKUP LOADED   /   F8 RESTORE", 1, BONE);
        } else if b.loading_failed {
            self.print(33, 251, "CHECK THE ENCOUNTER FILES", 1, SIGNAL);
        } else if b.error {
            self.print(33, 251, "SAVE UNAVAILABLE / SESSION ONLY", 1, SIGNAL);
        } else if let Some((i, t)) = checkpoint
            && b.row == 1
        {
            let stop = if i == 1 {
                "TRANSFER GALLERY"
            } else {
                "LAST PLATFORM"
            };
            let info = if b.checkpoint_assisted() {
                format!("ASSIST   /   {stop}")
            } else {
                format!("{stop}  /  {t:.2} S")
            };
            self.print(33, 251, &info, 1, MOON);
        } else if b.row >= 2 {
            self.print(
                33,
                251,
                match b.row {
                    2 => "F2  AUDIO   VIEW   PLAY   KEYS",
                    3 => "F3  PICK A STATION   /   NO SAVE",
                    4 => "F4  THE HERON LINE",
                    5 => "REMAP KEYS AND MOUSE BUTTONS",
                    7 => "24 CREWS / CLASSIC SAVE INTACT",
                    _ => "RETURN TO THE DESKTOP",
                },
                1,
                BONE,
            );
        } else if opt.prefs.support.affects(true) {
            let text = b.assisted_journey().map_or_else(
                || String::from("ASSIST  /  SEPARATE TIMES"),
                |t| format!("ASSIST BEST  /  {t:.2} S"),
            );
            self.print(33, 251, &text, 1, SIGNAL);
        } else if let Some(t) = b.personal_best() {
            self.print(33, 251, &format!("BEST ROUTE  /  {t:.2} S"), 1, LIGHT);
        } else {
            self.print(33, 251, "BOILER FLOOR  /  01", 1, MOON);
        }
        self.rect(28, 270, 258, 1, press::BRONZE);
        for (i, (x, w, y, label)) in [
            (28, 88, 275, "SETTINGS"),
            (119, 92, 275, "PRACTICE"),
            (214, 74, 275, "CREDITS"),
            (28, 139, 301, "F5 CONTROLS"),
            (170, 118, 301, "ESC QUIT"),
        ]
        .into_iter()
        .enumerate()
        {
            let focus = b.row == i + 2;
            self.rect(x, y, w, 21, if focus { press::WINE } else { DUSK });
            if focus {
                self.rect(x, y, 3, 21, press::HONEY);
            }
            self.print(
                x + w / 2 - 4 * label.len() as i32,
                y + 7,
                label,
                1,
                if focus { BONE } else { LIGHT },
            );
        }
        self.print(
            33,
            332,
            &format!(
                "V  MOTION {}    M  SOUND {}",
                if opt.calm { "LOW" } else { "FULL" },
                opt.audio_status(false)
            ),
            1,
            MOON,
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feature_ticket_is_a_high_line_target_in_both_save_states() {
        for save in [false, true] {
            for y in [8., 24., 39.] {
                for x in [28., 63., 151., 288.] {
                    assert_eq!(title_pick(Vec2::new(x, y), save), Some(7));
                }
            }
            assert_eq!(title_pick(Vec2::new(72., 40.), save), None);
            assert_eq!(title_pick(Vec2::new(289., 20.), save), None);
        }
        for text in [FEATURE, DISTANCE] {
            assert!(72 + text.len() * 8 <= 289);
        }
        assert!(33 + NAV.len() * 8 <= 289);
    }
    #[test]
    fn title_uses_the_same_inks_and_never_targets_a_missing_checkpoint() {
        assert_eq!(title_pick(Vec2::new(54., 167.), false), Some(0));
        for save in [true, false] {
            assert_eq!(title_pick(Vec2::new(54., 193.), save), Some(7));
        }
        assert_eq!(title_pick(Vec2::new(76., 221.), false), None);
        assert_eq!(title_pick(Vec2::new(76., 221.), true), Some(1));
        assert_eq!(title_pick(Vec2::new(410., 208.), true), None);
        let mut buf = vec![0; (W * H * 4) as usize];
        let mut book = profile::Book::open(false);
        for p in EDITIONS {
            let mut d = Draw(&mut buf, p, false);
            for i in [0, 5, 716, 24523] {
                book.clock = i as f32 * 0.1;
                d.title(&book, &Options::default());
            }
            assert!(d.0.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
        }
    }
}
