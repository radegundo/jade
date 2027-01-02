//! Nightfall. A 120 Hz combat clock drives every weapon, sound and articulated pose.
//! Presentation can slow or be reduced independently of the hit rules.
use crate::{Player, SPAWN, ViewInfo, collision, map::Map, ray};
use bevy::{
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

mod blade;
mod body_contact;
mod breach;
mod choir;
mod clapper;
mod counter;
mod drill;
mod encore;
mod episode;
#[cfg(test)]
mod firing_checks;
mod flight;
#[path = "../nightfall/fx.rs"]
mod fx;
#[path = "../nightfall/geo.rs"]
mod geo;
#[path = "../nightfall/grate.rs"]
mod grate;
#[path = "../nightfall/ground_light.rs"]
mod ground_light;
mod highline;
mod hud;
mod hunt;
#[path = "../nightfall/impact.rs"]
mod impact;
#[path = "../nightfall/light.rs"]
mod light;
mod lintel;
mod marks;
mod metal;
mod paths;
#[path = "../nightfall/player.rs"]
mod player;
#[path = "../nightfall/press.rs"]
mod press;
#[path = "../nightfall/print.rs"]
mod print;
mod profile;
mod rack;
mod reload;
mod rig;
mod screen;
mod sensor;
mod settings;
#[path = "../nightfall/shutter.rs"]
mod shutter;
#[path = "../nightfall/silhouette.rs"]
mod silhouette;
#[path = "../nightfall/slide.rs"]
mod slide;
mod sound;
mod specimens;
#[cfg(test)]
mod stage_checks;
#[path = "../nightfall/station.rs"]
mod station;
mod stop;
mod supply;
mod sword;
use sword::SHRIKE;
mod tool;
#[path = "../nightfall/trace.rs"]
mod trace;
#[path = "../nightfall/vent.rs"]
mod vent;
mod vfx;
mod wheel;
// Test the archived shield artwork against the original rig.
#[cfg(test)]
#[path = "../nightfall/wing.rs"]
mod wing;
mod works;
mod wreck;
mod wrist;
pub(crate) use profile::check_slot;
use sound::Cue;
// The campaign and editor store three lead actors. High Line can add six more
// live machines. Layouts on disk keep their original, fixed-size format.
const MAX_FOES: usize = 9;
const LEADS: usize = 3;
fn trio<T: Copy + Default>(core: [T; LEADS]) -> [T; MAX_FOES] {
    let mut slots = [T::default(); MAX_FOES];
    slots[..LEADS].copy_from_slice(&core);
    slots
}
const NESTS: [Vec2; LEADS] = [
    Vec2::new(73., 50.),
    Vec2::new(84., 66.),
    Vec2::new(84., 34.),
];
const RADIUS: f32 = 1.65;
const DT: f32 = 1. / 120.;
// Movement and weapon cycles share the fixed 120 Hz clock. Keep all input
// edges, enemy tells and counter windows in real time.
// At 120 Hz a straight input advances exactly one quarter of a map unit.
const RUN_SPEED: f32 = 30.;
const FIRE_PERIOD: f32 = 40. * DT;
const DASH: f32 = 105. * DT;
const BURST: f32 = 15. * DT;
const DASH_RANGE: f32 = 11.5;
fn sat(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn ease(t: f32) -> f32 {
    let t = sat(t);
    t * t * (3. - 2. * t)
}
fn tail(age: f32, length: f32) -> f32 {
    1. - ease(age / length)
}
fn dash_distance(t: f32) -> f32 {
    DASH_RANGE * (1. - (1. - sat(t / BURST)).powi(2))
}
#[derive(Resource, Clone, Copy)]
pub(super) struct Options {
    calm: bool,
    muted: bool,
    edition: usize,
    prefs: settings::Prefs,
}
impl Options {
    fn needs_captions(&self, silent: bool) -> bool {
        silent || self.muted || self.prefs.levels.master == 0 || self.prefs.levels.effects == 0
    }
    fn audio_status(&self, silent: bool) -> &'static str {
        if silent {
            "NO DEVICE"
        } else if self.muted || self.prefs.levels.master == 0 {
            "OFF"
        } else if self.prefs.levels.effects == 0 {
            "FX OFF"
        } else if self.prefs.levels.mono {
            "MONO"
        } else {
            "ON"
        }
    }
}
impl Default for Options {
    fn default() -> Self {
        Self {
            calm: false,
            muted: false,
            edition: press::DEFAULT,
            prefs: default(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Scout,
    Fighting,
    Lost,
    Cleared,
}
#[derive(Clone, Copy)]
struct Bolt {
    passed: bool,
    start: Vec3,
    pos: Vec3,
    dir: Vec3,
}
#[derive(Resource)]
pub(super) struct Fight {
    route: episode::Route,
    rack: rack::Rack,
    supply: supply::Supply,
    hunt: hunt::Hunt,
    burst: bool,
    want: bool,
    swap_age: f32,
    wings: [Vec3; tool::PELLETS - 1],
    marks: marks::Marks,
    choir: choir::Choir,
    sword: sword::Sword,
    wreck: wreck::Reel,
    encore: encore::Encore,
    sensor_calm: bool,
    pellet_walls: [bool; tool::PELLETS],
    lane_start: [f32; MAX_FOES],
    lane_side: [f32; MAX_FOES],
    lane_time: [f32; MAX_FOES],
    hull: i32,
    hp: [u8; MAX_FOES],
    timers: [f32; MAX_FOES],
    shots: Vec<Bolt>,
    guard: counter::Guard,
    drill: bool,
    pad_paced: bool,
    steam: vent::Cycle,
    fire: f32,
    dash: f32,
    hit: f32,
    damage: f32,
    elapsed: f32,
    combat_ticks: u32,
    started: bool,
    paused: bool,
    carry: f64,
    age: f32,
    ending: f32,
    busted: [f32; MAX_FOES],
    debris_gap: [f32; MAX_FOES],
    hurt: [f32; MAX_FOES],
    sent: [f32; MAX_FOES],
    facing: [f32; MAX_FOES],
    centers: [Vec3; MAX_FOES],
    fire_age: f32,
    // Trails and lens pulses can outlast the weapon that made the shot.
    fired_kiln: bool,
    dash_age: f32,
    dash_dir: Vec2,
    slide: slide::Slide,
    flight: flight::Flight,
    hit_dir: Vec2,
    aim_end: Vec3,
    muzzle: Vec3,
    contact: [Vec3; MAX_FOES],
    streak: f32,
    repairs: i32,
    repair_total: i32,
    landed: u32,
    taken: u32,
    repair_age: f32,
    step: f32,
    run: f32,
    sway: Vec2,
    lean: f32,
    fx: fx::Pool,
    cues: Vec<Cue>,
    cue_tick: [u8; 32],
    emitter: [u8; 32],
    serial: u32,
    // Machine, time and deployment slot for the latest counter cue.
    last_breach: Option<(u8, f32, usize)>,
    shell_ticks: [u8; 3],
    shell_origin: [Vec3; 3],
    locked: bool,
    trigger: bool,
    aimed_trigger: Option<Vec3>,
    jump: bool,
}
impl Default for Fight {
    fn default() -> Self {
        Self {
            route: default(),
            rack: default(),
            supply: default(),
            hunt: default(),
            burst: false,
            want: false,
            swap_age: 10.,
            wings: [Vec3::ZERO; tool::PELLETS - 1],
            marks: marks::Marks::default(),
            choir: default(),
            sword: default(),
            wreck: default(),
            encore: default(),
            sensor_calm: false,
            pellet_walls: [false; tool::PELLETS],
            lane_start: [0.; MAX_FOES],
            lane_side: [1.; MAX_FOES],
            lane_time: [0.; MAX_FOES],
            hull: 100,
            hp: trio([3; LEADS]),
            timers: trio([2.2, 3.3, 4.4]),
            shots: Vec::with_capacity(12),
            guard: default(),
            drill: false,
            pad_paced: false,
            steam: default(),
            fire: 0.,
            dash: 0.,
            hit: 0.,
            damage: 0.,
            elapsed: 0.,
            combat_ticks: 0,
            started: false,
            paused: false,
            carry: 0.,
            age: 0.,
            ending: 0.,
            busted: {
                let mut ages = [10.; MAX_FOES];
                ages[..LEADS].fill(0.);
                ages
            },
            debris_gap: [0.; MAX_FOES],
            hurt: [10.; MAX_FOES],
            sent: [10.; MAX_FOES],
            facing: trio(NESTS.map(|p| (SPAWN - p).to_angle())),
            centers: trio(NESTS.map(|p| p.extend(1.8))),
            fire_age: 10.,
            fired_kiln: false,
            dash_age: 10.,
            dash_dir: Vec2::ZERO,
            slide: default(),
            flight: default(),
            hit_dir: Vec2::ZERO,
            aim_end: Vec3::ZERO,
            muzzle: Vec3::ZERO,
            contact: [Vec3::ZERO; MAX_FOES],
            streak: 0.,
            repairs: 0,
            repair_total: 0,
            landed: 0,
            taken: 0,
            repair_age: 10.,
            step: 0.,
            run: 0.,
            sway: Vec2::ZERO,
            lean: 0.,
            fx: default(),
            cues: Vec::with_capacity(16),
            cue_tick: [0; 32],
            emitter: [0; 32],
            serial: 0,
            last_breach: None,
            shell_ticks: [u8::MAX; 3],
            shell_origin: [Vec3::ZERO; 3],
            locked: false,
            trigger: false,
            aimed_trigger: None,
            jump: false,
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Control {
    front: Vec2,
    motion: Vec2,
    pitch: f32,
    eye: f32,
    hold: bool,
}
impl Fight {
    fn release_scope(&mut self) {
        self.supply.aim_held = false;
        self.flight.aimed_aloft = false;
        self.supply.braced = 0.;
    }
    fn scoped(&self) -> bool {
        self.supply.braced > 0.
            && self.weapon_slot() == 6
            && self.target_slot() == 6
            && self.supply.loading == 0
            && !self.paused
            && !self.ended()
            && !self.drill
            && self.route.travel_to.is_none()
    }
    // Both mouse axes follow the same focal length as the world camera.
    fn optic_power(&self, opt: &Options) -> f32 {
        if !self.scoped() {
            return 1.;
        }
        if opt.calm || !opt.prefs.lens {
            return 3.;
        }
        1. + 2. * ease(self.supply.braced / supply::SETTLE)
    }
    fn stage(&self) -> Stage {
        if self.hull <= 0 || self.route.timeout {
            Stage::Lost
        } else if self.left() == 0 && (self.route.sheet.exit.is_none() || self.route.extracted) {
            Stage::Cleared
        } else if self.started {
            Stage::Fighting
        } else {
            Stage::Scout
        }
    }
    fn ended(&self) -> bool {
        matches!(self.stage(), Stage::Cleared | Stage::Lost)
    }
    // A counter or successful parry exposes the chassis to a follow-up.
    // The last two points are the engine. A worn hull can still attack.
    fn plated(&self, i: usize) -> bool {
        !self.drill && self.hunt.id[i] != 0 && self.supply.pin[i] <= 0. && self.hp[i] > 2
    }
    fn strike(&mut self, i: usize, d: f32) {
        self.damage_at(i, d, &[]);
    }
    fn damage_at(&mut self, i: usize, d: f32, excess: &[Vec3]) {
        if self.hp[i] == 0 {
            return;
        }
        let amount = if self.hunt.id[i] >= 13 {
            self.iron_damage(i)
        } else {
            1
        };
        if amount == 0 {
            return;
        }
        // Walking up and trading repeated blows against a plated machine
        // cannot refund the damage it just dealt. A close counter still
        // pays, including a deliberate finish during the opening.
        let close = d < 15. && (self.hunt.id[i] == 0 || self.supply.pin[i] > 0.);
        self.apply_wound(i, excess, amount, close);
    }
    fn apply_wound(&mut self, i: usize, excess: &[Vec3], amount: u8, close_kill: bool) {
        self.hp[i] = self.hp[i].saturating_sub(amount);
        self.hit = 0.13;
        self.hurt[i] = 0.;
        self.cues.push(Cue::Hit);
        if self.hp[i] == 0 {
            self.busted[i] = 0.;
            self.debris_gap[i] = 0.;
            if excess.is_empty() || self.drill {
                self.shatter(i);
            } else {
                self.wreck.expose(i, excess);
            }
            if close_kill && !self.supply.limited {
                self.repair(20, self.centers[i]);
            }
        }
    }
    fn clear_scrap(&mut self, eye: Vec3) {
        for (i, gap) in self.debris_gap.iter_mut().enumerate() {
            if self.hp[i] == 0 && self.busted[i] < 1. {
                *gap = gap.max(4.1 - eye.distance(self.centers[i]));
            }
        }
    }
    fn feedback(&mut self, p: Vec3) {
        self.age += DT;
        self.fire_age += DT;
        // The clear screen can last many frames. A queued draw must not
        // change the mounted weapon after the checkpoint has been taken.
        if !self.ended() {
            self.chamber();
        }
        self.marks.tick();
        self.sword.motion.tick(DT);
        self.break_apart();
        self.sword.loose = sat(self.sword.loose
            + if self.rack.line.is_some() {
                DT / 0.078
            } else {
                -DT / 0.152
            });
        let cooling = self.rack.hook_cool > 0.;
        self.rack.tick();
        if cooling && self.rack.hook_cool == 0. && !self.ended() {
            self.cues.push(Cue::HookReady);
        }
        for ticks in &mut self.shell_ticks {
            *ticks = ticks.saturating_add(1);
        }
        self.dash_age += DT;
        self.repair_age += DT;
        for i in 0..MAX_FOES {
            self.hurt[i] += DT;
            self.sent[i] += DT;
            if self.hp[i] == 0 && !self.wreck.held(i) {
                self.busted[i] += DT;
            }
        }
        for t in [
            &mut self.fire,
            &mut self.hit,
            &mut self.damage,
            &mut self.dash,
            &mut self.streak,
        ] {
            *t = (*t - DT).max(0.);
        }
        self.sway *= (-DT * 13.).exp();
        self.fx.tick(p);
    }
    fn tick(&mut self, map: &Map, p: &mut Vec2, c: Control) {
        let start = self.player_eye(map, *p, c.eye);
        self.feedback(start);
        self.cast_cores(map, start);
        if self.ended() {
            self.ending += DT;
            self.run *= 0.9;
            self.lean *= 0.9;
            return;
        }
        let v = if self.drill { Vec2::ZERO } else { c.motion };
        self.vertical_step(map, *p, c);
        self.vertical_contact(map, *p, start);
        self.start_burst(map, *p, c, v);
        if self.dash_age < BURST {
            let d = dash_distance(self.dash_age + DT) - dash_distance(self.dash_age);
            *p = self.walk(map, *p, self.dash_dir * d);
        }
        let old = *p;
        self.footwork(map, p, v, c);
        self.haul(map, p, c);
        if self.hunt.mode != 0 {
            self.tow(map, p);
        }
        self.trip_relay(map, *p);
        self.update_route(*p);
        if self.ended() {
            return;
        }
        let stride = old.distance(*p);
        if !self.flight.airborne() {
            self.step += stride * 0.66;
        }
        self.run += (sat(stride / (DT * RUN_SPEED)) - self.run) * 0.13;
        self.lean += (v.dot(c.front.perp()) - self.lean) * 0.11;
        let eye = self.player_eye(map, *p, c.eye);
        if !self.drill {
            self.hunt_move(map, eye, c.front);
        }
        self.supplies(map, eye);
        let aim = c.front.extend(c.pitch).normalize_or_zero();
        self.eject(map, eye, aim, (*p - old) / DT);
        self.ordnance(map, eye);
        self.triggers(map, eye, c);
        self.sight_brass(map, eye, aim);
        self.sight_hook(map, eye, aim);
        self.trigger = false;
        self.aimed_trigger = None;
        // A self-inflicted loss resolves before an incoming bolt. Defer
        // clearing ordnance until the projectile iterator has completed.
        if self.hull == 0 {
            self.cues.push(Cue::Loss);
            self.clear_projectiles();
            self.sight_signal(map, eye, c.front.extend(c.pitch).normalize_or_zero());
            return;
        }
        self.counter(map, eye, c.front.extend(c.pitch).normalize_or_zero());
        self.settle_risk(eye);
        if !self.started {
            return;
        }
        if self.ended() {
            self.cues.push(Cue::Clear);
            self.clear_projectiles();
            return;
        }
        // Keep the departure bell, splits and the last legal step on one
        // integer clock. Repeated floating-point additions drift in long takes.
        self.combat_ticks = self.combat_ticks.saturating_add(1);
        self.elapsed = self.combat_ticks as f32 / 120.;
        let last_hit = self.hit_dir;
        let mut hits = 0;
        for i in 0..MAX_FOES {
            if !self.active(i) {
                continue;
            }
            if self.supply.pin[i] > 0. {
                continue;
            }
            if !self.drill {
                hits += self.hunt_attack(i, map, eye, c.front);
                if self.ended() {
                    self.clear_projectiles();
                    self.cues.push(Cue::Clear);
                    return;
                }
                continue;
            }
            let prev = self.timers[i];
            // Keep the eye on its authored 0.6 s pose clock. Longer warnings
            // traverse it at half speed, leaving the movement and shot clocks alone.
            self.timers[i] -= if self.route.support.longer_tells && prev <= 0.60 {
                DT * 0.5
            } else {
                DT
            };
            let q = self.centers[i];
            // Stay armed behind a wall and telegraph from the beginning when exposed.
            if self.timers[i] <= 0.60 && trace::surface(map, q, eye).is_some() {
                self.timers[i] = 0.60 + DT;
                continue;
            }
            if prev > 0.60 && self.timers[i] <= 0.60 {
                self.cues.push(Cue::Tell(i));
            }
            if self.timers[i] <= 1e-5 {
                // On the fixed pad a far return can take longer than the
                // normal firing interval. Leave the lane clear until it lands.
                self.timers[i] += 3.15;
                if trace::surface(map, q, eye).is_none() && self.shots.len() < 12 {
                    let dir = (eye - q).normalize_or_zero();
                    self.shots.push(Bolt {
                        passed: false,
                        start: q,
                        pos: q,
                        dir,
                    });
                    self.sent[i] = 0.;
                    if let Some(w) = self.emitter.get_mut(self.cues.len()) {
                        *w = i as u8;
                    }
                    self.cues.push(Cue::Launch);
                }
            }
        }
        let d = self.bolt_speed() * DT;
        self.shots.retain_mut(|shot| {
            let step = shot.dir * d;
            let cover = trace::surface(map, shot.pos, shot.pos + step);
            let dist = trace::sphere(shot.pos, shot.dir, eye, 1.2);
            if dist.is_some_and(|s| {
                s <= d
                    && s < cover.unwrap_or(2.) * d
                    && trace::body_exposed(map, shot.pos + shot.dir * s, eye)
            }) {
                self.hit_dir = -shot.dir.xy().normalize_or_zero();
                hits += 1;
                return false;
            }
            if let Some(t) = cover {
                self.fx.burst(
                    shot.pos + step * t,
                    self.serial.wrapping_add(9),
                    fx::Kind::Miss,
                );
                return false;
            }
            // A near miss has a single audible pass on the side where the
            // live projectile crossed. A wall or body hit always wins first.
            let toward = (eye - shot.pos).dot(shot.dir);
            if !shot.passed && (0.0..d).contains(&toward) {
                shot.passed = true;
                let near = shot.pos + toward * shot.dir;
                if near.distance_squared(eye) < 30.25 && trace::surface(map, near, eye).is_none() {
                    let side = -c.front.perp().dot((near - eye).xy().normalize_or_zero());
                    self.cues.push(Cue::Pass((side * 100.).round() as i8));
                }
            }
            shot.pos += step;
            shot.pos.is_finite() && shot.pos.distance_squared(eye) < 300. * 300.
        });
        // A fan of converging attacks gets one damage beat. Resolve the
        // physical contacts first so a parry or a dodge can still pay out.
        // Leave separate telegraphs, recoil jumps and vent damage intact.
        if hits > 0 && self.crew_size() > LEADS {
            hits = 1;
            if self.damage > 0.38 - 0.16 {
                hits = 0;
                self.hit_dir = last_hit;
            }
        }
        if let Some(vent) = self.route.sheet.vent
            && self.steam.step(vent, *p)
        {
            // Projectile contact takes priority when both would finish the run.
            self.steam.fatal = self.hull > hits * 20 && self.hull <= (hits + 1) * 20;
            if hits == 0 {
                self.hit_dir = Vec2::ZERO;
            }
            hits += 1;
        }
        if hits > 0 {
            self.taken = self.taken.saturating_add(hits as u32);
            self.damage = 0.38;
            if self.drill {
                self.guard.pad_hit(self.age);
            } else {
                self.hull = (self.hull - hits * 20).max(0);
            }
            self.cues.push(Cue::Pain);
            if self.hull == 0 {
                self.cues.push(Cue::Loss);
                self.clear_projectiles();
            }
        }
        // Display only threats that survived the contact and cover tests.
        self.sight_signal(map, eye, c.front.extend(c.pitch).normalize_or_zero());
    }
    #[cfg(test)]
    fn advance(&mut self, dt: f64, map: &Map, p: &mut Vec2, c: Control) {
        self.advance_frame(dt, map, p, c, &Options::default());
    }
    fn advance_frame(&mut self, dt: f64, map: &Map, p: &mut Vec2, c: Control, opt: &Options) {
        if self.paused {
            return;
        }
        self.sensor_calm = opt.calm;
        let dt = self.pad_step(dt);
        // Count integer ticks, retaining fractional time when rendering faster than 120 Hz.
        self.carry += dt.clamp(0., 0.25) * 120.;
        let ticks = (self.carry + 1e-6).floor() as usize;
        self.carry -= ticks as f64;
        for at in 0..ticks {
            self.steam.frame_tick = at as u8;
            let from = self.cues.len();
            self.tick(map, p, c);
            // Once the player crosses a broken shell, keep the cleared space
            // open even if the player backs out before the wings have fallen.
            self.clear_scrap(self.player_eye(map, *p, c.eye));
            // Capture the displayed port on the ejection tick, even when a
            // render frame spans both this release and the next weapon pose.
            let slot = self.serial as usize % self.shell_ticks.len();
            if self.shell_ticks[slot] == rig::EJECT_TICK {
                self.shell_origin[slot] = rig::display_pose(self, opt, c.front)
                    .transform
                    .transform_point(rig::EJECT_PORT);
            }
            for k in from..self.cues.len().min(self.cue_tick.len()) {
                self.cue_tick[k] = at as u8;
            }
        }
    }
}

fn target(p: Vec3, dir: Vec3, q: Vec3) -> Option<f32> {
    trace::sphere(p, dir, q, RADIUS)
}
#[cfg(test)]
fn blocked(m: &Map, p: Vec2, q: Vec2) -> bool {
    trace::surface(m, p.extend(1.6), q.extend(1.6)).is_some()
}
#[cfg(test)]
fn near(p: Vec2, start: Vec2, move_by: Vec2) -> bool {
    trace::sphere(
        start.extend(0.),
        move_by.normalize_or_zero().extend(0.),
        p.extend(0.),
        1.2,
    )
    .is_some_and(|s| s <= move_by.length())
}

pub(super) fn initial(name: &str, map: &Map) -> Result<Fight, String> {
    let mut run = Fight::load_sheet(episode::Sheet::load(name, map)?, map, 0.);
    run.ready_blade();
    run.board_line(map, None);
    Ok(run)
}
pub(super) fn check_level(name: &str) -> Result<(), String> {
    let (map, f) = episode::level(name, 0.)?;
    println!(
        "{} v{} | {} sectors | {} actors | {} gates",
        name,
        f.route.sheet.version,
        map.sectors.len(),
        f.route.sheet.actors.len(),
        f.route.sheet.gates.len()
    );
    Ok(())
}
pub(super) fn front(app: &mut App, opening: bool) {
    let book = profile::Book::open(opening);
    app.insert_resource(book.options()).insert_resource(book);
}
pub fn install(app: &mut App) {
    sound::register(app);
    light::register(app);
    print::register(app);
    silhouette::register(app);
    player::register(app);
    let mut controls = crate::input::Controls::default();
    controls.minimap = false;
    app.insert_resource(controls)
        .init_resource::<crate::course::Course>()
        .init_resource::<Fight>()
        .init_resource::<Options>()
        .add_systems(
            Startup,
            (
                press::setup,
                silhouette::prepare,
                player::prepare,
                (rig::setup, hud::setup, sound::setup, vfx::setup),
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                flight::camera
                    .after(crate::map::update_eye_height)
                    .before(crate::sync_camera_to_player)
                    .before(rig::animate),
                press::update.after(play),
                print::expose.after(shutter::expose).after(vfx::animate),
                shutter::expose.after(crate::sync_camera_to_player),
                vfx::focus.after(shutter::expose).before(print::expose),
                light::update.after(station::build).after(shutter::expose),
                station::build.after(play).run_if(resource_changed::<Map>),
            ),
        )
        .add_systems(
            Update,
            (
                screen::handle,
                play,
                profile::persist,
                screen::fit,
                rig::animate,
                vfx::animate,
                vfx::expose,
                sound::mix,
                hud::paint,
            )
                .chain(),
        );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn play(
    mut fight: ResMut<Fight>,
    clock: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    scroll: Option<Res<AccumulatedMouseScroll>>,
    real: Option<Res<Time<Real>>>,
    mut player: Single<&mut Transform, With<Player>>,
    mut view: ResMut<ViewInfo>,
    mut map: ResMut<Map>,
    mut window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut options: ResMut<Options>,
    mut book: ResMut<profile::Book>,
    mut quit: MessageWriter<AppExit>,
) {
    let f = &mut *fight;
    use screen::Ticket;
    use settings::{Action::*, MenuResult, Page};
    f.cues.clear();
    f.cue_tick.fill(0);
    book.desk.preview = false;
    let focused = window.0.focused;
    if book.screen.stop_input || !window.0.focused || f.paused || book.desk.open || book.title {
        f.guard.interrupt();
        f.slide.grip(false);
        f.flight.interrupt();
        f.sword.cancel();
    }
    if book.screen.stop_input
        || !focused
        || f.paused
        || f.ended()
        || f.drill
        || book.desk.open
        || book.title
        || f.route.travel_to.is_some()
    {
        book.wheel.cancel();
        f.rack.hook_requested = false;
        if f.weapon_slot() == 6 {
            f.release_scope();
            f.supply.alt = false;
        }
    }
    if !focused {
        book.restoring = false;
    }
    if book.screen.stop_input {
        return;
    }
    let pointer = screen::pointer(window.0);
    let xy = window.0.cursor_position();
    let clicked = buttons.just_pressed(MouseButton::Left);
    let mut practice = None;
    let click = pointer.filter(|_| clicked && focused);
    let ticket = click.and_then(|p| screen::ticket_at(p, f, &book));
    let back = keys.just_pressed(KeyCode::Escape) || buttons.just_pressed(MouseButton::Right);
    let recovery = click.and_then(screen::recovery_at);
    if focused
        && book.title
        && !book.desk.open
        && (book.restoring
            || keys.just_pressed(KeyCode::F8)
            || recovery == Some(screen::Recovery::Open))
        && book.backup
    {
        if book.restoring
            && !back
            && (keys.just_pressed(KeyCode::Enter) || recovery == Some(screen::Recovery::Confirm))
        {
            book.restore();
            if !book.error {
                *options = book.options();
            }
        } else {
            book.restoring = !(back || recovery == Some(screen::Recovery::Cancel));
        }
        return;
    }
    if book.desk.open {
        window.1.visible = true;
        window.1.grab_mode = CursorGrabMode::None;
        if !focused {
            book.desk.cancel_edit();
            return;
        }
        if !book.desk.editing() && keys.just_pressed(KeyCode::KeyM) {
            options.muted ^= true;
        }
        if !book.desk.editing() && keys.just_pressed(KeyCode::KeyV) {
            options.calm ^= true;
        }
        match book.desk.take(&keys, &buttons, pointer, &mut options) {
            MenuResult::Exit => {
                quit.write(AppExit::Success);
                return;
            }
            MenuResult::Stay => return,
            MenuResult::Back => {
                book.mouse = xy;
                f.locked = true;
                return;
            }
            MenuResult::Start(i) => practice = Some(i),
        }
    }
    if focused && practice.is_none() && f.route.travel_to.is_none() {
        let quick = if keys.just_pressed(KeyCode::F2) || ticket == Some(Ticket::Settings) {
            Some(Page::Audio)
        } else if keys.just_pressed(KeyCode::F5) || ticket == Some(Ticket::Controls) {
            Some(Page::Keys)
        } else if book.title && keys.just_pressed(KeyCode::F3) {
            Some(Page::Practice)
        } else if book.title && keys.just_pressed(KeyCode::F4) {
            Some(Page::Credits)
        } else {
            None
        };
        if let Some(sheet) = quick {
            book.wheel.cancel();
            f.rack.hook_requested = false;
            if f.weapon_slot() == 6 {
                f.release_scope();
                f.supply.alt = false;
            }
            book.desk.show(sheet, pointer);
            if !book.title && !f.ended() {
                f.paused = true;
                f.locked = true;
                f.trigger = false;
                f.aimed_trigger = None;
                f.jump = false;
                f.slide.grip(false);
                f.flight.interrupt();
                f.sword.cancel();
            }
            window.1.visible = true;
            window.1.grab_mode = CursorGrabMode::None;
            return;
        }
    }
    if focused
        && !book.title
        && book.enabled()
        && f.ended()
        && (keys.just_pressed(KeyCode::F3) || ticket == Some(Ticket::Practice))
    {
        practice = f.practice_row();
        if practice.is_some() {
            book.title = true;
        }
    }
    let pref = options.prefs;
    let pressed = |a| pref.read(a, &keys, &buttons, true);
    let held = |a| pref.read(a, &keys, &buttons, false);
    if focused && keys.just_pressed(KeyCode::F6) {
        options.edition = (options.edition + 1) % press::EDITIONS.len();
    }
    if focused && keys.just_pressed(KeyCode::KeyV) {
        options.calm = !options.calm;
    }
    if focused && keys.just_pressed(KeyCode::KeyM) {
        options.muted = !options.muted;
    }
    let home = focused
        && !book.title
        && book.enabled()
        && (f.paused || f.ended())
        && (keys.just_pressed(KeyCode::KeyT) || ticket == Some(Ticket::Title));
    if home {
        book.title = true;
        book.practice = false;
        book.clock = 0.;
        book.row = usize::from(book.checkpoint().is_some());
        book.mouse = window.0.cursor_position();
    }
    if book.title {
        window.1.visible = true;
        window.1.grab_mode = CursorGrabMode::None;
        if !focused {
            return;
        }
        book.clock += clock.delta_secs();
        if home {
            return;
        }
        if back {
            book.desk.show(Page::Quit, pointer);
            return;
        }
        let hit = pointer.and_then(|p| hud::title_pick(p, book.checkpoint().is_some()));
        if (book.mouse != xy || clicked)
            && let Some(i) = hit
        {
            book.row = i;
        }
        book.mouse = xy;
        let rows: &[usize] = if book.checkpoint().is_some() {
            &[0, 7, 1, 2, 3, 4, 5, 6]
        } else {
            &[0, 7, 2, 3, 4, 5, 6]
        };
        let active = rows.iter().position(|k| *k == book.row).unwrap_or(0);
        let reverse = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        if !clicked {
            if keys.just_pressed(KeyCode::ArrowDown)
                || keys.just_pressed(KeyCode::ArrowRight)
                || keys.just_pressed(KeyCode::KeyS)
                || keys.just_pressed(KeyCode::Tab) && !reverse
            {
                book.row = rows[(active + 1) % rows.len()];
            } else if keys.just_pressed(KeyCode::ArrowUp)
                || keys.just_pressed(KeyCode::ArrowLeft)
                || keys.just_pressed(KeyCode::KeyW)
                || keys.just_pressed(KeyCode::Tab) && reverse
            {
                book.row = rows[(active + rows.len() - 1) % rows.len()];
            }
        }
        let resume = keys.just_pressed(KeyCode::KeyC) && book.checkpoint().is_some();
        let high =
            practice.is_none() && !resume && (keys.just_pressed(KeyCode::F7) || book.row == 7);
        if !(keys.just_pressed(KeyCode::Enter)
            || keys.just_pressed(KeyCode::Space)
            || clicked && hit.is_some()
            || resume
            || keys.just_pressed(KeyCode::F7)
            || practice.is_some())
        {
            return;
        }
        if !resume && !high && practice.is_none() && book.row >= 2 {
            let page = match book.row {
                2 => Page::Audio,
                3 => Page::Practice,
                4 => Page::Credits,
                5 => Page::Keys,
                _ => Page::Quit,
            };
            book.desk.show(page, pointer);
            return;
        }
        let continuing = !high && practice.is_none() && (resume || book.row == 1);
        if !book.check_content() && continuing {
            return;
        }
        let (i, prior) = if let Some(i) = practice {
            (i, 0.)
        } else if continuing {
            book.checkpoint().unwrap_or((0, 0.))
        } else {
            (0, 0.)
        };
        let lesson = practice == Some(drill::ROW);
        let trip = if high {
            episode::express_level(0, 0.)
        } else {
            episode::level(drill::level(i), prior)
        };
        match trip {
            Ok((world, run)) => {
                *map = world;
                *f = run;
                f.set_drill(lesson);
                if continuing {
                    book.equip_checkpoint(f);
                }
                if practice.is_some() && !lesson {
                    f.supply.limited = book.desk.limited;
                    if !f.board_line(&map, Some(book.desk.quarry)) {
                        f.set_hunt(&map, book.desk.quarry);
                    }
                }
                f.guard.interrupt();
                f.route.support = options.prefs.support;
                f.route.prior_help = prior > 0. && book.checkpoint_assisted();
                f.locked = true;
                **player = Transform::from_translation(f.route.sheet.spawn.extend(0.));
                view.pitch = 0.;
                view.eye_height = trace::ground(&map, f.route.sheet.spawn) + crate::EYE_OFFSET;
                book.title = false;
                book.practice = practice.is_some();
                book.continued = prior > 0.;
                book.loading_failed = false;
            }
            Err(e) => {
                eprintln!("Nightfall could not load that station. {e}");
                book.loading_failed = true;
            }
        }
        return;
    }
    if focused
        && !book.enabled()
        && f.ended()
        && (keys.just_pressed(KeyCode::Escape) || ticket == Some(Ticket::Exit))
    {
        quit.write(AppExit::Success);
        return;
    }
    let resume = f.paused;
    // A mapped mouse button over a menu is a UI press, never a gameplay edge.
    let menu_press = (resume || f.ended()) && clicked;
    let use_room = ticket == Some(Ticket::Use) || !menu_press && pressed(Use);
    let reset = focused
        && (ticket == Some(Ticket::Retry)
            || !menu_press && pressed(Retry)
            || book.practice && f.ended() && use_room);
    let wheel =
        if focused && !resume && !reset && !f.ended() && !f.drill && f.route.travel_to.is_none() {
            let now = real
                .as_deref()
                .map_or_else(|| clock.elapsed_secs_f64(), |t| t.elapsed_secs_f64());
            let input =
                wheel::Input::read(pref, &keys, &buttons, mouse.delta, scroll.as_deref(), now);
            book.wheel.step(
                input,
                sword::slot(f.target_slot()),
                sword::slot(f.slot_before()),
            )
        } else {
            book.wheel.cancel();
            f.rack.hook_requested = false;
            default()
        };
    if !focused && !f.ended() {
        f.paused = true;
    } else if !f.ended()
        && !wheel.consume_escape
        && (keys.just_pressed(KeyCode::Escape)
            || !menu_press && pressed(Pause)
            || ticket == Some(Ticket::Resume))
    {
        book.wheel.cancel();
        f.rack.hook_requested = false;
        f.paused = !f.paused;
    }
    if focused && !book.practice && use_room && f.stage() == Stage::Cleared {
        f.route.travel_to = f
            .express()
            .map(|i| (i + 1) % highline::NAMES.len())
            .or_else(|| {
                f.route
                    .sheet
                    .ordinal()
                    .map(|i| (i + 1) % episode::CHAPTERS.len())
            });
    }
    if focused && !reset && f.route.travel_to.is_some() {
        // Only a committed room change invalidates all static geometry.
        episode::travel(
            f,
            &mut player,
            &mut view,
            map.bypass_change_detection(),
            clock.delta_secs(),
        );
        if f.route.travel_to.is_none() && !f.route.error {
            f.route.support = options.prefs.support;
            if f.route.prior == 0. {
                book.continued = false;
            }
            map.set_changed();
        }
        return;
    }
    if reset {
        f.retry(&map, options.prefs.support);
        **player = Transform::from_translation(f.route.sheet.spawn.extend(0.));
        view.pitch = 0.;
        view.eye_height = trace::ground(&map, f.route.sheet.spawn) + crate::EYE_OFFSET;
    }
    let free = f.paused || f.ended() || !focused;
    window.1.visible = free;
    window.1.grab_mode = if free {
        CursorGrabMode::None
    } else {
        CursorGrabMode::Locked
    };
    if f.paused || resume || reset || !focused || wheel.block {
        f.release_scope();
        f.supply.alt = false;
        f.supply.reload = false;
        f.rack.hook_requested = false;
    }
    if f.paused || resume || reset || !focused {
        f.locked = true;
        f.trigger = false;
        f.aimed_trigger = None;
        f.jump = false;
        f.slide.grip(false);
        f.flight.interrupt();
        f.sword.cancel();
        f.sway = Vec2::ZERO;
        f.guard.interrupt();
        return;
    }
    if wheel.block {
        f.rack.hook_requested = false;
        // Release is still an input-capture frame. Held fire will need a fresh press.
        f.locked = true;
        f.trigger = false;
        f.aimed_trigger = None;
        f.jump = false;
        f.slide.grip(false);
        f.flight.interrupt();
        f.sword.cancel();
        f.guard.interrupt();
        f.sway = Vec2::ZERO;
    } else if !held(Fire) {
        f.locked = false;
    }
    if let Some(slot) = wheel.pick {
        f.choose_slot(sword::slot(slot));
    }
    if !f.ended() && !wheel.block {
        // Release before converting this frame's mouse delta. A held key
        // crossing the wheel, a focus break or a switch cannot start ADS.
        if !held(Ability) || f.drill || f.target_slot() != 6 {
            f.release_scope();
        } else if pressed(Ability) {
            f.begin_scope();
        }
        let scale = 0.002 * (pref.sensitivity as f32 / 100.) / f.optic_power(&options);
        player.rotate_z(-mouse.delta.x * scale);
        view.pitch = (view.pitch - mouse.delta.y * scale * if pref.invert { -1. } else { 1. })
            .clamp(-1.6, 1.6);
        f.sway = (f.sway + mouse.delta * 0.0016).clamp_length_max(0.2);
        let sword = f.holding_blade();
        f.guard.input(sword && pressed(Ability), held(Ability));
        if !f.drill {
            f.rack.hook_requested |= pressed(Hook);
            f.supply.reload |= f.target_slot() != SHRIKE && pressed(Reload);
            if !matches!(f.target_slot(), 6 | SHRIKE) {
                f.supply.alt |= pressed(Ability);
            }
        }
        f.jump |= pressed(Dash);
        f.flight.input(pressed(Jump), pressed(Slide), held(Slide));
        f.slide.grip(held(Dash));
        if !f.locked && pressed(Fire) {
            let aim = (player.rotation * Vec3::X)
                .xy()
                .extend(view.pitch)
                .normalize_or_zero();
            f.press_fire(aim);
        }
    }
    let front = (player.rotation * Vec3::X).xy();
    let axis = |a, b| f32::from(held(a)) - f32::from(held(b));
    let motion =
        (front * axis(Forward, Back) + front.perp() * axis(Left, Right)).normalize_or_zero();
    let c = Control {
        front,
        motion,
        pitch: view.pitch,
        eye: view.eye_height,
        hold: !f.locked && held(Fire),
    };
    let mut p = player.translation.xy();
    f.wreck.advance(clock.delta_secs());
    let dt = f.combat_delta(clock.delta_secs_f64(), wheel.slow);
    f.advance_frame(dt, &map, &mut p, c, &options);
    player.translation = p.extend(0.);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn aim_respects_depth_and_pitch() {
        assert!(target(Vec3::ZERO, Vec3::X, Vec3::X * 8.).is_some());
        assert!(target(Vec3::ZERO, Vec3::X, -Vec3::X * 8.).is_none());
        assert!(target(Vec3::ZERO, Vec3::X, Vec3::new(8., 0., 3.)).is_none());
    }
    #[test]
    fn arena_cover_blocks_fire_and_stops_dash() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>();
        let m =
            crate::map::save::load_map("nightfall", app.world().resource::<AssetServer>()).unwrap();
        assert_eq!(m.sectors.len(), 1);
        for p in NESTS {
            assert!(!blocked(&m, SPAWN, p));
        }
        let a = Vec2::new(52., 29.);
        let b = Vec2::new(62., 29.);
        assert!(blocked(&m, a, b) && blocked(&m, b, a));
        assert!(collision::walk(&m, a, b - a).x < 56.);
    }
    #[test]
    fn bolts_sweep_between_frames() {
        assert!(near(Vec2::ZERO, -Vec2::X * 3., Vec2::X * 6.));
        assert!(!near(Vec2::Y * 3., -Vec2::X * 3., Vec2::X * 6.));
    }
    #[test]
    fn close_kills_repair_and_retry_restores_arena() {
        let mut f = Fight {
            hull: 65,
            ..default()
        };
        for i in 0..3 {
            for _ in 0..3 {
                f.strike(i, if i == 0 { 10. } else { 22. });
            }
        }
        assert!(f.ended());
        assert_eq!(f.hull, 85);
        assert!(!Fight::default().ended());
    }
}
#[cfg(test)]
mod cases;
