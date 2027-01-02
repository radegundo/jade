//! Optional practice hunts use the same maps, clocks, shots and gate events as
//! the campaign. Slot zero is the selected quarry. Its wingmen rotate with it.
use super::*;
#[cfg(test)]
mod anchors;
mod cadence;
mod climb;
mod elevation;
mod gait;
#[cfg(test)]
mod hazards;
mod machinery;
mod ports;
mod sense;
mod skirmish;
mod support;
mod traffic;

pub(super) const COUNT: u8 = 16;
pub(super) const NAMES: [&str; 17] = [
    "HUNT",
    "STILT",
    "SPUR",
    "TOLL",
    "SHEARS",
    "WICK",
    "NEEDLE",
    "SHROUD",
    "CHIME",
    "SURVEYOR",
    "WELDER",
    "SWITCHMAN",
    "PILE DRIVER",
    "TENDER",
    "LATTICE",
    "MAGPIE",
    "TURNTABLE",
];
pub(super) fn label(mode: u8) -> String {
    match mode {
        0 => "CLASSIC".into(),
        1 => "HUNT / ORIGINAL".into(),
        _ => format!("{:02} {}", mode - 1, NAMES[(mode - 1) as usize]),
    }
}
#[derive(Default)]
pub(super) struct Hunt {
    pub mode: u8,
    paths: Option<paths::Paths>,
    spans: Vec<elevation::Span>,
    pub id: [u8; MAX_FOES],
    pub actors: [Agent; MAX_FOES],
    noise: u32,
    calls: [Option<sense::Echo>; MAX_FOES],
    board: Option<Boarding>,
    passes: [Option<traffic::Pass>; 2],
}
#[derive(Clone, Copy)]
struct Boarding {
    deck: f32,
    origin: Vec2,
    exit: Vec2,
    turn: Option<Vec2>,
    tick: u32,
}
impl Fight {
    pub(super) fn boarding_blocked(&self) -> bool {
        self.ready_to_leave()
            && self
                .hunt
                .board
                .is_some_and(|r| self.route.sheet.exit == Some(r.exit) && r.turn.is_none())
    }
    pub(super) fn boarding_hint(&self) -> Option<Vec2> {
        self.hunt
            .board
            .filter(|r| self.ready_to_leave() && self.route.sheet.exit == Some(r.exit))
            .and_then(|r| r.turn)
    }
}
// The launch sound also plays for a completed repair. Remember actual
// discharges on the attack clock, including individual unobstructed beats.
#[derive(Clone, Copy)]
enum Report {
    Bolt(f32),
    Beam,
    Repair,
}
#[derive(Default, Clone, Copy)]
pub(super) struct Agent {
    report: Option<Report>,
    pub stride: f32,
    pub tuck: f32,
    pub velocity: Vec2,
    // Velocity commanded by ordinary locomotion, independent of hit impulses.
    walk_velocity: Vec2,
    pub aim: Vec3,
    pub base: f32,
    roost: Vec2,
    elevation: elevation::Elevation,
    leap: Option<climb::Leap>,
    pub goal: Vec2,
    pub seen: bool,
    last: Vec3,
    memory: f32,
    echo: Option<sense::Echo>,
    footfalls: f32,
    sight_ticks: u8,
    step: Vec2,
    traffic: traffic::Track,
    pass: skirmish::Pass,
    next: u32,
    pub hit: bool,
    // Contact ends a ram. A successful dodge leaves the original lane open.
    recoil: Option<Vec2>,
    pub rounds: u16,
    pub marked: Vec3,
    pub source: Vec3,
    salvo: u8,
    pub ash: [Option<Vec3>; 5],
    pub locked: bool,
    pub ray: Option<[Vec3; 2]>,
    dash_origin: Option<Vec3>,
    lead: Vec2,
    pub drop: Option<[Vec3; 3]>,
    tug: f32,
    order: f32,
    flank: Vec2,
    full: u8,
    link: Option<usize>,
    elapsed: f32,
    repairs: u8,
    rest: f32,
    // Independent bearing. The Turntable drives beneath a rotating turret.
    // The Surveyor keeps this at deployment yaw and aims with Fight::facing
    // so the sight, HUD warning and shot all track the same upper assembly.
    pub turret: f32,
    pub stolen: bool,
    spent: bool,
}
fn wing(i: usize, round: u16) -> f32 {
    if (i + usize::from(round)).is_multiple_of(2) {
        1.
    } else {
        -1.
    }
}
fn turn(yaw: f32, dir: Vec2, rate: f32) -> f32 {
    if dir.length_squared() < 1e-5 {
        return yaw;
    }
    let offset = Vec2::from_angle(yaw).angle_to(dir);
    yaw + offset.clamp(-rate * DT, rate * DT)
}
fn reach(id: u8, round: u16) -> f32 {
    match id {
        1 => 15.,
        2 => 23.,
        3 => 19.,
        4 => 12.,
        5 => 48.,
        6 => 21.,
        7 => 35.,
        8 => 50.,
        9 => 66.,
        10 => 15.,
        11 => 32.,
        12 => 43.,
        13 => 40.,
        14 => 32.,
        15 => 47.,
        16 if round.is_multiple_of(2) => 24.,
        16 => 56.,
        _ => 68.,
    }
}
const STEP_IN: f32 = 0.052;
pub(super) const BEAM_LOCK: f32 = 0.20;
pub(super) const BEAM_TRAIL: f32 = 0.19;
pub(super) const MORTAR_DELAY: f32 = 0.56;
pub(super) const MORTAR_RADIUS: f32 = 4.2;
pub(super) const ASH_DELAY: f32 = 0.32;
pub(super) const ASH_STAGGER: f32 = 0.09;
pub(super) const ASH_RADIUS: f32 = 2.1;
fn reach_on_contact(id: u8) -> f32 {
    if id == 4 { 3.35 } else { 2.45 }
}
// Shears springs forward, then closes both blades in place. Needle
// cannot sting on the high approach. Prediction and contact share the clock.
fn cutting(id: u8, age: f32) -> bool {
    match id {
        4 => age >= 0.21,
        6 => age >= 0.16,
        _ => true,
    }
}
fn drive(id: u8, age: f32) -> bool {
    id != 4 || age < 0.26
}
// A diving Needle must use the same height on the actual pass and the
// projected counter window. Blades are only live on the lower leg.
fn flight_base(id: u8, base: f32, room: f32, clock: f32, age: f32) -> f32 {
    let height = match id {
        5 => 2.45 + 0.58 * (clock * 5.4).sin(),
        6 => {
            let drop = ease((age - 0.033) / 0.17) * tail((age - 0.38).max(0.), 0.42);
            3.74 + 0.5 * (clock * 3.).sin() * (1. - drop) - 2.08 * drop
        }
        7 => 3.86 + 0.53 * (clock * 2.88).sin(),
        8 => 2.9 + 0.35 * (clock * 3.3).sin(),
        _ => 2.6,
    };
    let min = if id == 7 { 2.55 } else { 1.55 };
    let above = if id == 14 { 1.70 } else { 1.42 };
    let h = height.clamp(min, (room - above).max(min));
    base + (h - base).clamp(-0.15, 0.076)
}
fn charge(id: u8, round: u16) -> (f32, f32) {
    // Speed and active period of a committed rush. A miss cannot turn around.
    match id {
        1 => (53., 0.27),
        2 => (55., 0.53),
        4 => (54., 0.32),
        6 => (54., 0.39),
        16 if !round.is_multiple_of(2) => (44., 0.52),
        _ => (0., 0.),
    }
}
impl Agent {
    fn braced(&self, f: &Fight, i: usize) -> bool {
        let id = f.hunt.id[i];
        let time = charge(id, self.rounds).1;
        id == 9
            || self.link.is_some()
            || f.timers[i] <= 0.60
            || f.sent[i]
                < time
                    + match id {
                        0 => 0.48,
                        10 => 0.67,
                        11 => 0.39,
                        12 => 0.54,
                        16 if time == 0. => 0.62,
                        _ => 0.23,
                    }
    }
}
impl Fight {
    // The hook and moving ordnance need a body, not a workshop cable.
    // Only the weapon ray can promote a valid part to first contact.
    pub(super) fn sight(&self, i: usize, p: Vec3, dir: Vec3) -> Option<f32> {
        let r = match self.hunt.id[i] {
            2 => 1.35,
            4 => 1.44,
            5 => 1.08,
            6 => 1.23,
            7 => 1.52,
            8 => 1.35,
            _ => return target(p, dir, self.centers[i]),
        };
        trace::sphere(p, dir, self.centers[i], r)
    }
    pub(super) fn set_hunt(&mut self, map: &Map, mode: u8) {
        if self.drill || mode == 0 || mode > COUNT + 1 {
            return;
        }
        self.deploy(map, mode, None);
    }
    pub(super) fn crew_hunt(&mut self, map: &Map, practice: Option<u8>, ids: [u8; 3]) {
        self.deploy(
            map,
            practice.unwrap_or(1),
            practice.is_none().then_some(ids),
        );
    }
    fn deploy(&mut self, map: &Map, mode: u8, crew: Option<[u8; 3]>) {
        // Slot numbers belong only to this crew.
        self.last_breach = None;
        let paths = self.hunt.paths.take();
        self.hunt = Hunt {
            mode,
            paths: paths.or_else(|| Some(paths::Paths::new(map))),
            spans: if self.route.platform.is_some() {
                elevation::Span::plan(map)
            } else {
                Vec::new()
            },
            ..default()
        };
        let posts = if crew.is_some() {
            self.reinforcements()
        } else {
            &[]
        };
        for i in 0..LEADS + posts.len() {
            let mut rise = 0.;
            let id = if i >= LEADS {
                let slot = i - LEADS;
                let post = posts[slot];
                let p = Vec2::new(post.at[0].into(), post.at[1].into());
                let floor = trace::ground(map, p);
                if post.high {
                    let top = flight::Flight::support(map, p, f32::INFINITY);
                    debug_assert!(top > floor);
                    rise = top - floor;
                    self.hunt.actors[i].elevation = elevation::Elevation::on_deck(top);
                }
                self.centers[i] = p.extend(floor + rise);
                let from = self
                    .route
                    .run
                    .as_ref()
                    .map_or(self.route.sheet.spawn, |run| run.approach());
                self.facing[i] = (from - p).to_angle();
                // Give a readable entry beat. The first pairs close before
                // the back rank is ready to attack, even on a running start.
                self.timers[i] = [1.64, 2.38, 1.98, 2.90, 2.62, 3.35][slot];
                self.busted[i] = 0.;
                self.lane_start[i] = p.y;
                post.id
            } else if let Some(ids) = crew.or(self.route.sheet.lineup) {
                ids[i]
            } else if mode <= 1 {
                0
            } else {
                1 + ((mode - 2) / 4) * 4 + ((mode - 2 + i as u8) % 4)
            };
            self.hunt.id[i] = id;
            let at = self.centers[i].xy();
            let ground = trace::ground(map, at) + rise;
            if id > 0 {
                self.centers[i].z = ground + specimens::height(id);
                self.hp[i] = match id {
                    _ if i < LEADS && self.route.sheet.lineup.is_some() => {
                        self.route.sheet.actors[i].health
                    }
                    1 => 6,
                    2 => 7,
                    3 => 9,
                    4 => 7,
                    5 => 5,
                    6 => 6,
                    7 => 7,
                    8 => 8,
                    9 => 9,
                    10 => 8,
                    11 => 8,
                    12 => 10,
                    13 => 7,
                    14 => 9,
                    15 => 6,
                    16 => 12,
                    _ => 3,
                };
            }
            self.hunt.actors[i].base = self.centers[i].z - ground;
            self.hunt.actors[i].full = self.hp[i];
            self.hunt.actors[i].turret = self.facing[i];
            self.hunt.actors[i].roost = at;
            self.hunt.actors[i].step = at;
            self.hunt.actors[i].goal = at;
        }
    }
    pub(super) fn tow(&mut self, map: &Map, p: &mut Vec2) {
        for i in 0..MAX_FOES {
            let time = self.hunt.actors[i].tug;
            if time <= 0. {
                continue;
            }
            let q = self.centers[i];
            let eye = self.player_eye(map, *p, crate::EYE_OFFSET);
            if !self.active(i)
                || self.supply.pin[i] > 0.
                || self.dash_age < BURST
                || trace::surface(map, q, eye).is_some()
            {
                self.hunt.actors[i].tug = 0.;
                continue;
            }
            self.hunt.actors[i].tug = (time - DT).max(0.);
            let delta = q.xy() - *p;
            let step = (delta.length() - 3.4).clamp(0., DT * 32.);
            *p = self.walk(map, *p, delta.normalize_or_zero() * step);
        }
    }
    pub(super) fn update_boarding(&mut self, map: &Map, from: Vec2) {
        // Board guidance only reads player position and static walkable
        // geometry. A fresh fight, route swap or waking guard clears it.
        if self.ready_to_leave()
            && let Some(exit) = self.route.sheet.exit
        {
            let paths = self
                .hunt
                .paths
                .get_or_insert_with(|| paths::Paths::new(map));
            let tick = self.combat_ticks;
            let deck = self.flight.deck;
            if self.hunt.board.is_none_or(|b| {
                b.exit != exit
                    || (deck - b.deck).abs() > 0.05
                    || from.distance_squared(b.origin) > 16.
                    || deck == 0.
                        && from != b.origin
                        && (tick.saturating_sub(b.tick) >= 12
                            || b.turn.is_none_or(|q| {
                                (q != exit && from.distance_squared(q) < 1.)
                                    || (!paths.clear(from, q)
                                        && !paths::Paths::footpath(map, from, q))
                            }))
            }) {
                let turn = if deck > 0. {
                    let feet = crate::map::combat_eye(from, map).unwrap_or(crate::EYE_OFFSET)
                        - crate::EYE_OFFSET
                        + deck;
                    paths.dismount(map, from, feet, exit)
                } else {
                    paths.boarding_turn(map, from, exit)
                };
                self.hunt.board = Some(Boarding {
                    deck,
                    origin: from,
                    exit,
                    turn,
                    tick,
                });
            }
        } else {
            self.hunt.board = None;
        }
    }

    pub(super) fn hunt_move(&mut self, map: &Map, eye: Vec3, front: Vec2) {
        // Classic and Original share one motor. Leave the fixed lesson out
        // of the graph entirely and keep Classic's mode and save identity.
        if self.hunt.mode == 0 && self.hunt.paths.is_none() {
            self.deploy(map, 0, None);
        }
        self.update_boarding(map, eye.xy());
        let Some(paths) = self.hunt.paths.as_ref() else {
            return;
        };
        self.hunt.passes = traffic::reserve(self, paths);
        // The sword wakes listeners without inflating the gun accuracy count.
        let noise = self.serial.wrapping_add(self.sword.swings);
        let heard = noise != self.hunt.noise;
        self.hunt.noise = noise;
        // Every listener receives the same previous-tick snapshot, regardless of slot order.
        self.hunt.calls = sense::relay(self, map);
        for i in 0..MAX_FOES {
            if !self.active(i) {
                continue;
            }
            let q = self.centers[i];
            let p = q.xy();
            let id = self.hunt.id[i];
            let flanker = self.flanker(i);
            if id == 0 && !flanker {
                self.hunt.actors[i].tuck = tail((q.distance(eye) - 2.64).max(0.), 1.65);
            }
            let mut a = self.hunt.actors[i];
            let home = self.route.sheet.actors.get(i).map_or(a.roost, |b| b.at);
            if !self.started {
                let base = (self.route.sheet.spawn - home).to_angle();
                let scan = (self.age * (0.78 + 0.12 * i as f32) + i as f32 * 2.7).sin();
                self.facing[i] = turn(self.facing[i], Vec2::from_angle(base + scan * 0.68), 1.9);
                continue;
            }
            // Pins last longer than a full volley. The attack clock keeps
            // ticking, so missed beats must not fire back-to-back on release.
            // Bolts already in the air finish their original flight.
            if self.supply.pin[i] > 0. {
                a.salvo = 0;
                if id == 9 {
                    // A pin cancels the painting pass, including the final lock.
                    a.locked = false;
                    a.dash_origin = None;
                    a.ray = None;
                    self.timers[i] = self.timers[i].max(0.60 + DT);
                }
            }
            let previous = a.seen;
            let prior_fix = a.last;
            let attention = a.perceive(self, map, i, eye, heard);
            let visible = a.seen;
            let lost = previous != visible;
            if id == 2 && !a.locked {
                // Spur extrapolates only two consecutive visual fixes. A
                // reversal after the shoulders set makes the ram overshoot.
                a.lead = if previous && visible {
                    ((eye - prior_fix).xy() * (0.34 / DT)).clamp_length_max(5.)
                } else {
                    Vec2::ZERO
                };
            }
            a.order = (a.order - DT).max(0.);
            a.rest = (a.rest - DT).max(0.);
            // The next trigger reads the line shown on the previous frame.
            // Retire that line only after the player has had a chance to
            // shoot the cable, pawl or lens. Pinned slots skip hunt_attack.
            if self.supply.pin[i] > 0. {
                a.ray = None;
            }
            if id == 9 {
                // A fixed installation still listens, scans and locks. Never
                // submit its center to pathfinding, separation or recoil.
                let look = if a.locked || self.sent[i] < BEAM_TRAIL {
                    a.aim.xy()
                } else if let Some(at) = attention {
                    at.xy() - p
                } else {
                    Vec2::from_angle(self.age * 1.53 + 2.6 * i as f32)
                };
                self.facing[i] = turn(self.facing[i], look, gait::Gait::for_body(id).yaw);
                a.velocity = Vec2::ZERO;
                a.walk_velocity = Vec2::ZERO;
                a.recoil = None;
                self.hunt.actors[i] = a;
                continue;
            }
            if matches!(id, 1 | 4)
                && let Some(next) = self.pursue_up(map, i, eye, &mut a)
            {
                self.facing[i] = turn(
                    self.facing[i],
                    a.last.xy() - p,
                    gait::Gait::for_body(id).yaw,
                );
                self.timers[i] = self.timers[i].max(0.76);
                self.hunt.actors[i] = a;
                self.centers[i] = next;
                continue;
            }
            let side = wing(i, a.rounds);
            let target = attention.map_or(home, |sample| sample.xy());
            let toward = (target - p).normalize_or_zero();
            let range = p.distance(target);
            let sideward = toward.perp() * side;
            let on_lane = id == 0 && flanker && (p.x - home.x).abs() < 0.01;
            if on_lane && self.supply.pin[i] <= 0. {
                self.lane_time[i] += DT;
            }
            let mut desired = if id == 0 {
                a.bird_goal(self, map, paths, i, attention)
            } else if !visible {
                target
            } else {
                match id {
                    1 => target - toward * 7.6 + sideward * 3.,
                    2 => target + sideward * 6. - front * 4.,
                    3 => {
                        if range > 15. {
                            target - toward * 12.
                        } else {
                            p
                        }
                    }
                    4 => target - front * 6. + front.perp() * side * 6.,
                    5 => {
                        target - toward * 16.
                            + sideward
                                * if (self.combat_ticks / 65).is_multiple_of(2) {
                                    11.
                                } else {
                                    -10.
                                }
                    }
                    6 => target - toward * 11.4 + sideward * 14.,
                    7 => target - toward * 20. + sideward * 21.,
                    8 => target - toward * 24. + sideward * 9.,
                    10 => target - toward * 8.4 + sideward * 3.4,
                    11 => target - toward * 15. + sideward * 16.,
                    12 => target - toward * 20. + sideward * 5.,
                    13 => target - toward * 22. + sideward * 7.,
                    14 => target - toward * 10. + sideward * 4.,
                    15 => target - toward * 14. + sideward * if a.stolen { 26. } else { 13. },
                    16 if a.rounds.is_multiple_of(2) => target - toward * 10. + sideward * 2.7,
                    16 => target - toward * 17. + sideward * 10.,
                    _ => home,
                }
            };
            if let Some(j) = self.patient(i) {
                let ally = self.centers[j].xy();
                desired = ally + (p - ally).normalize_or_zero() * 5.8;
            }
            if a.order > 0. && attention.is_some() {
                desired += a.flank;
            }
            let gait = gait::Gait::for_body(id);
            let speed = match id {
                1 => 10.6,
                2 => 17.,
                3 => 5.3,
                4 => 13.3,
                5 => 17.4,
                6 => 12.5,
                7 => 10.9,
                8 => 7.8,
                10 => 9.3,
                11 => 12.2,
                12 => 6.7,
                13 => 10.8,
                14 => 6.9,
                15 if a.stolen => 18.,
                15 => 13.6,
                16 => 7.1,
                _ if flanker => 13.8,
                _ => [10.6, 12.2, 11.3][i % LEADS],
            };
            let flies = matches!(id, 5..=8 | 14);
            let high = a.elevation.raised();
            if high && a.elevation.guard(visible, range, reach(id, a.rounds)) {
                desired = home;
            }
            let ground = !on_lane && !flies && !high;
            if ground && a.traffic.changed(self, i, target, lost || a.next == 0) {
                a.next = 0;
            }
            if on_lane || high {
                a.step = desired;
                a.goal = desired;
            } else if !a.traffic.escaping()
                && (self.combat_ticks >= a.next
                    || lost
                    || (p.distance(a.step) < 0.42 && p.distance(desired) > 1.))
            {
                a.next = self.combat_ticks.saturating_add(32 + i as u32 * 3);
                a.goal = desired;
                a.step = if id == 0 && paths.clear(p, desired) && !self.steam.armed {
                    desired
                } else {
                    paths.hunt_turn(map, self, i, desired, attention, speed)
                };
            }
            let (burst, time) = charge(id, a.rounds);
            let attack =
                a.recoil.is_none() && self.sent[i] >= STEP_IN && self.sent[i] < STEP_IN + time;
            let frozen =
                self.supply.pin[i] > 0. || id == 0 && (self.hurt[i] < 0.11 || a.settling(self, i));
            let braced = a.braced(self, i);
            let too_close = visible && range < 4.2;
            let steering = if ground
                && !attack
                && !braced
                && !frozen
                && !a.locked
                && !too_close
                && a.recoil.is_none_or(|v| v.length_squared() <= 0.25)
            {
                a.traffic.steer(self, paths, i, a.goal, a.step)
            } else {
                a.traffic.rest(p, self.combat_ticks);
                None
            };
            let mut v = if attack {
                if drive(id, self.sent[i]) {
                    a.aim.xy().normalize_or_zero() * burst
                } else {
                    Vec2::ZERO
                }
            } else if braced {
                Vec2::ZERO
            } else {
                (a.step - p).clamp_length_max(1.) * speed
            };
            if let Some(at) = steering {
                v = (at - p).clamp_length_max(1.) * speed;
            } else if !attack && !braced && !on_lane {
                for j in 0..MAX_FOES {
                    if j == i || !self.active(j) || !self.same_level(i, j) {
                        continue;
                    }
                    let away = p - self.centers[j].xy();
                    v += away.normalize_or_zero() * (5. - away.length()).max(0.) * 4.4;
                }
                if too_close {
                    v -= toward * speed
                }
                v = v.clamp_length_max(speed);
            }
            if frozen {
                v = Vec2::ZERO;
            }
            // The shield can throw a pinned chassis back. Keep the stun on
            // its own clock, and never steer the impulse after contact.
            let recoil = a.recoil.filter(|v| v.length_squared() > 0.25);
            if let Some(kick) = recoil {
                v = kick;
                a.recoil = Some(kick * 0.922);
            }
            if attack || frozen || braced || recoil.is_some() {
                a.walk_velocity = Vec2::ZERO;
            } else {
                // Brake before the telegraph, not at the instant a lunge is due.
                // A blocked or distant actor must continue closing the gap even
                // if its attack clock has reached the edge of the wind-up.
                let can_aim = if id == 12 {
                    a.memory > 0. && machinery::lob(map, q, a.last).is_some()
                } else {
                    visible
                };
                let sightline = if id == 12 {
                    a.last.xy() - p
                } else {
                    target - p
                };
                let bearing = if id == 16 { a.turret } else { self.facing[i] };
                let aligned = Vec2::from_angle(bearing).dot(sightline.normalize_or_zero()) > 0.87;
                if self.timers[i] <= 0.60 + gait.stop_in(speed)
                    && can_aim
                    && aligned
                    && sightline.length() <= reach(id, a.rounds)
                {
                    v = Vec2::ZERO;
                }
                a.walk_velocity = gait.approach(a.walk_velocity, v);
                v = a.walk_velocity;
            }
            let delta = v * DT;
            let mut pos = p;
            // Do not slide a charge along a wall or run through another actor.
            if delta.length_squared() > 1e-9 {
                let allowed = |at: Vec2| {
                    paths.clear(p, at)
                        && self.lane_open(i, q, a.base, at, high || flies)
                        && (attack
                            || !self.meets_player(i, q, eye)
                            || at.distance_squared(eye.xy())
                                >= p.distance_squared(eye.xy()).min(3.2 * 3.2))
                };
                for step in [delta, delta.perp() * side, -delta.perp() * side] {
                    let step = self.actor_step(i, q, eye, step);
                    if allowed(p + step) {
                        pos = p + step;
                        break;
                    }
                    if recoil.is_some() {
                        a.recoil = Some(Vec2::ZERO);
                        break;
                    }
                    if attack || steering.is_some() || on_lane {
                        break;
                    }
                }
            }
            if (pos - (p + delta)).length_squared() > 1e-8 {
                // The wall spent the forward component. Never bank blocked speed.
                a.walk_velocity = Vec2::ZERO;
            }
            a.velocity = (pos - p) / DT;
            a.stride += (pos - p).length() * if id == 2 { 1.38 } else { 1.96 };
            let moving = a.velocity.length_squared() > 1.;
            let look = if let Some(j) = a.link {
                self.centers[j].xy() - p
            } else if a.locked || attack || id == 0 && self.sent[i] < 0.33 {
                a.aim.xy()
            } else if (visible || id == 12 && a.memory > 0. || id == 0 && attention.is_some())
                && (self.timers[i] < if id == 0 { 1.06 } else { 0.96 } || braced)
                || a.answering() && range > 1.
            {
                toward
            } else if moving {
                a.velocity.normalize_or_zero() + toward * if visible { 0.33 } else { 0. }
            } else if attention.is_some() && range > 1. {
                toward
            } else {
                Vec2::from_angle(self.age * 1.53 + 2.6 * i as f32)
            };
            if id == 16 {
                a.turret = turn(
                    a.turret,
                    if a.locked || attack {
                        a.aim.xy()
                    } else if visible {
                        toward
                    } else {
                        look
                    },
                    4.4,
                );
            }
            self.facing[i] = turn(
                self.facing[i],
                if id == 16 && moving && recoil.is_none() {
                    a.velocity
                } else {
                    look
                },
                gait.yaw,
            );
            let floor = a.elevation.descend(map, pos, flies);
            // No vertical drift while lining up a shot.
            if flies && self.timers[i] > 0.60 && !frozen {
                let ceiling = crate::map::find_player_sector(pos, map)
                    .map_or(floor + 5., |k| map.sectors[k].ceiling_height);
                let ceiling = self.underpass(i, pos, floor, ceiling);
                let next = flight_base(id, a.base, ceiling - floor, self.age, self.sent[i]);
                if self.air_clear(i, pos.extend(floor + next), eye) {
                    a.base = next;
                }
            }
            self.centers[i] = pos.extend(floor + a.base);
            self.hunt.actors[i] = a;
        }
    }
    fn launch_bolt(&mut self, i: usize, aim: Vec3) {
        if self.shots.len() >= 12 {
            return;
        }
        self.shots.push(Bolt {
            passed: false,
            start: self.centers[i],
            pos: self.centers[i],
            dir: aim,
        });
    }
    pub(super) fn release(&mut self, i: usize) {
        if let Some(slot) = self.emitter.get_mut(self.cues.len()) {
            *slot = i as u8;
        }
        self.cues.push(Cue::Launch);
    }
    // Predict the first legal contact at a stationary eye. A dodge and the
    // shield use the same lane, but see different amounts of the future.
    fn contact_in(&self, map: &Map, eye: Vec3, i: usize, ticks: u8) -> Option<(u8, Vec2)> {
        let a = &self.hunt.actors[i];
        if !self.active(i) || self.supply.pin[i] > 0. || !a.locked && a.hit {
            return None;
        }
        let id = self.hunt.id[i];
        let q = self.centers[i];
        let round = a.rounds.wrapping_add(u16::from(a.locked));
        let (speed, period) = charge(id, round);
        if !matches!(id, 9 | 11) && speed == 0. {
            return None;
        }
        // Release consumes a tick. The first moving / chain sample follows it.
        let mut age = if a.locked { 0. } else { self.sent[i] };
        let launch = if a.locked {
            let time = self.timers[i]
                * if self.route.support.longer_tells {
                    2.
                } else {
                    1.
                };
            ((time - 0.00001) / DT).ceil().max(1.) as u8
        } else {
            0
        };
        if id == 9 {
            return (a.locked && launch <= ticks)
                .then(|| machinery::beam_contact(map, q, a.aim, eye))
                .flatten()
                .map(|_| (launch, q.xy()));
        }
        if launch >= ticks {
            return None;
        }
        let dir = a.aim.xy().normalize_or_zero();
        let mut at = q.xy();
        let mut base = a.base;
        let mut center = q;
        let mut elevation = a.elevation;
        for tick in launch + 1..=ticks {
            age += DT;
            if id == 11 {
                if age >= machinery::CHAIN_END {
                    return None;
                }
                if age >= machinery::CHAIN_START {
                    let end = machinery::chain_end(map, q, a.aim);
                    return machinery::chain_lane(map, q, end, eye).then_some((tick, at));
                }
                continue;
            }
            if age >= STEP_IN + period {
                return None;
            }
            let free = id != 0 || self.hurt[i] + f32::from(tick) * DT >= 0.11;
            if free && age >= STEP_IN && drive(id, age) {
                let next = at + self.actor_step(i, center, eye, dir * speed * DT);
                if self.lane_open(i, center, base, next, id == 6 || elevation.raised())
                    && self
                        .hunt
                        .paths
                        .as_ref()
                        .is_none_or(|paths| paths.clear(at, next))
                {
                    at = next;
                }
            }
            let floor = elevation.descend(map, at, id == 6);
            if id == 6 && free {
                let ceiling = crate::map::find_player_sector(at, map)
                    .map_or(floor + 5., |k| map.sectors[k].ceiling_height);
                let ceiling = self.underpass(i, at, floor, ceiling);
                let next = flight_base(
                    id,
                    base,
                    ceiling - floor,
                    self.age + DT * f32::from(tick),
                    age,
                );
                if self.air_clear(i, at.extend(floor + next), eye) {
                    base = next;
                }
            }
            center = at.extend(floor + base);
            if age >= STEP_IN
                && cutting(id, age)
                && self.meets_player(i, center, eye)
                && at.distance_squared(eye.xy()) < reach_on_contact(id).powi(2)
            {
                if self
                    .hunt
                    .paths
                    .as_ref()
                    .is_some_and(|paths| !paths.clear(q.xy(), at))
                    || trace::surface(map, center, eye).is_some()
                {
                    return None;
                }
                return Some((tick, at));
            }
        }
        None
    }
    pub(super) fn rush_risk(&self, map: &Map, eye: Vec3) -> Option<(usize, Vec2, Vec2)> {
        let window = (supply::WINDOW / DT).round() as u8;
        (0..MAX_FOES)
            .filter(|&i| !matches!(self.hunt.id[i], 9 | 11))
            .filter_map(|i| {
                self.contact_in(map, eye, i, window)
                    .map(|(tick, _)| (tick, i))
            })
            .min()
            .map(|(_, i)| {
                (
                    i,
                    self.centers[i].xy(),
                    self.hunt.actors[i].aim.xy().normalize_or_zero(),
                )
            })
    }
    pub(super) fn contact_warning(&self, map: &Map, eye: Vec3, aim: Vec3) -> bool {
        let front = aim.xy().normalize_or_zero();
        (0..MAX_FOES).any(|i| {
            self.contact_in(map, eye, i, counter::OPEN)
                .is_some_and(|(_, at)| front.dot((at - eye.xy()).normalize_or_zero()) > 0.48)
        })
    }
    // The pawl can still be shot while the hook is going back in.
    // The blade loses its chance as soon as the head passes the player.
    pub(super) fn chain_parry_live(&self, i: usize) -> bool {
        let a = self.hunt.actors[i];
        self.hunt.id[i] == 11
            && a.ray.is_some()
            && (a.locked || (!a.hit && self.sent[i] < machinery::CHAIN_END))
    }
    pub(super) fn cable_age(&self, i: usize) -> Option<f32> {
        let actor = &self.hunt.actors[i];
        actor.link.map(|_| actor.elapsed)
    }
    pub(super) fn just_repaired(&self, i: usize) -> bool {
        matches!(self.hunt.actors[i].report, Some(Report::Repair)) && self.sent[i] < 0.32
    }
    // Time since the latest live attack or shot. A hit, parry or paid dodge
    // consumes a contact attack, even if its animation is still running.
    pub(super) fn attack_age(&self, i: usize) -> Option<f32> {
        let a = &self.hunt.actors[i];
        let age = self.sent[i];
        if matches!(a.report, Some(Report::Beam)) {
            return (age < BEAM_TRAIL).then_some(age);
        }
        if let Some(Report::Bolt(at)) = a.report {
            return (age - at < 0.32).then_some(age - at);
        }
        if a.hit {
            return None;
        }
        let id = self.hunt.id[i];
        let live = match id {
            3 => (age - 0.072) * 24. < 19.,
            7 => a
                .ash
                .iter()
                .enumerate()
                .any(|(j, at)| at.is_some() && age - ASH_STAGGER * (j as f32) < 1.55),
            10 => age < 0.63,
            11 => age < 0.33,
            12 => a.drop.is_some() && age < 0.77,
            _ => {
                let (_, rush) = charge(id, a.rounds);
                rush > 0. && age < STEP_IN + rush
            }
        };
        live.then_some(age)
    }
    pub(super) fn hunt_attack(&mut self, i: usize, map: &Map, eye: Vec3, front: Vec2) -> i32 {
        let id = self.hunt.id[i];
        let q = self.centers[i];
        let distance = eye.xy().distance(q.xy());
        let mut a = self.hunt.actors[i];
        if id != 9 || self.sent[i] >= BEAM_TRAIL {
            a.ray = None;
        }
        let mut hit = 0;
        let exposed = trace::surface(map, q, eye).is_none();
        let age = self.sent[i];
        let (_, rush) = charge(id, a.rounds);
        if id == 13 && self.mend(i, map, &mut a) {
            if a.link.is_none() {
                a.report = Some(Report::Repair);
            }
            self.hunt.actors[i] = a;
            return 0;
        }
        let shots = self.shots.len();
        if matches!(id, 9..=12) {
            hit += self.machines(i, map, eye, front, &mut a);
            if !self.active(i) {
                return 0;
            }
        }
        let spacing = if id == 16 { 0.25 } else { 0.32 };
        if matches!(id, 8 | 16) && a.salvo > 0 && age >= spacing * f32::from(3 - a.salvo) {
            // Strike the three weights independently. A wall cancels a beat
            // instead of letting it wait, then firing all three on the same tick.
            if exposed {
                let aim = (a.marked - q).normalize_or_zero();
                if id == 16 {
                    self.twin(map, i, aim, if a.salvo == 2 { 1. } else { -1. });
                } else {
                    self.launch_bolt(i, aim);
                }
                self.release(i);
            }
            a.salvo -= 1;
        }
        if id == 7 && !a.hit {
            for j in 0..5 {
                let Some(at) = a.ash[j] else { continue };
                let t = age - ASH_STAGGER * j as f32;
                if (ASH_DELAY..1.55).contains(&t)
                    && at.xy().distance(eye.xy()) < ASH_RADIUS
                    && trace::surface(map, at + Vec3::Z * 0.25, eye).is_none()
                {
                    a.hit = true;
                    if self.dash_age < BURST {
                        self.pay_dodge(at);
                    } else {
                        hit = 1;
                        self.hit_dir = (at - eye).xy().normalize_or_zero();
                    }
                    break;
                }
            }
        }
        if !a.hit && exposed && self.supply.pin[i] <= 0. {
            let contact = if id == 3 {
                let wave = (age - 0.072) * 24.;
                // Match the low expanding ring in the rig. The collision
                // belongs to the feet, independent of slide or view bob.
                let feet = crate::map::combat_eye(eye.xy(), map).unwrap_or(eye.z)
                    - crate::EYE_OFFSET
                    + self.flight.deck
                    + self.flight.height;
                let top = q.z - a.base + 0.52;
                age > 0.072 && wave < 19. && (distance - wave).abs() < 0.68 && feet < top
            } else {
                rush > 0.
                    && age >= STEP_IN
                    && age < STEP_IN + rush
                    && cutting(id, age)
                    && self.meets_player(i, q, eye)
                    && distance < reach_on_contact(id)
            };
            if contact {
                a.hit = true;
                let away = (q - eye).xy().normalize_or_zero();
                let parry = rush > 0. && self.guard.open > 0 && front.dot(away) > 0.48;
                if rush > 0. && (parry || self.dash_age > 0.20) {
                    let normal = if away == Vec2::ZERO {
                        -a.aim.xy().normalize_or_zero()
                    } else {
                        away
                    };
                    a.recoil = Some(normal * if parry { 36. } else { 23. });
                    a.next = 0;
                }
                if parry {
                    self.repel(i, eye);
                    if !self.active(i) {
                        return 0;
                    }
                } else if self.dash_age <= 0.20 && (id != 3 || self.dash_age < BURST) {
                    self.pay_dodge(q);
                } else {
                    hit = 1;
                    self.hit_dir = (q - eye).xy().normalize_or_zero();
                }
            }
        }
        let prev = self.timers[i];
        let mut left = prev
            - if self.route.support.longer_tells && prev <= 0.6 {
                DT * 0.5
            } else {
                DT
            };
        let mortar = id == 12 && a.memory > 0.;
        // A live noise can steer an investigation. It cannot authorize a
        // shot. The mortar can still finish a lob at its last visual fix.
        let mark = if a.locked {
            a.marked
        } else if mortar || !a.seen {
            a.last
        } else {
            eye
        };
        // A runner below the player's bridge should spring or chase an
        // access point, never spend its wind-up cutting into the underside.
        let below = matches!(id, 1 | 4)
            && !a.locked
            && self.flight.deck > 0.
            && self.sole(eye) - self.flight.height > q.z - a.base + 3.45;
        let viable = if below {
            false
        } else if id == 12 {
            mortar && machinery::lob(map, q, mark).is_some()
        } else if id == 9 && a.locked {
            // Fire at the committed lane even if the player took cover.
            true
        } else {
            exposed && (a.seen || a.locked)
        };
        let aligned = Vec2::from_angle(if id == 16 { a.turret } else { self.facing[i] })
            .dot((mark - q).xy().normalize_or_zero())
            > 0.87;
        if left <= 0.60
            && (!viable
                || prev > 0.60
                    && ((!a.seen && !mortar)
                        || !aligned
                        || a.walk_velocity.length_squared() > 1e-5
                        || q.xy().distance(mark.xy()) > reach(id, a.rounds)
                        || self.defer_tell(i, map, eye)))
        {
            a.locked = false;
            left = 0.60 + DT;
        } else if left <= 0.60 {
            if prev > 0.60 {
                self.cues.push(Cue::Tell(i));
            }
            if !a.locked {
                let bearing = if id == 16 { a.turret } else { self.facing[i] };
                let actual = if id == 2 {
                    mark + a.lead.extend(0.)
                } else {
                    gait::barrel_mark(id, q, mark, bearing)
                };
                a.aim = (actual - q).normalize_or_zero();
                a.marked = actual;
                if left
                    <= match id {
                        0 => 0.22,
                        2 | 11 | 16 => 0.26,
                        9 => BEAM_LOCK,
                        12 => 0.32,
                        _ => 0.18,
                    }
                {
                    a.locked = true;
                }
            }
            if matches!(id, 9..=12) {
                self.machine_tell(i, map, &mut a);
            }
            if left <= 1e-5 {
                if id == 0 {
                    self.arm_lane(i);
                }
                self.sent[i] = 0.;
                a.rounds = a.rounds.wrapping_add(1);
                a.next = 0;
                a.hit = false;
                a.recoil = None;
                a.locked = false;
                self.release(i);
                a.report = None;
                a.source = q;
                match id {
                    0 | 13 | 14 => self.launch_bolt(i, a.aim),
                    5 => {
                        // Wick forks around its mark. Hold the gap at range.
                        if self.shots.len() <= 10 {
                            for angle in [-0.11, 0.11] {
                                self.launch_bolt(i, Quat::from_rotation_z(angle) * a.aim);
                            }
                        }
                    }
                    9 => hit += self.fire_beam(i, map, eye, front, &mut a),
                    15 => {
                        self.launch_bolt(i, a.aim);
                        a.stolen = false;
                    }
                    16 if a.rounds.is_multiple_of(2) => {
                        self.twin(map, i, a.aim, -1.);
                        a.salvo = 2;
                    }
                    11 => self.dispatch(i, map, a.marked),
                    7 => {
                        let across = a.aim.xy().normalize_or_zero().perp() * wing(i, a.rounds);
                        a.ash = std::array::from_fn(|j| {
                            let p = a.marked.xy() + across * ((j as f32 - 2.) * 3.1);
                            let at = p.extend(elevation::strike_plane(map, p, a.marked.z) + 0.085);
                            (crate::map::find_player_sector(p, map).is_some()
                                && trace::surface(map, q, at).is_none())
                            .then_some(at)
                        });
                    }
                    8 => {
                        self.launch_bolt(i, a.aim);
                        a.salvo = 2;
                    }
                    _ => {}
                }
                left = match id {
                    1 => 1.94,
                    2 => 2.30,
                    3 => 2.8,
                    4 => 2.17,
                    5 => 1.90,
                    6 => 2.29,
                    7 => 2.92,
                    8 => 3.3,
                    9 => 2.37,
                    10 => 2.48,
                    11 => 2.68,
                    12 => 3.37,
                    13 => 2.73,
                    14 => 2.55,
                    15 => 2.05,
                    16 => 2.48,
                    _ => 2.15,
                };
            }
        }
        // A released shell keeps its original trajectory through impact.
        // Losing a windup or finishing the blast retires the old reticle.
        if id == 12 && left > 0.60 && self.sent[i] >= 0.77 {
            a.drop = None;
        }
        if self.shots.len() > shots {
            a.report = Some(Report::Bolt(self.sent[i]));
        }
        self.timers[i] = left;
        self.hunt.actors[i] = a;
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn still() -> Control {
        Control {
            front: Vec2::X,
            eye: crate::EYE_OFFSET,
            ..default()
        }
    }
    #[test]
    fn practice_switches_on_a_group_without_altering_drill_or_records() {
        use settings::{Desk, Page};
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        let mut d = Desk::default();
        d.show(Page::Practice, None);
        for key in [KeyCode::Digit1, KeyCode::Tab] {
            let mut keys = ButtonInput::default();
            keys.press(key);
            d.take(&keys, &default(), None, &mut Options::default());
        }
        assert_eq!((d.quarry, d.limited), (2, true));
        f.set_hunt(&m, d.quarry);
        f.supply.limited = true;
        f.started = true;
        f.retry(&m, default());
        assert_eq!(f.hunt.id, trio([1, 2, 3]));
        assert!(!f.started && f.supply.limited);
        let mut lesson = episode::level("nightfall", 0.).unwrap().1;
        lesson.set_drill(true);
        lesson.set_hunt(&m, 2);
        assert!(lesson.drill && lesson.hunt.mode == 0);
    }
    #[test]
    fn no_tracking_through_cover_no_waking_another_platform_no_cancelled_ambush() {
        let (m, mut f) = episode::level("nf_gallery", 0.).unwrap();
        f.set_hunt(&m, 1);
        let asleep = f.centers[2];
        f.started = true;
        let mut p = Vec2::new(109., 45.);
        f.facing[0] = (p - f.centers[0].xy()).to_angle();
        f.tick(&m, &mut p, still());
        let last = f.hunt.actors[0].last;
        assert!(f.hunt.actors[0].seen);
        for x in [97., 96.5, 96.] {
            p = Vec2::new(x, 34.);
            f.tick(&m, &mut p, still());
            assert!(!f.hunt.actors[0].seen);
            assert_eq!(f.hunt.actors[0].last, last);
        }
        assert_eq!(asleep, f.centers[2]);
        assert!(f.sleeping(2));
        assert_eq!(f.route.opened, [false; 2]);
    }
    #[test]
    fn every_hunt_has_turn_limits_legal_footprints_and_readable_attack_windows() {
        let (m, initial) = episode::level("nightfall", 0.).unwrap();
        for mode in 1..=COUNT + 1 {
            let mut f = Fight::load_sheet(initial.route.sheet.clone(), &m, 0.);
            let mut p = SPAWN;
            f.set_hunt(&m, mode);
            let start = f.centers;
            f.started = true;
            f.serial = 1;
            let mut tells = [None; 3];
            let mut launched = [0; 3];
            let mut different = 0;
            for k in 0..740 {
                f.cues.clear();
                f.hull = 100;
                let pos = f.centers;
                let angle = f.facing;
                f.tick(&m, &mut p, still());
                for i in 0..3 {
                    if f.cues.contains(&Cue::Tell(i)) {
                        tells[i] = Some(k)
                    }
                    if f.sent[i] == 0. {
                        assert!(k - tells[i].unwrap() >= 71, "short tell on {mode} #{i}");
                        launched[i] += 1;
                    }
                    if f.timers[i] < 0.58 && f.timers[i] > 0.01 {
                        assert!(pos[i].xy().distance(f.centers[i].xy()) < 0.0001)
                    }
                    assert!(f.centers[i].is_finite() && f.facing[i].is_finite());
                    assert!(
                        pos[i].xy().distance(f.centers[i].xy()) <= 0.53,
                        "teleport {mode} {i}"
                    );
                    assert!((angle[i] - f.facing[i]).abs() < 0.072);
                    if k % 13 == 0 {
                        assert!(
                            f.hunt
                                .paths
                                .as_ref()
                                .unwrap()
                                .clear(pos[i].xy(), f.centers[i].xy())
                        );
                    }
                    if Vec2::from_angle(f.facing[i])
                        .dot((p - f.centers[i].xy()).normalize_or_zero())
                        < 0.9
                    {
                        different += 1;
                    }
                }
            }
            eprintln!(
                "mode {mode} launches {launched:?}, damage {}, moving orientations {different}",
                f.taken
            );
            assert!(different > 20);
            assert!(launched[0] > 0, "mode {mode} never committed");
            assert!(f.centers.iter().zip(start).any(|(a, b)| a.distance(b) > 2.));
        }
    }
    #[test]
    fn a_committed_lunge_can_be_sidestep_dodged_or_parried() {
        for parry in [false, true] {
            let (m, mut f) = episode::level("nightfall", 0.).unwrap();
            f.set_hunt(&m, 2);
            f.started = true;
            f.hull = 60;
            f.hp = trio([4, 0, 0]);
            f.centers[0].x = 57.;
            f.hunt.actors[0].aim = Vec3::NEG_X;
            f.sent[0] = 0.061;
            f.jump = !parry;
            f.guard.input(parry, parry);
            let mut p = SPAWN;
            for k in 0..31 {
                let v = if k < 9 && !parry { Vec2::Y } else { Vec2::ZERO };
                f.tick(
                    &m,
                    &mut p,
                    Control {
                        motion: v,
                        ..still()
                    },
                );
            }
            if parry {
                assert_eq!((f.guard.caught, f.hp[0], f.hull), (1, 2, 80));
            } else {
                assert_eq!((f.supply.dodges, f.supply.recovered, f.hull), (1, 3, 60));
            }
        }
    }
    fn airborne(id: u8) -> (Map, Fight, Vec3) {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&m, id + 1);
        f.hp[1..].fill(0);
        f.started = true;
        f.timers[0] = DT;
        let eye = SPAWN.extend(crate::EYE_OFFSET);
        f.centers[0] = eye + Vec3::new(13., 0., 1.4);
        f.hunt.actors[0].aim = (eye - f.centers[0]).normalize();
        f.hunt.actors[0].marked = eye;
        f.hunt.actors[0].locked = true;
        f.hunt_attack(0, &m, eye, Vec2::X);
        assert_eq!(f.hunt.actors[0].rounds, 1);
        (m, f, eye)
    }
    #[test]
    fn chime_strikes_three_weights_in_order_and_stops() {
        let (m, mut f, eye) = airborne(8);
        let mut beats = vec![0];
        for k in 1..160 {
            f.sent[0] = k as f32 * DT;
            let n = f.shots.len();
            f.hunt_attack(0, &m, eye + Vec3::Y * 3., Vec2::X);
            if f.shots.len() > n {
                beats.push(k);
            }
        }
        assert_eq!(beats, [0, 39, 77]);
        assert!(
            f.shots
                .iter()
                .all(|b| b.dir.dot((eye - b.start).normalize()) > 0.999)
        );
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Launch).count(), 3);
    }
    #[test]
    fn rivet_interrupts_the_remaining_beats_but_keeps_live_bolts() {
        for id in [8, 16] {
            for pin in [1, 42] {
                let (m, mut f) = episode::level("nightfall", 0.).unwrap();
                f.set_hunt(&m, id + 1);
                f.hp[1..].fill(0);
                f.started = true;
                f.timers[0] = DT;
                let mut p = f.route.sheet.spawn;
                let eye = p.extend(crate::map::combat_eye(p, &m).unwrap_or(crate::EYE_OFFSET));
                f.centers[0] = eye + Vec3::X * 13.;
                let a = &mut f.hunt.actors[0];
                a.rounds = u16::from(id == 16);
                a.aim = -Vec3::X;
                a.marked = eye;
                a.seen = true;
                a.locked = true;
                f.hunt_attack(0, &m, eye, Vec2::X);
                assert_eq!(f.hunt.actors[0].salvo, 2);
                f.rack.mounted = 2;
                f.rack.draw = 2;
                for tick in 1..=205 {
                    f.cues.clear();
                    f.supply.alt = tick == pin;
                    let d = f.centers[0] - eye;
                    let aim = Control {
                        front: d.xy().normalize(),
                        pitch: d.z / d.xy().length(),
                        eye: eye.z,
                        ..default()
                    };
                    f.tick(&m, &mut p, aim);
                    if tick == pin {
                        assert!(f.supply.pin[0] > 0.8 && f.hp[0] > 0);
                        assert!(!f.shots.is_empty());
                    }
                    if tick >= pin {
                        assert!(!f.cues.contains(&Cue::Launch));
                    }
                }
                assert_eq!(f.supply.pin[0], 0.);
                assert_eq!(f.hunt.actors[0].salvo, 0);
                assert_eq!(f.taken, if pin == 1 { 1 } else { 2 });
            }
        }
    }

    #[test]
    fn only_a_real_beat_refreshes_the_volley_caption() {
        for id in [8, 16] {
            let (m, mut f, eye) = airborne(id);
            if id == 16 {
                // The fixture skips locomotion and jumps to an acquired volley.
                f.hunt.actors[0].seen = true;
                f.timers[0] = DT;
                f.hunt_attack(0, &m, eye, Vec2::X);
            }
            assert_eq!(f.attack_age(0), Some(0.));
            f.shots.resize(12, f.shots[0]);
            f.sent[0] = 0.35;
            f.hunt_attack(0, &m, eye, Vec2::X);
            assert_eq!(f.attack_age(0), None);
            f.shots.pop();
            f.sent[0] = 0.67;
            f.hunt_attack(0, &m, eye, Vec2::X);
            assert_eq!(f.attack_age(0), Some(0.));
            f.sent[0] = 1.;
            assert_eq!(f.attack_age(0), None);
        }
    }
    #[test]
    fn lingering_hazards_end_with_the_contact_window_or_the_first_hit() {
        for (id, end) in [(3, 0.864), (7, 1.91), (10, 0.63), (12, 0.77)] {
            let (_, mut f, _) = if id == 12 { iron(id) } else { airborne(id) };
            f.sent[0] = end - DT;
            assert!(f.attack_age(0).is_some(), "crew {id}");
            f.hunt.actors[0].hit = true;
            assert_eq!(f.attack_age(0), None);
            f.hunt.actors[0].hit = false;
            f.sent[0] = end + DT;
            assert_eq!(f.attack_age(0), None);
        }
    }
    #[test]
    fn shroud_marks_five_visible_points_burns_once_and_can_be_evaded() {
        for dodge in [true, false] {
            let (m, mut f, eye) = airborne(7);
            let at = f.hunt.actors[0].ash.map(Option::unwrap);
            assert!(
                at.windows(2)
                    .all(|p| (p[0].distance(p[1]) - 3.1).abs() < 0.01)
            );
            assert!(
                at.iter()
                    .all(|&p| trace::surface(&m, f.centers[0], p).is_none())
            );
            f.sent[0] = 0.47;
            assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
            f.sent[0] = 0.56;
            assert_eq!(f.hunt_attack(0, &m, eye + Vec3::X * 4., Vec2::X), 0);
            if dodge {
                f.dash_age = 0.07;
            }
            assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), i32::from(!dodge));
            assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
            assert_eq!(f.supply.dodges, u32::from(dodge));
        }
    }
    #[test]
    fn needle_commits_to_one_low_pass_then_climbs() {
        let (m, mut f, eye) = airborne(6);
        let mut p = eye.xy() + Vec2::Y * 4.;
        let mut low = f32::MAX;
        for _ in 0..116 {
            f.tick(&m, &mut p, still());
            low = low.min(f.hunt.actors[0].base);
        }
        assert!(low < 1.78 && f.hunt.actors[0].base > 3.1);
        assert!(f.centers[0].x < eye.x - 2. && f.hull == 100);
    }
    #[test]
    fn wick_has_a_small_body_and_a_reversible_spark() {
        let (_m, f, eye) = airborne(5);
        let aim = (f.centers[0] - eye).normalize();
        assert!(f.sight(0, eye, aim).is_some());
        assert!(f.sight(0, eye + Vec3::Y * 1.21, aim).is_none());
        assert_eq!(f.shots.len(), 2);
        let fork = f.shots[0].dir + f.shots[1].dir;
        assert!(fork.normalize().dot(aim) < -0.999);
        for shot in &f.shots {
            assert!(shot.dir.dot(aim) < -0.99);
            assert!(shot.dir.cross(aim).length() > 0.09);
        }
    }
    fn poised(id: u8) -> (Map, Fight, Vec3) {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&m, id + 1);
        f.started = true;
        f.timers[0] = 0.28;
        f.timers[1..].fill(5.);
        let eye = SPAWN.extend(crate::EYE_OFFSET);
        f.centers[0] = eye + Vec3::new(12., 0., 0.4);
        f.facing[0] = std::f32::consts::PI;
        f.hunt.actors[0].last = eye;
        f.hunt.actors[0].seen = true;
        f.hunt.actors[0].memory = 2.2;
        (m, f, eye)
    }
    pub(super) fn iron(id: u8) -> (Map, Fight, Vec3) {
        let (m, mut f, eye) = poised(id);
        for _ in 0..34 {
            f.hunt_attack(0, &m, eye, Vec2::X);
        }
        assert_eq!(f.hunt.actors[0].rounds, 1);
        (m, f, eye)
    }
    #[test]
    fn switchman_prompt_tracks_the_clipped_chain_and_legal_contact_ticks() {
        let (m, mut f, eye) = iron(11);
        f.hp[1..].fill(0);
        f.sight_signal(&m, eye, Vec3::X);
        assert_eq!(f.guard.signal, counter::Signal::Now);
        for aim in [Vec3::NEG_X, Vec3::Y] {
            f.sight_signal(&m, eye, aim);
            assert_eq!(f.guard.signal, counter::Signal::Quiet);
        }
        f.sight_signal(&m, eye + Vec3::Y * 2., Vec3::X);
        assert_eq!(f.guard.signal, counter::Signal::Quiet);
        f.sent[0] = 0.159;
        f.sight_signal(&m, eye, Vec3::X);
        assert_eq!(f.guard.signal, counter::Signal::Quiet);
        f.sent[0] = 0.11;
        f.supply.pin[0] = 0.2;
        assert!(!f.contact_warning(&m, eye, Vec3::X));
        f.supply.pin[0] = 0.;
        let p = Vec3::new(54., 29., 0.6);
        f.centers[0] = p + Vec3::X * 11.;
        f.hunt.actors[0].aim = Vec3::NEG_X;
        assert!(trace::surface(&m, p, f.centers[0]).is_some());
        assert!(!f.contact_warning(&m, p, Vec3::X));
        f.centers[0] = eye + Vec3::X * 12.;
        f.guard.input(true, true);
        let mut p = eye.xy();
        for _ in 0..5 {
            f.tick(&m, &mut p, still());
        }
        assert_eq!((f.guard.caught, f.hull), (1, 100));
        assert!(!f.contact_warning(&m, eye, Vec3::X));
    }
    #[test]
    fn the_long_warning_assist_delays_the_prompt_not_the_guard_opening() {
        for id in [1, 11, 16] {
            let (m, mut f, eye) = iron(id);
            f.hp[1..].fill(0);
            let mut a = f.hunt.actors[0];
            a.rounds = 0;
            a.locked = true;
            a.hit = false;
            a.aim = Vec3::NEG_X;
            f.hunt.actors[0] = a;
            f.centers[0] = eye + Vec3::X * 3.1;
            f.timers[0] = if id == 11 { 0.02 } else { 0.065 };
            assert!(f.contact_warning(&m, eye, Vec3::X), "id {id}");
            f.route.support.longer_tells = true;
            assert!(!f.contact_warning(&m, eye, Vec3::X), "early {id}");
            f.timers[0] *= 0.5;
            assert!(f.contact_warning(&m, eye, Vec3::X), "late {id}");
            f.guard.input(true, true);
            let mut p = eye.xy();
            for _ in 0..counter::OPEN {
                f.tick(&m, &mut p, still());
            }
            assert_eq!((f.guard.caught, f.hull), (1, 100), "actor {id}");
        }
    }
    #[test]
    fn no_counter_for_a_spent_rush_or_volley_and_wide_blades_use_their_own_reach() {
        let (m, mut f, eye) = iron(16);
        f.hp[1..].fill(0);
        f.shots.clear();
        f.centers[0] = eye + Vec3::X * 3.55;
        f.sent[0] = 0.15;
        f.hunt.actors[0].aim = Vec3::NEG_X;
        f.hunt.actors[0].rounds = 2;
        assert!(!f.contact_warning(&m, eye, Vec3::X));
        f.hunt.actors[0].rounds = 1;
        assert!(f.contact_warning(&m, eye, Vec3::X));
        f.sent[0] = 0.563;
        assert!(!f.contact_warning(&m, eye, Vec3::X));
        assert!(f.rush_risk(&m, eye).is_none());
        f.sent[0] = 0.065;
        f.centers[0] += Vec3::Y * 2.7;
        assert!(f.rush_risk(&m, eye).is_none());
        // The narrow ram misses. Shears needs room to wind up before
        // its wider blades close, so an early pass is also safe.
        f.hunt.id[0] = 4;
        assert!(f.rush_risk(&m, eye).is_none());
        f.centers[0].x = eye.x + 8.3;
        assert!(f.rush_risk(&m, eye).is_some());
        f.hunt.actors[0].hit = true;
        assert!(!f.contact_warning(&m, eye, Vec3::X));
    }
    fn locked_beam() -> (Map, Fight, Vec3) {
        let (m, mut f, eye) = poised(9);
        f.hp[1..].fill(0);
        let at = eye + Vec3::Y * 2.;
        f.hunt_attack(0, &m, at, Vec2::X);
        assert_eq!(f.hunt.actors[0].marked, at);
        assert!(!f.hunt.actors[0].locked);
        for _ in 1..18 {
            f.hunt_attack(0, &m, eye, Vec2::X);
        }
        assert!(f.hunt.actors[0].locked);
        assert_eq!(f.hunt.actors[0].marked, eye);
        assert!(f.contact_warning(&m, eye, Vec3::X));
        assert!(!f.contact_warning(&m, eye, Vec3::NEG_X));
        (m, f, eye)
    }
    #[test]
    fn the_locked_beam_counts_one_contact_or_one_real_escape() {
        for (offset, start, dodges, hits) in [(0., 0., 0, 1), (3., 0., 1, 0), (3., 3., 0, 0)] {
            let (m, mut f, eye) = locked_beam();
            let lane = f.hunt.actors[0].ray.unwrap();
            f.supply.mag[0] = 1;
            f.mark_risk(&m, eye + Vec3::Y * start);
            f.dash_age = 0.11;
            let mut damage = 0;
            for _ in 0..18 {
                damage += f.hunt_attack(0, &m, eye + Vec3::Y * offset, Vec2::X);
                assert_eq!(f.hunt.actors[0].ray, Some(lane));
            }
            assert_eq!(damage, hits);
            assert_eq!(f.supply.dodges, dodges);
            assert_eq!(f.supply.mag[0], 1 + 3 * dodges as u8);
            assert!(f.shots.is_empty());
            assert!(!f.contact_warning(&m, eye, Vec3::X));
        }
    }
    #[test]
    fn shield_returns_the_actual_beam_and_repairs_only_on_contact() {
        for front in [Vec2::X, Vec2::NEG_X] {
            let (m, mut f, eye) = locked_beam();
            f.hull = 65;
            f.guard.input(true, true);
            let mut p = eye.xy();
            for _ in 0..17 {
                f.tick(&m, &mut p, Control { front, ..still() });
            }
            if front == Vec2::X {
                assert_eq!((f.guard.caught, f.hull), (1, 85));
                assert_eq!(f.guard.darts.len(), 1);
                assert!(f.guard.darts[0].dir.dot(f.hunt.actors[0].aim) < -0.999);
                for _ in 0..24 {
                    f.tick(&m, &mut p, still());
                }
                assert_eq!(f.guard.hits, 1);
                assert_eq!(f.repair_total, 20);
            } else {
                assert_eq!((f.guard.caught, f.hull), (0, 45));
                assert!(f.guard.darts.is_empty());
            }
        }
    }
    #[test]
    fn pinning_a_surveyor_cancels_the_lock_and_walls_stop_the_laser() {
        let (m, mut f, eye) = locked_beam();
        f.supply.pin[0] = 0.1;
        f.timers[0] = 0.61;
        f.mark_risk(&m, eye);
        f.hunt_move(&m, eye, Vec2::X);
        assert!(!f.hunt.actors[0].locked);
        assert!(f.hunt.actors[0].dash_origin.is_none());
        assert!(f.hunt.actors[0].ray.is_none());
        assert!(f.timers[0] > 0.6);
        let near = Vec3::new(54., 29., 0.6);
        let far = near + Vec3::X * 11.;
        assert!(trace::surface(&m, near, far).is_some());
        assert!(machinery::beam_contact(&m, far, Vec3::NEG_X, near).is_none());
    }
    #[test]
    fn surveyor_sight_freezes_before_the_beam_and_the_mount_stays_planted() {
        let (m, mut f, eye) = iron(9);
        let origin = f.centers[0];
        let ray = f.hunt.actors[0].ray.unwrap();
        assert_eq!(ray[0], origin);
        assert!(f.shots.is_empty());
        assert!(matches!(f.hunt.actors[0].report, Some(Report::Beam)));
        assert!(f.hunt.actors[0].aim.dot((ray[1] - ray[0]).normalize()) > 0.999);
        let mut p = eye.xy() + Vec2::Y * 4.;
        for _ in 0..150 {
            f.tick(&m, &mut p, still());
        }
        assert_eq!(origin, f.centers[0]);
        assert!(f.hunt.actors[0].ray.is_none());
        assert_eq!(f.hull, 100);
    }
    #[test]
    fn welder_plants_its_feet_until_the_short_sweep_ends() {
        let (m, mut f, eye) = iron(10);
        let mut p = eye.xy();
        f.hp[1..].fill(0);
        // iron() places the sight line 0.4 units above the player for
        // geometry checks. Deploy at the actual standing height here.
        f.centers[0].z = trace::ground(&m, f.centers[0].xy()) + specimens::height(10);
        let start = f.centers[0];
        let mut count = 0;
        for _ in 0..85 {
            f.tick(&m, &mut p, still());
            if f.sent[0] < 0.63 {
                assert_eq!(f.centers[0], start);
                assert!(f.hunt.actors[0].ray.is_some());
                count += 1;
            }
        }
        assert!(count >= 70);
    }

    #[test]
    fn welder_flame_hits_once_and_cannot_reach_outside_the_lance() {
        let (m, mut f, eye) = iron(10);
        let mut hits = 0;
        let mut tips = Vec::new();
        for j in 1..76 {
            f.sent[0] = j as f32 * DT;
            hits += f.hunt_attack(0, &m, eye, Vec2::X);
            tips.push(f.hunt.actors[0].ray.unwrap()[1]);
        }
        assert_eq!(hits, 1);
        assert!((tips[0].y - tips.last().unwrap().y).abs() > 10.);
        let (m, mut f, eye) = iron(10);
        for j in 1..76 {
            f.sent[0] = j as f32 * DT;
            assert_eq!(f.hunt_attack(0, &m, eye - Vec3::X * 7., Vec2::X), 0);
        }
    }
    #[test]
    fn switchman_repositions_allies_and_a_dash_severs_the_physical_chain() {
        for cancel in [false, true] {
            let (m, mut f, eye) = iron(11);
            assert_eq!(f.hunt.id[2], 9);
            assert_eq!(f.hunt.actors[2].order, 0.);
            assert!(
                f.hunt.actors[1..]
                    .iter()
                    .any(|a| a.order > 0. && a.flank.length() > 11.9)
            );
            f.sent[0] = 0.135;
            assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 1);
            let mut p = eye.xy();
            if cancel {
                f.dash_age = 0.;
            }
            for _ in 0..39 {
                f.tow(&m, &mut p);
            }
            assert_eq!(p == eye.xy(), cancel);
            if !cancel {
                assert!((5.9..7.1).contains(&p.distance(eye.xy())));
            }
        }
    }
    #[test]
    fn mortar_pays_a_real_escape_across_the_window_once_per_dash() {
        for hz in [30u32, 60, 120, 144, 240] {
            for ticks in [1u32, 4, 8, 12, 16, 20, 23, 24, 25, 30, 42] {
                let (m, mut f, eye) = iron(12);
                f.hp[1..].fill(0);
                f.sent[0] = MORTAR_DELAY - (ticks as f32 + 1.) * DT;
                f.supply.mag[0] = 1;
                f.jump = true;
                let mut p = eye.xy();
                let c = Control {
                    motion: Vec2::Y,
                    ..still()
                };
                for _ in 0..hz {
                    f.advance(1. / f64::from(hz), &m, &mut p, c);
                }
                let earned = u32::from(ticks <= 24);
                assert!(p.distance(eye.xy()) > MORTAR_RADIUS);
                assert_eq!(
                    (f.supply.dodges, f.supply.recovered, f.hull),
                    (earned, 3 * earned, 100),
                    "{ticks} ticks left, {hz} Hz"
                );
                assert_eq!(f.supply.mag[0], 1 + 3 * earned as u8);
                assert_eq!(
                    f.cues.iter().filter(|x| **x == Cue::Dodge).count(),
                    earned as usize
                );
            }
        }
    }

    #[test]
    fn mortar_needs_real_danger_and_an_exit_not_a_button_press() {
        for cause in 0..7 {
            let (m, mut f, eye) = iron(12);
            f.sent[0] = MORTAR_DELAY - 0.12;
            f.dash_age = 0.;
            let mut from = eye;
            match cause {
                0 => from += Vec3::Y * 4.3,
                1 => f.hunt.actors[0].hit = true,
                2 => f.sent[0] = MORTAR_DELAY - 0.21,
                _ => (),
            }
            f.mark_risk(&m, from);
            f.settle_risk(from);
            assert_eq!(f.supply.dodges, 0);
            match cause {
                3 => f.hp[0] = 0,
                4 => f.supply.pin[0] = 0.5,
                5 => f.hunt.actors[0].rounds += 1,
                6 => f.dash_age = BURST + DT,
                _ => (),
            }
            f.settle_risk(from + Vec3::Y * 8.);
            assert_eq!(f.supply.dodges, 0, "case {cause}");
        }
    }

    #[test]
    fn clearing_a_live_ash_mark_uses_its_own_staggered_arrival() {
        for index in 0..5 {
            let (m, mut f, eye) = airborne(7);
            let mut ash = [None; 5];
            ash[index] = Some(eye.xy().extend(0.085));
            f.hunt.actors[0].ash = ash;
            f.sent[0] = ASH_DELAY + index as f32 * ASH_STAGGER - 0.14;
            f.dash_age = 0.;
            f.mark_risk(&m, eye);
            f.settle_risk(eye + Vec3::Y * 1.9);
            assert_eq!(f.supply.dodges, 0);
            f.settle_risk(eye + Vec3::Y * 3.);
            f.settle_risk(eye + Vec3::Y * 5.);
            assert_eq!((f.supply.dodges, f.supply.recovered), (1, 3));
        }
    }
    #[test]
    fn pile_driver_arc_is_checked_and_a_stale_mark_does_not_follow_the_player() {
        for evade in [false, true] {
            let (m, mut f, eye) = iron(12);
            let [from, peak, to] = f.hunt.actors[0].drop.unwrap();
            assert!(peak.z > from.z && peak.z > to.z);
            assert!(trace::surface(&m, from, peak).is_none());
            assert!(trace::surface(&m, peak, to).is_none());
            assert!(machinery::lob(&m, from, Vec3::new(-2., -2., 1.)).is_none());
            f.sent[0] = 0.54;
            assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
            let p = if evade { eye + Vec3::Y * 6. } else { eye };
            f.sent[0] = 0.57;
            assert_eq!(f.hunt_attack(0, &m, p, Vec2::X), i32::from(!evade));
            assert_eq!(f.hunt_attack(0, &m, p, Vec2::X), 0);
            assert_eq!(to.xy(), eye.xy());
        }
    }
    #[test]
    fn mortar_memory_can_expire_during_flight_but_reticles_cannot_leak() {
        let (m, mut f, eye) = iron(12);
        let path = f.hunt.actors[0].drop.unwrap();
        f.hunt.actors[0].seen = false;
        f.hunt.actors[0].memory = 0.;
        let safe = eye + Vec3::Y * 7.;
        for age in [0.18, 0.55, 0.76] {
            f.sent[0] = age;
            assert_eq!(f.hunt_attack(0, &m, safe, Vec2::X), 0);
            assert_eq!(f.hunt.actors[0].drop, Some(path));
        }
        f.sent[0] = 0.77;
        f.hunt_attack(0, &m, safe, Vec2::X);
        assert!(f.hunt.actors[0].drop.is_none());
        f.sent[0] = 3.2;
        f.timers[0] = 0.31;
        f.hunt.actors[0].drop = Some(path);
        f.hunt.actors[0].locked = true;
        f.hunt_attack(0, &m, safe, Vec2::X);
        let a = f.hunt.actors[0];
        assert!(!a.locked && a.drop.is_none());
        assert_eq!(a.rounds, 1);
    }

    pub(super) fn crew(id: u8) -> (Map, Fight, Vec3) {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&m, id + 1);
        f.started = true;
        f.timers = [2.5; MAX_FOES];
        let eye = SPAWN.extend(crate::EYE_OFFSET);
        f.centers[0] = eye + Vec3::new(12., 0., 0.4);
        f.centers[1] = eye + Vec3::new(12., 7., 0.4);
        f.facing[0] = std::f32::consts::PI;
        f.hunt.actors[0].turret = f.facing[0];
        (m, f, eye)
    }
    #[test]
    fn charge_contacts_recoil_but_a_head_on_dodge_blocks_without_double_damage() {
        for id in [1, 2, 4, 6, 16] {
            for mode in 0..3 {
                let (m, mut f, eye) = crew(id);
                f.hp[1] = 0;
                f.hp[2] = 0;
                f.hull = 63;
                // Inside melee range, outside even the large mount's chassis.
                if id == 6 {
                    f.hunt.actors[0].base = 1.66;
                }
                f.centers[0] = (eye.xy() + Vec2::X * 2.40).extend(f.hunt.actors[0].base);
                f.hunt.actors[0].aim = Vec3::NEG_X;
                f.hunt.actors[0].rounds = 1;
                f.sent[0] = 0.06;
                if matches!(id, 4 | 6) {
                    assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
                    assert!(!f.hunt.actors[0].hit);
                    f.sent[0] = if id == 4 { 0.21 } else { 0.16 };
                }
                f.dash_age = if mode == 2 { 0.12 } else { 1. };
                f.guard.open = if mode == 1 { 2 } else { 0 };
                assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), i32::from(mode == 0));
                assert_eq!(f.hull, if mode == 1 { 83 } else { 63 });
                assert_eq!(f.supply.dodges, u32::from(mode == 2));
                assert!(f.hunt.actors[0].hit);
                if id == 4 && mode == 1 {
                    assert_eq!(f.hp[0], 0);
                    assert_eq!(f.recent_breach().unwrap().0, "BLADES PARTED");
                    continue;
                }
                assert!(f.active(0));
                let mut last = f.centers[0].x;
                for _ in 0..24 {
                    f.hunt_move(&m, eye, Vec2::X);
                    assert!(trace::surface(&m, f.centers[0], eye).is_none());
                    assert!(if mode == 2 {
                        f.centers[0].x <= last
                    } else {
                        f.centers[0].x >= last
                    });
                    last = f.centers[0].x;
                    assert_eq!(f.hunt_attack(0, &m, eye, Vec2::X), 0);
                    f.sent[0] += DT;
                }
                assert!(
                    match mode {
                        0 => last > eye.x + 4.,
                        1 => last > eye.x + 5.,
                        _ => last > eye.x && last <= eye.x + 2.40,
                    },
                    "id {id} mode {mode} end={last}"
                );
            }
        }
    }
    #[test]
    fn tender_keeps_its_patient_and_winds_in_a_broken_line() {
        let (m, mut f, eye) = crew(13);
        f.hp[1] = 1;
        f.centers[0] = eye;
        f.centers[1] = eye + Vec3::X * 12.98;
        f.hunt_attack(0, &m, eye, Vec2::Y);
        f.hp[2] = 1;
        f.centers[2] = eye + Vec3::Y * 3.;
        for tick in 0..55 {
            f.centers[1].x = eye.x + if tick % 2 == 0 { 13.08 } else { 12.98 };
            f.hunt_attack(0, &m, eye, Vec2::Y);
            assert_eq!(f.hunt.actors[0].link, Some(1));
        }
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Tell(0)).count(), 1);
        f.centers[1].x = eye.x + 15.1;
        f.hunt_attack(0, &m, eye, Vec2::Y);
        assert!(f.hunt.actors[0].ray.is_none() && f.cable_age(0).is_none());
        assert!(f.hunt.actors[0].rest > 0.3);
        assert_eq!(f.patient(0), None);
    }
    #[test]
    fn tender_needs_an_unbroken_cable_and_has_only_two_parts() {
        let (m, mut f, eye) = crew(13);
        f.hp[1] = 1;
        for _ in 0..64 {
            f.hunt_attack(0, &m, eye, Vec2::X);
        }
        assert_eq!(f.hunt.actors[0].link, Some(1));
        assert_eq!(f.hunt.actors[0].ray, Some([f.centers[0], f.centers[1]]));
        assert_eq!(f.hp[1], 1);
        f.strike(0, 12.);
        assert!(f.hunt.actors[0].ray.is_none());
        assert_eq!(f.hunt.actors[0].elapsed, 0.);
        f.hurt[0] = 1.;
        for _ in 0..2 {
            for _ in 0..97 {
                f.hunt_attack(0, &m, eye, Vec2::X);
            }
            f.hunt.actors[0].rest = 0.;
            f.sent[0] = 2.;
        }
        assert_eq!(f.hp[1], 3);
        assert!(f.patient(0).is_none());
        assert_eq!(f.hunt.actors[0].repairs, 2);
        f.hp[1] = 0;
        assert!(f.patient(0).is_none());
    }
    #[test]
    fn lattice_blocks_the_front_but_has_flanks_and_a_reset() {
        let (_m, mut f, _) = crew(14);
        f.timers[0] = 0.5;
        let q = f.centers[0];
        let full = f.hp[0];
        f.contact[0] = q - Vec3::X;
        f.strike(0, 5.);
        assert_eq!(f.hp[0], full);
        f.contact[0] = q + Vec3::Y;
        f.strike(0, 5.);
        assert_eq!(f.hp[0], full - 1);
        f.sent[0] = 0.21;
        f.contact[0] = q - Vec3::X;
        f.strike(0, 5.);
        assert_eq!(f.hp[0], full - 2);
    }
    #[test]
    fn magpie_can_take_one_payload_but_the_next_hit_drops_the_catch() {
        for kind in [3, 5] {
            let (m, mut f, eye) = crew(15);
            let ord = rack::Payload {
                pos: f.centers[0] - Vec3::X * 3.4,
                dir: Vec3::X,
                kind,
                age: 0.,
                remaining: 40.,
                banks: 0,
            };
            f.rack.projectiles.push(ord);
            f.ordnance(&m, eye);
            assert!(f.rack.projectiles.is_empty());
            assert!(f.hunt.actors[0].stolen);
            assert_eq!(f.hp[0], 6);
            f.rack.projectiles.push(ord);
            for _ in 0..5 {
                f.ordnance(&m, eye);
            }
            assert_eq!(f.hp[0], if kind == 3 { 3 } else { 4 });
            assert!(!f.hunt.actors[0].stolen);
            assert!(f.hunt.actors[0].spent);
        }
    }
    #[test]
    fn turntable_turns_independently_charges_and_staggers_three_shots() {
        let (m, mut f, eye) = crew(16);
        f.hp[1..].fill(0);
        f.timers[0] = 0.38;
        let mut p = eye.xy() + Vec2::Y * 3.;
        let mut divergent = false;
        let mut charge_seen = false;
        let mut shots = vec![];
        for k in 0..468 {
            f.cues.clear();
            f.hull = 100;
            f.tick(&m, &mut p, still());
            let a = f.hunt.actors[0];
            if a.rounds == 1 && a.velocity.length() > 42. {
                charge_seen = true;
            }
            if a.rounds == 2 && f.cues.contains(&Cue::Launch) {
                shots.push(k);
            }
            if (a.turret - f.facing[0]).sin().abs() > 0.44 {
                divergent = true;
            }
        }
        assert!(divergent && charge_seen);
        assert_eq!(shots.len(), 3, "shots {shots:?}");
        assert!((29..=31).contains(&(shots[1] - shots[0])));
        assert!((29..=31).contains(&(shots[2] - shots[1])));
        f.sent[0] = 0.66;
        f.contact[0] = f.centers[0] - Vec2::from_angle(f.facing[0]).extend(0.);
        f.strike(0, 22.);
        assert_eq!(f.hp[0], 12 - 2);
    }
    #[test]
    fn original_hunt_is_independent_of_monitor_rate() {
        let (m, base) = episode::level("nf_siding", 0.).unwrap();
        let mut first = None;
        for hz in [30u32, 60, 144, 240] {
            let mut f = Fight::load_sheet(base.route.sheet.clone(), &m, 0.);
            f.set_hunt(&m, 1);
            f.trigger = true;
            let mut p = SPAWN;
            for _ in 0..hz * 3 {
                f.cues.clear();
                f.advance(1. / f64::from(hz), &m, &mut p, still());
            }
            let state = (f.centers, f.facing, f.timers, f.hp, f.hull, f.combat_ticks);
            assert_eq!(*first.get_or_insert(state), state);
        }
    }
}

#[test]
fn a_rush_blocked_by_a_stationary_mount_cannot_light_a_counter() {
    let (map, mut f) = episode::level("nf_spillway", 0.).unwrap();
    assert!(f.board_line(&map, None));
    assert_eq!((f.hunt.id[0], f.hunt.id[3]), (9, 2));
    let eye = Vec3::new(161., 97., 5.6);
    f.centers[3] = Vec3::new(154.6, 97., 5.22);
    f.hunt.actors[3].aim = Vec3::X;
    f.hunt.actors[3].rounds = 1;
    f.sent[3] = 0.06;
    let start = f.centers[3];
    assert!(f.contact_in(&map, eye, 3, 36).is_none());
    f.started = true;
    f.hunt_move(&map, eye, -Vec2::X);
    assert!(f.centers[3].distance(start) < 0.0001);
    // One lane above the charge, the same chassis leaves a clear opening.
    f.centers[0].z += 7.;
    assert!(f.contact_in(&map, eye, 3, 36).is_some());
}
