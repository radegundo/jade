//! The bearing is relative to the camera. Positive world angles are left.
//! A blank rail means the planner has not confirmed a walkable leg.
use super::*;

const HALF: i32 = 76;
const C: i32 = W / 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    Turn,
    Edge,
    Reverse,
    Train,
}

fn project(angle: f32, limit: f32, platform: bool) -> (i32, Mark) {
    let x = (-angle / limit).clamp(-1., 1.);
    let symbol = if angle.abs() >= 150_f32.to_radians() {
        Mark::Reverse
    } else if angle.abs() > limit {
        Mark::Edge
    } else if platform {
        Mark::Train
    } else {
        Mark::Turn
    };
    (C + (x * HALF as f32).round() as i32, symbol)
}

fn warning(f: &Fight, from: Vec2, to: Vec2) -> bool {
    let sheet = &f.route.sheet;
    sheet.gates.iter().enumerate().any(|(i, gate)| {
        !f.route.opened[i]
            && gate.crossed(from, to)
            && sheet
                .actors
                .iter()
                .enumerate()
                .any(|(j, actor)| actor.wake == Some(i) && f.hp[j] > 0)
    })
}

// Eleven pixels wide. The off-axis arrows face right and mirror to the left.
const RELAY: [&str; 9] = [
    "     #     ",
    "    ###    ",
    "   ## ##   ",
    "  ##   ##  ",
    " ##  #  ## ",
    "  ##   ##  ",
    "   ## ##   ",
    "    ###    ",
    "     #     ",
];
const ARROW: [&str; 9] = [
    "     ##    ",
    "    ####   ",
    "   ######  ",
    "  ###  ### ",
    " ###    ###",
    "  #      # ",
    "           ",
    "           ",
    "           ",
];
const EDGE_ARROW: [&str; 9] = [
    "     ##    ",
    "      ##   ",
    "       ##  ",
    " ######### ",
    " ##########",
    " ######### ",
    "       ##  ",
    "      ##   ",
    "     ##    ",
];
const BACK: [&str; 9] = [
    "  #####    ",
    " #######   ",
    "##     ##  ",
    "##     ##  ",
    "##     ##  ",
    "##  #######",
    "##   ##### ",
    "##    ###  ",
    "##     #   ",
];
const TRAIN: [&str; 9] = [
    "  #######  ",
    " ######### ",
    " ##  #  ## ",
    " ##  #  ## ",
    " ######### ",
    " # ##### # ",
    "  #######  ",
    "  ##   ##  ",
    " ######### ",
];
const WARNING: [&str; 9] = [
    "     #     ",
    "    ###    ",
    "    # #    ",
    "   ## ##   ",
    "  ### ###  ",
    "  #######  ",
    " #### #### ",
    " ######### ",
    "###########",
];

impl Draw<'_> {
    fn symbol(&mut self, x: i32, rows: &[&str; 9], mirror: bool, ink: Ink) {
        for (dy, row) in rows.iter().enumerate() {
            for (dx, pixel) in row.bytes().enumerate() {
                if pixel == b'#' {
                    let u = dx as i32 - 5;
                    self.rect(x + if mirror { -u } else { u }, 12 + dy as i32, 1, 1, ink);
                }
            }
        }
    }

    pub(super) fn compass(&mut self, f: &Fight, player: &Transform, eye_z: f32, vfov: f32) {
        let front = (player.rotation * Vec3::X).xy();
        let limit = ((vfov * 0.5).tan() * W as f32 / H as f32).atan();
        // A narrow heading strip during combat leaves rows 14–29 to the
        // weapon name and hazard notices. Expand only for route symbols.
        let bottom = if f.ready_to_leave() { 22 } else { 12 };
        self.cut(&[(228, 3), (412, 3), (403, bottom), (237, bottom)], BLACK);
        self.rect(236, 5, 168, 1, SHADE);
        // 36 evenly spaced headings. Signed angles wrap at the back of the
        // player, so a turn through zero never resets the tick pattern.
        for n in 0..36 {
            let axis = Vec2::from_angle((n as f32 * 10.).to_radians());
            let angle = front.angle_to(axis);
            if angle.abs() <= limit {
                let (x, _) = project(angle, limit, false);
                let (height, ink) = match n % 9 {
                    0 if n == 9 => (5, MOON),
                    0 => (5, LIGHT),
                    3 | 6 => (4, EDGE),
                    _ => (2, EDGE),
                };
                self.rect(x, 6, 1, height, ink);
            }
        }
        self.rect(C - 3, 4, 7, 7, BLACK);
        for i in 0..4 {
            self.rect(C - 3 + i, 4 + i, 7 - 2 * i, 1, SIGNAL);
        }
        self.rect(C, 8, 1, 2, SIGNAL);
        // The large yards have several blind approaches. Keep a small notch
        // for each live machine, including the ones beyond the screen edge.
        if f.route.run.is_some() && !f.ready_to_leave() {
            for i in 0..f.crew_size() {
                if !f.active(i) {
                    continue;
                }
                let angle = front.angle_to(f.centers[i].xy() - player.translation.xy());
                let (x, _) = project(angle, limit, false);
                let height = f.centers[i].z - eye_z;
                let tip = if angle.abs() > limit {
                    press::HONEY
                } else {
                    SIGNAL
                };
                // Stacked bearings still show whether danger is above or below.
                if height > 3. {
                    for row in 0..3 {
                        self.rect(x - row, 6 + row, 1 + 2 * row, 1, tip);
                    }
                } else if height < -3. {
                    for row in 0..3 {
                        self.rect(x - row, 13 - row, 1 + 2 * row, 1, tip);
                    }
                } else {
                    self.rect(x - 2, 9, 5, 2, tip);
                }
            }
        }
        let (Some(turn), Some(exit)) = (f.boarding_hint(), f.route.sheet.exit) else {
            return;
        };
        let here = player.translation.xy();
        let angle = front.angle_to(turn - here);
        let platform = turn.distance(exit) <= episode::BOARD_RADIUS
            && here.distance(exit) <= episode::BOARD_RADIUS + 6.;
        let (x, mark) = project(angle, limit, platform);
        let rows = match mark {
            Mark::Turn => &ARROW,
            Mark::Edge => &EDGE_ARROW,
            Mark::Reverse => &BACK,
            Mark::Train if f.relay() => &RELAY,
            Mark::Train => &TRAIN,
        };
        self.symbol(
            x,
            rows,
            x < C && matches!(mark, Mark::Edge | Mark::Reverse),
            if f.relay() { press::HONEY } else { BONE },
        );
        if warning(f, here, turn) {
            self.symbol(
                x + if x > C + 59 { -14 } else { 14 },
                &WARNING,
                false,
                SIGNAL,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_across_north_and_return_from_behind() {
        let heading = |deg: f32| Vec2::from_angle(deg.to_radians());
        let mark = |a, b| project(heading(a).angle_to(heading(b)), 0.64, false);
        assert!(mark(359., 1.).0 < C);
        assert!(mark(1., 359.).0 > C);
        assert_eq!(mark(0., 80.), (C - HALF, Mark::Edge));
        assert_eq!(mark(0., -80.), (C + HALF, Mark::Edge));
        assert_eq!(mark(0., 177.), (C - HALF, Mark::Reverse));
        assert_eq!(mark(0., -177.), (C + HALF, Mark::Reverse));
        assert_eq!(project(0., 0.64, true), (C, Mark::Train));
        assert_eq!(project(0., 0.64, false), (C, Mark::Turn));
    }

    #[test]
    fn heading_stays_above_combat_labels_and_turns_with_the_camera() {
        let (_, f) = episode::level("nf_gallery", 0.).unwrap();
        let pixels = |yaw| {
            let mut image = vec![0; (W * H * 4) as usize];
            let camera = Transform::from_rotation(Quat::from_rotation_z(yaw));
            Draw(&mut image, EDITIONS[0], false).compass(&f, &camera, crate::EYE_OFFSET, 0.78);
            image
        };
        let face = pixels(0.);
        assert_ne!(face, pixels(0.06));
        assert!(face[(14 * W * 4) as usize..].iter().all(|byte| *byte == 0));
    }

    #[test]
    fn one_bearing_tracks_the_actual_eye_above_and_below_the_steel() {
        let (map, mut f) = episode::level("nf_spillway", 0.).unwrap();
        assert!(f.board_line(&map, None));
        f.hp[1..].fill(0);
        let here = f.route.sheet.spawn;
        let camera = Transform::from_translation(here.extend(0.));
        let ground = trace::ground(&map, here);
        let mut sample = |rise: f32| {
            f.flight.deck = rise;
            let eye = f.player_eye(&map, here, crate::EYE_OFFSET);
            let mut image = vec![0; (W * H * 4) as usize];
            Draw(&mut image, EDITIONS[0], false).compass(&f, &camera, eye.z, 0.78);
            image
        };
        assert!(ground > 0.);
        let level = sample(0.);
        let below = sample(7.);
        assert_ne!(level, below);
        f.centers[0].z += 7.;
        let mut image = vec![0; (W * H * 4) as usize];
        Draw(&mut image, EDITIONS[0], false).compass(&f, &camera, ground + crate::EYE_OFFSET, 0.78);
        assert!(level != image && below != image);
    }

    #[test]
    fn guard_warning_matches_live_forward_crossings_only() {
        let (_, mut f) = episode::level("nf_gallery", 0.).unwrap();
        let i = f.route.sheet.actors.iter().find_map(|a| a.wake).unwrap();
        let g = f.route.sheet.gates[i];
        let a = g.center() - Vec2::X;
        let b = g.center() + Vec2::X;
        assert!(warning(&f, a, b));
        assert!(!warning(&f, b, a));
        assert!(!warning(&f, a, a.lerp(b, 0.4)));
        f.crossing(a, b);
        assert!(!warning(&f, a, b));
    }

    #[test]
    fn follow_the_marker_after_a_wrong_turn_at_each_boarding_station() {
        for name in episode::CHAPTERS.into_iter().chain([drill::SIDING]) {
            let (m, mut f) = episode::level(name, 0.).unwrap();
            f.hp.fill(0);
            f.started = true;
            let mut p = f.route.sheet.spawn;
            if name == "nightfall" {
                // Boiler Floor clears immediately. There is no train to find.
                f.update_boarding(&m, p);
                assert!(f.ended() && f.boarding_hint().is_none());
                continue;
            }
            for tick in 1..=1400 {
                f.combat_ticks = tick;
                f.update_boarding(&m, p);
                let turn = f.boarding_hint().expect("reachable leg");
                let dir = (turn - p).normalize();
                assert_eq!(project(dir.angle_to(turn - p), 0.64, false).0, C);
                let step = if (40..56).contains(&tick) { -0.2 } else { 0.2 };
                p = f.walk(&m, p, dir * step);
                f.update_route(p);
                if f.route.extracted {
                    break;
                }
            }
            assert!(f.route.extracted, "{name} stalled at {p}");
        }
    }
}
