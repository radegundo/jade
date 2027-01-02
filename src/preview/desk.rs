//! The same enamel board hangs over the title and over a paused game.
//! Menus and clicks share one 640 x 360 coordinate space.
use super::*;
use crate::nightfall::{
    press::SUN,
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

// Practice stores CLASSIC and HUNT / ORIGINAL before the sixteen machines.
// Use the same one-based id as slot zero in Fight::deploy.
fn practice_tip(quarry: u8) -> &'static str {
    match quarry.checked_sub(1) {
        Some(id @ 1..=hunt::COUNT) => breach::hint(id),
        _ => "PICK ONE OF 16 MACHINES FOR A COUNTER TIP",
    }
}

impl Draw<'_> {
    pub(super) fn desk(&mut self, book: &profile::Book, opt: &Options, silent: bool) {
        let s = &book.desk;
        let page = s.page;
        let row = s.row;
        let wide = page == Page::Keys;
        let edge = if wide { 44 } else { 95 };
        let far = W - edge;
        for x in [edge + 30, far - 32] {
            self.rect(x, 0, 3, 42, BLACK);
            self.rect(x + 1, 0, 1, 42, EDGE);
        }
        self.cut(
            &[
                (edge, 34),
                (edge + 11, 23),
                (far - 11, 23),
                (far, 34),
                (far, 321),
                (far - 11, 332),
                (edge + 11, 332),
                (edge, 321),
            ],
            BLACK,
        );
        for y in [29, 325] {
            self.rect(edge + 15, y, far - edge - 30, 1, press::HONEY);
        }
        if !page.title() {
            for (i, p) in settings::TABS.iter().enumerate() {
                let x = 104 + 108 * i as i32;
                let active = page == *p;
                self.cut(
                    &[(x + 6, 43), (x + 105, 43), (x + 99, 70), (x, 70)],
                    if active { press::WINE } else { DUSK },
                );
                if active {
                    self.rect(x + 1, 68, 99, 2, press::HONEY);
                }
                self.print(
                    x + 52 - 4 * p.name().len() as i32,
                    53,
                    p.name(),
                    1,
                    if page == *p { BONE } else { MOON },
                );
            }
            if wide {
                self.print(73, 74, "MOVEMENT AND COMBAT", 1, press::HONEY);
                self.print(337, 74, "WEAPONS", 1, press::HONEY);
                self.rect(319, 75, 1, 196, SHADE);
                self.rect(234, 77, 73, 1, SHADE);
                self.rect(401, 77, 172, 1, SHADE);
            } else {
                self.rect(119, 77, 402, 1, EDGE);
            }
        } else {
            let practice = page == Page::Practice;
            let y = if practice { 36 } else { 49 };
            self.feather(129, y - 1, 1.);
            self.feather(490, y - 1, 1.);
            self.centered(y, page.name(), 2, BONE);
            if practice {
                self.centered(
                    62,
                    if row == drill::ROW {
                        "ENTER START   /   SAFE PARRY PRACTICE"
                    } else {
                        "1-4 GROUP   < > CREW   TAB AMMO   ENTER START"
                    },
                    1,
                    MOON,
                );
            }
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
        for i in page.rows() {
            let y = page.y(i);
            let selected = row == i;
            let col = if selected { BONE } else { LIGHT };
            if wide {
                let x = settings::key_left(i);
                let width = settings::KEY_WIDTH;
                let top = y - 5;
                self.rect(
                    x,
                    top,
                    width,
                    settings::KEY_ROW_HEIGHT,
                    if selected { press::WINE } else { DUSK },
                );
                if selected {
                    self.rect(x, top, 4, settings::KEY_ROW_HEIGHT, press::HONEY);
                }
                self.print(x + 11, y, page.label(i), 1, col);
                let value = page.value(i, opt);
                let w = 8 * value.len() as i32;
                let at = x + width - w - 12;
                self.rect(
                    at - 5,
                    top + 1,
                    w + 10,
                    settings::KEY_ROW_HEIGHT - 2,
                    if selected { BONE } else { SHADE },
                );
                self.print(at, y, &value, 1, if selected { BLACK } else { BONE });
                continue;
            }
            if selected {
                let height = if page == Page::Practice {
                    23
                } else if page.title() {
                    26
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
                    } else if i >= drill::HIGH {
                        (format!("HIGH LINE  {}", i + 1 - drill::HIGH), press::HONEY)
                    } else if i == drill::YARD {
                        ("SIDING".into(), MOON)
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
                let value = match (page, i) {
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
                self.print(
                    510 - 8 * value.len() as i32,
                    y,
                    &value,
                    1,
                    if selected { SIGNAL } else { MOON },
                );
            }
        }
        let changed;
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
        } else if wide {
            let action = settings::ACTIONS[row];
            Some(if s.changed {
                changed = format!(
                    "{}   /   NOW BOUND TO {}",
                    action.name(),
                    page.value(row, opt)
                );
                &changed
            } else if let Some(slot) = settings::SLOTS.iter().position(|&a| a == action) {
                wheel::ROLES[slot]
            } else {
                match action {
                    Dash => "AIR OR GROUND   /   DASH INTO A WALL TO KICK",
                    Jump => "TAP AGAIN IN THE AIR   /   HOP ON LANDING",
                    Slide => "SLIDE LOW   /   HOLD BEFORE LANDING TO SKIM",
                    Hook => "PULL TO AN ENEMY OR WALL   /   ALL WEAPONS",
                    Reload => "FILL THE MAGAZINE   /   SWITCH TO CANCEL",
                    Ability => "PARRY WITH SHRIKE OR USE A GUN ABILITY",
                    Swap => "TAP FOR PREVIOUS   /   HOLD FOR THE WEAPON WHEEL",
                    Pause => "ESC ALWAYS PAUSES OR GOES BACK",
                    DrawBlade => "DRAW SHRIKE   /   USE ALT TO PARRY",
                    Use => "BOARD THE NEXT TRAIN OR REPEAT PRACTICE",
                    _ => "ENTER OR CLICK TO CHANGE A KEY OR MOUSE BUTTON",
                }
            })
        } else if page == Page::Practice {
            Some(if row == drill::ROW {
                "RETURN THREE BOLTS   /   NO HULL DAMAGE"
            } else {
                practice_tip(s.quarry)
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
                if wide { 277 } else { 273 },
                t,
                1,
                if silent && page == Page::Audio
                    || book.prefs_error
                    || page == Page::Practice && row != drill::ROW && s.quarry > 1
                {
                    press::HONEY
                } else {
                    MOON
                },
            );
        }
        self.rect(115, 289, 410, 1, EDGE);
        self.rect(106, 295, 91, 24, DUSK);
        self.print(
            116,
            303,
            if s.editing() { "ESC UNDO" } else { "ESC BACK" },
            1,
            LIGHT,
        );
        if s.editing() {
            self.confirmation(s, opt);
        } else if page == Page::Practice && row != drill::ROW {
            self.rect(204, 295, 197, 24, press::WINE);
            self.print(209, 303, "<", 1, press::HONEY);
            self.print(386, 303, ">", 1, press::HONEY);
            let name = hunt::label(s.quarry);
            self.print(302 - 4 * name.len() as i32, 303, &name, 1, BONE);
            self.rect(405, 295, 129, 24, DUSK);
            self.print(
                417,
                303,
                if s.limited {
                    "AMMO LIMITED"
                } else {
                    "AMMO INFINITE"
                },
                1,
                press::HONEY,
            );
        } else if !page.title() {
            self.print(
                212,
                303,
                if wide {
                    "TAB PAGE   ENTER REBIND"
                } else {
                    "TAB PAGE   ARROWS EDIT"
                },
                1,
                MOON,
            );
            self.rect(449, 295, 85, 24, DUSK);
            self.print(468, 303, "RESET", 1, press::HONEY);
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

    fn confirmation(&mut self, s: &settings::Desk, opt: &Options) {
        let p = s.page;
        let current = p.label(s.row);
        let (heading, first, second, action) = if s.reset {
            (
                "RESTORE DEFAULTS",
                format!("RESET ALL {} SETTINGS", p.name()),
                "OTHER PAGES STAY THE SAME".to_string(),
                "ENTER RESET",
            )
        } else if let Some(j) = s.conflict {
            if s.mb4_alias {
                (
                    "MOVE REAR BUTTON",
                    format!("MB4   >   {current}"),
                    format!("DRAW KEEPS {}", opt.prefs.label(DrawBlade)),
                    "ENTER MOVE",
                )
            } else {
                (
                    "SWAP CONTROLS",
                    format!(
                        "{}   >   {}",
                        opt.prefs.label(settings::ACTIONS[j]),
                        current
                    ),
                    format!(
                        "{}   >   {}",
                        opt.prefs.label(settings::ACTIONS[s.row]),
                        if p.rows().any(|r| r == j) {
                            p.label(j)
                        } else {
                            "STORED WEAPON KEY"
                        }
                    ),
                    "ENTER SWAP",
                )
            }
        } else {
            (
                "CHANGE CONTROL",
                format!("{current}   /   {}", p.value(s.row, opt)),
                if s.reserved {
                    if settings::ACTIONS[s.row] == Pause {
                        "CHOOSE A FREE KEY   /   ESC STAYS RESERVED"
                    } else {
                        "RESERVED   /   TRY ANOTHER KEY OR BUTTON"
                    }
                } else {
                    "PRESS A KEY OR MOUSE BUTTON"
                }
                .to_string(),
                "",
            )
        };
        // Isolate destructive choices and never let a background row activate
        // through a dialog. Each button shares Desk::take's target rectangle.
        // Include the ascenders of the large controls headings.
        self.rect(54, 72, 532, 217, BLACK);
        self.rect(103, 94, 434, 151, press::HONEY);
        self.rect(104, 95, 432, 149, DUSK);
        self.centered(111, heading, 2, BONE);
        self.centered(145, &first, 1, BONE);
        self.centered(165, &second, 1, press::HONEY);
        self.rect(136, 194, 154, 30, SHADE);
        self.print(173, 205, "ESC CANCEL", 1, BONE);
        if s.binding {
            self.print(310, 205, "WAITING FOR INPUT", 1, MOON);
        } else {
            self.rect(304, 194, 200, 30, press::WINE);
            self.print(404 - 4 * action.len() as i32, 205, action, 1, BONE);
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
    fn practice_shows_the_selected_machine_tip_below_all_eight_stations() {
        assert_eq!(practice_tip(0), practice_tip(1));
        let mut book = profile::Book::open(false);
        book.desk.show(Page::Practice, None);
        book.desk.row = drill::HIGH + highline::NAMES.len() - 1;
        let mut pixels = vec![0; (W * H * 4) as usize];
        let mut expected = pixels.clone();
        for id in 1..=hunt::COUNT {
            book.desk.quarry = id + 1;
            let tip = breach::hint(id);
            assert_eq!(practice_tip(id + 1), tip);
            assert!(!tip.is_empty() && tip.is_ascii() && tip.len() * 8 <= 400);
            for large in [false, true] {
                let mut opt = Options::default();
                opt.prefs.bigger = large;
                Draw(&mut pixels, EDITIONS[0], large).desk(&book, &opt, false);
                let mut sample = Draw(&mut expected, EDITIONS[0], large);
                sample.rect(115, 265, 410, 24, BLACK);
                sample.centered(273, tip, 1, press::HONEY);
                for y in 265..289 {
                    let i = ((y * W + 115) * 4) as usize;
                    assert_eq!(&pixels[i..i + 1640], &expected[i..i + 1640], "{id} at {y}");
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
