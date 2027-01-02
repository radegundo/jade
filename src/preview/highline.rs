//! Eight crews per station. The player can enter either crossing.
//! Each lit relay advances along the station; laser Surveyors keep anchored firing positions.
use super::*;
mod formations;
pub(super) const NAMES: [&str; 3] = ["nf_freight", "nf_spillway", "nf_viaduct"];
const SHEETS: [&str; 3] = [
    include_str!("../../assets/encounters/nf_freight.json"),
    include_str!("../../assets/encounters/nf_spillway.json"),
    include_str!("../../assets/encounters/nf_viaduct.json"),
];
const CREWS_PER_STATION: usize = 8;

struct Dispatch {
    crews: [[u8; 3]; CREWS_PER_STATION],
    switches: [[u16; 2]; CREWS_PER_STATION - 1],
    final_exit: [u16; 2],
    anchors: [[[u16; 2]; 3]; CREWS_PER_STATION - 1],
}
const LINE: [Dispatch; 3] = [
    Dispatch {
        crews: [
            [2, 5, 1],
            [9, 4, 11],
            [6, 3, 8],
            [12, 7, 10],
            [14, 2, 13],
            [8, 15, 12],
            [16, 5, 14],
            [9, 6, 1],
        ],
        switches: [
            [186, 151],
            [229, 82],
            [316, 147],
            [395, 88],
            [474, 115],
            [544, 82],
            [600, 142],
        ],
        final_exit: [630, 128],
        anchors: [
            [[189, 210], [145, 168], [184, 74]],
            [[302, 146], [271, 66], [287, 102]],
            [[326, 203], [264, 179], [381, 144]],
            [[435, 107], [378, 62], [363, 75]],
            [[532, 102], [470, 165], [520, 70]],
            [[595, 111], [573, 65], [536, 150]],
            [[628, 197], [560, 156], [624, 89]],
        ],
    },
    Dispatch {
        crews: [
            [9, 4, 11],
            [14, 2, 13],
            [8, 15, 12],
            [5, 7, 10],
            [16, 1, 3],
            [11, 4, 6],
            [12, 14, 2],
            [9, 13, 8],
        ],
        switches: [
            [195, 139],
            [265, 210],
            [198, 292],
            [187, 398],
            [192, 472],
            [282, 495],
            [361, 514],
        ],
        final_exit: [390, 550],
        anchors: [
            [[258, 135], [194, 89], [278, 103]],
            [[335, 232], [244, 253], [194, 224]],
            [[153, 284], [134, 291], [208, 328]],
            [[225, 418], [210, 450], [147, 405]],
            [[251, 478], [208, 422], [205, 536]],
            [[327, 497], [255, 547], [288, 447]],
            [[362, 466], [437, 500], [405, 546]],
        ],
    },
    Dispatch {
        crews: [
            [7, 6, 4],
            [11, 9, 15],
            [16, 5, 14],
            [2, 8, 1],
            [13, 10, 3],
            [4, 14, 12],
            [5, 11, 7],
            [9, 16, 6],
        ],
        switches: [
            [177, 108],
            [299, 113],
            [344, 188],
            [423, 177],
            [477, 108],
            [575, 141],
            [665, 152],
        ],
        final_exit: [730, 190],
        anchors: [
            [[210, 117], [233, 111], [242, 101]],
            [[377, 128], [310, 180], [324, 92]],
            [[313, 214], [385, 188], [331, 136]],
            [[447, 112], [414, 249], [397, 136]],
            [[540, 118], [514, 110], [545, 104]],
            [[605, 88], [624, 192], [638, 136]],
            [[723, 148], [666, 91], [638, 197]],
        ],
    },
];
fn at([x, y]: [u16; 2]) -> Vec2 {
    Vec2::new(f32::from(x), f32::from(y))
}
#[derive(Clone)]
pub(super) struct Run {
    pub station: usize,
    pub crew: usize,
    // Some means an individual practice run using the chosen opponent set.
    pub practice: Option<u8>,
    pub original: Box<episode::Sheet>,
}
impl Run {
    pub(super) fn approach(&self) -> Vec2 {
        self.crew
            .checked_sub(1)
            .map_or(self.original.spawn, |n| at(LINE[self.station].switches[n]))
    }
    fn destination(&self) -> Vec2 {
        LINE[self.station]
            .switches
            .get(self.crew)
            .copied()
            .map_or_else(|| at(LINE[self.station].final_exit), at)
    }
}
impl Fight {
    pub(super) fn express(&self) -> Option<usize> {
        self.route
            .run
            .as_ref()
            .filter(|r| r.practice.is_none())
            .map(|r| r.station)
    }
    pub(super) fn relay(&self) -> bool {
        self.route
            .run
            .as_ref()
            .is_some_and(|r| r.crew + 1 < CREWS_PER_STATION)
    }
    pub(super) fn board_line(&mut self, map: &Map, practice: Option<u8>) -> bool {
        let Some(station) = self.route.platform else {
            return false;
        };
        if self.route.sheet.map != NAMES[station] {
            return false;
        }
        // Edited companions belong to the author, even with an unchanged map.
        let stock: episode::Sheet = serde_json::from_str(SHEETS[station]).expect("stock crew");
        if serde_json::to_value(&stock).unwrap() != serde_json::to_value(&self.route.sheet).unwrap()
        {
            return false;
        }
        self.route.run = Some(Run {
            station,
            crew: 0,
            practice,
            original: Box::new(stock),
        });
        self.dispatch_crew(map, self.route.sheet.spawn);
        true
    }
    fn dispatch_crew(&mut self, map: &Map, from: Vec2) {
        let run = self.route.run.as_ref().unwrap();
        let plan = &LINE[run.station];
        let practice = run.practice;
        let ids = plan.crews[run.crew];
        let destination = run.destination();
        self.route.sheet.exit = Some(destination);
        self.route.boarding_height = crate::map::combat_eye(destination, map)
            .unwrap_or(crate::EYE_OFFSET)
            - crate::EYE_OFFSET;
        self.route.exit_age = 0.;
        if run.crew > 0 {
            // A slot is about to represent a different machine. Finish tracking
            // the dead crew before reusing its slots. Keep the player's launch,
            // reload, health, reserve, focus, strike count and movement budgets.
            self.shots.clear();
            self.guard.darts.clear();
            self.guard.signal = counter::Signal::Quiet;
            self.rack.projectiles.clear();
            if self.rack.line.is_some_and(|line| line.catch.is_some()) {
                self.rack.release();
            }
            self.supply.retire_crew();
            self.wreck = default();
            self.encore = default();
            self.hp.fill(0);
            self.centers.fill(Vec3::ZERO);
            self.timers.fill(0.);
            self.busted.fill(10.);
            self.busted[..LEADS].fill(0.);
            self.debris_gap = [0.; MAX_FOES];
            self.hurt = [10.; MAX_FOES];
            self.sent = [10.; MAX_FOES];
            self.contact = [Vec3::ZERO; MAX_FOES];
            for (i, b) in self.route.sheet.actors.iter_mut().enumerate() {
                b.at = at(plan.anchors[run.crew - 1][i]);
                self.centers[i] =
                    b.at.extend(trace::ground(map, b.at) + b.kind.center_height());
                self.facing[i] = (from - b.at).to_angle();
                self.timers[i] = b.first;
                self.lane_start[i] = b.at.y;
                self.hp[i] = b.health;
            }
            self.cues.push(Cue::Gate);
        }
        self.crew_hunt(map, practice, ids);
    }
    pub(super) fn at_pad(&self, p: Vec2) -> bool {
        // The pad lives in the lower lane. A running jump over its paint
        // still works, a landing on the roof above it does not.
        (self.route.platform.is_none() || self.flight.deck < 0.01)
            && self
                .route
                .sheet
                .exit
                .is_some_and(|q| q.distance(p) < episode::BOARD_RADIUS)
    }
    pub(super) fn trip_relay(&mut self, map: &Map, p: Vec2) {
        // Leave the first few strides free to look around. In a linked
        // run, crossing the apron wakes the crew even on a silent approach.
        if !self.started
            && self.express().is_some()
            && self.route.sheet.spawn.distance_squared(p) >= 144.
        {
            self.started = true;
        }
        if self.relay() && self.ready_to_leave() && self.at_pad(p) {
            self.route.run.as_mut().unwrap().crew += 1;
            self.dispatch_crew(map, p);
        }
    }
}

pub(super) fn marker() -> geo::Geo {
    use geo::*;
    let mut g = Geo::default();
    for (r, w, ink) in [
        (3.77, 0.12, BLACK),
        (3.59, 0.17, HONEY),
        (3.20, 0.055, MOON),
    ] {
        g.wheel([0., 0., 0.], r, r - w, 0.045, 24, ink);
    }
    for i in 0..4 {
        let u = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_2);
        for sign in [-1., 1.] {
            g.bar(
                (u * 1.63).extend(0.02).to_array(),
                (u * 2.7 + u.perp() * sign).extend(0.02).to_array(),
                0.28,
                0.05,
                HONEY,
            );
        }
        for z in [1.65, 2.38] {
            g.stroke((u * 0.86).extend(z + 0.69), Vec3::Z * z, 0.15, SIGNAL);
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_court_has_clear_approaches_and_a_new_crew_without_a_reload() {
        let mut seen = [false; 17];
        for (n, name) in NAMES.into_iter().enumerate() {
            let (map, mut f) = episode::level(name, 12.).unwrap();
            let start = f.route.sheet.spawn;
            let exit = f.route.sheet.exit;
            assert!(f.board_line(&map, None));
            let graph = paths::Paths::new(&map);
            f.hull = 63;
            f.supply.mag[1] = 1;
            f.supply.limited = true;
            f.flight.height = 2.;
            f.flight.up = 1.;
            f.rack.hook_cool = 0.22;
            f.combat_ticks = 807;
            let mut origin = start;
            for (k, ids) in LINE[n].crews.iter().enumerate() {
                let at = f.route.sheet.exit.unwrap();
                assert_eq!(f.express(), Some(n));
                assert_eq!(f.relay(), k + 1 < CREWS_PER_STATION);
                assert_eq!(f.hunt.id[..LEADS], *ids);
                f.route.sheet.validate(name, &map).unwrap();
                for (i, p) in f.centers[..f.crew_size()].iter().enumerate() {
                    seen[f.hunt.id[i] as usize] = true;
                    assert!(origin.distance(p.xy()) > 20., "{p} vs {origin}");
                    assert!(
                        graph.boarding_turn(&map, origin, p.xy()).is_some(),
                        "{name} crew {k} slot {i}"
                    );
                }
                assert!(graph.boarding_turn(&map, origin, at).is_some());
                // Early arrival cannot skip a fight.
                f.trip_relay(&map, at);
                assert_eq!(f.left(), LEADS + f.reinforcements().len());
                assert_eq!(f.route.run.as_ref().unwrap().crew, k);
                f.hp.fill(0);
                f.trip_relay(&map, at + Vec2::Y * 4.);
                assert_eq!(f.left(), 0);
                f.supply.pin = [1.; MAX_FOES];
                f.trip_relay(&map, at);
                f.update_route(at);
                if k + 1 < CREWS_PER_STATION {
                    assert!(!f.ended() && f.supply.pin == [0.; MAX_FOES]);
                    assert_eq!((f.hull, f.supply.mag[1], f.combat_ticks), (63, 1, 807));
                    assert_eq!(
                        (f.flight.height, f.flight.up, f.rack.hook_cool),
                        (2., 1., 0.22)
                    );
                }
                origin = at;
            }
            assert!(f.stage() == Stage::Cleared);
            assert_eq!(f.route.sheet.exit, exit);
            f.retry(&map, default());
            assert_eq!(f.hunt.id[..LEADS], LINE[n].crews[0]);
            assert!(f.relay() && f.supply.limited && f.hull == 100);
            assert_eq!(f.route.prior, 12.);
            assert_eq!(
                f.route.sheet.actors[0].at,
                f.route.run.as_ref().unwrap().original.actors[0].at
            );
        }
        assert!(seen[1..].iter().all(|v| *v));
    }
    #[test]
    fn workshop_edits_keep_their_own_exit_and_lineup() {
        let (m, mut f) = episode::level("nf_spillway", 0.).unwrap();
        f.route.sheet.actors[1].health = 2;
        let exit = f.route.sheet.exit;
        assert!(!f.board_line(&m, None) && !f.relay());
        assert_eq!(f.route.sheet.exit, exit);
        assert_eq!(f.hunt.mode, 0);
    }
    #[test]
    fn practice_keeps_its_quarry_for_the_entire_route() {
        for mode in [0, 1, 10, 17] {
            let (m, mut f) = episode::level("nf_viaduct", 0.).unwrap();
            assert!(f.board_line(&m, Some(mode)));
            for _ in 0..2 {
                f.hp.fill(0);
                f.trip_relay(&m, f.route.sheet.exit.unwrap());
                assert_eq!(f.hunt.id[0], mode.saturating_sub(1));
                assert_eq!(f.crew_size(), LEADS);
                assert!(f.hp[LEADS..].iter().all(|&h| h == 0));
                assert_eq!(f.hunt.mode, mode);
                assert_eq!(f.express(), None);
            }
            f.retry(&m, default());
            assert!(f.relay());
            assert_eq!(f.hunt.mode, mode);
        }
    }
}

#[cfg(test)]
mod station_checks {
    use super::*;
    #[test]
    fn express_travel_changes_platform_and_never_uses_the_campaign_list() {
        let (mut map, mut f) = episode::express_level(0, 0.).unwrap();
        let mut player = Transform::IDENTITY;
        let mut view = ViewInfo::default();
        for i in [1, 2, 0] {
            f.elapsed = 12.;
            f.route.travel_to = Some(i);
            assert!(episode::travel(
                &mut f,
                &mut player,
                &mut view,
                &mut map,
                0.5
            ));
            assert_eq!(f.route.sheet.map, NAMES[i]);
            assert_eq!(f.express(), Some(i));
            assert_eq!(f.route.prior, 12. * i as f32);
            assert_eq!(f.practice_row(), Some(drill::HIGH + i));
            assert_eq!(f.hunt.id[..LEADS], LINE[i].crews[0]);
            assert_eq!(f.weapon_slot(), 7);
            assert_eq!(view.eye_height, [0., 4., 1.][i] + crate::EYE_OFFSET);
        }
    }
    #[test]
    fn practice_click_and_keyboard_agree_for_every_station() {
        use settings::{Desk, MenuResult::Start, Page::Practice};
        for k in 0..drill::HIGH + NAMES.len() {
            let mut d = Desk::default();
            d.show(Practice, None);
            let mut b = ButtonInput::default();
            b.press(MouseButton::Left);
            let mut o = Options::default();
            assert_eq!(
                d.take(
                    &default(),
                    &b,
                    Some(Vec2::new(175., Practice.y(k) as f32 + 7.)),
                    &mut o
                ),
                Start(k)
            );
            if k >= drill::HIGH {
                assert_eq!(drill::level(k), NAMES[k - drill::HIGH]);
            }
            d.show(Practice, None);
            d.row = k;
            let mut keys = ButtonInput::default();
            keys.press(KeyCode::Enter);
            assert_eq!(d.take(&keys, &default(), None, &mut o), Start(k));
        }
    }
}

#[test]
fn the_compass_can_get_down_from_every_roof() {
    let mut roofs = 0;
    for name in NAMES {
        let (map, mut f) = episode::level(name, 0.).unwrap();
        assert!(f.board_line(&map, None));
        f.hp.fill(0);
        for s in &map.sectors {
            for o in &s.obstacles {
                let p = o
                    .edges
                    .iter()
                    .map(|e| *e.start(&map.vertices))
                    .sum::<Vec2>()
                    / o.edges.len() as f32;
                f.flight.deck =
                    o.top + crate::EYE_OFFSET - crate::map::combat_eye(p, &map).unwrap();
                f.flight.height = 0.;
                f.update_boarding(&map, p);
                let goal = f
                    .boarding_hint()
                    .unwrap_or_else(|| panic!("{name} roof {} at {p}", o.id));
                assert!(goal.distance(p) < 24.);
                let n = (p.distance(goal) * 3.).ceil() as u32;
                let mut here = p;
                for i in 1..=n {
                    let q = p.lerp(goal, i as f32 / n as f32);
                    here = f.walk(&map, here, q - here);
                }
                assert!(
                    here.distance(goal) < 0.02 && f.flight.airborne() && f.flight.deck == 0.,
                    "{name} {} {p}->{goal} via {here}",
                    o.id
                );
                f.update_boarding(&map, goal);
                assert!(
                    f.boarding_hint().is_some(),
                    "{name} {} after landing at {goal}",
                    o.id
                );
                roofs += 1;
            }
        }
    }
    assert!(roofs >= 190);
}

#[test]
fn the_apron_gives_space_to_look_but_running_past_the_first_crew_wakes_them() {
    let (m, mut f) = episode::express_level(0, 0.).unwrap();
    let mut p = f.route.sheet.spawn;
    for _ in 0..45 {
        f.tick(
            &m,
            &mut p,
            Control {
                front: Vec2::X,
                motion: Vec2::X,
                ..default()
            },
        );
    }
    assert!(!f.started);
    for _ in 0..10 {
        f.tick(
            &m,
            &mut p,
            Control {
                front: Vec2::X,
                motion: Vec2::X,
                ..default()
            },
        );
    }
    assert!(f.started && f.combat_ticks > 0);
    let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
    assert!(f.board_line(&m, Some(0)));
    f.trip_relay(&m, p);
    assert!(!f.started);
}

#[test]
fn the_line_has_192_distinct_posts_with_clear_counterplay_on_both_levels() {
    for name in NAMES {
        let (map, mut f) = episode::level(name, 0.).unwrap();
        assert!(f.board_line(&map, None));
        let mut total = 0;
        for crew in 0..CREWS_PER_STATION {
            let size = f.crew_size();
            assert!((7..=9).contains(&size));
            assert_eq!(f.left(), size);
            let mut raised = 0;
            let source = f.route.run.as_ref().unwrap().approach();
            let eye = source.extend(trace::ground(&map, source) + crate::EYE_OFFSET);
            for i in 0..size {
                let id = f.hunt.id[i];
                let p = f.centers[i];
                let foot = p.z - specimens::height(id);
                assert!((1..=hunt::COUNT).contains(&id));
                assert!(!f.hunt.id[..i].contains(&id));
                assert!(f.active(i) && f.hp[i] >= 5 && f.timers[i] > 0.60);
                assert!(f.centers[..i].iter().all(|q| q.distance(p) > 3.2));
                assert!((flight::Flight::support(&map, p.xy(), foot) - foot).abs() < 0.001);
                if foot > trace::ground(&map, p.xy()) + 0.1 {
                    raised += 1;
                    assert!(
                        trace::surface(&map, eye, p).is_none(),
                        "{name} crew {crew} upper {i}"
                    );
                }
            }
            assert!((2..=3).contains(&raised));
            assert!(f.hp[size..].iter().all(|&h| h == 0));
            assert!(f.hunt.id[size..].iter().all(|&id| id == 0));
            // A surviving rear guard holds the relay even after the lead trio breaks.
            let last = size - 1;
            f.hp[..last].fill(0);
            let exit = f.route.sheet.exit.unwrap();
            f.trip_relay(&map, exit);
            assert_eq!(f.route.run.as_ref().unwrap().crew, crew);
            assert_eq!(f.left(), 1);
            assert!(!f.ready_to_leave());
            let point = f.centers[last];
            f.hit_machine(last, point, eye, 40);
            assert!(f.ready_to_leave());
            f.trip_relay(&map, exit);
            total += size;
        }
        assert_eq!(total, 64);
    }
}

#[test]
fn the_relay_below_a_bridge_cannot_be_triggered_from_its_roof() {
    let mut roofs = 0;
    for name in NAMES {
        let (map, mut f) = episode::level(name, 0.).unwrap();
        assert!(f.board_line(&map, None));
        for n in 0..CREWS_PER_STATION {
            f.hp.fill(0);
            let p = f.route.sheet.exit.unwrap();
            let rise = flight::Flight::support(&map, p, 100.) - trace::ground(&map, p);
            if rise > 0. {
                roofs += 1;
                f.flight.deck = rise;
                f.trip_relay(&map, p);
                f.update_route(p);
                assert_eq!(f.route.run.as_ref().unwrap().crew, n);
                assert!(!f.route.extracted);
            }
            f.flight.deck = 0.;
            f.flight.height = 1.5;
            f.trip_relay(&map, p);
            f.update_route(p);
            if n + 1 < CREWS_PER_STATION {
                assert_eq!(f.route.run.as_ref().unwrap().crew, n + 1);
            } else {
                assert!(f.route.extracted);
            }
        }
    }
    assert!(roofs >= 3);
}

#[test]
fn chime_covers_the_first_crossing_and_drops_after_the_opening_volley() {
    let (map, mut f) = episode::level("nf_freight", 0.).unwrap();
    assert!(f.board_line(&map, None));
    let mut p = f.route.sheet.spawn;
    let c = Control {
        front: Vec2::X,
        eye: crate::EYE_OFFSET,
        ..default()
    };
    f.started = true;
    let opening = f.centers[5];
    let mut calls = 0;
    for _ in 0..440 {
        f.cues.clear();
        f.tick(&map, &mut p, c);
        calls += usize::from(f.cues.contains(&Cue::Tell(5)));
        assert_eq!(f.centers[5].xy(), opening.xy());
        assert!(f.centers[5].z > 8.);
    }
    assert!(calls > 0);
    // With the player still in view, abandon the perch after the opening exchange.
    for _ in 0..640 {
        f.hull = 100;
        f.tick(&map, &mut p, c);
    }
    assert!(
        f.centers[5].z < 5. && f.centers[5].xy().distance(opening.xy()) > 7.,
        "{} after starting at {opening}",
        f.centers[5]
    );
}

#[test]
fn overlapping_shots_resolve_one_contact_and_the_next_tell_can_still_hurt() {
    let (map, mut f) = episode::level("nf_freight", 0.).unwrap();
    assert!(f.board_line(&map, None));
    let mut p = f.route.sheet.spawn;
    let c = Control {
        front: Vec2::X,
        eye: crate::EYE_OFFSET,
        ..default()
    };
    let eye = f.player_eye(&map, p, c.eye);
    f.started = true;
    let bolt = |toward: Vec3| Bolt {
        start: eye + toward * 2.,
        pos: eye + toward * 1.25,
        dir: -toward,
        passed: false,
    };
    f.shots.extend([bolt(Vec3::X), bolt(-Vec3::X)]);
    f.tick(&map, &mut p, c);
    assert_eq!((f.hull, f.taken, f.shots.len()), (80, 1, 0));
    let direction = f.hit_dir;
    f.shots.push(bolt(Vec3::Y));
    f.tick(&map, &mut p, c);
    assert_eq!((f.hull, f.taken, f.hit_dir), (80, 1, direction));
    for _ in 0..20 {
        f.tick(&map, &mut p, c);
    }
    f.shots.push(bolt(Vec3::Y));
    f.tick(&map, &mut p, c);
    assert_eq!((f.hull, f.taken, f.hit_dir), (60, 2, Vec2::Y));
}
