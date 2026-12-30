//! The same enamel board hangs over the title and over a paused game.
//! Menus and clicks share one 640 x 360 coordinate space.
use super::*;
use crate::nightfall::{
    press::{LIVERY, SUN},
    settings::{self, Page},
};
// The long Gallery name occupies 256 pixels. Leave two letter cells of
// breathing room even for a slow record or an eleven-row large-type label.
fn practice_record(t: Option<f32>) -> String {
    match t {
        None => "NO BEST".into(),
        Some(s) if s >= 1000. => format!("BEST {:.0} S", s),
        Some(s) => format!("BEST {s:.2} S"),
    }
}

impl Draw<'_> {
    pub(super) fn desk(&mut self, book: &profile::Book, opt: &Options, silent: bool) {
        let s = &book.desk;
        let page = s.page;
        let row = s.row;
        for x in [125, 513] {
            self.rect(x, 0, 3, 42, BLACK);
            self.rect(x + 1, 0, 1, 42, EDGE);
        }
        self.cut(
            &[
                (95, 34),
                (106, 23),
                (534, 23),
                (545, 34),
                (545, 321),
                (534, 332),
                (106, 332),
                (95, 321),
            ],
            BLACK,
        );
        for y in [29, 325] {
            self.rect(110, y, 420, 1, MOON);
        }
        if !page.title() {
            for (i, p) in settings::TABS.iter().enumerate() {
                let x = 104 + 108 * i as i32;
                if page == *p {
                    self.cut(&[(x + 6, 43), (x + 105, 43), (x + 99, 70), (x, 70)], LIVERY);
                }
                self.print(
                    x + 52 - 4 * p.name().len() as i32,
                    53,
                    p.name(),
                    1,
                    if page == *p { BONE } else { MOON },
                );
            }
            self.rect(119, 77, 402, 1, EDGE);
        } else {
            self.feather(129, 48, 1.);
            self.feather(490, 48, 1.);
            self.centered(49, page.name(), 2, BONE);
            self.rect(119, 76, 402, 1, EDGE);
        }
        if page == Page::Credits {
            let lines = [
                ("THE HERON LINE", BONE),
                ("A JADE NIGHTFALL PRODUCTION", MOON),
                ("CREATIVE DIRECTION    /    RADE", LIGHT),
                ("NIGHTFALL CODE AND ART    /    CODEX WITH RADE", LIGHT),
                ("RUST   /   BEVY   /   JADE AND JADE ED", LIGHT),
                ("EYESPLIT   /   SHANE IVERS   /   CC BY 4.0", LIGHT),
                ("FIELD RECORDINGS    /    FREESOUND VIA OPENVERSE", LIGHT),
                ("MECHANISMS    /    REAL SFX   +   EARSHOT", LIGHT),
                ("RECORDISTS    /    AUDIO CREDITS IN THIS KIT", MOON),
            ];
            for (i, (line, color)) in lines.iter().enumerate() {
                self.centered(95 + i as i32 * 21, line, 1, *color);
            }
        }
        if page == Page::Quit {
            self.centered(101, "RETURN TO THE DESKTOP", 1, MOON);
        }
        for i in 0..page.count() {
            let y = page.y(i);
            let selected = row == i;
            let col = if selected { BONE } else { LIGHT };
            if selected {
                let height = if page.title() {
                    26
                } else if page == Page::Keys {
                    14
                } else {
                    15
                };
                self.rect(115, y - 4, 410, height, SHADE);
                self.rect(115, y - 4, 4, height, SUN);
            }
            if page.title() {
                self.print(141, y, page.label(i), 2, col);
                if page == Page::Practice {
                    let (note, ink) = if i == drill::ROW {
                        ("COUNTERS".into(), SIGNAL)
                    } else if i == drill::YARD {
                        ("SPUR".into(), MOON)
                    } else {
                        (
                            practice_record(book.record_for(i, opt.prefs.support.affects(i == 2))),
                            MOON,
                        )
                    };
                    self.print(517 - 8 * note.len() as i32, y + 5, &note, 1, ink);
                }
            } else {
                self.print(133, y, page.label(i), 1, col);
                let mut value = match (page, i) {
                    (Page::Audio, settings::TEST_ROW) => {
                        self.cut(&[(306, y + 4), (316, y - 1), (316, y + 10)], col);
                        self.cut(&[(365, y + 4), (355, y - 1), (355, y + 10)], col);
                        settings::AUDITIONS[s.audition].to_string()
                    }
                    (Page::Audio, 6) if !opt.prefs.captions && opt.needs_captions(silent) => {
                        "AUTO ON".to_string()
                    }
                    _ => page.value(i, opt),
                };
                if let Some((lo, hi)) = page.meter(i) {
                    let v = value.parse::<u8>().unwrap_or(lo);
                    let x = 314
                        + (i32::from(v) - i32::from(lo)) * 143 / (i32::from(hi) - i32::from(lo));
                    self.rect(314, y + 2, 144, 3, EDGE);
                    self.rect(314, y + 2, x - 314, 3, if selected { SUN } else { MOON });
                    self.rect(x - 1, y - 2, 3, 11, col);
                }
                if selected && s.binding {
                    value = "PRESS KEY".to_string();
                }
                self.print(
                    510 - 8 * value.len() as i32,
                    y,
                    &value,
                    1,
                    if selected { SIGNAL } else { MOON },
                );
            }
        }
        let status = if book.prefs_error {
            Some("SETTINGS FILE UNAVAILABLE   /   SESSION ONLY")
        } else if page == Page::Audio {
            Some(if silent {
                "CAPTIONS ON  /  CONNECT AUDIO AND RESTART"
            } else if opt.muted || opt.prefs.levels.master == 0 {
                "MUTED   /   ESSENTIAL CAPTIONS ON"
            } else if row == settings::TEST_ROW && s.audition >= settings::FIRST_RIFF {
                if opt.prefs.levels.music == 0 {
                    "MUSIC OFF   /   RAISE MUSIC TO HEAR THIS TRACK"
                } else {
                    "EYESPLIT   /   SHANE IVERS   /   ENTER TO PLAY"
                }
            } else if opt.prefs.levels.effects == 0 {
                "EFFECTS OFF  /  ESSENTIAL CAPTIONS ON"
            } else if row == settings::TEST_ROW {
                "ARROWS CHOOSE    /    ENTER PLAYS THE SAMPLE"
            } else {
                "ARROWS ADJUST   /   TEST MIX PLAYS A SAMPLE"
            })
        } else if page == Page::Keys && settings::ACTIONS[row] == settings::Action::Dash {
            Some("TAP TO DASH    /    HOLD TO SLIDE")
        } else if page == Page::Practice {
            Some(if row == drill::ROW {
                "RETURN THREE BOLTS   /   NO HULL DAMAGE"
            } else if row == drill::YARD {
                "TAKE THE NORTH LOOP OR RUN THE YARD DIRECT"
            } else {
                "PRACTICE   /   CHECKPOINT AND TIMES UNCHANGED"
            })
        } else if page.motion_locked(row, opt.calm) {
            Some("TURN LOW MOTION OFF TO EDIT EFFECTS")
        } else if page == Page::Motion {
            Some("F10 WINDOW SIZE   /   F11 FULL SCREEN")
        } else if page == Page::Mouse {
            Some(match row {
                0 => "100 IS THE ORIGINAL MOUSE SPEED",
                1 => "REVERSE UP AND DOWN WHEN AIMING",
                2 => "SHOW MOVEMENT AND RELAY TIPS",
                3 => "TALLER LETTERS IN MENUS AND CAPTIONS",
                4 => "DOUBLE CHARGE TIME   /   ON START OR RETRY",
                _ => "ADD 20 S TO LAST TRAIN   /   ON START OR RETRY",
            })
        } else {
            None
        };
        if page == Page::Mouse && (row >= 4 || opt.prefs.support.affects(true)) {
            self.centered(253, "ASSISTED TIMES SAVED SEPARATELY", 1, SIGNAL);
        }
        if let Some(t) = status {
            self.centered(
                273,
                t,
                1,
                if silent && page == Page::Audio || book.prefs_error {
                    SUN
                } else {
                    MOON
                },
            );
        }
        self.rect(115, 289, 410, 1, EDGE);
        self.print(116, 303, "ESC BACK", 1, LIGHT);
        if s.binding {
            self.print(
                212,
                303,
                if s.reserved {
                    "RESERVED   /   TRY ANOTHER KEY"
                } else {
                    "PRESS A KEY OR MOUSE BUTTON"
                },
                1,
                SUN,
            );
        } else if let Some(j) = s.conflict {
            self.print(
                212,
                303,
                &format!("SWAP WITH {}   /   ENTER", page.label(j)),
                1,
                SUN,
            );
        } else if s.reset {
            self.print(212, 303, "ENTER TO RESTORE THIS PAGE", 1, SUN);
        } else if !page.title() {
            self.print(
                216,
                303,
                if page == Page::Keys {
                    "TAB PAGE   ENTER REBIND"
                } else {
                    "TAB PAGE   ARROWS EDIT"
                },
                1,
                MOON,
            );
            self.print(468, 303, "RESET", 1, LIGHT);
        } else {
            self.print(
                346,
                303,
                if page == Page::Credits {
                    "ENTER TO RETURN"
                } else {
                    "ENTER TO SELECT"
                },
                1,
                MOON,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paused_view_paints_both_controls_and_the_locked_blur_hint_at_both_type_sizes() {
        let mut book = profile::Book::open(false);
        book.desk.show(Page::Motion, None);
        book.desk.row = settings::BLUR_ROW;
        for bigger in [false, true] {
            for calm in [false, true] {
                let mut opt = Options { calm, ..default() };
                opt.prefs.bigger = bigger;
                let palette = EDITIONS[opt.edition];
                let mut pixels = vec![0; (W * H * 4) as usize];
                Draw(&mut pixels, palette, bigger).desk(&book, &opt, false);
                let mut expected = vec![0; pixels.len()];
                let mut sample = Draw(&mut expected, palette, bigger);
                let blur = Page::Motion.y(settings::BLUR_ROW);
                let light = Page::Motion.y(settings::LIGHT_ROW);
                sample.rect(115, blur - 4, 410, 15, SHADE);
                sample.rect(115, blur - 4, 4, 15, SUN);
                sample.rect(115, light - 4, 410, 15, BLACK);
                sample.print(133, blur, "MOTION BLUR", 1, BONE);
                let value = if calm { "OFF / LOW MOTION" } else { "ON" };
                sample.print(510 - 8 * value.len() as i32, blur, value, 1, SIGNAL);
                sample.print(133, light, "STATION LIGHT", 1, LIGHT);
                sample.print(494, light, "ON", 1, MOON);
                sample.rect(115, 269, 410, 18, BLACK);
                let hint = if calm {
                    "TURN LOW MOTION OFF TO EDIT EFFECTS"
                } else {
                    "F10 WINDOW SIZE   /   F11 FULL SCREEN"
                };
                sample.centered(273, hint, 1, MOON);
                for y in (blur - 4..blur + 11)
                    .chain(light - 4..light + 11)
                    .chain(269..287)
                {
                    let i = ((y * W + 115) * 4) as usize;
                    assert_eq!(
                        &pixels[i..i + 410 * 4],
                        &expected[i..i + 410 * 4],
                        "row {y}, large type {bigger}, low motion {calm}"
                    );
                }
            }
        }
    }

    #[test]
    fn practice_times_always_clear_the_gallery_label() {
        let end = 141 + 16 * Page::Practice.label(1).len();
        for t in [
            None,
            Some(0.01),
            Some(17.50),
            Some(999.99),
            Some(1000.),
            Some(259200.),
        ] {
            let text = practice_record(t);
            assert!(517 - 8 * text.len() >= end + 16, "{text}");
        }
    }
}
