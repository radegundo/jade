//! Footwork in the fixed combat step. XY displacement always uses Fight::walk
//! so even the fastest hop still hits walls and trips the right pressure plates.
use super::*;

mod traction;

const AIR_FOCUS: f64 = 1.20;
const LIFT_DELAY: f64 = 0.15;
const FOCUS_RATE: f64 = 0.32;
const GRAVITY: f32 = 56.;
const TAKEOFF: f32 = 17.5;
const BUFFER: u8 = 14;
const LANDING: u8 = 12;
const SKID: u8 = 55;
const MAX_EXTRA: f32 = 22.;

#[derive(Default)]
pub(super) struct Flight {
    pub(super) height: f32,
    // Feet above the local ramp while standing on a boxcar. Height and
    // jump/focus budgets stay relative to this support, even as it changes.
    pub(super) deck: f32,
    pub(super) up: f32,
    pub(super) wall: Vec2,
    crouch: f32,
    lift: u8,
    pub(super) jumped_twice: bool,
    focus_used: f64,
    takeoff_age: f64,
    pub(super) aimed_aloft: bool,
    down: bool,
    skid_requested: bool,
    remaining: u8,
    wait: u8,
    scrape: u8,
    grace: u8,
    // Real swept displacement, including the stride that led into a catch.
    // Once the line lets go this becomes the starting velocity for air control.
    pub(super) velocity: Vec2,
    pub(super) coasting: bool,
    pub(super) recent_leap: u8,
    drift: Vec2,
    extra: f32,
    facing: Vec2,
    pub(super) spring: f32,
}
impl Flight {
    pub(super) fn input(&mut self, leap: bool, skid: bool, held: bool) {
        if leap {
            self.lift = BUFFER;
        }
        self.skid_requested |= skid;
        self.down = held;
    }
    pub(super) fn interrupt(&mut self) {
        self.lift = 0;
        self.down = false;
        self.remaining = 0;
        self.skid_requested = false;
        self.wall = Vec2::ZERO;
    }
    pub(super) fn airborne(&self) -> bool {
        self.height > 0. || self.up > 0.
    }
    fn landed(&mut self) {
        self.jumped_twice = false;
        self.focus_used = 0.;
        self.takeoff_age = 0.;
        self.aimed_aloft = false;
    }
    pub(super) fn focus_left(&self) -> f32 {
        (1. - self.focus_used / AIR_FOCUS).clamp(0., 1.) as f32
    }
    pub(super) fn sliding(&self) -> bool {
        self.remaining > 0 || self.wall != Vec2::ZERO
    }
    pub(super) fn offset(&self) -> f32 {
        self.deck + self.height - 0.72 * self.crouch
    }
    // Reserve room for the head and the near plane under station awnings.
    // Count the footprint as well as the centre to avoid seeing through trim.
    fn clearance(&self, map: &Map, p: Vec2) -> f32 {
        let Some(k) = crate::map::find_player_sector(p, map) else {
            return 0.;
        };
        let sector = &map.sectors[k];
        let eye = crate::map::combat_eye(p, map).unwrap_or(sector.floor_height + crate::EYE_OFFSET);
        // A bridge is a ceiling while underneath and support while on top.
        // Compare world heights, including ramps, before the next jump step.
        let feet = eye - crate::EYE_OFFSET + self.deck + self.height;
        let mut roof = sector.ceiling_height;
        let nearby = |e: &crate::map::LineDef| {
            let a = *e.start(&map.vertices);
            let d = *e.end(&map.vertices) - a;
            let near = a + d * sat(d.dot(p - a) / d.length_squared().max(1e-8));
            p.distance_squared(near) < (collision::CLEARANCE - 0.0001).powi(2)
        };
        for w in &sector.walls {
            if let Some(to) = collision::passage(map, sector, w)
                && nearby(w)
            {
                roof = roof.min(map.sectors[to].ceiling_height);
            }
        }
        for o in &sector.obstacles {
            if feet + 0.0001 < o.top
                && o.bottom >= eye
                && o.bottom < roof
                && (crate::map::inside_loop(p, &o.edges, &map.vertices)
                    || o.edges.iter().any(nearby))
            {
                roof = o.bottom;
            }
        }
        (roof - eye - 0.24).max(0.)
    }
    // Clip the same disc as walking against the *upper* half of a portal
    // and the fascias of suspended structures before observing any gates.
    // Test the axes separately so a blocked pull can still slide sideways.
    pub(super) fn clip_axis(&self, map: &Map, p: Vec2, delta: Vec2, tops: bool) -> Vec2 {
        if (!self.airborne() && self.deck == 0.) || delta == Vec2::ZERO {
            return delta;
        }
        let head = crate::map::combat_eye(p, map).unwrap_or(crate::EYE_OFFSET)
            + self.deck
            + self.height
            + 0.24;
        let feet = head - crate::EYE_OFFSET - 0.24;
        let mut limit = 1.0_f32;
        let mut clip = |w: &crate::map::LineDef| {
            limit = limit.min(collision::approach(
                p,
                delta,
                *w.start(&map.vertices),
                *w.end(&map.vertices),
            ));
        };
        for s in &map.sectors {
            for w in &s.walls {
                if let Some(to) = collision::passage(map, s, w)
                    && head > map.sectors[to].ceiling_height + 0.0001
                    && head <= s.ceiling_height + 0.0001
                {
                    clip(w);
                }
            }
            for o in &s.obstacles {
                if o.bottom >= s.floor_height + crate::EYE_OFFSET
                    && head > o.bottom + 0.0001
                    && (!tops || feet + 0.0001 < o.top)
                {
                    for w in &o.edges {
                        clip(w);
                    }
                }
            }
        }
        delta * limit
    }
    pub(super) fn pass_height(&self, map: &Map, p: Vec2, tops: bool) -> f32 {
        if !tops || (!self.airborne() && self.deck == 0.) {
            return f32::NEG_INFINITY;
        }
        crate::map::combat_eye(p, map).unwrap_or(crate::EYE_OFFSET) - crate::EYE_OFFSET
            + self.deck
            + self.height
            + 0.0001
    }
    // A lip can support the player's disc, even before its centre crosses.
    // Match the rounded sweep, leaving a tiny gap at exactly one radius so
    // a stationary jump against a wall never hoists the player onto it.
    pub(super) fn support(map: &Map, p: Vec2, feet: f32) -> f32 {
        let Some(k) = crate::map::find_player_sector(p, map) else {
            return 0.;
        };
        let s = &map.sectors[k];
        s.obstacles
            .iter()
            .filter(|o| {
                o.top <= feet + 0.0001
                    && (crate::map::inside_loop(p, &o.edges, &map.vertices)
                        || o.edges.iter().any(|e| {
                            let a = *e.start(&map.vertices);
                            let d = *e.end(&map.vertices) - a;
                            let near = a + d * sat(d.dot(p - a) / d.length_squared().max(1e-8));
                            p.distance_squared(near) < (collision::CLEARANCE - 0.0001).powi(2)
                        }))
            })
            .fold(s.floor_height, |h, o| h.max(o.top))
    }
    pub(super) fn follow_floor(&mut self, map: &Map, from: Vec2, to: Vec2, tops: bool) {
        if from == to || (!self.airborne() && self.deck == 0.) {
            return;
        }
        if let (Some(a), Some(b)) = (
            crate::map::combat_eye(from, map),
            crate::map::combat_eye(to, map),
        ) {
            let absolute = a - crate::EYE_OFFSET + self.deck + self.height;
            if tops {
                let was_on_top = self.deck > 0. && !self.airborne();
                let floor = b - crate::EYE_OFFSET;
                // (floor + 1.6) - 1.6 need not recover the exact floor.
                // A few ulps must not hold the compass in rooftop mode.
                let raised = Self::support(map, to, absolute) - floor;
                self.deck = if raised > 0.0001 { raised } else { 0. };
                // Falling off the far side must preserve world height, not
                // teleport the player to the track or give a free landing.
                self.height = (absolute - floor - self.deck).max(0.);
                if self.up <= 0. && self.height < 0.0001 {
                    self.height = 0.;
                }
                if was_on_top && self.airborne() {
                    self.remaining = 0;
                }
            } else {
                self.height = (self.height + (a - b)).max(0.);
            }
            if self.height == 0. && self.up < 0. {
                self.up = 0.;
                self.wall = Vec2::ZERO;
                self.grace = LANDING;
                self.landed();
            }
        }
    }
    // Use the nearest point of each solid segment, including the rounded
    // corners of pillars. Only the solid part of a doorway can catch a player.
    fn wall_normal(map: &Map, p: Vec2, feet: f32, wish: Vec2) -> Vec2 {
        // Same player radius as collision::walk. The small skin absorbs
        // contact rounding without granting coyote time for a wall dash.
        const SKIN: f32 = collision::CLEARANCE + 0.002;
        let mut normal = Vec2::ZERO;
        let mut best = f32::NEG_INFINITY;
        let mut consider = |a: Vec2, b: Vec2| {
            let d = b - a;
            let near = a + d * sat(d.dot(p - a) / d.length_squared().max(1e-8));
            let out = p - near;
            if out.length_squared() <= SKIN * SKIN {
                let n = out.normalize_or_zero();
                let score = -wish.dot(n);
                if n != Vec2::ZERO && score > best {
                    best = score;
                    normal = n;
                }
            }
        };
        for s in &map.sectors {
            if feet >= s.ceiling_height || feet + crate::EYE_OFFSET < s.floor_height {
                continue;
            }
            for w in &s.walls {
                if collision::passage(map, s, w).is_none_or(|to| {
                    feet + crate::EYE_OFFSET + 0.24 > map.sectors[to].ceiling_height + 0.0001
                }) {
                    consider(*w.start(&map.vertices), *w.end(&map.vertices));
                }
                if let Some(stairs) = crate::stairs::Flight::from_below(map, s, w) {
                    for (a, b) in stairs.sides() {
                        consider(a, b);
                    }
                }
            }
            for o in &s.obstacles {
                if o.top > feet
                    && o.bottom < feet + crate::EYE_OFFSET
                    && o.bottom < s.floor_height + crate::EYE_OFFSET
                {
                    for w in &o.edges {
                        consider(*w.start(&map.vertices), *w.end(&map.vertices));
                    }
                }
            }
        }
        normal
    }
    fn coast(&mut self, wish: Vec2) -> Vec2 {
        let velocity = self.velocity;
        let speed = velocity.length();
        let airborne = self.airborne();
        let desired = if airborne && speed > RUN_SPEED && wish != Vec2::ZERO {
            wish * (speed - 12. * DT).max(RUN_SPEED)
        } else {
            wish * RUN_SPEED
        };
        // Ease the whole velocity towards the new heading. In particular,
        // releasing the keys in midair must not throw away the swing.
        let rate = if !airborne {
            200.
        } else if wish == Vec2::ZERO {
            10.
        } else if wish.dot(velocity) < 0. {
            135.
        } else {
            75.
        };
        let change = desired - velocity;
        if change.length() <= rate * DT && desired.length() <= RUN_SPEED + 0.001 {
            self.coasting = false;
        }
        velocity + change.clamp_length_max(rate * DT)
    }
    fn slide_power(&self) -> f32 {
        ease(f32::from(self.remaining) / f32::from(SKID))
    }
    fn takeoff(&mut self, wish: Vec2, carry: f32) {
        let skid = self.remaining > 0;
        let chained = self.grace > 0 && wish != Vec2::ZERO && self.drift.dot(wish) > 0.3;
        let last = if chained { self.extra + 4.5 } else { 0. };
        self.up = TAKEOFF;
        self.spring = -0.65;
        self.lift = 0;
        self.grace = 0;
        self.drift = if skid { self.facing } else { wish };
        self.extra = last
            .max(20. * self.slide_power())
            .max(carry * 18.)
            .min(MAX_EXTRA);
        self.remaining = 0;
        self.skid_requested = false;
        self.crouch = 0.;
    }
}
impl Fight {
    /// Only a new aim press after takeoff arms the timer. A live scope on
    /// landing stays zoomed but is no longer armed for the next jump.
    pub(super) fn begin_scope(&mut self) {
        if !self.supply.aim_held {
            self.flight.aimed_aloft = self.flight.airborne();
            self.supply.aim_held = true;
        }
    }

    pub(super) fn focus_ring(&self) -> bool {
        self.supply.loading == 0
            && self.flight.aimed_aloft
            && self.flight.airborne()
            && self.flight.takeoff_age + 1e-8 >= LIFT_DELAY
            && self.supply.aim_held
            && self.scoped()
    }

    /// Spend real seconds only while looking through live glass. A partial
    /// last frame returns to normal speed for the remainder of that frame.
    pub(super) fn combat_delta(&mut self, real: f64, wheel: bool) -> f64 {
        if self.paused {
            return 0.;
        }
        let dt = real.clamp(0., 0.25);
        let wait = (LIFT_DELAY - self.flight.takeoff_age).clamp(0., dt);
        if self.flight.airborne() {
            self.flight.takeoff_age = (self.flight.takeoff_age + dt).min(LIFT_DELAY);
        }
        if wheel {
            return dt * 0.18;
        }
        let rate = self.supply.slow();
        if self.focus_ring() {
            let time = (AIR_FOCUS - self.flight.focus_used).clamp(0., dt - wait);
            self.flight.focus_used += time;
            if self.flight.focus_used + 1e-8 >= AIR_FOCUS {
                self.flight.focus_used = AIR_FOCUS;
            }
            return time * rate.min(FOCUS_RATE) + (dt - time) * rate;
        }
        dt * rate
    }

    // Contact comes from the live projectile, including the remote fuse.
    // Test cover from the air side of the impact: starting inside a wall
    // would reject even a point-blank blast on the player's own side.
    pub(super) fn furnace_jump(&mut self, map: &Map, eye: Vec3, center: Vec3) {
        const RADIUS: f32 = 6.4;
        let delta = eye - center;
        let distance = delta.distance(Vec3::Z * 1.1);
        if distance >= RADIUS || trace::surface(map, center, eye).is_some() {
            return;
        }
        let strength = 1. - distance / RADIUS;
        if self.impulse(map, eye, delta.xy(), 15. + 12. * strength, 20) {
            let f = &mut self.flight;
            f.coasting = false;
            let thrust = 9. + 15. * strength;
            let kick = delta.xy().normalize_or_zero() * thrust + f.drift * f.extra * 0.35;
            f.drift = kick.normalize_or_zero();
            f.extra = kick.length().min(MAX_EXTRA);
        }
    }

    // One damage event and one vertical takeoff. Only a surviving player
    // with room to move receives the weapon's horizontal impulse.
    fn impulse(&mut self, map: &Map, eye: Vec3, away: Vec2, vertical: f32, cost: i32) -> bool {
        if self.drill || self.hull <= 0 {
            return false;
        }
        self.hull = (self.hull - cost).max(0);
        self.taken = self.taken.saturating_add(1);
        self.hit_dir = -away.normalize_or_zero();
        self.damage = if cost < 10 { 0.16 } else { 0.32 };
        self.cues.push(Cue::Pain);
        if self.hull == 0 || self.flight.clearance(map, eye.xy()) - self.flight.deck < 0.20 {
            return false;
        }
        self.slide.grip(false);
        let f = &mut self.flight;
        f.grace = 0;
        f.lift = 0;
        f.remaining = 0;
        f.wall = Vec2::ZERO;
        f.crouch = 0.;
        f.spring = -1.;
        f.up = (vertical + 0.20 * f.up.max(0.)).min(29.);
        true
    }
    pub(super) fn player_eye(&self, map: &Map, p: Vec2, fallback: f32) -> Vec3 {
        p.extend(crate::map::combat_eye(p, map).map_or(fallback, |z| z + self.flight.offset()))
    }
    pub(super) fn vertical_step(&mut self, map: &Map, p: Vec2, c: Control) {
        if self.drill {
            self.flight = default();
            return;
        }
        let f = &mut self.flight;
        let ground_jump = f.lift == BUFFER && self.rack.jump_on_line(f.airborne());
        f.recent_leap = f.recent_leap.saturating_sub(1);
        f.spring *= 0.86;
        f.scrape = f.scrape.saturating_sub(1);
        f.wait = f.wait.saturating_sub(1);
        if f.lift > 0 && f.clearance(map, p) - f.height - f.deck > 0.20 {
            if !f.airborne() {
                f.jumped_twice = false;
                f.takeoff(c.motion, self.slide.weight);
                f.recent_leap = 26;
                self.slide.grip(false);
                self.cues.push(Cue::Leap);
            } else if ground_jump {
                // The reel just lifted our feet. Honour the jump at the
                // latch as a ground jump and leave the air step available.
                f.up = f.up.max(TAKEOFF);
                f.wall = Vec2::ZERO;
                f.spring = -0.65;
                f.lift = 0;
                f.recent_leap = 26;
                self.cues.push(Cue::Leap);
            } else if !f.jumped_twice && f.lift == BUFFER {
                // A late tap queues the landing hop instead of spending the
                // extra jump inches off the floor. Keep the slide's momentum.
                let t = 10. * DT;
                if f.up >= 0. || f.height + t * (f.up - 0.5 * GRAVITY * t) > 0. {
                    f.up = if f.coasting {
                        f.up.max(TAKEOFF)
                    } else {
                        TAKEOFF
                    };
                    f.recent_leap = 26;
                    f.spring = -0.5;
                    f.lift = 0;
                    f.jumped_twice = true;
                    f.wall = Vec2::ZERO;
                    self.cues.push(Cue::AirStep);
                }
            }
        }
        f.lift = f.lift.saturating_sub(1);
        f.grace = f.grace.saturating_sub(1);
        let was = f.wall;
        f.wall = Vec2::ZERO;
        if f.airborne() {
            let v = f.up;
            f.up -= GRAVITY * DT;
            if f.up < 0. && c.motion != Vec2::ZERO && self.dash_age >= BURST {
                let feet = crate::map::combat_eye(p, map).unwrap_or(crate::EYE_OFFSET)
                    - crate::EYE_OFFSET
                    + f.height
                    + f.deck;
                let n = Flight::wall_normal(map, p, feet, c.motion);
                if c.motion.dot(n) < -0.15 {
                    f.wall = n;
                    f.up = f.up.max(-4.75);
                    if was == Vec2::ZERO && f.scrape == 0 {
                        self.cues.push(Cue::Glide);
                    }
                    f.scrape = 8;
                }
            }
            f.height += 0.5 * (f.up + v.max(f.up)) * DT;
            if v > 0. {
                let ceiling = (f.clearance(map, p) - f.deck).max(0.);
                if f.height >= ceiling {
                    f.height = ceiling;
                    f.up = 0.;
                }
            }
            if f.height <= 0. {
                f.height = 0.;
                f.up = 0.;
                f.wall = Vec2::ZERO;
                f.grace = LANDING;
                f.landed();
                f.skid_requested = f.down;
                f.spring = (v.abs() / 18.).min(1.);
                if v < -4. {
                    self.cues.push(Cue::Land);
                }
            }
        }
        if f.skid_requested
            && f.down
            && !f.airborne()
            && f.wait == 0
            && self.dash_age >= BURST
            && !self.jump
            && c.motion != Vec2::ZERO
        {
            f.coasting = false;
            f.remaining = SKID;
            f.facing = c.motion;
            f.wait = SKID + 15;
            self.slide.grip(false);
            self.cues.push(Cue::Glide);
        }
        f.skid_requested = false;
        if !f.down || c.motion.dot(f.facing) < -0.25 {
            f.remaining = 0;
        }
    }
    pub(super) fn contact_dash(&self, map: &Map, p: Vec2, dir: Vec2) -> Option<Vec2> {
        if !self.flight.airborne() {
            return Some(dir);
        }
        let n = Flight::wall_normal(
            map,
            p,
            self.player_eye(map, p, crate::EYE_OFFSET).z - crate::EYE_OFFSET,
            dir,
        );
        if n == Vec2::ZERO {
            return Some(dir);
        }
        // Pushing into the wall means kick away. Along it, keep the tangent.
        let inward = dir.dot(n).min(0.);
        let exit = (dir - 2. * inward * n).normalize_or_zero();
        // In the gap between a column and the outer wall, reflecting off
        // either face alone can point directly into the other. Search the
        // nearest open angle without running any world triggers.
        let open = |test: Vec2| {
            let towards = test * 1.35;
            let step = self
                .flight
                .clip_axis(map, p, towards, self.route.platform.is_some());
            let feet = self
                .flight
                .pass_height(map, p, self.route.platform.is_some());
            let moved = collision::walk_above(map, p, step, feet, |_, _| {}) - p;
            moved.dot(test) > 1.05
        };
        if open(exit) {
            return Some(exit);
        }
        for i in 1..=8 {
            let turn = i as f32 * std::f32::consts::FRAC_PI_8;
            for a in [turn, -turn] {
                let test = Vec2::from_angle(a).rotate(exit);
                if test.dot(n) >= -0.001 && open(test) {
                    return Some(test);
                }
            }
        }
        None
    }
    pub(super) fn burst_impulse(&mut self, dir: Vec2) {
        self.dash_dir = dir;
        self.dash = DASH;
        self.dash_age = 0.;
        self.flight.coasting = false;
        self.flight.remaining = 0;
        self.flight.extra = 0.;
        self.flight.grace = 0;
        self.flight.wall = Vec2::ZERO;
        if self.flight.airborne() {
            self.slide.grip(false);
        } else {
            self.slide.launch();
        }
    }
    pub(super) fn start_burst(&mut self, map: &Map, p: Vec2, c: Control, v: Vec2) {
        let dir = if v == Vec2::ZERO { c.front } else { v };
        if !self.drill
            && self.jump
            && self.dash <= 1e-5
            && self.dash_age >= BURST
            && let Some(dir) = self.contact_dash(map, p, dir)
        {
            self.mark_risk(map, self.player_eye(map, p, c.eye));
            self.burst_impulse(dir);
            self.cues.push(Cue::Dash);
        }
        self.jump = false;
    }
    pub(super) fn footwork(&mut self, map: &Map, p: &mut Vec2, v: Vec2, c: Control) {
        let old = *p;
        let pull = self.line_velocity(map, old, c);
        let f = &mut self.flight;
        let delta = if let Some(velocity) = pull {
            // One sweep for the entire step. Never stack a run on a pull.
            f.remaining = 0;
            f.extra = 0.;
            f.grace = 0;
            self.slide.grip(false);
            velocity * DT
        } else if f.coasting {
            let mut stride = f.coast(v);
            if f.wall != Vec2::ZERO {
                stride -= f.wall * stride.dot(f.wall);
            }
            stride * DT
        } else if f.airborne() {
            if v.dot(f.drift) < 0. {
                f.extra = 0.;
            }
            f.extra = (f.extra - 3. * DT).max(0.);
            let mut stride = v * RUN_SPEED + f.drift * f.extra;
            if f.wall != Vec2::ZERO {
                let tangent = stride - f.wall * stride.dot(f.wall);
                stride = (tangent * std::f32::consts::SQRT_2).clamp_length_max(stride.length());
            }
            stride * DT
        } else if f.remaining > 0 {
            f.facing = f.facing.lerp(v, 0.065).normalize_or_zero();
            let speed = RUN_SPEED + 26. * f.slide_power();
            f.remaining -= 1;
            f.facing * speed * DT
        } else {
            let speed = self.slide.stride(self.dash_age, self.dash_dir, v);
            let carry = if f.grace > 0 && f.drift.dot(v) > 0.3 {
                f.extra * ease(f32::from(f.grace) / f32::from(LANDING))
            } else {
                0.
            };
            v * DT * (speed + carry)
        };
        *p = self.walk(map, *p, delta);
        self.flight.velocity = (*p - old) / DT;
        if p.distance_squared(old) < 1e-8 && delta != Vec2::ZERO {
            self.slide.grip(false);
            self.flight.remaining = 0;
            self.flight.extra = 0.;
        } else if self.slide.caught() && !self.flight.airborne() {
            self.cues.push(Cue::Glide);
        }
        let low = if self.flight.remaining > 0 {
            1.
        } else if !self.flight.airborne() {
            self.slide.weight
        } else {
            0.
        };
        self.flight.crouch += (low - self.flight.crouch) * 0.30;
        if self.flight.crouch < 0.0001 {
            self.flight.crouch = 0.;
        }
        self.slide.settle(self.dash_age, self.dash_dir, c.front, v);
    }
}

// Rebuild from the ground every draw, even while paused. Never accumulate
// offsets on frames where the player is exactly on an unclassified seam.
pub(super) fn camera(
    f: Res<Fight>,
    map: Res<Map>,
    cache: Res<crate::PlayerCameraCache>,
    mut view: ResMut<ViewInfo>,
) {
    let pos = cache.transform.translation.truncate();
    view.eye_height = f.player_eye(&map, pos, view.eye_height).z;
}
#[cfg(test)]
mod tests {
    use super::*;
    fn control(v: Vec2) -> Control {
        Control {
            front: Vec2::X,
            motion: v,
            pitch: 0.,
            eye: crate::EYE_OFFSET,
            hold: false,
        }
    }
    #[test]
    fn run_off_a_boxcar_onto_each_low_gallery_and_jump_again() {
        for (station, start, end, delay, strides) in [
            ("nf_freight", [119.5, 123.5], [119.5, 133.5], 5, 40),
            ("nf_spillway", [96.5, 137.], [85.5, 137.], 1, 44),
            ("nf_viaduct", [112.25, 138.25], [101.75, 134.75], 0, 45),
        ] {
            let (m, mut f) = episode::level(station, 0.).unwrap();
            let mut p = Vec2::from(start);
            let dir = (Vec2::from(end) - p).normalize();
            let ground = trace::ground(&m, p);
            f.flight.deck = 2.;
            f.flight.input(true, false, false);
            for tick in 0..55 {
                let v = if (delay..delay + strides).contains(&tick) {
                    dir
                } else {
                    Vec2::ZERO
                };
                f.vertical_step(&m, p, control(v));
                f.footwork(&m, &mut p, v, control(v));
            }
            assert!(p.distance(Vec2::from(end)) < 0.26, "{station} {p}");
            assert_eq!(f.flight.deck, 4.5);
            assert!(!f.flight.airborne());
            let high = f.player_eye(&m, p, 0.);
            let low = p.extend(ground + crate::EYE_OFFSET);
            for (a, b, cap) in [(high, low, 4.5), (low, high, 3.75)] {
                let hit = trace::surface(&m, a, b).unwrap();
                assert!((a.lerp(b, hit).z - ground - cap).abs() < 0.001);
            }
            f.flight.input(true, false, false);
            for _ in 0..25 {
                f.vertical_step(&m, p, control(Vec2::ZERO));
            }
            assert!(f.flight.offset() > 6.5);
            // The identical footprint also has a clear lower lane.
            f.flight = Flight::default();
            f.flight.input(true, false, false);
            for _ in 0..25 {
                f.vertical_step(&m, p, control(Vec2::ZERO));
                assert!(f.player_eye(&m, p, 0.).z + 0.24 <= ground + 3.751);
            }
            assert_eq!(f.flight.deck, 0.);
            for _ in 0..50 {
                f.vertical_step(&m, p, control(Vec2::ZERO));
            }
            assert!(!f.flight.airborne());
        }
    }

    #[test]
    fn gallery_lip_blocks_a_side_dart_but_a_foot_above_it_can_cross() {
        let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
        let p = Vec2::new(115., 128.);
        for (height, clear) in [
            (0., true),
            (2.4, false),
            (4.48, false),
            (4.5, true),
            (5., true),
        ] {
            f.flight = Flight::default();
            f.flight.height = height;
            let q = f.walk(&m, p, Vec2::Y * 7.);
            assert_eq!(
                (q.y - 135.).abs() < 0.01,
                clear,
                "height {height} ended at {q}"
            );
            if height >= 4.5 {
                assert_eq!(f.flight.deck, 4.5);
                let r = f.walk(&m, q, Vec2::Y * 10.);
                assert_eq!(r.y, 145.);
                assert_eq!(f.flight.deck, 0.);
                assert!(f.flight.airborne());
                assert!((f.flight.height - height).abs() < 0.001);
            }
        }
    }

    #[test]
    fn boxcars_support_single_double_and_shotgun_jumps_without_grounding_in_midair() {
        for (start, high, twice) in [(106., 2., false), (142., 4., true)] {
            let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
            let mut p = Vec2::new(start, 118.);
            // Start the high jump beside the second wagon, clear of the first.
            if twice {
                p = Vec2::new(152., 102.);
            }
            let dir = if twice { Vec2::Y } else { Vec2::X };
            let dest = p + dir * 16.;
            assert!(f.walk(&m, p, dir * 16.).distance(dest) > 5.);
            for n in 0..150 {
                f.flight.input(n == 0 || twice && n == 36, false, false);
                f.vertical_step(&m, p, control(dir));
                if (p - dest).dot(dir) < -3.5 {
                    p = f.walk(&m, p, dir * 0.25);
                }
            }
            assert_eq!(f.flight.deck, high, "{p}");
            assert!(!f.flight.airborne() && !f.flight.jumped_twice);
            let eye = f.player_eye(&m, p, 0.);
            assert_eq!(eye.z, crate::EYE_OFFSET + high);
            f.grapnel_jump(&m, eye, -Vec3::Z, p.extend(high));
            assert!(f.flight.up > 20. && f.hull == 94);
        }
    }
    #[test]
    fn ledge_preserves_altitude_and_the_next_floor_returns_the_jump() {
        let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
        let p = Vec2::new(128., 115.);
        f.flight.deck = 2.;
        let q = f.walk(&m, p, Vec2::new(0., -7.));
        assert_eq!(q.y, 108.);
        assert_eq!((f.flight.deck, f.flight.height), (0., 2.));
        assert!(f.flight.airborne());
        let eye = f.player_eye(&m, q, 0.);
        assert_eq!(eye.z, crate::EYE_OFFSET + 2.);
        for _ in 0..60 {
            f.vertical_step(&m, q, control(Vec2::ZERO));
        }
        assert!(!f.flight.airborne() && f.cues.contains(&Cue::Land));
        assert_eq!(f.player_eye(&m, q, 0.).z, crate::EYE_OFFSET);
    }
    #[test]
    fn single_jump_cannot_climb_a_double_height_face_or_catch_its_lip() {
        let (m, mut f) = episode::level("nf_freight", 0.).unwrap();
        let mut p = Vec2::new(152., 102.);
        f.flight.input(true, false, false);
        for _ in 0..130 {
            f.vertical_step(&m, p, control(Vec2::Y));
            p = f.walk(&m, p, Vec2::Y * 0.38);
            assert!(p.y <= 111.351 && f.flight.deck == 0.);
        }
        assert!(!f.flight.airborne());
        let (m, mut f) = episode::level("nf_siding", 0.).unwrap();
        assert_eq!(f.route.platform, None);
        f.flight.height = 10.;
        assert_eq!(f.flight.pass_height(&m, SPAWN, false), f32::NEG_INFINITY);
    }
    #[test]
    fn jump_has_a_consistent_arc_and_spends_one_dash_before_recovery() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for hz in [30, 60, 120, 240] {
            let mut f = Fight::default();
            let mut pos = SPAWN + Vec2::Y * 5.;
            f.flight.input(true, false, false);
            let mut apex = 0f32;
            for step in 0..hz {
                if step == 0 || step == hz / 5 || step == hz / 2 {
                    f.jump = true;
                }
                f.advance(1. / hz as f64, &map, &mut pos, control(Vec2::ZERO));
                apex = apex.max(f.flight.height);
            }
            assert!((2.64..2.77).contains(&apex), "{hz} {apex}");
            assert_eq!(f.cues.iter().filter(|x| **x == Cue::Dash).count(), 1);
            assert!(f.cues.contains(&Cue::Land) && !f.flight.airborne());
            assert!((pos.x - SPAWN.x - DASH_RANGE).abs() < 0.001);
            assert_eq!(f.dash, 0.);
            f.jump = true;
            for _ in 0..20 {
                f.tick(&map, &mut pos, control(Vec2::ZERO));
            }
            assert!((pos.x - SPAWN.x - 2. * DASH_RANGE).abs() < 0.001);
        }
    }

    #[test]
    fn double_jump_needs_an_edge_and_neither_dash_nor_pause_can_refresh_it() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for hz in [30, 60, 120, 240] {
            let mut f = Fight::default();
            let mut p = SPAWN;
            let mut peak = 0f32;
            for k in 0..hz + hz / 4 {
                f.flight
                    .input(k == 0 || k == hz / 3 || k == hz / 2, false, false);
                if k == hz / 2 {
                    f.jump = true;
                }
                if k == hz / 2 - 1 {
                    f.flight.interrupt();
                }
                f.advance(1. / hz as f64, &map, &mut p, control(Vec2::ZERO));
                peak = peak.max(f.flight.height);
            }
            assert!((5.15..5.5).contains(&peak), "{hz} {peak}");
            assert_eq!(f.cues.iter().filter(|&&c| c == Cue::AirStep).count(), 1);
            assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Leap).count(), 1);
            assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dash).count(), 1);
            assert!(!f.flight.airborne() && !f.flight.jumped_twice);
            assert!((p.x - SPAWN.x - DASH_RANGE).abs() < 0.001);
            for k in 0..24 {
                f.flight.input(k == 0 || k == 20, false, false);
                f.tick(&map, &mut p, control(Vec2::ZERO));
            }
            assert!(f.flight.jumped_twice && f.flight.up > 14.);
        }
    }
    #[test]
    fn airborne_scope_is_a_real_time_budget_not_a_toggle_bonus() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for hz in [30, 60, 120, 240] {
            let mut f = Fight::default();
            f.rack.mounted = 6;
            f.rack.draw = 6;
            let dt = 1. / hz as f64;
            assert_eq!(f.combat_delta(dt, false), dt);
            f.flight.input(true, false, false);
            f.vertical_step(&map, SPAWN, control(Vec2::ZERO));
            f.begin_scope();
            f.supply.braced = supply::SETTLE;
            assert_eq!(f.combat_delta(LIFT_DELAY, false), LIFT_DELAY);
            for _ in 0..hz / 2 {
                assert!((f.combat_delta(dt, false) - dt * FOCUS_RATE).abs() < 1e-8);
            }
            let left = f.flight.focus_left();
            assert!((left - 7. / 12.).abs() < 1e-5);
            f.release_scope();
            assert_eq!(f.combat_delta(dt, false), dt);
            f.begin_scope();
            f.supply.braced = supply::SETTLE;
            f.paused = true;
            assert_eq!(f.combat_delta(dt, false), 0.);
            f.paused = false;
            assert_eq!(f.combat_delta(dt, true), dt * 0.18);
            f.flight.input(true, false, false);
            f.vertical_step(&map, SPAWN, control(Vec2::ZERO));
            f.burst_impulse(Vec2::X);
            assert_eq!(f.flight.focus_left(), left);
            for _ in 0..7 * hz / 10 {
                f.combat_delta(dt, false);
            }
            assert_eq!(f.flight.focus_left(), 0.);
            assert_eq!(f.combat_delta(dt, false), dt);
            assert!(f.scoped());
            for _ in 0..110 {
                f.vertical_step(&map, SPAWN, control(Vec2::ZERO));
            }
            assert_eq!(f.flight.focus_left(), 1.);
            assert!(!f.flight.airborne());
        }
    }

    #[test]
    fn ground_aim_cannot_arm_a_jump_or_the_next_takeoff() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.begin_scope();
        f.supply.braced = supply::SETTLE;
        for flight in 0..2 {
            f.flight.input(true, false, false);
            f.vertical_step(&map, SPAWN, control(Vec2::ZERO));
            f.begin_scope(); // Continued hold is not a new aim edge.
            for _ in 0..3 {
                assert_eq!(f.combat_delta(0.20, false), 0.20);
                assert!(f.scoped() && !f.focus_ring());
                assert_eq!(f.flight.focus_left(), 1.);
            }
            if flight == 0 {
                f.release_scope();
                f.begin_scope();
                f.supply.braced = supply::SETTLE;
                assert!((f.combat_delta(0.1, false) - 0.032).abs() < 1e-8);
                assert!(f.focus_ring());
            }
            for _ in 0..90 {
                f.vertical_step(&map, SPAWN, control(Vec2::ZERO));
            }
            assert!(f.scoped() && !f.focus_ring());
            assert_eq!(f.flight.focus_left(), 1.);
        }
    }

    #[test]
    fn early_aim_waits_for_takeoff_without_taxing_the_budget_at_any_frame_rate() {
        for hz in [30, 60, 90, 120, 144, 240] {
            let mut f = Fight::default();
            f.rack.mounted = 6;
            f.rack.draw = 6;
            f.flight.height = 1.;
            let dt = 1. / hz as f64;
            let mut elapsed = 0.;
            for frame in 1..=hz / 2 {
                if frame == 2 {
                    f.begin_scope();
                    f.supply.braced = supply::SETTLE;
                }
                elapsed += f.combat_delta(dt, false);
                let time = frame as f64 * dt;
                let active = (time - LIFT_DELAY).max(0.);
                assert!((elapsed - (time - active * (1. - FOCUS_RATE))).abs() < 1e-7);
                assert!((f.flight.focus_left() as f64 - (1. - active / AIR_FOCUS)).abs() < 1e-6);
                if time < LIFT_DELAY - 1e-7 {
                    assert!(!f.focus_ring());
                }
            }
        }
    }
    #[test]
    fn focus_ends_mid_frame_and_never_multiplies_a_dodge_slowdown() {
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.flight.height = 1.;
        f.begin_scope();
        f.flight.takeoff_age = LIFT_DELAY;
        f.supply.braced = 0.07;
        f.supply.focus = 0.05;
        assert!((f.combat_delta(0.1, false) - 0.032).abs() < 1e-6);
        f.supply.focus = 0.;
        f.flight.focus_used = AIR_FOCUS - 0.01;
        assert!((f.combat_delta(0.02, false) - 0.0132).abs() < 1e-7);
        f.flight.focus_used = 0.;
        f.supply.braced = 0.;
        assert_eq!(f.combat_delta(0.02, false), 0.02);
        assert_eq!(f.flight.focus_left(), 1.);
    }

    #[test]
    fn bunny_hops_reward_landing_edges_and_do_not_repeat_on_hold() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for (next, bonus) in [
            (25, false),
            (60, false),
            (68, true),
            (80, true),
            (96, false),
        ] {
            let mut f = Fight::default();
            let mut pos = Vec2::new(32., 50.);
            let mut launch = 0;
            for frame in 0..110 {
                f.flight.input(frame == 0 || frame == next, false, false);
                f.tick(&map, &mut pos, control(Vec2::X));
                if f.flight.up > 16. {
                    launch = frame;
                }
            }
            assert_eq!(f.flight.extra > 0., bonus, "{next}");
            assert_eq!(launch > 60, next >= 60);
            assert_eq!(f.cues.contains(&Cue::AirStep), next <= 60);
            assert_eq!(
                f.cues.iter().filter(|x| **x == Cue::Leap).count(),
                if next > 60 { 2 } else { 1 }
            );
        }
    }
    #[test]
    fn a_held_skid_can_land_and_hop_again_then_brake_on_reversal() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let mut f = Fight::default();
        let mut p = Vec2::new(24., 50.);
        f.flight.input(false, true, true);
        for frame in 0..94 {
            if frame == 6 || frame == 85 {
                f.flight.input(true, false, true);
            }
            f.tick(&map, &mut p, control(Vec2::X));
            if frame == 83 {
                assert!(f.flight.sliding());
            }
        }
        assert!(f.flight.extra > 17. && f.flight.extra <= MAX_EXTRA);
        assert!(p.x > 55.);
        f.tick(&map, &mut p, control(Vec2::NEG_X));
        assert_eq!(f.flight.extra, 0.);
        f.flight.input(true, true, true);
        f.flight.interrupt();
        assert_eq!(f.flight.lift, 0);
        assert!(!f.flight.down);
    }
    #[test]
    fn slide_into_pillar_corner_has_a_real_escape_and_no_free_hover() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let start = collision::walk(&map, Vec2::new(42., 16.65), Vec2::X * 4.);
        assert!((start.x - 43.452).abs() < 0.002);
        let wish = Vec2::from_angle(-0.675);
        for dash in [false, true] {
            let mut f = Fight::default();
            let mut p = start;
            f.flight.height = 2.3;
            f.flight.up = -4.7;
            for k in 0..96 {
                f.jump = dash && k == 8;
                f.tick(
                    &map,
                    &mut p,
                    control(if k < 11 { wish } else { Vec2::ZERO }),
                );
                if k == 18 && dash {
                    assert!(p.distance(start) > 6., "{p:?}");
                    assert!(f.cues.contains(&Cue::Dash));
                }
            }
            assert!(!f.flight.airborne());
            assert_eq!(f.cues.iter().filter(|x| **x == Cue::Glide).count(), 1);
        }
    }

    #[test]
    fn gallery_header_stops_a_high_jump_before_crossing_and_preserves_sideways_motion() {
        let (map, _) = episode::level("nf_gallery", 0.).unwrap();
        for x in [64.5, 65.9] {
            let mut f = Fight::default();
            f.flight.height = 6.;
            f.flight.up = -1.;
            let mut p = Vec2::new(x, 32.);
            let old = f.player_eye(&map, p, 0.).z;
            p = f.walk(&map, p, Vec2::new(3., 1.));
            assert!(p.x < 66. && (p.y - 33.).abs() < 0.001, "{p:?}");
            assert!((f.player_eye(&map, p, 0.).z - old).abs() < 0.001);
            f.tick(&map, &mut p, control(Vec2::X));
            assert!(p.x < 66. && f.flight.height > 5.9);
            for _ in 0..70 {
                f.tick(&map, &mut p, control(Vec2::X));
            }
            assert!(p.x > 67., "{p:?}");
        }
        let mut f = Fight::default();
        f.flight.height = 2.;
        let q = Vec2::new(67., 32.);
        let height = f.player_eye(&map, q, 0.).z;
        let at = f.walk(&map, q, Vec2::NEG_X * 2.);
        assert!(at.x < 66.);
        assert!((f.player_eye(&map, at, 0.).z - height).abs() < 0.002);
    }
    #[test]
    fn suspended_metal_stops_a_fast_pull_without_lowering_the_player() {
        let (mut map, _) = episode::level("nightfall", 0.).unwrap();
        map.sectors[0].obstacles[0].bottom = 4.;
        let mut f = Fight::default();
        f.flight.height = 4.;
        let p = Vec2::new(52., 29.);
        let blocked = f.walk(&map, p, Vec2::X * 12.);
        assert!((blocked.x - 55.35).abs() < 0.002, "{blocked:?}");
        assert_eq!(f.flight.height, 4.);
        f.flight.height = 1.;
        let through = f.walk(&map, p, Vec2::X * 12.);
        assert!(through.x > 62.);
    }
    #[test]
    fn wall_needs_pressure_to_slow_but_contact_alone_allows_a_dash() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let wall = collision::walk(&map, Vec2::new(50., 29.), Vec2::X * 10.);
        assert!((wall.x - 55.35).abs() < 0.001);
        let mut f = Fight::default();
        let mut p = wall;
        f.flight.input(true, false, false);
        for _ in 0..59 {
            f.tick(&map, &mut p, control(Vec2::X));
        }
        assert!(f.flight.wall.distance(Vec2::NEG_X) < 1e-5);
        assert!(f.flight.height > 1.7 && f.flight.up >= -4.76);
        let before = p;
        f.tick(&map, &mut p, control(Vec2::ONE.normalize()));
        assert!(p.y - before.y > 0.24);
        f.tick(&map, &mut p, control(Vec2::ZERO));
        assert!(f.flight.up < -5. && !f.flight.sliding());
        assert_eq!(
            f.contact_dash(&map, p - Vec2::X * 0.05, Vec2::NEG_X),
            Some(Vec2::NEG_X)
        );
        f.jump = true;
        f.tick(&map, &mut p, control(Vec2::X));
        assert!(f.dash_dir.distance(Vec2::NEG_X) < 1e-5);
        assert!(p.x < before.x);
        assert_eq!(f.flight.wall, Vec2::ZERO);
    }
    #[test]
    fn wall_contact_never_stops_gravity_or_lifts_the_player() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        let mut f = Fight::default();
        let mut p = Vec2::new(55.35, 29.);
        f.flight.input(true, false, false);
        let mut last = 4.;
        for n in 0..130 {
            f.tick(&map, &mut p, control(Vec2::X));
            if n > 39 {
                assert!(last > f.flight.height || !f.flight.airborne());
            }
            last = f.flight.height;
        }
        assert!(!f.flight.airborne());
        assert_eq!(f.cues.iter().filter(|c| **c == Cue::Glide).count(), 1);
    }
    #[test]
    fn low_slide_launches_without_spending_dash_and_a_wall_brakes_it() {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        let mut pos = SPAWN;
        f.flight.input(false, true, true);
        for _ in 0..9 {
            f.tick(&map, &mut pos, control(Vec2::X));
        }
        assert!(f.flight.sliding() && f.flight.offset() < -0.64 && f.dash == 0.);
        assert!(pos.x > SPAWN.x + 3.8);
        let old = pos;
        f.flight.input(true, false, true);
        f.tick(&map, &mut pos, control(Vec2::X));
        assert!(f.flight.airborne() && !f.flight.sliding() && pos.x - old.x > RUN_SPEED * DT);
        let mut blocked = Fight::default();
        let mut at = Vec2::new(52., 29.);
        blocked.flight.input(false, true, true);
        for _ in 0..36 {
            blocked.tick(&map, &mut at, control(Vec2::X));
        }
        assert!(!blocked.flight.sliding() && at.x < 56.);
    }
    #[test]
    fn low_roof_and_fixed_shield_drill_do_not_accept_a_jump() {
        let (mut map, _) = episode::level("nightfall", 0.).unwrap();
        for fixed in [false, true] {
            let mut f = Fight {
                drill: fixed,
                ..default()
            };
            map.sectors[0].ceiling_height = if fixed { 9. } else { crate::EYE_OFFSET + 0.25 };
            f.flight.input(true, false, false);
            let mut at = SPAWN;
            for _ in 0..18 {
                f.tick(&map, &mut at, control(Vec2::ZERO));
            }
            assert_eq!(f.flight.height, 0.);
        }
    }
    #[test]
    fn jumping_clears_a_low_bolt_but_does_not_make_the_player_invulnerable() {
        let (map, _) = episode::level("nightfall", 0.).unwrap();
        for high in [false, true] {
            let mut f = Fight {
                started: true,
                timers: [9.; MAX_FOES],
                ..default()
            };
            let mut pos = SPAWN;
            f.flight.input(true, false, false);
            for _ in 0..34 {
                f.tick(&map, &mut pos, control(Vec2::ZERO));
            }
            let z = crate::EYE_OFFSET + if high { f.flight.height } else { 0. };
            let q = (pos + Vec2::X * 1.35).extend(z);
            f.shots.push(Bolt {
                start: q,
                pos: q,
                dir: Vec3::NEG_X,
                passed: false,
            });
            f.tick(&map, &mut pos, control(Vec2::ZERO));
            assert_eq!(f.hull, if high { 80 } else { 100 });
        }
    }
}

#[cfg(test)]
mod trestle_reload_scope_cases {
    use super::*;

    #[test]
    fn held_scope_is_hidden_during_cycle_and_reacquires_without_rearming_air_focus() {
        let mut f = Fight::default();
        f.rack.mounted = 6;
        f.rack.draw = 6;
        f.supply.aim_held = true;
        f.supply.braced = supply::SETTLE;
        f.flight.height = 1.;
        f.flight.takeoff_age = LIFT_DELAY;
        f.flight.aimed_aloft = true;
        f.supply.loading = 1;
        assert!(!f.scoped() && !f.focus_ring());
        let left = f.flight.focus_left();
        assert_eq!(f.combat_delta(0.20, false), 0.20);
        assert_eq!(f.flight.focus_left(), left);
        f.supply.loading = 0;
        f.supply.braced = 0.;
        assert!(f.supply.aim_held && f.flight.aimed_aloft);
        assert!(
            !f.scoped() && !f.focus_ring(),
            "bracing delay starts after action"
        );
        f.supply.braced = supply::SETTLE;
        assert!(f.scoped() && f.focus_ring());
        assert_eq!(f.flight.focus_left(), left);
    }
}
