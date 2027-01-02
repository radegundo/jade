//! Single stereo engine for Nightfall. The Bevy audio callback and the
//! recorder use the same DSP and the same frame packets. No game state is
//! owned by the output device and no gameplay logic runs on its thread.
use super::*;
use bevy::audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cue {
    Shot,
    Choir(bool),
    LastStop,
    Encore,
    Headshot,
    Swing(bool),
    Shear,
    Hit,
    Break,
    Dash,
    Leap,
    AirStep,
    Land,
    Glide,
    Tell(usize),
    Pain,
    Clear,
    Loss,
    Launch,
    Pass(i8),
    Repair,
    Gate,
    Swap,
    Burst,
    Brace,
    Return(usize),
    ReturnHit,
    Load(usize),
    BoltOpen,
    BoltLock,
    Winch,
    CatchLine,
    HookReady,
    Blast,
    Eject,
    Grip,
    Cylinder,
    Seat,
    Loaded,
    Dry,
    Pickup,
    Dodge,
}

pub(super) const RATE: usize = 48_000;
// Eyesplit, Shane Ivers (CC BY 4.0). Each room enters a different cut
// of the same performance. The field recordings keep their own clock.
const BAR: usize = 69_120;
const RIFF: usize = BAR * 16;
const SCORE: usize = RIFF * 3;
const INTRO: usize = BAR * 8;
const ROOM: usize = RATE * 32 / 5;
const VOICES: usize = 24;
const MAX_NOTES: usize = 32;
const MAX_QUEUE: usize = 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Levels {
    pub master: u8,
    pub effects: u8,
    pub music: u8,
    pub ambience: u8,
    pub mono: bool,
}
impl Default for Levels {
    fn default() -> Self {
        Self {
            master: 90,
            effects: 100,
            music: 70,
            ambience: 65,
            mono: false,
        }
    }
}
impl Levels {
    pub(super) fn valid(self) -> bool {
        [self.master, self.effects, self.music, self.ambience]
            .iter()
            .all(|v| *v <= 100)
    }
}
macro_rules! pcm {
    ($name:literal) => {
        include_bytes!(concat!("../../audio/bank/", $name, ".s16")) as &'static [u8]
    };
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Default)]
pub(super) enum Sound {
    #[default]
    Rail,
    Kiln,
    Plate,
    Crown,
    Wall,
    Shatter,
    Collapse,
    Flyby,
    Skid,
    Rush,
    Ready,
    Charge,
    Flank,
    Bolt,
    Windup(u8),
    Strike(u8),
    Pain,
    Mend,
    Relay,
    Switch,
    Clear,
    Loss,
    Clock,
    LastCall,
    Board,
    Select,
    Latch,
    Doors,
    Traction,
    Arrival,
    Step,
    Glide,
    Ratchet,
    Rebound,
    Riposte,
    Valve,
    Steam,
}
use Sound::*;
#[path = "foley.rs"]
mod foley;
impl Sound {
    fn samples(self, variant: usize) -> &'static [u8] {
        match self {
            Rail => [pcm!("rail0"), pcm!("rail1"), pcm!("rail2")][variant % 3],
            Kiln => [pcm!("kiln0"), pcm!("kiln1")][variant % 2],
            Plate => [pcm!("hit"), pcm!("hit1"), pcm!("hit2")][variant % 3],
            Crown => pcm!("headshot"),
            Wall => pcm!("miss"),
            Shatter => pcm!("break"),
            Collapse => pcm!("collapse"),
            Flyby => pcm!("pass"),
            Skid => pcm!("skid"),
            Glide => pcm!("glide"),
            Rush => pcm!("dash"),
            Ready => pcm!("ready"),
            Valve => pcm!("valve"),
            Steam => pcm!("steam"),
            Ratchet => pcm!("brace"),
            Riposte => pcm!("riposte"),
            Rebound => [pcm!("return0"), pcm!("return1")][variant % 2],
            Charge => [
                pcm!("wind0"),
                pcm!("wind2"),
                pcm!("wind4"),
                pcm!("wind6"),
                pcm!("wind8"),
                pcm!("wind10"),
            ][variant % 6],
            Flank => [
                pcm!("wind1"),
                pcm!("wind3"),
                pcm!("wind5"),
                pcm!("wind7"),
                pcm!("wind9"),
                pcm!("wind11"),
            ][variant % 6],
            Bolt => pcm!("bolt"),
            Windup(id) => foley::CUES[usize::from(id - 1)][variant % 2],
            Strike(id) => foley::CUES[usize::from(id - 1)][2],
            Pain => pcm!("pain"),
            Mend => pcm!("repair"),
            Relay => pcm!("gate"),
            Switch => pcm!("switch"),
            Clear => pcm!("clear"),
            Loss => pcm!("loss"),
            Clock => pcm!("tick"),
            LastCall => pcm!("last"),
            Board => pcm!("board"),
            Select => pcm!("select"),
            Latch => pcm!("latch"),
            Doors => pcm!("doors"),
            Traction => pcm!("traction"),
            Arrival => [pcm!("arrival_gallery"), pcm!("arrival_platform")][variant % 2],
            Step => [
                pcm!("sole0"),
                pcm!("sole1"),
                pcm!("sole2"),
                pcm!("sole3"),
                pcm!("sole4"),
                pcm!("sole5"),
            ][variant % 6],
        }
    }
    fn priority(self) -> u8 {
        match self {
            Step | Select | Wall | Ready => 0,
            Plate | Switch | Latch | Arrival | Traction | Ratchet | Glide => 1,
            Shatter | Collapse | Rush | Doors | Bolt | Strike(_) | Flyby | Skid => 2,
            Rail | Kiln | Mend | Relay | Board | Rebound | Riposte | Crown => 3,
            Charge | Flank | Windup(_) | Clock | LastCall | Pain | Loss | Clear => 4,
            Valve | Steam => 5,
        }
    }
    fn gain(self) -> f32 {
        match self {
            Rail => 0.645,
            Kiln => 0.76,
            Plate => 0.228,
            Crown => 0.485,
            Wall => 0.16,
            Shatter => 0.42,
            Collapse => 0.425,
            Flyby => 0.26,
            Skid => 0.195,
            Rush => 0.54,
            Glide => 0.32,
            Ready => 0.22,
            Valve => 0.47,
            Steam => 0.58,
            Ratchet => 0.27,
            Rebound => 0.67,
            Riposte => 0.44,
            Charge | Flank | Windup(_) => 0.30,
            Bolt | Strike(_) => 0.299,
            Pain => 0.59,
            Mend => 0.505,
            Relay => 0.38,
            Switch => 0.29,
            Clear | Loss => 0.344,
            Clock => 0.237,
            LastCall => 0.31,
            Board => 0.35,
            Select => 0.14,
            Latch => 0.28,
            Doors => 0.265,
            Traction => 0.272,
            Arrival => 0.232,
            Step => 0.156,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Note {
    pub kind: Sound,
    pub offset: usize,
    pub pan: f32,
    pub level: f32,
    pub variant: usize,
    pub emitter: Option<usize>,
    pub seek: usize,
    pub demo: Option<usize>,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Packet {
    pub levels: Levels,
    pub quiet: bool,
    pub title: bool,
    pub transition: bool,
    pub results: bool,
    pub combat: bool,
    pub scouting: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sliding: bool,
    pub room: usize,
    pub lower: bool,
    pub warning: [bool; MAX_FOES],
    // Follow the active machine through a turn or dash without retriggering it.
    pub tracking: [Option<[f32; 2]>; MAX_FOES],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vent: Option<[f32; 2]>,
    pub long_tells: bool,
    pub urgent: bool,
    pub restart: bool,
    pub audition: Option<usize>,
    pub demo_music: Option<usize>,
    pub count: usize,
    #[serde(skip)]
    pub notes: [Note; MAX_NOTES],
}
impl Packet {
    fn add(&mut self, kind: Sound, tick: u8, pan: f32, level: f32, variant: usize) {
        if self.count == MAX_NOTES {
            return;
        }
        self.notes[self.count] = Note {
            kind,
            offset: tick as usize * (RATE / 120),
            pan: pan.clamp(-1., 1.),
            level,
            variant,
            emitter: None,
            seek: 0,
            demo: None,
        };
        self.count += 1;
    }
    fn preview(&mut self, slot: usize) {
        self.demo_music = None;
        if self.quiet || self.levels.master == 0 {
            return;
        }
        if slot >= settings::FIRST_RIFF {
            if self.levels.music > 0 && slot < settings::AUDITIONS.len() {
                self.count = 0;
                self.demo_music = Some(slot - settings::FIRST_RIFF);
            }
            return;
        }
        if self.levels.effects == 0 {
            return;
        }
        self.count = 0;
        match slot {
            0 => {
                self.add(Charge, 0, -0.94, 1., 0);
                self.add(Flank, 88, 0.94, 1., 0);
            }
            1 => {
                self.add(Rail, 0, 0., 0.87, 1);
                self.add(Plate, 3, 0., 0.83, 0);
            }
            2 => self.add(Kiln, 0, 0., 0.87, 1),
            3 => self.add(Mend, 0, 0., 1., 0),
            4 => self.add(LastCall, 0, 0., 1., 0),
            5 => {
                self.add(Doors, 0, 0., 1., 0);
                self.add(Traction, 54, 0.2, 0.96, 0);
            }
            6 => self.add(Relay, 0, -0.1, 1., 0),
            _ => return,
        }
        for note in &mut self.notes[..self.count] {
            note.demo = Some(slot);
        }
    }
    fn tell(&mut self, kind: Sound, tick: u8, i: usize, pan: f32, level: f32) {
        let n = self.count;
        // Preserve this machine's voice on resume and double its warning
        // duration without changing the order of its catches.
        self.add(
            kind,
            tick,
            pan,
            level,
            (i % 3) * 2 + usize::from(self.long_tells),
        );
        if self.count > n {
            self.notes[n].emitter = Some(i);
        }
    }
    pub(super) fn events(&self) -> &[Note] {
        &self.notes[..self.count]
    }
}
fn bearing(front: Vec2, offset: Vec2) -> f32 {
    -front.perp().dot(offset.normalize_or_zero()).clamp(-1., 1.)
}
fn attenuation(offset: Vec2) -> f32 {
    (1. - offset.length() / 140.).clamp(0.49, 1.)
}
#[derive(Default)]
struct Director {
    vent_onset: Option<Sound>,
    room: usize,
    age: f32,
    step: i32,
    dash: f32,
    remaining: i32,
    ready: bool,
    title: bool,
    row: usize,
    transfer: bool,
    edition: usize,
    menu: Option<(usize, usize)>,
    paused: bool,
    levels: Levels,
    muted: bool,
}
struct Scene<'a> {
    f: &'a Fight,
    opt: &'a Options,
    pos: Vec2,
    front: Vec2,
    title: bool,
    row: usize,
    menu: Option<(usize, usize)>,
    focused: bool,
    lower: bool,
}
impl Director {
    fn plan(&mut self, s: Scene<'_>) -> Packet {
        let Scene {
            f,
            opt,
            pos,
            front,
            title,
            row,
            menu,
            focused,
            lower,
        } = s;
        let levels = opt.prefs.levels;
        let pause = !title && f.paused;
        let transfer = !title && f.route.travel_to.is_some();
        let room = f.route.sheet.ordinal().or(f.route.platform).unwrap_or(0);
        let reset = self.age > f.age + 0.001 || room != self.room || self.title != title;
        let remaining = (f.deadline() - f.elapsed).max(0.).ceil() as i32;
        let ready = f.ready_to_leave() && !f.ended();
        let warning = std::array::from_fn(|i| {
            f.active(i)
                && f.started
                && !f.ended()
                && (f.timers[i] <= 0.60 || f.cable_age(i).is_some())
        });
        let clock = f.route.sheet.deadline > 0. && f.started && !f.ended();
        let mut p = Packet {
            levels,
            quiet: opt.muted || !focused || pause && menu.is_none(),
            title,
            transition: transfer,
            results: !title && f.ended() && !transfer && menu.is_none(),
            combat: !title && !pause && !transfer && f.stage() == Stage::Fighting,
            sliding: !title
                && !pause
                && !transfer
                && !f.ended()
                && (f.slide.weight > 0. || f.flight.sliding()),
            scouting: !f.started,
            room,
            lower,
            warning,
            tracking: std::array::from_fn(|i| {
                warning[i].then(|| {
                    let delta = f.centers[i].xy() - pos;
                    [bearing(front, delta), 0.68 + 0.32 * attenuation(delta)]
                })
            }),
            vent: f
                .route
                .sheet
                .vent
                .map(|v| [bearing(front, v.at - pos), v.proximity(pos)]),
            long_tells: f.route.support.longer_tells,
            urgent: clock && remaining <= 7,
            restart: reset || self.paused != pause || self.muted != opt.muted,
            ..default()
        };
        let step = ((f.step + 1.4) / std::f32::consts::PI).floor() as i32;
        if !p.quiet && !pause && !title {
            // Reserve the first slot for the grate even during crowded combat.
            if let Some((tick, kind)) = f.steam.onset
                && self.vent_onset != Some(kind)
                && let Some([pan, level]) = p.vent
                && level > 0.
                && levels.master > 0
                && levels.effects > 0
            {
                p.add(kind, tick, pan, level, 0);
            }
            if step > self.step
                && !reset
                && f.dash_age > 0.18
                && !f.ended()
                && !transfer
                && !p.sliding
            {
                let v = if lower {
                    4
                } else if room == 0 {
                    0
                } else {
                    2
                };
                let foot = step.rem_euclid(2) as usize;
                p.add(Step, 0, if foot == 0 { -0.14 } else { 0.14 }, 1., v + foot);
            }
            if self.dash > 0.00001
                && f.dash <= 0.00001
                && !reset
                && !f.ended()
                && !f
                    .cues
                    .iter()
                    .any(|e| matches!(e, Cue::Gate | Cue::Return(_)))
            {
                p.add(Ready, 0, 0.1, 1., 0);
            }
            if ready && !self.ready && !reset {
                let target = f.route.sheet.exit.unwrap_or(pos);
                p.add(Board, 0, bearing(front, target - pos) * 0.7, 1., 0);
            }
            if clock && (1..=7).contains(&remaining) && remaining < self.remaining && !reset {
                p.add(if remaining <= 3 { LastCall } else { Clock }, 0, 0., 1., 0);
            }
            if transfer && !self.transfer && !f.route.extracted {
                p.add(Doors, 0, 0., 1., 0);
            }
            if reset && self.transfer && room != self.room && room > 0 {
                p.add(Arrival, 0, 0., 1., room - 1);
            }
            if reset && self.title {
                p.add(Latch, 0, 0.1, 0.79, 0);
            }
            if self.paused || self.muted {
                for (i, &lit) in warning.iter().enumerate() {
                    if !lit || f.cues.contains(&Cue::Tell(i)) {
                        continue;
                    }
                    let delta = f.centers[i].xy() - pos;
                    let kind = if f.hunt.id[i] > 0 {
                        Windup(f.hunt.id[i])
                    } else if f.flanker(i) {
                        Flank
                    } else {
                        Charge
                    };
                    let next = p.count;
                    p.tell(
                        kind,
                        0,
                        i,
                        bearing(front, delta),
                        0.68 + 0.32 * attenuation(delta),
                    );
                    if next < p.count {
                        let time = f.cable_age(i).unwrap_or_else(|| {
                            (0.60 - f.timers[i]).clamp(0., 0.60)
                                * if p.long_tells { 2. } else { 1. }
                        });
                        p.notes[next].seek = (time * RATE as f32).round() as usize;
                    }
                }
            }
            let mut plate = false;
            let mut rings = 0u8;
            for (index, &cue) in f.cues.iter().enumerate() {
                let tick = f.cue_tick.get(index).copied().unwrap_or(0);
                let machine = |i: usize| f.centers[i].xy() - pos;
                match cue {
                    Cue::Load(kind) => {
                        let (primary, layer, gain, mix) = match kind {
                            2 => (Ratchet, Rail, 0.94, 0.64),
                            3 => (Kiln, Steam, 0.9, 0.68),
                            4 => (Charge, Riposte, 1., 0.73),
                            5 => (Skid, Switch, 1., 0.84),
                            6 => (Rail, Kiln, 0.89, 0.73),
                            _ => unreachable!(),
                        };
                        p.add(primary, tick, 0.04, gain, f.serial as usize);
                        p.add(layer, tick.saturating_add(1), -0.09, mix, f.serial as usize);
                        plate = false;
                    }
                    Cue::Swing(rise) => {
                        let side = if rise { -0.33 } else { 0.33 };
                        p.add(Skid, tick, side, 0.84, 0);
                        p.add(Flyby, tick.saturating_add(3), -side, 0.97, 0);
                    }
                    Cue::Shear => {
                        p.add(Riposte, tick, -0.08, 0.78, 0);
                        p.add(Ratchet, tick.saturating_add(3), 0.05, 0.72, 0);
                    }
                    Cue::Headshot => {
                        // Let the muzzle transient clear first. Split a
                        // penetrating multi-hit into distinct contacts.
                        p.add(Crown, tick.saturating_add(9 + rings * 8), 0., 1., 0);
                        rings = (rings + 1).min(2);
                    }
                    Cue::Encore => {
                        p.add(Ratchet, tick, 0., 0.83, 0);
                        p.add(Riposte, tick.saturating_add(3), -0.32, 0.84, 0);
                        p.add(Flyby, tick.saturating_add(7), 0.34, 0.93, 1);
                    }
                    Cue::LastStop => {
                        p.add(Latch, tick, -0.13, 0.92, 0);
                        p.add(Flyby, tick.saturating_add(3), 0.23, 1., 1);
                        p.add(Riposte, tick.saturating_add(9), 0., 0.97, 1);
                    }
                    Cue::Choir(pair) => {
                        // Two differently struck pieces of metal, separated far
                        // enough to hear the second contact over a rifle report.
                        p.add(Switch, tick, -0.22, 0.94, 0);
                        p.add(Plate, tick.saturating_add(3), -0.19, 1., 1);
                        if pair {
                            p.add(Latch, tick.saturating_add(12), 0.23, 0.87, 0);
                            p.add(Plate, tick.saturating_add(14), 0.25, 1., 2);
                        }
                    }
                    Cue::BoltOpen => {
                        p.add(Ratchet, tick, 0.16, 0.72, 0);
                        p.add(Switch, tick.saturating_add(3), 0.24, 0.34, 0);
                    }
                    Cue::BoltLock => {
                        p.add(Latch, tick, 0.1, 0.85, 0);
                        p.add(Plate, tick.saturating_add(1), 0.08, 0.27, 0);
                    }
                    Cue::Winch => {
                        p.add(Ratchet, tick, -0.16, 0.87, 0);
                        p.add(Flyby, tick, 0.15, 0.84, 0)
                    }
                    Cue::CatchLine => p.add(Latch, tick, 0.04, 0.9, 0),
                    // Handle and contact noises come from the same recordings as
                    // the action. Leave the low-frequency impact for the shot.
                    Cue::Grip => p.add(Latch, tick, 0.19, 0.48, 0),
                    Cue::Cylinder => p.add(Ratchet, tick, 0.14, 0.62, 0),
                    Cue::Eject if f.weapon_slot() == 0 => {
                        // Lift now. The cylinder can only open after the catch.
                        p.add(Switch, tick, 0.21, 0.69, 0);
                    }
                    Cue::Eject => {
                        let slide = [Ratchet, Switch, Skid, Valve, Glide, Ratchet, Switch, Valve]
                            [f.weapon_slot()];
                        p.add(Switch, tick, 0.24, 0.71, 0);
                        p.add(slide, tick.saturating_add(5), 0.09, 0.60, 0);
                    }
                    Cue::Seat => {
                        let slot = f.weapon_slot();
                        let seat =
                            [Latch, Ratchet, Select, Doors, Switch, Plate, Ratchet, Valve][slot];
                        p.add(
                            seat,
                            tick,
                            -0.08,
                            if matches!(slot, 3 | 5) { 0.42 } else { 0.83 },
                            slot,
                        );
                        if matches!(slot, 1 | 2 | 6) {
                            p.add(Latch, tick.saturating_add(4), 0.15, 0.55, 0);
                        }
                    }
                    Cue::HookReady => p.add(Latch, tick, -0.36, 0.42, 0),
                    Cue::Loaded => p.add(Latch, tick, 0.18, 0.95, 0),
                    Cue::Dry => {
                        p.add(Select, tick, 0.34, 1.36, 0);
                        p.add(Select, tick.saturating_add(8), 0.29, 0.96, 0);
                    }
                    Cue::Pickup => {
                        p.add(Plate, tick, -0.21, 0.84, 2);
                        p.add(Switch, tick.saturating_add(4), 0.06, 1., 0);
                        p.add(Ratchet, tick.saturating_add(12), 0.35, 1.04, 0);
                    }
                    Cue::Dodge => {
                        p.add(Latch, tick, -0.49, 1.12, 0);
                        p.add(Ratchet, tick.saturating_add(5), 0.44, 1.14, 0);
                        p.add(Ready, tick.saturating_add(11), 0.07, 0.98, 0);
                    }
                    Cue::Blast => {
                        p.add(Collapse, tick, 0., 0.87, 0);
                        p.add(Shatter, tick, 0., 0.93, 0)
                    }
                    Cue::Shot | Cue::Burst => {
                        let kind = if cue == Cue::Burst { Kiln } else { Rail };
                        p.add(kind, tick, 0.04, 1., f.serial as usize);
                        plate = false;
                        if !f.cues[index + 1..]
                            .iter()
                            .take_while(|x| !matches!(x, Cue::Shot | Cue::Burst | Cue::ReturnHit))
                            .any(|x| *x == Cue::Hit)
                        {
                            p.add(
                                Wall,
                                tick + 2,
                                bearing(front, f.aim_end.xy() - pos),
                                attenuation(f.aim_end.xy() - pos),
                                0,
                            )
                        }
                    }
                    Cue::Brace => p.add(Ratchet, tick, -0.22, 1., 0),
                    Cue::Return(take) => p.add(
                        Rebound,
                        tick,
                        -0.08,
                        if take.is_multiple_of(2) { 0.91 } else { 1. },
                        take,
                    ),
                    Cue::ReturnHit => {
                        // This replaces the ordinary plate tap. A bolt may have
                        // hit a different guard or travelled past the player.
                        let i = usize::from(f.emitter.get(index).copied().unwrap_or(0))
                            .min(MAX_FOES - 1);
                        p.add(Riposte, tick, bearing(front, machine(i)), 1., 0);
                        plate = true;
                    }
                    Cue::Hit if !plate => {
                        p.add(Plate, tick, 0., 1., f.serial as usize);
                        plate = true;
                    }
                    Cue::Hit => {}
                    Cue::Break => {
                        let i = usize::from(f.emitter.get(index).copied().unwrap_or(0))
                            .min(MAX_FOES - 1);
                        p.add(
                            if f.flanker(i) { Collapse } else { Shatter },
                            tick,
                            bearing(front, machine(i)),
                            1.,
                            0,
                        );
                    }
                    Cue::Pass(value) => p.add(Flyby, tick, f32::from(value) / 100., 1., 0),
                    Cue::Dash => p.add(Rush, tick, bearing(front, f.dash_dir) * 0.51, 1., 0),
                    Cue::Leap => p.add(Step, tick, -0.09, 0.87, 1),
                    Cue::AirStep => {
                        p.add(Step, tick, 0.08, 0.76, 0);
                        p.add(Steam, tick.saturating_add(1), -0.08, 0.48, 0);
                    }
                    Cue::Land => p.add(Step, tick, 0.07, 1.35, 2),
                    Cue::Glide if p.sliding && levels.effects > 0 && levels.master > 0 => {
                        p.add(Glide, tick, bearing(front, f.dash_dir) * 0.3, 1., 0)
                    }
                    Cue::Glide => {}
                    Cue::Tell(i) if warning[i] => {
                        let delta = machine(i);
                        p.tell(
                            if f.hunt.id[i] > 0 {
                                Windup(f.hunt.id[i])
                            } else if f.flanker(i) {
                                Flank
                            } else {
                                Charge
                            },
                            tick,
                            i,
                            bearing(front, delta),
                            0.68 + 0.32 * attenuation(delta),
                        );
                    }
                    Cue::Tell(_) => {}
                    Cue::Launch => {
                        let i = usize::from(f.emitter.get(index).copied().unwrap_or(0))
                            .min(MAX_FOES - 1);
                        if f.flanker(i) && f.hunt.id[i] == 0 {
                            p.add(
                                Skid,
                                tick + 4,
                                bearing(front, machine(i)),
                                attenuation(machine(i)),
                                i,
                            );
                        }
                        p.add(
                            if f.hunt.id[i] > 0 {
                                Strike(f.hunt.id[i])
                            } else {
                                Bolt
                            },
                            tick,
                            bearing(front, machine(i)),
                            attenuation(machine(i)),
                            i,
                        );
                    }
                    Cue::Pain => p.add(Pain, tick, bearing(front, f.hit_dir) * 0.6, 1., 0),
                    Cue::Clear | Cue::Loss => {
                        p.add(
                            if cue == Cue::Clear { Clear } else { Loss },
                            tick,
                            0.,
                            1.,
                            0,
                        );
                        if (f.route.extracted || f.route.timeout)
                            && let Some(at) = f.route.sheet.exit
                        {
                            p.add(
                                Doors,
                                tick + 6,
                                bearing(front, at - pos) * 0.8,
                                attenuation(at - pos),
                                0,
                            );
                            // Actual departure starts after the door lock. Carry
                            // the drive through the short room change if needed.
                            p.add(
                                Traction,
                                tick + 60,
                                bearing(front, at - pos) * 0.45,
                                attenuation(at - pos),
                                0,
                            );
                        }
                    }
                    Cue::Repair => p.add(Mend, tick, -0.19, 1., 0),
                    Cue::Gate => p.add(Relay, tick, 0., 1., 0),
                    Cue::Swap => p.add(Switch, tick, 0.27, 1., 0),
                }
            }
        }
        let ui_change = menu != self.menu
            || title && row != self.row
            || opt.edition != self.edition
            || levels != self.levels;
        if !p.quiet && (ui_change || self.muted && !opt.muted) {
            p.add(Select, 0, 0., 1., 0);
        }
        *self = Self {
            vent_onset: f.steam.onset.map(|(_, kind)| kind),
            room,
            age: f.age,
            step,
            dash: f.dash,
            remaining,
            ready,
            title,
            row,
            transfer,
            edition: opt.edition,
            menu,
            paused: pause,
            levels,
            muted: opt.muted,
        };
        p
    }
}

// The callback has a fixed voice budget. A reloading tool or a footfall
// never evicts an active tell. Only one tell per emitter can be audible.
#[derive(Clone, Copy)]
struct Voice {
    event: Note,
    samples: &'static [u8],
    pos: usize,
    gains: [f32; 2],
    target: [f32; 2],
    release: f32,
    ending: bool,
    attack: f32,
}
impl Voice {
    fn stereo(kind: Sound, pan: f32, level: f32) -> [f32; 2] {
        let gain = kind.gain() * level;
        let x = pan.clamp(-1., 1.) * 0.84;
        [gain * (1. - x).sqrt(), gain * (1. + x).sqrt()]
    }
    fn start(event: Note) -> Self {
        let gains = Self::stereo(event.kind, event.pan, event.level);
        Self {
            event,
            samples: event.kind.samples(event.variant),
            pos: event.seek,
            attack: if event.seek > 0 { 0. } else { 1. },
            gains,
            target: gains,
            release: 1.,
            ending: false,
        }
    }
    fn next(&mut self) -> Option<[f32; 2]> {
        if self.event.offset != 0 {
            if self.ending {
                return None;
            }
            self.event.offset -= 1;
            return Some([0.; 2]);
        }
        if self.ending {
            self.release -= 1. / 192.;
        }
        if self.release <= 0. || self.pos >= self.samples.len() / 2 {
            return None;
        }
        // A 4 ms time constant suppresses hard steps when the camera turns.
        if !self.ending
            && (self.event.emitter.is_some() || matches!(self.event.kind, Valve | Steam))
        {
            for c in 0..2 {
                self.gains[c] += (self.target[c] - self.gains[c]) / 192.;
            }
        }
        self.attack = (self.attack + 1. / 192.).min(1.);
        let x = read(self.samples, self.pos) * self.release * self.attack;
        self.pos += 1;
        Some([self.gains[0] * x, self.gains[1] * x])
    }
}
#[inline]
fn read(buf: &[u8], i: usize) -> f32 {
    f32::from(i16::from_le_bytes([buf[2 * i], buf[2 * i + 1]])) / 32768.
}
fn ease_to(x: &mut f32, target: f32, rate: f32) {
    let delta = target - *x;
    if delta.abs() < 0.000001 || *x + delta * rate == *x {
        *x = target;
    } else {
        *x += delta * rate;
    }
}
fn protect(x: f32) -> f32 {
    let excess = (x.abs() - 0.56).max(0.);
    x.signum() * (x.abs().min(0.56) + excess / (1. + excess / 0.191))
}
const PREVIEW_LEN: usize = BAR * 4;
const PREVIEW_EDGE: usize = RATE / 200;
struct RiffPreview {
    room: usize,
    age: usize,
    remaining: usize,
}
impl RiffPreview {
    fn new(room: usize) -> Self {
        Self {
            room,
            age: 0,
            remaining: PREVIEW_LEN,
        }
    }
}
#[derive(Default)]
pub(super) struct Mixer {
    voices: [Option<Voice>; VOICES],
    music_position: usize,
    release_position: usize,
    music_live: bool,
    preview: Option<RiffPreview>,
    next_preview: Option<usize>,
    intro_position: usize,
    air_position: usize,
    rooms: [f32; 3],
    volumes: [f32; 4],
    goals: [f32; 4],
    mono: f32,
    stereo_mix: f32,
    active: bool,
    danger: f32,
    urgent: bool,
    room: usize,
    lower: bool,
    underpass: f32,
    filtered: [f32; 2],
    duck: f32,
    duck_target: f32,
    duck_frames: usize,
    catch_frames: usize,
    tail_frames: usize,
    echo: Vec<[f32; 2]>,
    head: usize,
}
impl Mixer {
    pub(super) fn new() -> Self {
        Self {
            echo: vec![[0.; 2]; 8192],
            duck: 1.,
            duck_target: 1.,
            ..default()
        }
    }
    fn schedule(&mut self, note: Note) {
        let place = self.voices.iter().position(|v| v.is_none()).or_else(|| {
            self.voices
                .iter()
                .enumerate()
                .filter_map(|(i, o)| o.as_ref().map(|v| (i, v)))
                .filter(|(_, v)| v.event.kind.priority() <= note.kind.priority())
                .min_by_key(|(_, v)| (v.event.kind.priority(), std::cmp::Reverse(v.pos)))
                .map(|(i, _)| i)
        });
        if let Some(i) = place {
            self.voices[i] = Some(Voice::start(note));
        }
    }
    pub(super) fn update(&mut self, p: &Packet) {
        let arriving = self.room != p.room && !p.title;
        // Enter on a downbeat regardless of how long the player scouted.
        // Pausing, toggling mute and turning the camera never restart a riff.
        if p.scouting || arriving || p.title || p.results || p.transition {
            self.music_live = false;
        }
        if p.combat && !self.music_live {
            self.music_position = p.room * RIFF;
            self.music_live = true;
        }
        self.active = p.combat;
        self.room = p.room;
        self.lower = p.lower;
        self.urgent = p.urgent;
        let scale = |v: u8| v as f32 / 100.;
        let l = p.levels;
        self.goals = [
            if p.quiet { 0. } else { scale(l.master) },
            scale(l.effects),
            scale(l.music)
                * if p.results {
                    0.
                } else if p.transition {
                    0.36
                } else if p.title {
                    0.88
                } else {
                    1.
                },
            if p.results { 0. } else { scale(l.ambience) },
        ];
        self.stereo_mix = f32::from(l.mono);
        // Keep preview playback independent of the paused game transport.
        // Fade out even if the player changes tracks on the first beat.
        let requested = p
            .audition
            .filter(|_| !p.quiet && l.master > 0 && l.music > 0);
        if self
            .next_preview
            .is_some_and(|id| requested != Some(settings::FIRST_RIFF + id))
        {
            self.next_preview = None;
        }
        if let Some(active) = &mut self.preview
            && (requested != Some(settings::FIRST_RIFF + active.room) || p.demo_music.is_some())
        {
            active.remaining = active.remaining.min(PREVIEW_EDGE);
        }
        if let Some(room) = p.demo_music
            && room < 3
            && requested == Some(settings::FIRST_RIFF + room)
        {
            self.next_preview = Some(room);
        }
        let retrigger = p.events().iter().any(|e| e.demo.is_some());
        for v in self.voices.iter_mut().flatten() {
            let vent_voice = matches!(v.event.kind, Valve | Steam);
            if p.quiet
                || vent_voice && (p.vent.is_none() || l.effects == 0 || l.master == 0)
                || v.event.kind == Glide && (!p.sliding || l.effects == 0 || l.master == 0)
                || v.event.demo.is_some() && (retrigger || p.audition != v.event.demo)
                || p.restart && !(arriving && matches!(v.event.kind, Doors | Traction))
                || v.event.emitter.is_some_and(|i| !p.warning[i])
            {
                v.ending = true;
            } else if let Some([pan, level]) = if vent_voice {
                p.vent
            } else {
                v.event.emitter.and_then(|i| p.tracking[i])
            } {
                v.target = Voice::stereo(v.event.kind, pan, level);
            }
        }
        if p.quiet || p.restart {
            self.duck_frames = 0;
            self.tail_frames = 0;
        }
        if p.quiet || p.restart || l.effects == 0 || l.master == 0 {
            self.catch_frames = 0;
        }
        if !p.quiet {
            for &note in p.events() {
                self.schedule(note);
            }
        }
        self.duck_target = if p.audition.is_some() {
            0.32
        } else if p.combat && p.warning.contains(&true) {
            // Reserve more space during a pile-up, leave the backbeat audible
            // under a lone guard. Full polyphony must never bury a warning.
            if p.count >= VOICES
                || self.voices.iter().flatten().count() >= VOICES
                || p.warning.iter().filter(|x| **x).count() > 1
            {
                0.44
            } else {
                0.655
            }
        } else if p.urgent {
            0.737
        } else {
            1.
        };
        if p.events()
            .iter()
            .any(|e| matches!(e.kind, Mend | Pain | Loss | Board | Clear | Relay | Riposte))
        {
            self.duck_frames = RATE / 6;
        }
    }
    pub(super) fn sample(&mut self) -> [f32; 2] {
        let mut fx = [0.; 2];
        for v in &mut self.voices {
            if let Some(a) = v {
                if let Some(x) = a.next() {
                    // Start on the sample at contact, not on the packet boundary.
                    // Keep the score playing in time. Warnings are on the FX bus.
                    if a.event.kind == Rebound
                        && a.pos == 1
                        && !a.ending
                        && self.goals[0] > 0.
                        && self.goals[1] > 0.
                    {
                        self.catch_frames = RATE * 9 / 100;
                    }
                    fx[0] += x[0];
                    fx[1] += x[1];
                } else {
                    *v = None;
                }
            }
        }
        for (fader, goal) in self.volumes.iter_mut().zip(self.goals) {
            ease_to(fader, goal, 0.004);
        }
        let [master, effects, music, air] = self.volumes;
        if self.preview.is_none() {
            self.preview = self.next_preview.take().map(RiffPreview::new);
        }
        let mut sample = [0.; 2];
        let mut fade = 0.;
        if let Some(preview) = &mut self.preview {
            let frame = preview.room * RIFF + preview.age;
            fade = (preview.age as f32 / PREVIEW_EDGE as f32)
                .min(preview.remaining as f32 / PREVIEW_EDGE as f32)
                .min(1.);
            sample = [
                read(pcm!("pressure"), frame * 2),
                read(pcm!("pressure"), frame * 2 + 1),
            ];
            preview.age += 1;
            preview.remaining -= 1;
            if preview.remaining == 0 {
                self.preview = None;
            }
        }
        ease_to(&mut self.mono, self.stereo_mix, 0.004);
        for (i, g) in self.rooms.iter_mut().enumerate() {
            ease_to(g, f32::from(i == self.room), 0.00026);
        }
        let duck = if self.duck_frames > 0 {
            self.duck_frames -= 1;
            self.duck_target.min(0.675)
        } else {
            self.duck_target
        };
        let (duck, rate) = if self.catch_frames > 0 {
            self.catch_frames -= 1;
            (duck.min(0.245), 0.012)
        } else {
            (duck, if duck < self.duck { 0.0032 } else { 0.00032 })
        };
        ease_to(&mut self.duck, duck, rate);
        ease_to(
            &mut self.danger,
            f32::from(self.active),
            if self.active { 0.003 } else { 0.00027 },
        );
        let position = if self.active {
            self.music_position
        } else {
            self.release_position
        } * 2;
        let intro = self.intro_position * 2;
        let ambience = self.air_position * 2;
        // Hold the transport through pause. Keep it running when only the
        // volume changes so re-enabling sound stays locked to the fight.
        if self.active {
            self.music_position = (self.music_position + 1) % SCORE;
            self.release_position = self.music_position;
        } else {
            self.release_position = (self.release_position + 1) % SCORE;
        }
        self.intro_position = (self.intro_position + 1) % INTRO;
        self.air_position = (self.air_position + 1) % ROOM;
        // Two short, asymmetrical reflections give the loft, tiled passage
        // and open platform different dimensions without smearing the attack.
        // Crossfade only the room and score under the tracks. Warnings,
        // gunfire and relay confirmation keep their full bandwidth.
        ease_to(&mut self.underpass, f32::from(self.lower), 0.00065);
        let (a, b, wet) = if self.lower {
            (929, 2123, 0.185)
        } else {
            [(1613, 2579, 0.125), (2243, 3929, 0.16), (3481, 5219, 0.077)][self.room]
        };
        let tap = |delay| {
            if self.tail_frames >= delay {
                self.echo[(self.head + 8192 - delay) % 8192]
            } else {
                [0.; 2]
            }
        };
        let old = tap(a);
        let far = tap(b);
        self.tail_frames = (self.tail_frames + 1).min(8192);
        self.echo[self.head] = [fx[0] + old[1] * 0.135, fx[1] + old[0] * 0.135];
        self.head = (self.head + 1) % 8192;
        let mut y = [0.; 2];
        for c in 0..2 {
            let impact = fx[c] + wet * (old[1 - c] + far[c] * 0.59);
            let hum = read(pcm!("boiler"), ambience + c) * self.rooms[0]
                + read(pcm!("gallery"), ambience + c) * self.rooms[1]
                + read(pcm!("platform"), ambience + c) * self.rooms[2];
            let calm = read(pcm!("pulse"), intro + c) * 0.335;
            let combat =
                read(pcm!("pressure"), position + c) * if self.urgent { 0.965 } else { 0.921 };
            let score = calm + (combat - calm) * self.danger;
            let background = hum * air * 0.197 + score * music * self.duck;
            let bed = background * (1. - fade) + fade * sample[c] * music * 0.921;
            self.filtered[c] += (bed - self.filtered[c]) * 0.089;
            let filtered = bed + self.underpass * 0.88 * (self.filtered[c] * 0.89 - bed);
            y[c] = master * (impact * effects + filtered);
        }
        let mid = (y[0] + y[1]) * 0.5;
        y.map(|v| protect(v + (mid - v) * self.mono))
    }
}

// Keep at most eight frame packets. On overload drop stale frames instead
// of replaying them late. A missing or unplugged sink never stalls gameplay.
#[derive(Default)]
struct Pipe {
    queue: Mutex<VecDeque<Packet>>,
    heartbeat: AtomicU64,
}
#[derive(Asset, TypePath, Clone)]
pub(super) struct Station(Arc<Pipe>);
pub(super) struct Feed {
    pipe: Arc<Pipe>,
    engine: Mixer,
    count: usize,
    right: f32,
}
impl Decodable for Station {
    type Decoder = Feed;
    fn decoder(&self) -> Feed {
        Feed {
            pipe: self.0.clone(),
            engine: Mixer::new(),
            count: 0,
            right: 0.,
        }
    }
}
impl Source for Feed {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE as u32).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
impl Iterator for Feed {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let i = self.count;
        self.count = i.wrapping_add(1);
        if i % 2 == 1 {
            return Some(self.right);
        }
        if i.is_multiple_of(64) {
            if let Ok(mut q) = self.pipe.queue.try_lock() {
                for packet in q.drain(..) {
                    self.engine.update(&packet);
                }
            }
            self.pipe.heartbeat.fetch_add(1, Ordering::Relaxed);
        }
        let [left, right] = self.engine.sample();
        self.right = right;
        Some(left)
    }
}
#[derive(Resource)]
pub(super) struct Bus {
    pipe: Arc<Pipe>,
    director: Director,
    pub last: Packet,
    seen: u64,
    changed: Instant,
}
impl Bus {
    fn new() -> Self {
        Self {
            pipe: Arc::new(Pipe {
                queue: Mutex::new(VecDeque::with_capacity(MAX_QUEUE)),
                ..default()
            }),
            director: default(),
            last: default(),
            seen: 0,
            changed: Instant::now(),
        }
    }
    pub(super) fn source(&self) -> Station {
        Station(self.pipe.clone())
    }
    pub(super) fn silent(&self) -> bool {
        self.changed.elapsed() > Duration::from_millis(1400)
    }
    fn publish(&mut self, frame: Packet) {
        self.last = frame;
        let current = self.pipe.heartbeat.load(Ordering::Relaxed);
        if current != self.seen {
            self.seen = current;
            self.changed = Instant::now();
        }
        if let Ok(mut q) = self.pipe.queue.lock() {
            if self.silent() {
                q.clear();
                // If the device unexpectedly returns, do not replay shots from a stale frame.
                q.push_back(Packet {
                    count: 0,
                    restart: true,
                    ..self.last
                });
                return;
            }
            if q.len() == MAX_QUEUE {
                q.pop_front();
            }
            q.push_back(self.last);
        }
    }
}
pub(super) fn register(app: &mut App) {
    app.add_audio_source::<Station>();
}
pub(super) fn setup(mut cmds: Commands, mut streams: ResMut<Assets<Station>>) {
    let bus = Bus::new();
    let track = streams.add(bus.source());
    cmds.spawn(AudioPlayer(track));
    cmds.insert_resource(bus);
}
#[allow(clippy::too_many_arguments)]
pub(super) fn mix(
    mut bus: ResMut<Bus>,
    f: Res<Fight>,
    opt: Res<Options>,
    book: Res<profile::Book>,
    player: Single<&Transform, With<Player>>,
    map: Res<Map>,
    window: Single<&Window, With<PrimaryWindow>>,
) {
    let pos = player.translation.xy();
    let scene = Scene {
        f: &f,
        opt: &opt,
        pos,
        front: (player.rotation * Vec3::X).xy(),
        title: book.title,
        row: book.row,
        menu: book.desk.selection(),
        focused: window.focused,
        lower: trace::ground(&map, pos) < -0.1,
    };
    let mut packet = bus.director.plan(scene);
    let desk = &book.desk;
    if desk.selection() == Some((settings::Page::Audio as usize, settings::TEST_ROW)) {
        packet.audition = Some(desk.audition);
        if desk.preview {
            packet.preview(desk.audition);
        }
    }
    bus.publish(packet);
}
#[cfg(test)]
#[path = "sound_tests.rs"]
mod tests;
