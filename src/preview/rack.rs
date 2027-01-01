//! Selection and combat live on different clocks. The wheel chooses a destination
//! on a real input edge. The arm changes its load only at the bottom of its travel.
use super::*;

pub(super) const SLOTS: usize = 8;
pub(super) const TRAILS: usize = 28;
pub(super) const FLYING: usize = 8;
pub(super) const RINGS: usize = 5;
pub(super) const COOLDOWN: [f32; SLOTS] = [
    FIRE_PERIOD,
    tool::CYCLE,
    16. * DT,
    90. * DT,
    53. * DT,
    47. * DT,
    102. * DT,
    67. * DT,
];
pub(super) const TIPS: [Vec3; SLOTS] = [
    Vec3::new(0., 0., -241.),
    Vec3::new(0., 3., -260.),
    Vec3::new(0., 1., -313.),
    Vec3::new(0., 4., -295.),
    Vec3::new(0., 1., -280.),
    Vec3::new(0., 3., -286.),
    Vec3::new(0., 2., -443.),
    Vec3::new(0., 0., -319.),
];

#[derive(Default)]
pub(super) struct Rack {
    pub mounted: usize,
    pub draw: usize,
    pub fired: usize,
    // Last trigger press caught the barrel on a different surface from
    // the sight. Never let a centre-screen hit bypass a physical wall.
    pub obstructed: bool,
    pub previous: Option<usize>,
    pub hook_requested: bool,
    pub hook_cool: f32,
    pub hook_span: f32,
    pub line: Option<Line>,
    pub projectiles: Vec<Payload>,
    pub trails: Vec<Trail>,
    pub rings: Vec<Ring>,
}
#[derive(Clone, Copy)]
pub(super) struct Trail {
    pub start: Vec3,
    pub end: Vec3,
    pub life: f32,
    pub time: f32,
    pub width: f32,
}
#[derive(Clone, Copy)]
pub(super) struct Ring {
    pub pos: Vec3,
    pub dir: Vec3,
    pub time: f32,
    pub radius: f32,
}
#[derive(Clone, Copy)]
pub(super) struct Payload {
    pub pos: Vec3,
    pub dir: Vec3,
    pub kind: usize,
    pub age: f32,
    pub remaining: f32,
    pub banks: u8,
}
#[derive(Clone, Copy)]
pub(super) struct Line {
    pub end: Vec3,
    pub at: Vec3,
    pub catch: Option<usize>,
    pub age: f32,
    pulled: bool,
    launch: f32,
    home: Option<(Vec3, f32)>,
}
const PULL_WAIT: f32 = 102. * DT;
const MISS_WAIT: f32 = 39. * DT;

impl Rack {
    fn cool(&mut self, time: f32) {
        self.hook_span = time;
        self.hook_cool = time;
    }
    // A long pull cannot spend the cooldown in flight. All exits, including
    // parry and weapon swaps, cross the same boundary exactly once.
    fn finish(&mut self, line: &mut Line) {
        if line.home.is_none() {
            line.home = Some((line.at, line.age));
            self.cool(if line.pulled { PULL_WAIT } else { MISS_WAIT });
        }
    }
    pub(super) fn release(&mut self) {
        if let Some(mut line) = self.line.take() {
            self.finish(&mut line);
        }
        self.hook_requested = false;
    }
    pub(super) fn casting(&self) -> bool {
        self.line.is_some_and(|l| l.home.is_none())
    }
    pub(super) fn spool(&self) -> f32 {
        if self.casting() {
            0.
        } else if self.hook_cool <= 0. {
            1.
        } else {
            sat(1. - self.hook_cool / self.hook_span.max(DT))
        }
    }
    pub(super) fn clear(&mut self) {
        self.release();
        self.projectiles.clear();
    }
    pub(super) fn tick(&mut self) {
        self.hook_cool = if self.hook_cool <= DT + 1e-5 {
            0.
        } else {
            self.hook_cool - DT
        };
        self.trails.retain_mut(|r| {
            r.time += DT;
            r.time < r.life
        });
        self.rings.retain_mut(|r| {
            r.time += DT;
            r.time < 0.24
        });
    }
    pub(super) fn streak(&mut self, start: Vec3, end: Vec3, width: f32, life: f32) {
        if start.distance_squared(end) < 0.001 {
            return;
        }
        if self.trails.len() == TRAILS {
            self.trails.remove(0);
        }
        self.trails.push(Trail {
            start,
            end,
            life,
            width,
            time: 0.,
        });
    }
    pub(super) fn ring(&mut self, pos: Vec3, dir: Vec3, radius: f32) {
        if self.rings.len() == RINGS {
            self.rings.remove(0);
        }
        self.rings.push(Ring {
            pos,
            dir,
            radius,
            time: 0.,
        });
    }
}
impl Fight {
    pub(super) fn weapon_slot(&self) -> usize {
        if self.burst { 1 } else { self.rack.mounted }
    }
    pub(super) fn target_slot(&self) -> usize {
        if self.want { 1 } else { self.rack.draw }
    }
    pub(super) fn slot_before(&self) -> usize {
        if self.target_slot() != self.weapon_slot() {
            self.weapon_slot()
        } else {
            self.rack
                .previous
                .unwrap_or(usize::from(self.weapon_slot() != 1))
        }
    }
    pub(super) fn choose_slot(&mut self, next: usize) {
        if next >= SLOTS || self.ended() || self.paused || self.drill || next == self.target_slot()
        {
            return;
        }
        self.supply.cancel();
        self.aimed_trigger = None;
        self.rack.obstructed = false;
        self.release_scope();
        self.rack.draw = next;
        self.want = next == 1;
        self.rack.hook_requested = false;
        if let Some(mut line) = self.rack.line.take() {
            self.rack.finish(&mut line);
            self.rack.line = Some(line);
        }
        // Rapid notches retarget the current descent. During a draw, reverse
        // from the current wrist height instead of popping back to the sight.
        if self.swap_age >= 0.117 {
            self.swap_age = (tool::LOCK - self.swap_age).clamp(0., tool::LOCK - 0.125) * 0.115
                / (tool::LOCK - 0.125);
            self.cues.push(Cue::Swap);
        }
    }
    pub(super) fn tip(&self) -> Vec3 {
        TIPS[self.weapon_slot()]
    }
    fn origin(&self, eye: Vec3, aim: Vec3, local: Vec3) -> Vec3 {
        let pose = rig::weapon_pose(self, false, aim.xy().normalize_or_zero()).transform;
        Transform::from_translation(eye)
            .looking_to(aim, Vec3::Z)
            .transform_point(pose.transform_point(local))
    }
    pub(super) fn haul(&mut self, map: &Map, p: &mut Vec2, c: Control) {
        let requested = std::mem::take(&mut self.rack.hook_requested);
        if !requested && self.rack.line.is_none() {
            return;
        }
        let eye = self.player_eye(map, *p, c.eye);
        let aim = c.front.extend(c.pitch).normalize_or_zero();
        let hand = Transform::from_translation(eye).looking_to(aim, Vec3::Z);
        let muzzle = hand.transform_point(wrist::port(0.));
        if requested
            && !self.drill
            && self.swap_age >= tool::LOCK
            && self.rack.hook_cool <= 1e-5
            && self.rack.line.is_none()
        {
            let (mut end, hit, wall) = self.trace_round(map, eye, aim, 39.);
            let mut attach = hit.map(|(i, _)| i);
            let mut solid = wall || hit.is_some();
            if trace::surface(map, eye, muzzle).is_some() {
                self.rack.cool(20. * DT);
                return;
            }
            if let Some(t) = trace::surface(map, muzzle, end) {
                end = muzzle.lerp(end, t);
                attach = None;
                solid = true;
            }
            let distance = end.distance(muzzle);
            let mut shoot = Line {
                pulled: false,
                end,
                at: muzzle,
                catch: attach,
                age: 0.,
                launch: (distance / 192.).clamp(0.042, 0.205),
                home: None,
            };
            if !solid || end.xy().distance(*p) < 2.5 {
                shoot.launch = -shoot.launch;
            }
            self.rack.line = Some(shoot);
            self.cues.push(Cue::Winch);
        }
        let Some(mut line) = self.rack.line.take() else {
            return;
        };
        let prev = line.age;
        line.age += DT;
        let muzzle = hand.transform_point(wrist::port(line.age));
        if let Some(i) = line.catch {
            if self.active(i) {
                line.end = self.centers[i]
            } else {
                self.rack.finish(&mut line);
            }
        }
        let travel = line.launch.abs();
        if let Some((from, age)) = line.home {
            let u = (line.age - age) / 0.106;
            if u >= 1. {
                return;
            }
            line.at = from.lerp(muzzle, ease(u));
        } else if line.age < travel {
            let next = muzzle.lerp(line.end, line.age / travel);
            if let Some(t) = trace::surface(map, line.at, next) {
                line.at = line.at.lerp(next, t);
                self.rack.finish(&mut line)
            } else {
                line.at = next;
            }
        } else {
            line.at = line.end;
            let d = line.end.xy() - *p;
            let len = d.length();
            let gap = if line.catch.is_some() { 4.3 } else { 2.1 };
            let stop = eye.lerp(line.end, 0.997);
            if line.launch < 0.
                || self.dash_age < BURST
                || len <= gap
                || line.age > travel + 0.52
                || trace::surface(map, eye, stop).is_some()
                || trace::surface(map, muzzle, stop).is_some()
            {
                self.rack.finish(&mut line);
            } else {
                line.pulled = true;
                if prev < travel {
                    if line.catch.is_some() {
                        self.supply.flash(supply::Flash::Latch, 0);
                    }
                    self.fx.burst(line.end, self.serial, fx::Kind::Hit);
                    self.cues.push(Cue::CatchLine);
                    self.started = true;
                    self.steam.armed = self.route.sheet.vent.is_some();
                }
                let old = *p;
                let stride = (len - gap).min(76. * DT);
                *p = self.walk(map, *p, d.normalize_or_zero() * stride);
                if old.distance(*p) < stride * 0.25 || len - gap <= stride + 0.01 {
                    self.rack.finish(&mut line);
                }
            }
        }
        self.rack.line = Some(line);
    }
    fn hit_machine(&mut self, i: usize, at: Vec3, eye: Vec3, count: usize) {
        if !self.active(i) {
            return;
        }
        self.contact[i] = at;
        self.fx
            .burst(at, self.serial.wrapping_add(i as u32), fx::Kind::Hit);
        for _ in 0..count {
            self.strike(i, at.distance(eye));
        }
    }
    fn impact(&mut self, map: &Map, eye: Vec3, at: Vec3, dir: Vec3, direct: Option<usize>) {
        let center = at - dir * 0.045;
        self.fx.burst(center, self.serial, fx::Kind::Shatter);
        self.rack.ring(center, dir, 6.8);
        self.cues.push(Cue::Blast);
        self.furnace_jump(map, eye, center);
        let mut landed = false;
        for i in 0..3 {
            let to = self.centers[i];
            let distance = to.distance(center);
            if !self.active(i)
                || (direct != Some(i)
                    && (distance > 9.6 || trace::surface(map, center, to).is_some()))
            {
                continue;
            }
            let damage = if direct == Some(i) || distance < 4.2 {
                3
            } else if distance < 7. {
                2
            } else {
                1
            };
            self.hit_machine(i, if direct == Some(i) { at } else { to }, eye, damage);
            landed = true;
        }
        self.landed = self.landed.saturating_add(u32::from(landed));
    }
    pub(super) fn ordnance(&mut self, map: &Map, eye: Vec3) {
        let mut i = 0;
        while i < self.rack.projectiles.len() {
            let mut a = self.rack.projectiles[i];
            let rocket = a.kind == 3;
            let step = a.remaining.min(if rocket { 98. * DT } else { 152. * DT });
            let (point, victim, wall) = self.trace_round(map, a.pos, a.dir, step);
            let prev = a.pos;
            a.pos = point;
            a.age += DT;
            a.remaining -= point.distance(prev);
            if matches!(a.kind, 3 | 5) && self.intercept(map, prev, point) {
                self.rack.projectiles.swap_remove(i);
                continue;
            }
            if rocket && (wall || victim.is_some() || a.remaining < 1e-4) {
                self.impact(map, eye, point, a.dir, victim.map(|(i, _)| i));
            } else if let Some((target, _)) = victim {
                // Bellows returns are interceptions. Only its initial cone
                // counts towards gun accuracy, regardless of bolts returned.
                if a.kind != 7 {
                    self.landed = self.landed.saturating_add(1);
                }
                self.hit_machine(target, point, eye, if a.banks == 0 { 2 } else { 3 });
            } else if !rocket && wall && a.banks < 3 && a.remaining > 0.1 {
                let normal = surface_normal(map, prev, a.dir, step, point);
                let reflected = a.dir.reflect(normal).normalize_or_zero();
                // A corner or a stair riser can have two simultaneous
                // contacts. Do not spend later banks outside the map.
                let next = point + reflected * 0.032;
                a.dir = if trace::surface(map, next, next).is_none() {
                    reflected
                } else {
                    -a.dir
                };
                a.pos += a.dir * 0.032;
                if trace::surface(map, a.pos, a.pos).is_some() {
                    self.rack.projectiles.swap_remove(i);
                    continue;
                }
                a.banks += 1;
                self.fx.burst(a.pos, self.serial, fx::Kind::Miss);
                self.cues.push(Cue::CatchLine);
                self.rack.projectiles[i] = a;
                i += 1;
                continue;
            } else if !wall && a.remaining > 1e-4 {
                self.rack.projectiles[i] = a;
                i += 1;
                continue;
            } else {
                self.fx
                    .burst(point - a.dir * 0.05, self.serial, fx::Kind::Miss);
            }
            self.rack.projectiles.remove(i);
        }
    }

    pub(super) fn discharge(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        let kind = self.weapon_slot();
        self.fire = COOLDOWN[kind];
        if kind == 6 {
            // Drop the optic on the same frame as the shot. Preserve the
            // physical hold separately so releasing during the bolt works.
            self.supply.braced = 0.;
        }
        self.cues.push(Cue::Load(kind));
        self.muzzle = self.origin(eye, aim, self.tip());
        self.streak = 0.;
        let (sight, mut victim, mut wall) = self.trace_round(map, eye, aim, 220.);
        let blocked = trace::surface(map, eye, self.muzzle);
        if let Some(t) = blocked {
            self.rack.obstructed = true;
            self.muzzle = eye.lerp(self.muzzle, t);
            self.aim_end = self.muzzle;
            self.fx
                .burst(self.muzzle - aim * 0.05, self.serial, fx::Kind::Miss);
            if kind == 3 {
                self.impact(map, eye, self.muzzle, aim, None);
            }
            return;
        }
        if matches!(kind, 2 | 4 | 6) && self.trick_shot(map, eye, aim) {
            return;
        }
        let source = self.muzzle;
        let dir = (sight - source).normalize_or_zero();
        self.aim_end = sight;
        if let Some(t) = trace::surface(map, source, sight) {
            self.aim_end = source.lerp(sight, t);
            // Rockets and discs follow the rail after launch. A wall
            // beyond the muzzle may be intentional on a bank shot.
            self.rack.obstructed = matches!(kind, 2 | 4) && victim.is_some();
            victim = None;
            wall = true;
        }
        let dest = self.aim_end;
        let mut landed = false;
        match kind {
            2 => {
                // Alternating feed. A short thick streak carries a single fast spike.
                self.rack.streak(source, dest, 0.048, 0.07);
                if let Some((i, _)) = victim {
                    if self.supply.rivet {
                        self.supply.pin[i] = 0.82;
                        if self.hunt.id[i] == 9 {
                            self.hunt.actors[i].locked = false;
                            self.hunt.actors[i].ray = None;
                        }
                        self.rack.ring(dest, dir, 1.9);
                        self.timers[i] = self.timers[i].max(0.61);
                    }
                    self.hit_machine(i, dest, eye, if self.supply.rivet { 2 } else { 1 });
                    landed = true;
                } else if wall {
                    self.fx
                        .burst(dest - dir * 0.045, self.serial, fx::Kind::Miss);
                }
            }
            3 | 5 => {
                if self.rack.projectiles.len() < FLYING {
                    self.rack.projectiles.push(Payload {
                        kind,
                        pos: source,
                        dir: if dir.dot(aim) < 0.2 { aim } else { dir },
                        age: 0.,
                        banks: 0,
                        remaining: if kind == 3 { 95. } else { 116. },
                    });
                }
            }
            4 => {
                self.arc(source, dest);
                if let Some((mut i, _)) = victim {
                    let mut at = dest;
                    let mut seen = [false; 3];
                    for j in 0..3 {
                        seen[i] = true;
                        landed = true;
                        self.hit_machine(i, at, eye, if j == 0 { 2 } else { 1 });
                        let a = self.centers[i];
                        let next = (0..3)
                            .filter(|&k| !seen[k] && self.active(k))
                            .map(|k| (k, a.distance(self.centers[k])))
                            .filter(|&(k, d)| {
                                d <= 21.5 && trace::surface(map, a, self.centers[k]).is_none()
                            })
                            .min_by(|a, b| a.1.total_cmp(&b.1));
                        let Some((k, _)) = next else { break };
                        i = k;
                        at = self.centers[i];
                        self.arc(a, at);
                    }
                } else if wall {
                    self.fx
                        .burst(dest - aim * 0.06, self.serial, fx::Kind::Miss);
                }
            }
            6 => {
                // Penetration stops on the first piece of architecture. Both the
                // offset muzzle line and the reticle must be clear for each hit.
                let range = 220.;
                let max = trace::surface(map, eye, eye + aim * range).unwrap_or(1.) * range;
                let end = eye + aim * max;
                let rail = source.lerp(end, trace::surface(map, source, end).unwrap_or(1.));
                self.aim_end = rail;
                self.rack.streak(source, rail, 0.094, 0.235);
                self.rack.ring(source + aim * 1.65, aim, 1.3);
                for i in 0..3 {
                    if !self.active(i) {
                        continue;
                    }
                    // A tall sentry's pupil can sit outside its forgiving body
                    // sphere. Test the live model once on an actual rifle shot.
                    let head = self.head_contact(i, eye, aim);
                    let Some(t) = head.or_else(|| self.sight(i, eye, aim)) else {
                        continue;
                    };
                    let at = eye + t * aim;
                    if t >= max || !trace::body_exposed(map, at, self.centers[i]) {
                        continue;
                    }
                    if t > (rail - eye).dot(aim) || trace::surface(map, source, at).is_some() {
                        self.rack.obstructed = true;
                    } else {
                        let hp = self.hp[i];
                        self.hit_machine(i, at, eye, 3);
                        if head.is_some() && self.hp[i] < hp {
                            self.cues.push(Cue::Headshot);
                        }
                        self.rack.ring(at, aim, 1.6);
                        landed = true;
                    }
                }
                if !landed && max < range {
                    self.fx
                        .burst(rail - aim * 0.06, self.serial, fx::Kind::Miss);
                }
            }
            7 => {
                let inside = |at: Vec3| {
                    let v = at - eye;
                    let d = v.length();
                    d < 17.5
                        && v.dot(aim) > 0.735 * d
                        && trace::surface(map, source, at).is_none()
                        && trace::surface(map, eye, at).is_none()
                };
                for i in 0..3 {
                    let at = self.centers[i];
                    if self.active(i) && inside(at) {
                        self.hit_machine(i, at, eye, if at.distance(eye) < 8.3 { 3 } else { 2 });
                        landed = true;
                    }
                }
                // Reflected bolts are real projectiles and never earn a timed parry.
                for j in (0..self.shots.len()).rev() {
                    let b = self.shots[j];
                    if self.rack.projectiles.len() < FLYING && b.dir.dot(aim) < 0. && inside(b.pos)
                    {
                        self.shots.remove(j);
                        self.rack.projectiles.push(Payload {
                            kind: 7,
                            pos: b.pos,
                            dir: -b.dir,
                            age: 0.,
                            remaining: 66.,
                            banks: 3,
                        });
                        self.fx.burst(b.pos, self.serial, fx::Kind::Hit);
                    }
                }
                let reach = trace::surface(map, source, source + aim * 14.).unwrap_or(1.) * 14.;
                for t in [0.2, 0.46, 0.84] {
                    self.rack
                        .ring(source + aim * (reach * t), aim, reach * t * 0.48);
                }
            }
            _ => unreachable!(),
        }
        self.rack.obstructed &= !landed;
        self.landed = self.landed.saturating_add(u32::from(landed));
    }
    fn arc(&mut self, a: Vec3, b: Vec3) {
        let axis = (b - a).normalize_or_zero();
        let right = axis.cross(Vec3::Z).normalize_or_zero();
        let up = right.cross(axis);
        let width = (a.distance(b) * 0.041).min(1.12);
        let mut prev = a;
        for i in 1..=7 {
            let at = if i == 7 {
                b
            } else {
                let (s, c) = (i as f32 * 2.39 + self.serial as f32 * 0.83).sin_cos();
                a.lerp(b, i as f32 / 7.) + (s * right + c * up) * width
            };
            self.rack.streak(prev, at, 0.062, 0.155);
            prev = at;
        }
    }
}

fn surface_normal(map: &Map, from: Vec3, dir: Vec3, distance: f32, point: Vec3) -> Vec3 {
    // Match the exact contacted edge even when a wall runs diagonally.
    let delta = dir * distance;
    for s in &map.sectors {
        for wall in s
            .walls
            .iter()
            .chain(s.obstacles.iter().flat_map(|o| o.edges.iter()))
        {
            if let Some(t) = ray::edge_hit(from.xy(), delta.xy(), wall, map)
                && (from + delta * t).distance_squared(point) < 0.000001
            {
                let edge = map.vertices[wall.end_idx] - map.vertices[wall.start_idx];
                return edge.perp().normalize_or_zero().extend(0.);
            }
        }
    }
    Vec3::Z
}

pub(super) const MOVES: [&str; 8] = [
    "FAN", "CHOKE", "PIN", "FUSE", "GROUND", "RECALL", "SCOPE", "KICK",
];
impl Fight {
    // Tangent of the cone half-angle. Share it with the sight. At 120 Hz
    // the stride filter drops below a quarter in ten ticks after a stop.
    pub(super) fn rifle_spread(&self) -> f32 {
        if self.weapon_slot() != 6 {
            return 0.;
        }
        let loose = 1. - ease(self.supply.braced / supply::SETTLE);
        let movement = if self.flight.airborne()
            && self.scoped()
            && self.supply.aim_held
            && self.flight.focus_left() > 0.
        {
            // A settled sight during the brass arc should reward lining
            // up a moving eye. Ordinary jumping spread returns at zero.
            0.002 + 0.027 * loose
        } else if self.flight.airborne() {
            0.029
        } else if self.dash_age < BURST || self.flight.sliding() {
            0.019
        } else {
            0.013 * ease((self.run - 0.25) / 0.75)
        };
        movement + 0.032 * loose
    }

    pub(super) fn press_fire(&mut self, aim: Vec3) {
        if self.trigger {
            return;
        }
        // At 32% speed a render frame can contain no combat step. Keep
        // the sight sample even if RMB is released before the next tick.
        // Ammo, obstruction and damage still resolve on the combat clock.
        self.aimed_trigger = self.scoped().then(|| self.rifle_direction(aim));
        self.trigger = true;
    }

    fn rifle_direction(&self, aim: Vec3) -> Vec3 {
        let spread = self.rifle_spread();
        if spread == 0. {
            return aim;
        }
        // One repeatable sample per discharge. A pause or a different
        // display rate must never reroll a rifle shot.
        let seed = self.serial.wrapping_add(1).wrapping_mul(0x9e37_79b9);
        let turn = (seed >> 16) as f32 * (std::f32::consts::TAU / 65536.);
        let radius = (((seed & 0xffff) as f32 + 0.5) / 65536.).sqrt() * spread;
        let side = Vec3::Z.cross(aim).try_normalize().unwrap_or(Vec3::Y);
        let up = aim.cross(side);
        (aim + (side * turn.cos() + up * turn.sin()) * radius).normalize_or_zero()
    }

    /// A secondary press is consumed only once even on a long render frame.
    /// F operates the cable separately from either trigger and any magazine.
    pub(super) fn triggers(&mut self, map: &Map, eye: Vec3, c: Control) {
        let i = self.weapon_slot();
        let held = c.hold || self.trigger;
        let alt = std::mem::take(&mut self.supply.alt);
        if self.drill || self.ended() || self.swap_age < tool::LOCK {
            return;
        }
        let aim = c.front.extend(c.pitch).normalize_or_zero();
        if alt && self.supply.alt_cool[i] <= 0. {
            match i {
                3 if self.rack.projectiles.iter().any(|a| a.kind == 3) => {
                    // A second squeeze bursts the oldest rocket where it is.
                    let j = self
                        .rack
                        .projectiles
                        .iter()
                        .position(|a| a.kind == 3)
                        .unwrap();
                    let a = self.rack.projectiles.remove(j);
                    self.impact(map, eye, a.pos, a.dir, None);
                    self.supply.alt_cool[i] = 0.22;
                    return;
                }
                4 => {
                    let mut n = 0;
                    for k in (0..self.shots.len()).rev() {
                        let p = self.shots[k].pos;
                        if p.distance(eye) < 16. && trace::surface(map, eye, p).is_none() {
                            self.shots.remove(k);
                            self.arc(eye + aim * 0.4 - Vec3::Z * 0.18, p);
                            self.fx.burst(p, self.serial, fx::Kind::Hit);
                            n += 1;
                        }
                    }
                    if n > 0 {
                        self.rack.ring(eye + aim, aim, 6.);
                        self.cues.push(Cue::Load(4));
                        self.supply.alt_cool[i] = 1.7;
                    }
                    return;
                }
                5 if self.rack.projectiles.iter().any(|a| a.kind == 5) => {
                    let at = self.trace_round(map, eye, aim, 70.).0;
                    for a in &mut self.rack.projectiles {
                        if a.kind == 5 && a.pos.distance(at) > 0.1 {
                            a.dir = (at - a.pos).normalize();
                            a.banks = a.banks.max(1);
                        }
                    }
                    self.cues.push(Cue::CatchLine);
                    self.supply.alt_cool[i] = 0.27;
                    return;
                }
                7 => {
                    if self.dash_age >= BURST
                        && let Some(dir) = self.contact_dash(map, eye.xy(), -c.front)
                    {
                        self.mark_risk(map, eye);
                        self.burst_impulse(dir);
                        self.rack.ring(eye + aim * 1.1, aim, 4.2);
                        self.cues.push(Cue::Load(7));
                        self.supply.alt_cool[i] = 1.1;
                    }
                    return;
                }
                _ => {}
            }
        }
        let special = alt && self.supply.alt_cool[i] <= 0. && matches!(i, 0..=3 | 5);
        if self.fire > 1e-5
            || self.supply.loading != 0
            || !(held || special || self.supply.burst > 0)
        {
            return;
        }
        let cost = if special && i == 1 {
            2
        } else if special && i == 2 {
            3
        } else {
            1
        };
        if self.supply.mag[i] < cost {
            self.supply.burst = 0;
            if self.supply.age > 0.34 || self.supply.flash != supply::Flash::Empty {
                self.supply.reload = true;
            }
            return;
        }
        self.supply.mag[i] -= cost;
        if i == 1 {
            self.choir.spent |= ((1 << cost) - 1) << self.supply.mag[1];
        }
        self.supply.seated = 0.;
        if special && i == 0 {
            self.supply.burst = self.supply.mag[0].min(2);
        } else {
            self.supply.burst = self.supply.burst.saturating_sub(1);
        }
        self.supply.tight = special && i == 1;
        self.supply.rivet = special && i == 2;
        let round = if i == 6 {
            self.aimed_trigger
                .take()
                .unwrap_or_else(|| self.rifle_direction(aim))
        } else {
            aim
        };
        self.shoot(map, eye, round);
        if c.hold && self.supply.mag[i] == 0 {
            self.supply.reload = true;
        }
        self.supply.tight = false;
        self.supply.rivet = false;
        if self.supply.burst != 0 {
            self.fire = 6. * DT;
        }
        if special {
            self.supply.alt_cool[i] = [0.8, 0.84, 1., 0.12, 0., 0.12, 0., 0.][i];
            if i == 1 {
                self.fire = 0.82;
                self.rack.ring(self.muzzle, aim, 0.84);
            }
            if i == 2 {
                self.fire = 0.39;
            }
        }
        self.steam.armed = self.route.sheet.vent.is_some();
    }
}
