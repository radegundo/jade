//! Physical magazines, crate pickups and skill rewards. Unlimited reserve
//! is the default in Preview. Scavenge is opt-in and confined to practice.
use super::geo::*;
use super::*;
pub(super) const SETTLE: f32 = 0.14;
pub(super) const CLIP: [u8; 8] = [6, 2, 18, 4, 8, 6, 1, 5];
pub(super) const LOAD: [u16; 8] = [66, 76, 71, 90, 73, 70, 126, 85];
pub(super) const CRATES: usize = 5;
pub(super) const WINDOW: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flash {
    Dodge,
    Latch,
    Pickup,
    Empty,
    Parry,
}
pub(super) struct Supply {
    pub mag: [u8; 8],
    pub reserve: [u8; 8],
    pub limited: bool,
    pub loading: u16,
    // Trestle is the only one-round action. Keep its exact stop while another
    // gun uses loading. On return the index also identifies discharged effects.
    pub(super) rifle_index: u16,
    pub seated: f32,
    // Quick loads can cover a spent Grapnel case before R. Keep at most
    // one per barrel. Only Choir consumes cases when the fork opens.
    pub kept_cases: u8,
    // Visual only. Remember which cups move even after the cases leave.
    pub feeding: u8,
    pub reload: bool,
    pub alt: bool,
    pub alt_cool: [f32; 8],
    pub flash: Flash,
    pub age: f32,
    pub focus: f32,
    pub gain: u8,
    pub crates: [Option<Vec3>; CRATES],
    pub dry: [f32; CRATES],
    pub dodges: u32,
    pub recovered: u32,
    pub ammo_age: f32,
    pub collected: u32,
    risk: Option<Bolt>,
    rush: Option<(usize, Vec2, Vec2)>,
    ground: Option<GroundStrike>,
    paid: bool,
    // Pending Kestrel rounds, in order, as slopes above the current aim.
    pub fan: &'static [f32],
    pub aim_held: bool,
    /// Time spent looking through the glass, capped when the sight settles.
    pub braced: f32,
    pub tight: bool,
    pub rivet: bool,
    pub pin: [f32; MAX_FOES],
}
// A fast dash leaves the blast before the contact test. Save the
// specific incoming strike and pay on clearing its radius. Existing
// invulnerability still resolves a dodge made at the instant of impact.
#[derive(Clone, Copy)]
struct GroundStrike {
    slot: usize,
    round: u16,
    at: Vec3,
    radius: f32,
}
impl Fight {
    fn ground_strike(&self, map: &Map, eye: Vec3) -> Option<GroundStrike> {
        use hunt::{ASH_DELAY, ASH_RADIUS, ASH_STAGGER, MORTAR_DELAY, MORTAR_RADIUS};
        let mut soonest = WINDOW + 1e-5;
        let mut result = None;
        for (i, &id) in self.hunt.id.iter().enumerate() {
            if !matches!(id, 7 | 12) || !self.active(i) || self.supply.pin[i] > 0. {
                continue;
            }
            let a = &self.hunt.actors[i];
            if a.hit || a.rounds == 0 || a.locked {
                continue;
            }
            let mut sample = |at: Vec3, radius: f32, onset: f32| {
                let eta = onset - self.sent[i];
                if (-1e-5..=soonest).contains(&eta)
                    && eye.xy().distance(at.xy()) < radius
                    && trace::surface(map, at, eye).is_none()
                {
                    soonest = eta;
                    result = Some(GroundStrike {
                        slot: i,
                        round: a.rounds,
                        at,
                        radius,
                    });
                }
            };
            if id == 12 {
                if let Some([_, _, ground]) = a.drop {
                    sample(ground, MORTAR_RADIUS, MORTAR_DELAY);
                }
            } else {
                for (j, at) in a.ash.iter().enumerate() {
                    if let Some(at) = at {
                        sample(
                            *at + Vec3::Z * 0.25,
                            ASH_RADIUS,
                            ASH_DELAY + j as f32 * ASH_STAGGER,
                        );
                    }
                }
            }
        }
        result
    }
}
impl Default for Supply {
    fn default() -> Self {
        Self {
            mag: CLIP,
            reserve: CLIP,
            limited: false,
            loading: 0,
            rifle_index: 0,
            seated: 0.,
            kept_cases: 0,
            feeding: 0,
            reload: false,
            alt: false,
            alt_cool: [0.; 8],
            flash: Flash::Pickup,
            age: 10.,
            focus: 0.,
            gain: 0,
            crates: [None; CRATES],
            dry: [0.; CRATES],
            dodges: 0,
            recovered: 0,
            ammo_age: 10.,
            collected: 0,
            risk: None,
            rush: None,
            ground: None,
            paid: false,
            fan: &[],
            aim_held: false,
            braced: 0.,
            tight: false,
            rivet: false,
            pin: [0.; MAX_FOES],
        }
    }
}
impl Supply {
    pub(super) fn retire_crew(&mut self) {
        self.pin = [0.; MAX_FOES];
        self.ground = None;
        self.rush = None;
        self.risk = None;
        self.paid = false;
    }
    pub(super) fn set_crates(&mut self, map: &Map, name: &str) {
        let sites = match name {
            "nightfall" => [(52, 38), (53, 63), (68, 27), (74, 72), (92, 52)],
            "nf_gallery" => [(53, 38), (63, 52), (77, 30), (103, 61), (116, 46)],
            "nf_platform" => [(53, 62), (68, 39), (83, 52), (110, 55), (129, 42)],
            "nf_freight" => [(90, 160), (186, 64), (282, 156), (440, 210), (583, 131)],
            "nf_spillway" => [(80, 112), (270, 150), (193, 267), (190, 404), (430, 560)],
            "nf_viaduct" => [(135, 120), (264, 108), (270, 220), (440, 250), (715, 238)],
            "nf_siding" => [(53, 58), (64, 40), (61, 75), (78, 88), (96, 53)],
            _ => return,
        };
        self.crates = sites.map(|(x, y)| {
            let at = Vec2::new(x as f32, y as f32);
            let floor = trace::ground(map, at);
            let p = at.extend(floor + 0.5);
            // Reject invalid placements when a map is revised in the editor.
            (0..8)
                .all(|n| {
                    let q = at + Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_4) * 1.22;
                    trace::surface(map, p, q.extend(p.z)).is_none()
                        && crate::map::find_player_sector(q, map).is_some()
                })
                .then_some(at.extend(floor))
        });
    }
    // The animation and the transfer at the latch must count the same rounds.
    pub(super) fn refill(&self, slot: usize) -> u8 {
        let missing = CLIP[slot].saturating_sub(self.mag[slot]);
        if self.limited {
            missing.min(self.reserve[slot])
        } else {
            missing
        }
    }
    pub(super) fn phase(&self, slot: usize) -> f32 {
        let left = self.held_loading(slot);
        if left == 0 {
            0.
        } else {
            1. - left as f32 / LOAD[slot] as f32
        }
    }
    fn live_barrels(&self) -> u8 {
        (1 << self.mag[1].min(CLIP[1])) - 1
    }
    pub(super) fn open_fork(&mut self, spent: &mut u8) {
        *spent |= std::mem::take(&mut self.kept_cases);
        self.feeding = (!self.live_barrels() | *spent) & 0b11;
    }
    // A rapid second selection can reverse a swap before the mounted slot
    // changes. Never overwrite an earlier stop with an empty active clock.
    pub(super) fn stow(&mut self, slot: usize) {
        if slot == 6 && self.loading != 0 {
            self.rifle_index = self.loading;
        }
        self.cancel();
    }
    pub(super) fn held_loading(&self, slot: usize) -> u16 {
        if slot == 6 && self.loading == 0 {
            self.rifle_index
        } else {
            self.loading
        }
    }
    pub(super) fn cancel(&mut self) {
        self.loading = 0;
        self.feeding = 0;
        self.seated = 0.;
        self.reload = false;
        self.alt = false;
        self.fan = &[];
    }
    pub(super) fn flash(&mut self, kind: Flash, n: u8) {
        // Keep the gain separate from messages. A later hook or empty click
        // must not erase the colour of the rounds we actually picked up.
        if n > 0 && matches!(kind, Flash::Pickup | Flash::Dodge) {
            self.ammo_age = 0.;
        }
        self.flash = kind;
        self.age = 0.;
        self.gain = n;
        if matches!(kind, Flash::Dodge | Flash::Latch) {
            self.focus = if kind == Flash::Dodge { 0.072 } else { 0.064 };
        }
    }
    pub(super) fn slow(&self) -> f64 {
        if self.focus > 0. {
            0.35 + 0.65 * f64::from(tail(self.focus, 0.038))
        } else {
            1.
        }
    }
    pub(super) fn ammo(&self, i: usize) -> String {
        if self.limited {
            format!("{:02} / {:02}", self.mag[i], self.reserve[i])
        } else {
            format!("{:02} / INF", self.mag[i])
        }
    }
}
impl Fight {
    pub(super) fn repair(&mut self, amount: i32, from: Vec3) {
        if self.hull <= 0 || self.hull >= 100 {
            return;
        }
        self.repairs = (100 - self.hull).min(amount);
        self.hull += self.repairs;
        self.repair_total = self.repair_total.saturating_add(self.repairs);
        self.repair_age = 0.;
        self.cues.push(Cue::Repair);
        self.fx.return_energy(from);
    }
    pub(super) fn mark_risk(&mut self, map: &Map, eye: Vec3) {
        // Only a projectile which would actually hit the pre-dash position
        // qualifies. Project the first contact, not the closest approach.
        self.supply.paid = false;
        self.mark_beam_risk(eye);
        self.supply.ground = self.ground_strike(map, eye);
        self.supply.rush = self.rush_risk(map, eye);
        self.supply.risk = self
            .shots
            .iter()
            .copied()
            .filter_map(|b| {
                if (eye - b.pos).dot(b.dir) <= 0. {
                    return None;
                }
                let d = trace::sphere(b.pos, b.dir, eye, 1.2)?;
                (d <= self.bolt_speed() * WINDOW + 0.0001
                    && trace::surface(map, b.pos, b.pos + b.dir * d).is_none()
                    && trace::surface(map, b.pos, eye).is_none())
                .then_some((d, b))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, b)| b);
    }
    pub(super) fn pay_dodge(&mut self, at: Vec3) {
        if self.drill || self.supply.paid {
            return;
        }
        let mut i = self.ammo_recipient();
        if i == 6 && !self.supply.limited {
            // In Unlimited an extra reserve cartridge would be meaningless.
            // Send it to the most depleted other firearm instead.
            i = rack::guns()
                .filter(|&j| j != 6)
                .min_by_key(|&j| 100 * u16::from(self.supply.mag[j]) / u16::from(CLIP[j]))
                .unwrap();
        }
        let s = &mut self.supply;
        let reward = CLIP[i].div_ceil(2);
        // A dodge can overfill the chamber by half a magazine. Never throw
        // rounds away just because the player timed it at full capacity.
        let added = if i == 6 {
            0
        } else {
            reward.min((CLIP[i] + reward).saturating_sub(s.mag[i]))
        };
        s.mag[i] += added;
        let extra = if s.limited {
            (reward - added).min((3 * CLIP[i]).saturating_sub(s.reserve[i]))
        } else {
            0
        };
        s.reserve[i] += extra;
        s.dodges = s.dodges.saturating_add(1);
        s.recovered = s.recovered.saturating_add(u32::from(added + extra));
        s.risk = None;
        s.paid = true;
        s.ground = None;
        s.rush = None;
        if i == self.rack.mounted && s.mag[i] >= CLIP[i] && i != 1 {
            s.loading = 0;
        }
        s.flash(Flash::Dodge, added + extra);
        self.fx.return_energy(at);
        self.cues.push(Cue::Dodge);
    }
    pub(super) fn settle_risk(&mut self, eye: Vec3) {
        if let Some(strike) = self.supply.ground {
            let i = strike.slot;
            let a = &self.hunt.actors[i];
            if self.dash_age > BURST
                || !self.active(i)
                || self.supply.pin[i] > 0.
                || a.hit
                || a.rounds != strike.round
            {
                self.supply.ground = None;
            } else if eye.xy().distance(strike.at.xy()) >= strike.radius {
                self.pay_dodge(strike.at);
            }
        }
        if let Some((i, origin, direction)) = self.supply.rush {
            if self.dash_age > BURST || !self.active(i) || self.supply.pin[i] > 0. {
                self.supply.rush = None;
            } else if (eye.xy() - origin).perp_dot(direction).abs() > 3.5 {
                self.pay_dodge(self.centers[i]);
            }
        }
        let Some(b) = self.supply.risk else { return };
        if self.dash_age > BURST
            || !self.shots.iter().any(|shot| {
                shot.start == b.start
                    && shot.dir == b.dir
                    && (shot.pos - b.pos).length() <= self.bolt_speed() * BURST + 0.01
            })
        {
            self.supply.risk = None;
            return;
        }
        let across = (eye - b.pos).cross(b.dir).length();
        if across > 1.55 && self.dash_age <= BURST {
            self.pay_dodge(b.pos);
        }
    }
    pub(super) fn supplies(&mut self, map: &Map, eye: Vec3) {
        if self.drill {
            return;
        }
        let i = self.weapon_slot();
        let feed = self.ammo_recipient();
        let s = &mut self.supply;
        s.age += DT;
        s.ammo_age += DT;
        s.seated = (s.seated - DT).max(0.);
        s.focus = (s.focus - DT).max(0.);
        for x in s
            .alt_cool
            .iter_mut()
            .chain(s.pin.iter_mut())
            .chain(s.dry.iter_mut())
        {
            *x = (*x - DT).max(0.);
        }
        // Match the trigger tolerance at the exact end of a Kestrel cycle.
        // Otherwise 150 subtractions leave FAN locked for one extra tick.
        if s.alt_cool[0] <= 1e-5 {
            s.alt_cool[0] = 0.;
        }
        if i == 0 && self.fire <= 1e-5 {
            self.fire = 0.;
        }
        for k in 0..CRATES {
            let Some(pos) = s.crates[k] else { continue };
            if s.dry[k] > 0.
                || pos.xy().distance_squared(eye.xy()) > 2.65 * 2.65
                || trace::surface(map, eye, pos + Vec3::Z * 0.68).is_some()
            {
                continue;
            }
            let mut add = 0;
            // Each crate feeds the held gun and the driest other magazine.
            let needy = rack::guns()
                .filter(|&j| j != feed)
                .min_by_key(|&j| {
                    u16::from(s.mag[j] + if s.limited { s.reserve[j] } else { 0 }) * 100
                        / u16::from(CLIP[j])
                })
                .unwrap();
            for j in [feed, needy] {
                let left = if j == 6 {
                    0
                } else {
                    CLIP[j].saturating_sub(s.mag[j])
                };
                s.mag[j] += left;
                add += left;
                if s.limited {
                    let refill = CLIP[j].min((CLIP[j] * 3).saturating_sub(s.reserve[j]));
                    s.reserve[j] += refill;
                    add += refill;
                }
            }
            if add > 0 {
                s.dry[k] = 18.;
                s.collected = s.collected.saturating_add(1);
                // A pickup can top off a Grapnel mid-stroke. Let the paid
                // cases clear the breech on time. refill() counts only the
                // rounds still missing, even if the crate filled both.
                if !matches!(i, 1 | 6) {
                    s.loading = 0;
                }
                s.flash(Flash::Pickup, add);
                self.cues.push(Cue::Pickup);
                self.fx.return_energy(pos + Vec3::Z * 0.75);
            }
        }
        // eject() clears any cases covered by an instant top-up outside
        // the stroke. Save them first, including on a holstered gun or a
        // cancelled stroke. The live rounds remain immediately usable.
        if i != 1 || s.loading == 0 {
            s.kept_cases |= self.choir.spent & s.live_barrels();
        }
        if i == SHRIKE {
            s.cancel();
            return;
        }
        // The draw cannot work the bolt. Resume only once the rifle is up.
        // Consume a tick exactly as if the player had never left this stroke.
        if i == 6 && self.swap_age >= tool::LOCK && s.loading == 0 {
            s.loading = s.rifle_index;
        }
        if s.loading > 0 {
            s.loading -= 1;
            if i == 0 && s.loading == LOAD[0] - reload::KESTREL_TURN {
                self.cues.push(Cue::Cylinder);
            }
            if i == 6 {
                // Timed to the extraction stroke, then the final handle return.
                match s.loading {
                    n if n == LOAD[6] - 33 => self.cues.push(Cue::BoltOpen),
                    9 => self.cues.push(Cue::BoltLock),
                    _ => {}
                }
            }
            if s.loading == 16 {
                self.cues.push(Cue::Seat);
            }
            if s.loading == 0 {
                if i == 6 {
                    s.rifle_index = 0;
                }
                s.feeding = 0;
                let n = s.refill(i);
                s.mag[i] += n;
                if s.limited {
                    s.reserve[i] -= n;
                }
                s.seated = 0.26;
                self.cues.push(Cue::Loaded);
            }
        }
        let manual = std::mem::take(&mut s.reload);
        let extract = i == 1 && s.kept_cases != 0;
        if (manual || s.mag[i] == 0 && (self.trigger || i == 6 && (!s.limited || s.reserve[i] > 0)))
            && (s.mag[i] < CLIP[i] || extract)
            && self.swap_age >= tool::LOCK
            && s.loading == 0
        {
            if s.limited && s.reserve[i] == 0 && !extract {
                if s.flash != Flash::Empty || s.age >= 0.34 {
                    self.cues.push(Cue::Dry);
                    s.flash(Flash::Empty, 0);
                }
            } else {
                if i == 1 {
                    s.open_fork(&mut self.choir.spent);
                }
                s.loading = LOAD[i];
                s.seated = 0.;
                s.fan = &[];
                self.cues.push(Cue::Eject);
            }
        }
        // Only reopen the sight if the player is still holding aim.
        let cycling = self.rack.fired == 6 && self.fire_age < tool::BOLT_READY;
        if s.aim_held && i == 6 && self.swap_age >= tool::LOCK && s.loading == 0 && !cycling {
            if s.braced == 0. {
                self.cues.push(Cue::Swap);
            }
            s.braced = (s.braced + DT).min(SETTLE);
        } else {
            s.braced = 0.;
        }
    }
}
pub(super) fn box_mesh() -> Geo {
    let mut m = Geo::default();
    m.slab([0., 0.46, 0.], [1.84, 0.92, 1.20], 0.085, SHADE);
    m.slab([0., 0.95, 0.], [1.92, 0.17, 1.25], 0.046, BRONZE);
    for side in [-1., 1.] {
        m.slab([side * 0.64, 0.49, 0.], [0.14, 1.02, 1.27], 0.03, LIGHT);
        m.slab([0., 0.51, side * 0.611], [0.94, 0.56, 0.05], 0.01, BLACK);
        for x in [-0.24, 0., 0.24] {
            m.slab([x, 0.50, side * 0.652], [0.126, 0.34, 0.056], 0.02, HONEY);
        }
    }
    m.slab([0., 1.054, 0.], [0.37, 0.052, 0.89], 0.01, HONEY);
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    fn player() -> Control {
        Control {
            front: Vec2::X,
            eye: crate::EYE_OFFSET,
            ..default()
        }
    }
    fn bolt(p: Vec3) -> Bolt {
        Bolt {
            pos: p,
            start: p,
            dir: -Vec3::X,
            passed: false,
        }
    }
    fn run() -> (Map, Fight, Vec2) {
        let (m, mut f) = episode::level("nightfall", 0.).unwrap();
        f.started = true;
        f.timers = [100.; MAX_FOES];
        (m, f, SPAWN)
    }
    const EYE: Vec3 = Vec3::new(50., 50., 1.6);
    fn fired_grapnel(both: bool) -> (Map, Fight) {
        let (map, mut f, _) = run();
        f.rack.mounted = 1;
        f.rack.draw = 1;
        f.burst = true;
        f.want = true;
        f.swap_age = 1.;
        f.supply.limited = true;
        f.supply.reserve[1] = 0;
        f.supply.crates.fill(None);
        f.trigger = true;
        f.supply.alt = both;
        f.triggers(&map, EYE, player());
        f.trigger = false;
        assert_eq!(f.choir.spent, if both { 3 } else { 2 });
        (map, f)
    }
    fn fork_steps(map: &Map, f: &mut Fight, ticks: u16) {
        for _ in 0..ticks {
            f.supplies(map, EYE);
            f.eject(map, EYE, Vec3::X, Vec2::ZERO);
        }
    }
    #[test]
    fn a_checkpoint_keeps_the_paid_pair_only_until_release() {
        for elapsed in [0, 20, 50] {
            let (map, mut f) = fired_grapnel(true);
            f.supply.crates[0] = Some(EYE.with_z(0.));
            fork_steps(&map, &mut f, 2);
            if elapsed > 0 {
                f.supply.reload = true;
                fork_steps(&map, &mut f, elapsed);
            }
            let bytes = serde_json::to_vec(&episode::Equipped::capture(&f)).unwrap();
            let state: episode::Equipped = serde_json::from_slice(&bytes).unwrap();
            assert!(state.valid());
            let mut next = Fight::default();
            state.equip(&mut next);
            assert_eq!(next.supply.loading, f.supply.loading);
            assert_eq!(next.supply.feeding, f.supply.feeding);
            next.supply.reload = elapsed == 0;
            fork_steps(&map, &mut next, LOAD[1] + 1);
            assert_eq!(
                next.choir.flying.each_ref().map(Option::is_some),
                [elapsed < 50; 2]
            );
            assert_eq!((next.supply.loading, next.supply.mag[1]), (0, 2));
        }
    }
    #[test]
    fn a_pair_already_in_the_air_stays_out_of_the_fork_after_travel() {
        let (map, mut f) = fired_grapnel(true);
        f.supply.crates[0] = Some(EYE.with_z(0.));
        fork_steps(&map, &mut f, 2);
        f.supply.reload = true;
        fork_steps(&map, &mut f, 49);
        assert!(f.choir.flying.iter().all(Option::is_some));
        let current = serde_json::to_value(episode::Equipped::capture(&f)).unwrap();
        assert_eq!(current["feeding"], 3);
        assert_eq!(current["spent"], 0);
        let mut old = current.clone();
        old.as_object_mut().unwrap().remove("feeding");
        for (c, want) in [(current.clone(), 3), (old, 0)] {
            let item: episode::Equipped = serde_json::from_value(c).unwrap();
            assert!(item.valid());
            let mut arrived = Fight::default();
            item.equip(&mut arrived);
            assert_eq!(arrived.supply.feeding, want);
            assert_eq!(arrived.supply.loading, f.supply.loading);
            fork_steps(&map, &mut arrived, LOAD[1] + 1);
            assert!(arrived.choir.flying.iter().all(Option::is_none));
        }
        let mut invalid = current;
        invalid["feeding"] = serde_json::json!(4);
        assert!(
            !serde_json::from_value::<episode::Equipped>(invalid)
                .unwrap()
                .valid()
        );
    }
    #[test]
    fn quick_loads_keep_only_the_fired_barrels_for_one_extraction() {
        for (both, dodge, delay) in [
            (true, false, 0),
            (true, false, 2),
            (false, false, 2),
            (false, true, 2),
            (true, true, 2),
        ] {
            let (map, mut f) = fired_grapnel(both);
            if dodge {
                f.pay_dodge(EYE);
            } else {
                f.supply.crates[0] = Some(EYE.with_z(0.));
            }
            fork_steps(&map, &mut f, delay);
            f.supply.reload = true;
            fork_steps(&map, &mut f, 1);
            let ammo = (if dodge && both { 1 } else { 2 }, if dodge { 0 } else { 2 });
            assert_eq!(f.supply.loading, LOAD[1]);
            assert_eq!((f.supply.mag[1], f.supply.reserve[1]), ammo);
            fork_steps(&map, &mut f, LOAD[1]);
            assert_eq!(f.choir.flying.each_ref().map(Option::is_some), [both, true]);
            assert_eq!((f.supply.mag[1], f.supply.reserve[1]), ammo);
            fork_steps(&map, &mut f, 210);
            f.supply.reload = true;
            fork_steps(&map, &mut f, 50);
            assert_eq!(f.supply.loading, 0);
            assert!(f.choir.flying.iter().all(Option::is_none));
        }
    }
    #[test]
    fn a_crate_still_allows_immediate_fire_and_cancel_does_not_duplicate_cases() {
        let (map, mut f) = fired_grapnel(false);
        f.supply.crates[0] = Some(EYE.with_z(0.));
        fork_steps(&map, &mut f, 1);
        f.fire = 0.;
        f.trigger = true;
        f.triggers(&map, EYE, player());
        f.trigger = false;
        assert_eq!((f.serial, f.supply.mag[1]), (2, 1));
        f.supply.reload = true;
        fork_steps(&map, &mut f, 20);
        f.supply.cancel();
        fork_steps(&map, &mut f, 1);
        assert!(f.choir.flying.iter().all(Option::is_none));
        f.supply.reload = true;
        fork_steps(&map, &mut f, 50);
        assert_eq!(
            f.choir.flying.each_ref().map(Option::is_some),
            [false, true]
        );
        f.supply.cancel();
        fork_steps(&map, &mut f, 210);
        f.supply.reload = true;
        fork_steps(&map, &mut f, LOAD[1] + 1);
        assert!(f.choir.flying.iter().all(Option::is_none));
        assert_eq!((f.supply.mag[1], f.supply.reserve[1]), (2, 1));
    }
    #[test]
    fn kestrel_only_sounds_a_catch_and_opening_if_the_turn_reaches_them() {
        let (map, mut f, mut pos) = run();
        f.choose_slot(1);
        for _ in 0..50 {
            f.chamber();
        }
        f.cues.clear();
        f.choose_slot(0);
        for _ in 0..25 {
            f.chamber();
        }
        f.choose_slot(1);
        for _ in 0..60 {
            f.chamber();
        }
        assert!(!f.cues.contains(&Cue::Grip));
        f.cues.clear();
        f.choose_slot(0);
        for _ in 0..60 {
            f.chamber();
        }
        assert_eq!(f.cues, [Cue::Swap, Cue::Grip]);
        f.supply.mag[0] = 2;
        f.supply.reload = true;
        f.cues.clear();
        for _ in 0..reload::KESTREL_TURN {
            f.tick(&map, &mut pos, player());
        }
        assert_eq!(f.cues, [Cue::Eject]);
        let (_, mut interrupted, mut other) = run();
        interrupted.supply.mag[0] = 2;
        interrupted.supply.reload = true;
        for _ in 0..reload::KESTREL_TURN {
            interrupted.tick(&map, &mut other, player());
        }
        assert_eq!(interrupted.cues, [Cue::Eject]);
        f.tick(&map, &mut pos, player());
        assert_eq!(f.cues, [Cue::Eject, Cue::Cylinder]);
        interrupted.choose_slot(1);
        for _ in 0..50 {
            interrupted.tick(&map, &mut other, player());
        }
        assert!(!interrupted.cues.contains(&Cue::Cylinder));
    }

    #[test]
    fn reload_has_a_seat_and_a_stop_and_a_dry_trigger_is_rate_limited() {
        let (m, mut f, mut p) = run();
        f.supply.limited = true;
        f.supply.mag[0] = 0;
        f.supply.reserve[0] = 0;
        for _ in 0..120 {
            f.trigger = true;
            f.tick(&m, &mut p, player());
        }
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dry).count(), 3);
        assert!(f.supply.flash == Flash::Empty);
        assert_eq!(f.supply.loading, 0);
        f.cues.clear();
        f.supply.reserve[0] = 3;
        f.supply.reload = true;
        for _ in 0..=LOAD[0] {
            f.tick(&m, &mut p, player());
        }
        assert_eq!(f.cues, [Cue::Eject, Cue::Cylinder, Cue::Seat, Cue::Loaded]);
        assert_eq!((f.supply.mag[0], f.supply.reserve[0]), (3, 0));
        assert!(f.supply.seated > 0.);
        f.choose_slot(1);
        assert_eq!(f.supply.seated, 0.);
    }
    #[test]
    fn rewards_require_a_real_approach_and_a_successful_escape() {
        let (m, _, _) = run();
        for (distance, offset, dash, want) in [
            (1.8, 0., Vec2::Y, 1),
            (3., 0., Vec2::Y, 1),
            (7.9, 0., Vec2::Y, 1),
            (9.58, 0., Vec2::Y, 1),
            (9.62, 0., Vec2::Y, 0),
            (3., 1.4, Vec2::Y, 0),
            (3., 0., Vec2::X, 0),
        ] {
            let mut f = Fight {
                started: true,
                jump: true,
                ..default()
            };
            let mut p = SPAWN;
            f.supply.mag[0] = 1;
            f.shots.push(bolt(
                (p + Vec2::new(distance, offset)).extend(crate::EYE_OFFSET),
            ));
            for _ in 0..28 {
                f.tick(
                    &m,
                    &mut p,
                    Control {
                        motion: dash,
                        ..player()
                    },
                );
            }
            assert_eq!(f.supply.dodges, want, "{distance} {offset} {dash}");
            assert_eq!(f.supply.mag[0], 1 + 3 * want as u8);
            if want == 1 {
                assert_eq!(f.taken, 0)
            }
        }
        let mut f = Fight::default();
        let eye = Vec3::new(54.5, 29., 1.5);
        f.shots.push(bolt(eye + Vec3::X * 4.8));
        f.mark_risk(&m, eye);
        assert!(f.supply.risk.is_none());
    }
    #[test]
    fn a_missed_press_does_not_restore_life_and_a_catch_heals_once() {
        for (start, want) in [(60, 80), (96, 100), (100, 100)] {
            let (m, mut f, mut p) = run();
            f.hull = start;
            f.guard.input(true, true);
            f.tick(&m, &mut p, player());
            assert_eq!(f.hull, start);
            f.shots
                .push(bolt((p + Vec2::X * 3.).extend(crate::EYE_OFFSET)));
            for _ in 0..9 {
                f.tick(&m, &mut p, player())
            }
            assert_eq!(
                (f.guard.caught, f.hull, f.repair_total),
                (1, want, want - start)
            );
        }
    }
    #[test]
    fn all_twenty_crates_feed_the_held_gun_and_wait_before_returning() {
        for name in ["nightfall", "nf_gallery", "nf_platform", "nf_siding"] {
            let (m, mut f) = episode::level(name, 0.).unwrap();
            f.supply.limited = true;
            for k in 0..CRATES {
                let site = f.supply.crates[k].unwrap_or_else(|| panic!("{name} crate {k}"));
                let p = site + Vec3::Z * crate::EYE_OFFSET;
                f.supply.mag[0] = 0;
                f.supplies(&m, p);
                assert_eq!(f.supply.mag[0], 6);
                assert_eq!(f.supply.ammo_age, 0.);
                f.supply.mag[0] = 1;
                f.supplies(&m, p);
                assert_eq!(f.supply.mag[0], 1);
            }
            assert_eq!(f.supply.collected, 5);
            f.retry(&m, default());
            assert!(f.supply.limited);
            assert_eq!(f.supply.dry, [0.; 5]);
        }
    }
    #[test]
    fn sword_dodges_and_crates_ignore_even_empty_stored_magazines() {
        for limited in [false, true] {
            let (m, mut f, p) = run();
            f.ready_blade();
            f.rack.previous = Some(2);
            f.supply.limited = limited;
            f.supply.reserve.fill(0);
            for i in [2, 4, 5] {
                f.supply.mag[i] = 0;
            }
            f.supply.mag[6] = 0;
            assert_eq!(f.ammo_recipient(), 6);
            f.pay_dodge(p.extend(crate::EYE_OFFSET));
            assert_eq!(f.supply.mag[6], 0);
            assert_eq!(f.supply.reserve[6], u8::from(limited));
            f.supply.mag[6] = CLIP[6];
            f.rack.previous = Some(1);
            f.supply.mag[1] = 0;
            f.supply.mag[3] = 1;
            let pos = f.supply.crates[0].unwrap();
            f.supplies(&m, pos + Vec3::Z * crate::EYE_OFFSET);
            assert_eq!(f.supply.collected, 1);
            for i in [1, 3] {
                assert_eq!(f.supply.mag[i], CLIP[i]);
                assert_eq!(f.supply.reserve[i], if limited { CLIP[i] } else { 0 });
            }
            for i in [2, 4, 5] {
                assert_eq!((f.supply.mag[i], f.supply.reserve[i]), (0, 0));
            }
        }
    }
    #[test]
    fn every_magazine_obeys_reserve_reload_and_swap_cancel() {
        let (m, _, p) = run();
        let eye = p.extend(crate::EYE_OFFSET);
        for i in 0..SHRIKE {
            let mut f = Fight::default();
            f.rack.mounted = i;
            f.rack.draw = i;
            f.burst = i == 1;
            f.want = f.burst;
            f.supply.mag[i] = 0;
            f.supply.reload = true;
            f.supplies(&m, eye);
            assert!(f.supply.loading > 0);
            for _ in 0..LOAD[i] {
                f.supplies(&m, eye)
            }
            assert_eq!((f.supply.mag[i], f.supply.reserve[i]), (CLIP[i], CLIP[i]));
            f.supply.mag[i] = 0;
            f.supply.reserve[i] = 1;
            f.supply.limited = true;
            f.supply.reload = true;
            for _ in 0..=LOAD[i] {
                f.supplies(&m, eye)
            }
            assert_eq!((f.supply.mag[i], f.supply.reserve[i]), (1, 0));
            f.supply.reserve[i] = 2;
            f.supply.reload = true;
            f.supplies(&m, eye);
            f.choose_slot(SHRIKE);
            assert_eq!(
                (f.supply.mag[i], f.supply.reserve[i], f.supply.loading),
                (1, 2, 0)
            );
        }
    }
    #[test]
    fn universal_grapple_latches_from_every_weapon_and_rearms() {
        for i in 0..8 {
            let (m, mut f, mut p) = run();
            f.rack.mounted = i;
            f.rack.draw = i;
            f.burst = i == 1;
            f.want = f.burst;
            f.rack.hook_requested = true;
            let mut slow = false;
            for _ in 0..146 {
                f.tick(&m, &mut p, player());
                slow |= f.supply.slow() < 0.5;
            }
            assert!(slow && p.x > 67. && p.x < 70., "slot {i} {p}");
            assert_eq!(f.rack.hook_cool, 0.);
            assert_eq!(f.supply.mag, CLIP);
        }
    }
    #[test]
    fn eight_alternate_actions_are_independent_of_the_grapple() {
        for i in 0..8 {
            let (m, mut f, mut p) = run();
            f.rack.mounted = i;
            f.rack.draw = i;
            f.burst = i == 1;
            f.want = f.burst;
            if i == 4 {
                f.shots
                    .push(bolt((p + Vec2::X * 10.).extend(crate::EYE_OFFSET)));
            }
            f.supply.alt = i < 6;
            f.guard.input(i == SHRIKE, i == SHRIKE);
            f.supply.aim_held = i == 6;
            f.tick(&m, &mut p, player());
            assert!(f.rack.line.is_none());
            match i {
                0 => {
                    for _ in 0..36 {
                        f.tick(&m, &mut p, player());
                    }
                    assert_eq!(f.serial, 3);
                }
                1 => assert_eq!((f.hp[0], f.supply.mag[1]), (0, 0)),
                2 => assert!(f.supply.pin[0] > 0.75 && f.hp[0] == 1),
                3 | 5 => {
                    assert_eq!(f.rack.projectiles.len(), 1);
                    // The recall target must still be beyond the faster disc.
                    f.centers[0].x = 83.;
                    for _ in 0..16 {
                        f.tick(&m, &mut p, player());
                    }
                    f.supply.alt = true;
                    f.tick(&m, &mut p, player());
                    if i == 3 {
                        assert!(f.rack.projectiles.is_empty())
                    } else {
                        assert_eq!(f.rack.projectiles[0].banks, 1)
                    }
                }
                4 => assert!(f.shots.is_empty() && f.supply.alt_cool[4] > 1.),
                6 => assert!(f.scoped()),
                SHRIKE => {
                    assert!(f.guard.open > 0 && f.guard.cooldown > 0);
                    assert_eq!(f.guard.attempts, 1);
                    assert_eq!(f.supply.mag, CLIP);
                    assert_eq!(p, SPAWN);
                }
                _ => unreachable!(),
            }
        }
    }
    #[test]
    fn a_crate_and_a_perfect_dodge_never_chamber_a_second_rifle_round() {
        for limited in [false, true] {
            let (m, mut f, _) = run();
            f.rack.mounted = 6;
            f.rack.draw = 6;
            f.supply.mag[6] = 0;
            f.supply.limited = limited;
            f.supply.reserve[6] = 1;
            f.supply.mag[1] = 0;
            let at = f.supply.crates[0].unwrap() + Vec3::Z * crate::EYE_OFFSET;
            f.supply.loading = 49;
            f.pay_dodge(at);
            assert_eq!(f.supply.mag[6], 0);
            assert_eq!(f.supply.loading, 49);
            assert_eq!(f.supply.reserve[6], if limited { 2 } else { 1 });
            f.supplies(&m, at);
            assert_eq!((f.supply.loading, f.supply.mag[6]), (48, 0));
            assert_eq!(f.supply.reserve[6], if limited { 3 } else { 1 });
            for _ in 0..48 {
                f.supplies(&m, at);
            }
            assert_eq!(f.supply.mag[6], 1);
            f.supply.paid = false;
            f.pay_dodge(at);
            assert_eq!(f.supply.mag[6], 1);
        }
    }

    #[test]
    fn trestle_single_round_shot_auto_loads_one_and_respects_reserve_and_r() {
        let (map, mut f, _) = run();
        let eye = Vec3::new(500., 500., crate::EYE_OFFSET);
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.supply.limited = true;
        f.supply.mag[6] = 0;
        f.supply.reserve[6] = 1;
        f.trigger = true;
        f.supplies(&map, eye);
        assert_eq!((f.supply.mag[6], f.supply.loading), (0, LOAD[6]));
        for _ in 0..LOAD[6] {
            f.supplies(&map, eye);
        }
        assert_eq!(
            (f.supply.mag[6], f.supply.reserve[6], f.supply.loading),
            (1, 0, 0)
        );

        f.supply.mag[6] = 1;
        f.supply.reload = true;
        f.supplies(&map, eye);
        assert_eq!(f.supply.loading, 0, "R cannot cycle a full chamber");

        f.supply.mag[6] = 0;
        f.supply.reserve[6] = 0;
        f.trigger = true;
        f.supplies(&map, eye);
        assert_eq!((f.supply.mag[6], f.supply.loading), (0, 0));
    }

    #[test]
    fn stowed_trestle_owes_only_its_remaining_ticks_and_never_works_the_bolt_twice() {
        let (m, _, _) = run();
        for elapsed in [1, 21, 28, 33, 68, 110, 117, 125] {
            for away in [8, 193] {
                let mut f = Fight::default();
                f.rack.mounted = 6;
                f.rack.draw = 6;
                f.supply.limited = true;
                f.supply.reserve[6] = 2;
                f.trigger = true;
                f.triggers(&m, EYE, player());
                f.trigger = false;
                f.supplies(&m, EYE);
                for _ in 0..elapsed {
                    f.supplies(&m, EYE);
                }
                let left = LOAD[6] - elapsed;
                assert_eq!(f.supply.loading, left);
                f.choose_slot(SHRIKE);
                for _ in 0..away {
                    f.chamber();
                    f.supplies(&m, EYE);
                    assert_eq!((f.supply.loading, f.supply.rifle_index), (0, left));
                }
                // Also reverse a draw while Trestle is still in hand.
                f.choose_slot(6);
                while f.swap_age + DT < tool::LOCK {
                    f.chamber();
                    f.supplies(&m, EYE);
                    assert_eq!((f.supply.loading, f.supply.mag[6]), (0, 0));
                }
                f.supply.reload = true;
                for remaining in (1..=left).rev() {
                    f.chamber();
                    assert_eq!(f.supply.mag[6], 0);
                    f.supplies(&m, EYE);
                    assert_eq!(f.supply.loading, remaining - 1);
                }
                for cue in [
                    Cue::Eject,
                    Cue::BoltOpen,
                    Cue::Seat,
                    Cue::BoltLock,
                    Cue::Loaded,
                ] {
                    assert_eq!(f.cues.iter().filter(|&&c| c == cue).count(), 1);
                }
                assert_eq!(
                    (f.supply.mag[6], f.supply.reserve[6], f.supply.rifle_index),
                    (1, 1, 0)
                );
                f.supplies(&m, EYE);
                assert_eq!(f.supply.loading, 0);
            }
        }
    }

    #[test]
    fn reloading_a_second_weapon_cannot_spend_or_replace_the_rifle_index() {
        let (map, mut f, _) = run();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.supply.mag[6] = 0;
        f.supply.loading = 52;
        f.choose_slot(3);
        for _ in 0..40 {
            f.chamber();
        }
        f.supply.mag[3] = 1;
        f.supply.reload = true;
        for _ in 0..=LOAD[3] {
            f.supplies(&map, EYE);
        }
        assert_eq!(
            (f.supply.mag[3], f.supply.mag[6], f.supply.rifle_index),
            (4, 0, 52)
        );
        f.choose_slot(6);
        for _ in 0..40 {
            f.chamber();
        }
        f.supplies(&map, EYE);
        assert_eq!(f.supply.loading, 51);
    }
}
