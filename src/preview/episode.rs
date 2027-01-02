//! Versioned encounter data is a companion to a plain Jade map. The original
//! map format remains unchanged. A missing companion never affects Free Walk.
use super::*;
use crate::{
    course,
    map::{find_player_sector, inside_loop, save},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

type Inks = [u32; 8];
// Only omission selects the game's stock. Explicit null and partial palettes fail.
fn read_pigments<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Inks>, D::Error> {
    let palette = Inks::deserialize(d)?;
    validate_pigments(&palette).map_err(serde::de::Error::custom)?;
    Ok(Some(palette))
}

fn luma(rgb: u32) -> u32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    2126 * u32::from(r) + 7152 * u32::from(g) + 722 * u32::from(b)
}

fn validate_pigments(palette: &Inks) -> Result<(), String> {
    for (i, &rgb) in palette.iter().enumerate() {
        if rgb > 0xffffff {
            return Err(format!("Swatch {} needs six hex digits.", i + 1));
        }
        if let Some(j) = palette[..i].iter().position(|&other| other == rgb) {
            return Err(format!("Swatches {} and {} must differ.", j + 1, i + 1));
        }
        if i != 0 && i != 5 && luma(palette[i - 1]) >= luma(rgb) {
            return Err(format!("Swatch {} must be lighter than {}.", i + 1, i));
        }
    }
    Ok(())
}

pub(super) const CHAPTERS: [&str; 3] = ["nightfall", "nf_gallery", "nf_platform"];
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Sentry,
    Flanker,
}

impl Kind {
    pub(super) fn center_height(self) -> f32 {
        match self {
            Self::Sentry => 1.80,
            Self::Flanker => 1.30,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Actor {
    pub id: String,
    pub at: Vec2,
    pub health: u8,
    pub kind: Kind,
    pub lane: f32,
    pub wake: Option<usize>,
    pub first: f32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Gate {
    pub x: f32,
    pub from_y: f32,
    pub to_y: f32,
}
impl Gate {
    pub(super) fn center(self) -> Vec2 {
        Vec2::new(self.x, (self.from_y + self.to_y) * 0.5)
    }
    pub(super) fn crossed(self, a: Vec2, b: Vec2) -> bool {
        a.x <= self.x
            && b.x > self.x
            && course::crossing(
                a.as_dvec2(),
                b.as_dvec2(),
                Vec2::new(self.x, self.from_y).as_dvec2(),
                Vec2::new(self.x, self.to_y).as_dvec2(),
            )
            .is_some()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sheet {
    pub version: u8,
    pub map: String,
    pub title: String,
    pub spawn: Vec2,
    pub actors: [Actor; 3],
    pub gates: Vec<Gate>,
    pub exit: Option<Vec2>,
    pub deadline: f32,
    #[serde(
        default,
        deserialize_with = "vent::read_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub vent: Option<vent::Vent>,
    #[serde(
        default,
        deserialize_with = "read_pigments",
        skip_serializing_if = "Option::is_none"
    )]
    pub pigments: Option<Inks>,
    // A v4 sheet can mix any three machines. The legacy anchors still own
    // position, health, wake gate and first shot when a map is retried.
    #[serde(
        default,
        deserialize_with = "read_lineup",
        skip_serializing_if = "Option::is_none"
    )]
    pub lineup: Option<[u8; 3]>,
}
fn read_lineup<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<[u8; 3]>, D::Error> {
    let ids = <[u8; 3]>::deserialize(d)?;
    if !ids.iter().all(|id| (1..=hunt::COUNT).contains(id)) {
        return Err(serde::de::Error::custom(
            "Machine numbers must be 1 through 16",
        ));
    }
    Ok(Some(ids))
}
impl Default for Sheet {
    fn default() -> Self {
        serde_json::from_str(include_str!("../../assets/encounters/nightfall.json"))
            .expect("built-in Boiler Floor")
    }
}
impl Sheet {
    pub(super) fn ordinal(&self) -> Option<usize> {
        CHAPTERS.iter().position(|&s| s == self.map)
    }
    pub(super) fn next(&self) -> Option<&'static str> {
        self.ordinal().and_then(|i| CHAPTERS.get(i + 1).copied())
    }
    pub(super) fn load(name: &str, map: &Map) -> Result<Self, String> {
        if !save::valid_name(name) {
            return Err("Bad encounter name".into());
        }
        let path = format!("assets/encounters/{name}.json");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{path} {e}"))?;
        let sheet: Self = serde_json::from_str(&text).map_err(|e| format!("{path} {e}"))?;
        sheet
            .validate(name, map)
            .map_err(|why| format!("{path} / {why}"))?;
        Ok(sheet)
    }
    pub(super) fn validate(&self, name: &str, map: &Map) -> Result<(), String> {
        if let Some(chips) = self.pigments {
            validate_pigments(&chips)?;
        }
        let rev = if let Some(ids) = self.lineup {
            if !ids.iter().all(|id| (1..=hunt::COUNT).contains(id)) {
                return Err("Invalid machine number in lineup".into());
            }
            4
        } else if self.pigments.is_some() {
            3
        } else if self.vent.is_some() {
            2
        } else {
            1
        };
        if self.version != rev || name != self.map || !save::valid_name(name) {
            return Err("Map name or encounter version does not match".into());
        }
        if self.title.is_empty()
            || self.title.len() > 8
            || !self
                .title
                .bytes()
                .all(|v| v.is_ascii_uppercase() || v == b' ')
        {
            return Err("Use 1 to 8 upper-case letters for the HUD title".into());
        }
        if self.gates.len() > 2 || !(self.deadline == 0. || (5.0..=300.).contains(&self.deadline)) {
            return Err("At most two gates and a timer of 5 to 300 seconds or zero".into());
        }
        let free = |p: Vec2, r: f32| -> bool {
            if !p.is_finite() {
                return false;
            }
            let Some(i) = find_player_sector(p, map) else {
                return false;
            };
            let s = &map.sectors[i];
            let away = |edge: &crate::map::LineDef| {
                let a = *edge.start(&map.vertices);
                let d = *edge.end(&map.vertices) - a;
                let q = a + d * sat(d.dot(p - a) / d.length_squared().max(1e-8));
                p.distance(q) > r
            };
            !s.obstacles.iter().any(|o| {
                o.bottom < s.floor_height + 2.
                    && o.top > s.floor_height
                    && (inside_loop(p, &o.edges, &map.vertices) || o.edges.iter().any(|e| !away(e)))
            }) && s
                .walls
                .iter()
                .all(|e| collision::passage(map, s, e).is_some() || away(e))
        };
        if !free(self.spawn, 0.68) {
            return Err("Blocked player spawn".into());
        }
        let mut ids = BTreeSet::new();
        for (i, b) in self.actors.iter().enumerate() {
            if !save::valid_name(&b.id) || !ids.insert(&b.id) {
                return Err("Missing or duplicate actor ID".into());
            }
            if !(1..=3).contains(&b.health)
                || !(0.9..=20.).contains(&b.first)
                || b.wake.is_some_and(|k| k >= self.gates.len())
            {
                return Err(format!(
                    "{} has invalid health, wake gate or attack delay",
                    b.id
                ));
            }
            if b.kind == Kind::Flanker && !(2.0..=10.).contains(&b.lane)
                || b.kind == Kind::Sentry && b.lane != 0.
            {
                return Err(format!("{} needs a valid lateral lane", b.id));
            }
            for s in -40..=40 {
                let p = b.at + Vec2::Y * b.lane * (s as f32 / 40.);
                if !free(p, 1.52)
                    || p.distance(self.spawn) < 4.
                    || self.actors[..i].iter().any(|other| {
                        let y = p.y.clamp(other.at.y - other.lane, other.at.y + other.lane);
                        p.distance(Vec2::new(other.at.x, y)) < 3.2
                    })
                {
                    return Err(format!(
                        "{} crosses blocked floor, a machine or the start",
                        b.id
                    ));
                }
            }
        }
        if self.actors.iter().all(|a| a.wake.is_some()) {
            return Err("Encounter has no live actor".into());
        }
        for (i, &gate) in self.gates.iter().enumerate() {
            if !(4.0..=24.).contains(&(gate.to_y - gate.from_y))
                || gate.x <= self.spawn.x
                || (i > 0 && gate.x <= self.gates[i - 1].x + 3.)
                || self.actors.iter().filter(|a| a.wake == Some(i)).count() > 1
            {
                return Err("Gate needs a unique forward span and at most one wake target".into());
            }
            let p = gate.center();
            let a = p - Vec2::X;
            let b = p + Vec2::X;
            if !free(a, 0.68) || !free(b, 0.68) || collision::walk(map, a, b - a).distance(b) > 0.01
            {
                return Err("Gate crosses a solid".into());
            }
        }
        if let Some(exit) = self.exit {
            if !free(exit, 1.)
                || exit.distance(self.spawn) < 6.
                || self.gates.last().is_some_and(|g| exit.x < g.x + 3.)
            {
                return Err("Exit is blocked or precedes the final gate".into());
            }
            // Only visit real traversable portal links, not arbitrary sector numbers.
            let mut visited = vec![false; map.sectors.len()];
            let mut todo = vec![find_player_sector(self.spawn, map).unwrap()];
            while let Some(i) = todo.pop() {
                if visited[i] {
                    continue;
                }
                visited[i] = true;
                for w in &map.sectors[i].walls {
                    if let Some(j) = collision::passage(map, &map.sectors[i], w)
                        && !visited[j]
                    {
                        todo.push(j);
                    }
                }
            }
            if !visited[find_player_sector(exit, map).unwrap()] {
                return Err("Exit has no connected route".into());
            }
        }
        if let Some(plate) = self.vent {
            plate.validate(self, map)?;
        }
        Ok(())
    }
}
pub(super) const BOARD_RADIUS: f32 = 3.8;
#[derive(Clone)]
pub(super) struct Route {
    pub sheet: Sheet,
    pub opened: [bool; 2],
    pub pulse: [f32; 2],
    pub extracted: bool,
    pub timeout: bool,
    pub exit_age: f32,
    pub transfer: f32,
    pub travel_to: Option<usize>,
    pub error: bool,
    pub prior: f32,
    pub support: settings::Support,
    pub prior_help: bool,
    pub platform: Option<usize>,
    pub boarding_height: f32,
    pub run: Option<highline::Run>,
}
impl Default for Route {
    fn default() -> Self {
        Self {
            sheet: default(),
            opened: [false; 2],
            pulse: [10.; 2],
            extracted: false,
            timeout: false,
            exit_age: 0.,
            transfer: 0.,
            travel_to: None,
            error: false,
            prior: 0.,
            support: default(),
            prior_help: false,
            platform: None,
            boarding_height: 0.,
            run: None,
        }
    }
}
impl Fight {
    pub(super) fn load_sheet(sheet: Sheet, map: &Map, prior: f32) -> Self {
        let mut f = Fight::default();
        for (i, b) in sheet.actors.iter().enumerate() {
            f.lane_start[i] = b.at.y;
            f.hp[i] = b.health;
            f.timers[i] = b.first;
            f.facing[i] = (sheet.spawn - b.at).to_angle();
            f.centers[i] =
                b.at.extend(trace::ground(map, b.at) + b.kind.center_height());
        }
        if let Some(plate) = sheet.vent {
            f.steam.floor = trace::ground(map, plate.at);
        }
        // Only the three exact high-line plans have landable freight.
        // An edited yard keeps the normal workshop collision rules.
        f.route.platform = station::dressing(map).and_then(|i| i.checked_sub(4));
        f.route.boarding_height = sheet.exit.map_or(0., |p| trace::ground(map, p));
        f.supply.set_crates(map, &sheet.map);
        f.route.sheet = sheet;
        f.route.prior = prior;
        if let Some(ids) = f.route.sheet.lineup {
            f.set_hunt(map, ids[0] + 1);
        }
        f
    }
    pub(super) fn assisted(&self) -> bool {
        self.route.support.affects(self.route.sheet.deadline > 0.)
    }
    pub(super) fn deadline(&self) -> f32 {
        let d = self.route.sheet.deadline;
        if d > 0. && self.route.support.extra_time {
            d + 20.
        } else {
            d
        }
    }
    pub(super) fn sleeping(&self, i: usize) -> bool {
        if self.drill {
            return self.hp[..i].iter().any(|&hp| hp != 0);
        }
        self.route
            .sheet
            .actors
            .get(i)
            .and_then(|a| a.wake)
            .is_some_and(|k| !self.route.opened[k])
    }
    pub(super) fn active(&self, i: usize) -> bool {
        self.hp[i] > 0 && !self.sleeping(i)
    }
    pub(super) fn flanker(&self, i: usize) -> bool {
        self.route
            .sheet
            .actors
            .get(i)
            .is_some_and(|a| a.kind == Kind::Flanker)
    }
    pub(super) fn crew_size(&self) -> usize {
        LEADS
            + self.hunt.id[LEADS..]
                .iter()
                .take_while(|&&id| id != 0)
                .count()
    }
    pub(super) fn left(&self) -> usize {
        (0..MAX_FOES).filter(|&i| self.active(i)).count()
    }
    pub(super) fn ready_to_leave(&self) -> bool {
        self.left() == 0 && self.route.sheet.exit.is_some()
    }
    pub(super) fn crossing(&mut self, a: Vec2, b: Vec2) {
        for (i, &gate) in self.route.sheet.gates.iter().enumerate() {
            if self.route.opened[i] || !gate.crossed(a, b) {
                continue;
            }
            self.route.opened[i] = true;
            self.route.pulse[i] = 0.;
            self.started = true;
            self.dash = 0.;
            self.cues.push(Cue::Gate);
            for (j, actor) in self.route.sheet.actors.iter().enumerate() {
                if actor.wake == Some(i) {
                    self.timers[j] = actor.first;
                }
            }
        }
    }
    pub(super) fn update_route(&mut self, p: Vec2) {
        for t in &mut self.route.pulse {
            *t += DT;
        }
        if self.started && self.route.sheet.deadline > 0. && self.elapsed >= self.deadline() {
            self.route.timeout = true;
            self.clear_projectiles();
            self.cues.push(Cue::Loss);
            return;
        }
        if self.ready_to_leave() {
            self.route.exit_age += DT;
            if self
                .route
                .sheet
                .exit
                .is_some_and(|q| q.distance(p) < BOARD_RADIUS)
            {
                self.route.extracted = true;
                self.clear_projectiles();
                self.cues.push(Cue::Clear);
            }
        } else {
            self.route.exit_age = 0.;
        }
    }
    pub(super) fn arm_lane(&mut self, i: usize) {
        self.lane_time[i] = 0.;
        self.lane_start[i] = self.centers[i].y;
        self.lane_side[i] *= -1.;
    }
}

pub(super) fn level(name: &str, prior: f32) -> Result<(Map, Fight), String> {
    let map = save::geometry(save::read_map(name)?);
    let sheet = Sheet::load(name, &map)?;
    let fight = Fight::load_sheet(sheet, &map, prior);
    Ok((map, fight))
}
pub(super) fn express_level(station: usize, prior: f32) -> Result<(Map, Fight), String> {
    let (map, mut run) = level(highline::NAMES[station], prior)?;
    if !run.board_line(&map, None) {
        return Err(
            "The High Line needs its original map and encounter. Open custom work in Practice."
                .into(),
        );
    }
    run.ready_blade();
    Ok((map, run))
}

// Keep only the weapon in hand. The next station supplies the rest of the
// rack and its reserves. A chamber in mid-reload still owes every remaining tick.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Equipped {
    slot: usize,
    rounds: u8,
    loading: u16,
    spent: u8,
    // Loading cups can still be moving after both paid cases have
    // left the room. Keep their sides independent of the ejector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    feeding: Option<u8>,
}
impl Equipped {
    pub(super) fn capture(f: &Fight) -> Self {
        let slot = f.weapon_slot();
        Self {
            slot,
            rounds: f.supply.mag[slot],
            loading: f.supply.held_loading(slot),
            feeding: (slot == 1 && f.supply.loading > 0).then_some(f.supply.feeding),
            spent: if slot == 1 {
                f.choir.spent | f.supply.kept_cases
            } else {
                0
            },
        }
    }

    pub(super) fn valid(self) -> bool {
        let i = self.slot;
        if self
            .feeding
            .is_some_and(|v| i != 1 || self.loading == 0 || v > 3)
        {
            return false;
        }
        if i == SHRIKE {
            return self.rounds == supply::CLIP[i] && self.loading == 0 && self.spent == 0;
        }
        if !rack::is_gun(i) {
            return false;
        }
        let clip = supply::CLIP[i];
        // Perfect dodges can overfill a magazine, never the Trestle chamber.
        let maximum = if i == 6 {
            clip
        } else {
            clip + clip.div_ceil(2)
        };
        self.rounds <= maximum
            && self.loading <= supply::LOAD[i]
            && (self.loading == 0 || self.rounds < clip || i == 1)
            && (self.spent == 0 || i == 1 && self.spent < 1 << maximum)
    }

    pub(super) fn equip(self, fresh: &mut Fight) {
        if !self.valid() || self.slot == SHRIKE {
            fresh.ready_blade();
            return;
        }
        fresh.rack.mounted = self.slot;
        fresh.rack.draw = self.slot;
        fresh.burst = self.slot == 1;
        fresh.want = fresh.burst;
        fresh.supply.mag[self.slot] = self.rounds;
        fresh.supply.loading = self.loading;
        // The next room inherits the mechanism, never airborne brass or smoke.
        if self.slot == 6 {
            fresh.supply.rifle_index = self.loading;
        }
        // Older overfilled shotguns could save a non-existent third lane.
        fresh.choir.spent = if self.spent & 4 == 0 {
            self.spent
        } else if self.spent == 4 {
            2
        } else {
            3
        };
        if self.slot == 1 && self.loading > 0 {
            fresh.supply.open_fork(&mut fresh.choir.spent);
            if let Some(feeding) = self.feeding {
                fresh.supply.feeding = feeding;
            }
        }
    }
}

pub(super) fn travel(
    f: &mut Fight,
    player: &mut Transform,
    view: &mut ViewInfo,
    map: &mut Map,
    delta: f32,
) -> bool {
    let Some(n) = f.route.travel_to else {
        return false;
    };
    f.route.transfer += delta;
    if f.route.transfer < 0.44 {
        return true;
    }
    let committed = if n == 0 {
        0.
    } else {
        f.route.prior + f.elapsed
    };
    let trip = if f.express().is_some() {
        express_level(n, committed)
    } else {
        level(CHAPTERS[n], committed)
    };
    match trip {
        Ok((next, mut run)) => {
            *map = next;
            if n == 0 {
                run.ready_blade();
            } else {
                Equipped::capture(f).equip(&mut run);
                run.supply.limited = f.supply.limited;
                run.route.prior_help = f.route.prior_help || f.assisted();
            }
            *f = run;
            f.guard.interrupt();
            f.locked = true;
            *player = Transform::from_translation(f.route.sheet.spawn.extend(0.));
            view.pitch = 0.;
            view.eye_height = trace::ground(map, f.route.sheet.spawn) + crate::EYE_OFFSET;
        }
        Err(e) => {
            eprintln!("Nightfall could not start next encounter. {e}");
            f.route.travel_to = None;
            f.route.transfer = 0.;
            f.route.error = true;
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    fn transfer(map: &mut Map, f: &mut Fight, next: usize) {
        f.hp.fill(0);
        f.route.extracted = true;
        f.elapsed = 12.;
        f.route.travel_to = Some(next);
        let mut player = Transform::IDENTITY;
        let mut view = ViewInfo::default();
        assert!(travel(f, &mut player, &mut view, map, 0.2));
        assert_eq!(f.route.travel_to, Some(next));
        assert!(travel(f, &mut player, &mut view, map, 0.3));
        assert!(!f.route.error && f.route.travel_to.is_none());
        assert_eq!(f.route.prior, next as f32 * 12.);
    }

    #[test]
    fn both_routes_keep_every_mounted_weapon_until_the_loop_restarts() {
        for high in [false, true] {
            for slot in settings::PLAYABLE.map(sword::slot) {
                let (mut map, mut f) = if high {
                    express_level(0, 0.)
                } else {
                    level(CHAPTERS[0], 0.)
                }
                .unwrap();
                f.ready_blade();
                f.choose_slot(slot);
                for _ in 0..40 {
                    f.chamber();
                }
                let other = usize::from(slot == 0);
                f.supply.mag[other] = 0;
                if slot != SHRIKE {
                    f.supply.mag[slot] -= 1;
                }
                if slot == 1 {
                    f.choir.spent = 2;
                }
                let rounds = f.supply.mag[slot];
                if high {
                    while f.relay() {
                        f.hp.fill(0);
                        f.trip_relay(&map, f.route.sheet.exit.unwrap());
                        assert_eq!((f.weapon_slot(), f.supply.mag[slot]), (slot, rounds));
                        assert_eq!(f.left(), 3);
                    }
                }
                f.trigger = true;
                f.aimed_trigger = Some(Vec3::X);
                f.supply.aim_held = true;
                f.supply.braced = supply::SETTLE;
                f.supply.fan = &[0.08];
                f.guard.input(true, true);
                for next in [1, 2] {
                    transfer(&mut map, &mut f, next);
                    assert_eq!((f.weapon_slot(), f.target_slot()), (slot, slot));
                    assert_eq!(f.lower(), 0.);
                    assert_eq!(f.supply.mag[slot], rounds);
                    assert_eq!(f.supply.mag[other], supply::CLIP[other]);
                    assert_eq!(f.choir.spent, if slot == 1 { 2 } else { 0 });
                    assert!(f.locked && !f.trigger && f.aimed_trigger.is_none());
                    assert!(f.supply.fan.is_empty() && !f.supply.aim_held && !f.scoped());
                    f.guard.input(true, true);
                    assert!(!f.guard.busy());
                }
                transfer(&mut map, &mut f, 0);
                assert!(f.holding_blade());
                assert_eq!(f.supply.mag, supply::CLIP);
            }
        }
    }

    #[test]
    fn swap_at_the_exit_uses_the_mounted_side_of_the_changeover() {
        for (ticks, mounted) in [(14, 0), (15, 1)] {
            let (mut map, mut f) = level(CHAPTERS[0], 0.).unwrap();
            f.choose_slot(1);
            for _ in 0..ticks {
                f.chamber();
            }
            assert_eq!(f.weapon_slot(), mounted);
            f.hp.fill(0);
            let mut p = f.route.sheet.spawn;
            f.advance(0.25, &map, &mut p, default());
            assert_eq!(f.weapon_slot(), mounted);
            transfer(&mut map, &mut f, 1);
            assert_eq!((f.weapon_slot(), f.target_slot()), (mounted, mounted));
            assert_eq!(f.lower(), 0.);
            f.retry(&map, default());
            assert!(f.holding_blade());
        }
    }

    #[test]
    fn an_empty_trestle_still_needs_each_reload_tick_after_transfer() {
        for left in [0, 1, 83] {
            let (mut map, mut f) = level(CHAPTERS[0], 0.).unwrap();
            f.choose_slot(6);
            for _ in 0..40 {
                f.chamber();
            }
            f.supply.limited = true;
            f.supply.mag[6] = 0;
            f.supply.reserve[6] = u8::from(left != 0);
            f.supply.loading = left;
            transfer(&mut map, &mut f, 1);
            assert_eq!((f.supply.mag[6], f.supply.loading), (0, left));
            assert!(f.supply.limited && f.supply.reserve[6] > 0);
            let eye = f.route.sheet.spawn.extend(crate::EYE_OFFSET);
            if left == 0 {
                f.supplies(&map, eye);
                assert_eq!(f.supply.loading, supply::LOAD[6]);
            }
            for _ in 0..f.supply.loading {
                assert_eq!(f.supply.mag[6], 0);
                f.supplies(&map, eye);
            }
            assert_eq!((f.supply.mag[6], f.supply.reserve[6], f.serial), (1, 0, 0));
        }
    }

    #[test]
    fn large_platforms_have_two_crossings_per_court_and_a_walkable_way_home() {
        for name in ["nf_freight", "nf_spillway", "nf_viaduct"] {
            let (map, fight) = level(name, 0.).unwrap();
            let sheet = &fight.route.sheet;
            assert_eq!(map.sectors.len(), 7);
            assert_eq!(
                map.sectors
                    .iter()
                    .flat_map(|s| &s.walls)
                    .filter(|w| w.back_side_def.is_some())
                    .count(),
                16
            );
            assert!(
                fight.supply.crates.iter().all(Option::is_some),
                "{name} {:?}",
                fight.supply.crates
            );
            let graph = paths::Paths::new(&map);
            let mut p = sheet.spawn;
            let exit = sheet.exit.unwrap();
            for goal in [exit, sheet.spawn] {
                for _ in 0..96 {
                    let q = graph.boarding_turn(&map, p, goal).expect(name);
                    assert!(paths::Paths::footpath(&map, p, q), "{name} {p} to {q}");
                    p = q;
                    if p == goal {
                        break;
                    }
                }
                assert_eq!(p, goal, "{name}");
            }
        }
    }

    #[test]
    fn workshop_lineup_survives_retry_and_preserves_authored_gates_and_health() {
        for name in ["nightfall", "nf_gallery", "nf_platform", "nf_siding"] {
            let (m, f) = level(name, 0.).unwrap();
            let mut s = f.route.sheet;
            let legacy = serde_json::to_value(&s).unwrap();
            assert!(legacy.get("lineup").is_none());
            s.version = 4;
            assert!(s.validate(name, &m).is_err());
            for ids in [[1, 8, 9], [16, 16, 2], [13, 14, 15]] {
                s.lineup = Some(ids);
                s.actors[0].health = 2;
                let b = serde_json::to_string(&s).unwrap();
                let parsed: Sheet = serde_json::from_str(&b).unwrap();
                parsed.validate(name, &m).unwrap();
                let mut fight = Fight::load_sheet(parsed, &m, 0.);
                for retry in [false, true] {
                    if retry {
                        fight.hp[0] = 0;
                        fight.retry(&m, default());
                    }
                    assert_eq!(fight.hunt.id[..LEADS], ids);
                    for i in 0..3 {
                        assert_eq!(fight.hp[i], s.actors[i].health);
                        assert_eq!(fight.centers[i].xy(), s.actors[i].at);
                        assert_eq!(fight.timers[i], s.actors[i].first);
                        assert_eq!(fight.sleeping(i), s.actors[i].wake.is_some());
                    }
                }
            }
            s.version = legacy["version"].as_u64().unwrap() as u8;
            assert!(s.validate(name, &m).is_err());
            for raw in [
                "null",
                "[1,2]",
                "[0,2,3]",
                "[17,2,3]",
                "[1,2,3,4]",
                "[1,2,1.5]",
            ] {
                let mut invalid = legacy.clone();
                invalid["version"] = serde_json::json!(4);
                invalid["lineup"] = serde_json::from_str(raw).unwrap();
                assert!(serde_json::from_value::<Sheet>(invalid).is_err());
            }
        }
    }
    #[test]
    fn coloured_levels_need_their_own_version_with_or_without_a_vent() {
        let chips = [
            0x0b0c13, 0x151b26, 0x293443, 0x485565, 0x8996a1, 0x553535, 0xb77253, 0x92ecff,
        ];
        for name in ["nightfall", "nf_siding"] {
            let (m, f) = level(name, 0.).unwrap();
            let mut s = f.route.sheet;
            let old = s.version;
            assert!(
                s.pigments.is_none() && !serde_json::to_string(&s).unwrap().contains("pigments")
            );
            s.version = 3;
            assert!(s.validate(name, &m).is_err());
            s.pigments = Some(chips);
            let mut restored: Sheet =
                serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
            restored.validate(name, &m).unwrap();
            assert_eq!(restored.pigments, Some(chips));
            restored.version = old;
            assert!(restored.validate(name, &m).is_err());
            let mut raw = serde_json::to_value(&s).unwrap();
            for wrong in [
                serde_json::Value::Null,
                serde_json::json!([1, 2]),
                serde_json::json!([0, 1, 2, 3, 4, 5, 6, 6]),
                serde_json::json!([0, 1, 3, 2, 4, 5, 6, 7]),
                serde_json::json!([0, 1, 2, 3, 4, 7, 6, 5]),
                serde_json::json!([0, 1, 2, 3, 4, 5, 6, 16777216]),
            ] {
                raw["pigments"] = wrong;
                assert!(serde_json::from_value::<Sheet>(raw.clone()).is_err());
            }
        }
    }

    #[test]
    fn all_companions_are_loadable_and_restorable() {
        for (k, name) in CHAPTERS.iter().enumerate() {
            let (m, f) = level(name, 0.).unwrap();
            assert_eq!(f.route.sheet.ordinal(), Some(k));
            let bytes = serde_json::to_string(&f.route.sheet).unwrap();
            let same: Sheet = serde_json::from_str(&bytes).unwrap();
            same.validate(name, &m).unwrap();
            assert!(f.left() >= 2);
        }
    }
    #[test]
    fn reject_stale_version_duplicate_id_blocked_actor_and_gate() {
        let (m, f) = level("nf_gallery", 0.).unwrap();
        let source = f.route.sheet;
        for i in 0..7 {
            let mut b = source.clone();
            match i {
                0 => b.version = 2,
                1 => b.actors[0].id = b.actors[1].id.clone(),
                2 => b.actors[2].at = Vec2::new(58., 58.),
                3 => b.spawn = Vec2::new(1., 1.),
                4 => b.gates[0].from_y = 65.,
                5 => b.exit = Some(Vec2::new(198., 14.)),
                _ => b.actors[0].wake = Some(1),
            }
            assert!(b.validate("nf_gallery", &m).is_err(), "case {i}");
        }
    }
    #[test]
    fn threshold_requires_accepted_forward_departure_and_only_pays_once() {
        let (m, mut f) = level("nf_gallery", 0.).unwrap();
        assert_eq!(f.left(), 2);
        f.dash = 1.;
        let at = Vec2::new(66., 50.);
        f.crossing(at - Vec2::X, at);
        f.crossing(at, at);
        f.crossing(at + Vec2::X, at - Vec2::X);
        assert_eq!(f.left(), 2);
        assert_eq!(f.dash, 1.);
        let q = f.walk(&m, at, Vec2::X * 4.);
        assert!(q.x > 69.);
        assert_eq!(f.left(), 3);
        assert_eq!(f.dash, 0.);
        assert!(f.timers[2] > 0.60);
        f.dash = 0.9;
        f.crossing(at - Vec2::X, at + Vec2::X);
        assert_eq!(f.dash, 0.9);
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Gate).count(), 1);
    }
    #[test]
    fn covered_route_does_not_wake_a_unit_and_retains_exit() {
        let (m, mut f) = level("nf_gallery", 0.).unwrap();
        let mut p = Vec2::new(64., 32.);
        let end = f.walk(&m, p, Vec2::X * 35.);
        assert!(end.x > 98.);
        assert_eq!(f.left(), 2);
        f.hp[0] = 0;
        f.hp[1] = 0;
        f.started = true;
        assert!(f.ready_to_leave());
        assert!(!f.ended());
        p = f.route.sheet.exit.unwrap();
        f.update_route(p);
        assert_eq!(f.stage(), Stage::Cleared);
    }
    #[test]
    fn door_apertures_and_steps_agree_with_collision() {
        let (m, _) = level("nf_gallery", 0.).unwrap();
        let cast = |y, z| trace::surface(&m, Vec3::new(60., y, z), Vec3::new(71., y, z));
        assert_eq!(cast(50., 1.6), None);
        assert!(cast(41., 1.6).is_some());
        assert!(cast(50., 8.4).is_some());
        assert!(cast(32., -0.4).is_some());
        assert_eq!(trace::ground(&m, Vec2::new(72., 32.)), -1.);
    }
    #[test]
    fn platform_counts_both_gates_and_times_out_once() {
        let (m, mut f) = level("nf_platform", 0.).unwrap();
        let p = f.walk(&m, Vec2::new(70., 50.), Vec2::X * 37.);
        assert!(p.x > 100.);
        assert_eq!(f.route.opened, [true; 2]);
        assert_eq!(f.left(), 3);
        f.elapsed = 38.;
        f.update_route(p);
        assert_eq!(f.stage(), Stage::Lost);
        let mut q = p;
        f.tick(&m, &mut q, Control::default());
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Loss).count(), 1);
    }

    #[test]
    fn a_rifle_mid_stow_keeps_its_stop_in_travel_and_the_optional_checkpoint() {
        for high in [false, true] {
            let (mut map, mut f) = if high {
                express_level(0, 0.)
            } else {
                level(CHAPTERS[0], 0.)
            }
            .unwrap();
            f.choose_slot(6);
            for _ in 0..40 {
                f.chamber();
            }
            f.supply.mag[6] = 0;
            f.supply.loading = 44;
            f.choose_slot(0);
            for _ in 0..12 {
                f.chamber();
            }
            assert_eq!(f.weapon_slot(), 6);
            assert_eq!(f.supply.loading, 0);
            let saved = serde_json::to_vec(&Equipped::capture(&f)).unwrap();
            let state: Equipped = serde_json::from_slice(&saved).unwrap();
            assert!(state.valid());
            let mut restored = Fight::default();
            state.equip(&mut restored);
            transfer(&mut map, &mut f, 1);
            for arrived in [&mut restored, &mut f] {
                assert_eq!((arrived.weapon_slot(), arrived.supply.loading), (6, 44));
                arrived.cues.clear();
                let eye = arrived.route.sheet.spawn.extend(crate::EYE_OFFSET);
                for _ in 0..44 {
                    assert_eq!(arrived.supply.mag[6], 0);
                    arrived.supplies(&map, eye);
                }
                assert_eq!((arrived.supply.mag[6], arrived.supply.rifle_index), (1, 0));
                assert_eq!(arrived.cues, vec![Cue::Seat, Cue::BoltLock, Cue::Loaded]);
            }
        }
    }
}
