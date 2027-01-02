//! Brass Choir. Charged hulls leave the open breech. No
//! screen-space targeting: the fork, hulls and pellet hits use combat time.
use super::{geo::*, *};

const RADIUS: f32 = 0.275;
const MIN_RANGE: f32 = 0.55;
const RIM: f32 = 31.;
// Single-sided wall finishes reach 0.19 past the collision plane
// (station::boiler bands). Keep another 0.01 for depth separation.
const WALL_FINISH: f32 = 0.20;

// At distance d the spinning hull fits inside a sphere of radius d * slope.
// Intersect its growing bounds with each finite face in that face's axes.
// This also catches grazing a corner between the centre and any sample rays.
#[derive(Clone, Copy)]
struct Throw {
    eye: Vec3,
    dir: Vec3,
    slope: f32,
    range: f32,
}

impl Throw {
    fn clip_box(&mut self, from: Vec3, ray: Vec3, lo: Vec3, hi: Vec3) {
        let mut near = 0_f32;
        let mut far = self.range;
        for i in 0..3 {
            for (gap, speed) in [
                (lo[i] - from[i], ray[i] + self.slope),
                (from[i] - hi[i], self.slope - ray[i]),
            ] {
                // Each overlapping projection needs speed * d >= gap.
                if speed > 0. {
                    near = near.max(gap / speed);
                } else if speed < 0. {
                    far = far.min(gap / speed);
                } else if gap > 0. {
                    return;
                }
                if near > far {
                    return;
                }
            }
        }
        self.range = near;
    }

    fn face(&mut self, map: &Map, wall: &crate::map::LineDef, bottom: f32, top: f32, finish: f32) {
        let a = *wall.start(&map.vertices);
        let edge = *wall.end(&map.vertices) - a;
        let along = edge.normalize_or_zero();
        let local = |v: Vec3| Vec3::new(v.xy().dot(along), along.perp_dot(v.xy()), v.z);
        self.clip_box(
            local(self.eye - a.extend(0.)),
            local(self.dir),
            Vec3::new(0., -finish, bottom),
            Vec3::new(edge.length(), finish, top),
        );
    }

    fn cap(&mut self, map: &Map, edges: &[crate::map::LineDef], z: f32) {
        let gap = z - self.eye.z;
        let rate = self.slope + self.dir.z * gap.signum();
        if rate > 0. && gap.abs() <= self.range * rate {
            let d = gap.abs() / rate;
            if crate::map::inside_loop((self.eye + d * self.dir).xy(), edges, &map.vertices) {
                self.range = d;
            }
        }
    }

    fn clear_range(mut self, map: &Map) -> (f32, f32) {
        let mut visible = self;
        for room in &map.sectors {
            self.cap(map, &room.walls, room.floor_height);
            self.cap(map, &room.walls, room.ceiling_height);
            for w in &room.walls {
                if let Some(back) = &w.back_side_def {
                    let other = &map.sectors[back.facing];
                    if room.floor_height < other.floor_height {
                        self.face(map, w, room.floor_height, other.floor_height, 0.);
                    }
                    if room.ceiling_height > other.ceiling_height {
                        self.face(map, w, other.ceiling_height, room.ceiling_height, 0.);
                    }
                    if let Some(stairs) = crate::stairs::Flight::from_below(map, room, w) {
                        for (lo, hi) in stairs.solid_steps() {
                            self.clip_box(self.eye, self.dir, lo, hi);
                        }
                    }
                } else {
                    self.face(map, w, room.floor_height, room.ceiling_height, 0.);
                    visible.face(map, w, room.floor_height, room.ceiling_height, WALL_FINISH);
                }
            }
            for o in &room.obstacles {
                self.cap(map, &o.edges, o.bottom);
                self.cap(map, &o.edges, o.top);
                for w in &o.edges {
                    self.face(map, w, o.bottom, o.top, 0.);
                }
            }
        }
        (self.range, self.range.min(visible.range))
    }
}

// Give a fast flick about three degrees of leeway. A true hit uses the
// front of the brass. A near miss pays the full depth to its centre, so
// the assist cannot reach forward and steal a hit on a nearer machine.
fn catch_depth(eye: Vec3, aim: Vec3, pos: Vec3, scale: f32, arc: f32) -> Option<f32> {
    let v = pos - eye;
    let d = v.dot(aim);
    if d <= 0. || v.length_squared() < MIN_RANGE * MIN_RANGE {
        return None;
    }
    let radius = RADIUS * scale;
    let reach = (radius + d * 0.056 * arc).min(0.68 * scale);
    if (v - d * aim).length_squared() > reach * reach {
        return None;
    }
    Some(trace::sphere(eye, aim, pos, radius).unwrap_or(d))
}
#[derive(Clone, Copy)]
pub(super) struct Hull {
    pub pos: Vec3,
    bearing: Vec3,
    range: f32,
    draw_range: f32,
    scale: f32,
    arc: f32,
    focus: Vec3,
    age: f32,
    // Last time this particular case earned a gold tab, in combat seconds.
    glint: Option<(f32, Vec3)>,
}

impl Hull {
    fn size(&self) -> f32 {
        0.002 + 0.008 * ease(self.age / 0.24)
    }

    fn place(&mut self, map: &Map, eye: Vec3, aim: Vec3, index: usize, scoped: bool) -> bool {
        let side = if index == 0 { 1. } else { -1. };
        let t = self.age;
        if let Some((when, ray)) = self.glint
            && (t - when > 6. * DT + 1e-5 || ray.dot(aim) < 0.9999)
        {
            self.glint = None;
        }
        // Rebuild the arc from the *resolved* eye each tick. This includes
        // dash, haul, steps, crouch and both vertical and horizontal recoil.
        // Leave a gap between the rims even when both pass the sight.
        let forward = 0.81 + (6.45 + side * 0.96) * t;
        let width = 0.105 + 0.225 * ease(t / 0.33);
        // Soften the last drop after the crossing so a long jump
        // does not send the hull below the bottom of the view.
        let rise = -0.14 + (3.2 - 3.375 * t) * t + 4.7 * (t - 0.95).max(0.).powi(2);
        // Reserve the nearer hull's entire arc and spinning rim inside the
        // 146 px glass (optic.rs). Calm can go straight to 3x on the first
        // settle tick. Scale both offsets, rims and leeway together so a
        // turn cannot stack the cases or pull a miss onto the crosshair.
        let slack = if scoped {
            let glass = (144. / 180.) * (0.5 * PerspectiveProjection::default().fov).tan() / 3.;
            let near = 0.81 + (6.45 - 0.96) * t;
            let envelope = (width.hypot(rise) + RIM * self.size()) / near;
            self.arc = glass / (0.24 + envelope);
            0.24 * self.arc
        } else {
            self.arc = 1.;
            0.18
        };
        // Keep the firing bearing through fine aim. Only a larger turn
        // takes up the slack, leaving the player free to miss or reacquire.
        let along = self.bearing.dot(aim);
        let across = self.bearing - aim * along;
        if along <= 0. || across.length_squared() > (slack * along).powi(2) {
            let edge = across.try_normalize().unwrap_or_else(|| aim.cross(Vec3::Z));
            self.bearing = (aim + edge * slack).normalize_or_zero();
        }
        let right = self
            .bearing
            .cross(Vec3::Z)
            .try_normalize()
            .unwrap_or(Vec3::NEG_Y);
        let up = right.cross(self.bearing);
        let offset =
            self.bearing * forward + right * (side * width * self.arc) + up * (rise * self.arc);
        let free = offset.length();
        let dir = offset / free;

        // A wall or low roof shortens the throw along its actual ray.
        // On clearing an edge ease back out, never jump to full depth.
        // The spinning mesh fits in a 31 mm sphere at source scale.
        let margin = RIM * self.size() * self.arc / free;
        let reach = free.min(self.range + 16. * DT);
        let probe = eye + dir * (reach * (1. + margin));
        let (range, visible) = Throw {
            eye,
            dir,
            slope: margin,
            range: reach * trace::surface(map, eye, probe).unwrap_or(1.),
        }
        .clear_range(map);
        if range < MIN_RANGE {
            return false;
        }
        let next = eye + dir * range;
        // Never pull a disconnected shell across the level or let a
        // sweep through a pillar respawn it on the far side.
        if self.pos.distance(eye) > self.range + 3. || trace::surface(map, self.pos, next).is_some()
        {
            return false;
        }
        self.range = range;
        self.draw_range = visible.min(self.draw_range + 16. * DT);
        self.scale = range / free * self.arc;
        self.pos = next;
        true
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trick {
    #[default]
    Brass,
    Twin,
    LastStop,
    Encore,
}
impl Trick {
    pub fn name(self) -> &'static str {
        match self {
            Self::Brass => "BRASS CHOIR",
            Self::Twin => "BRASS CHOIR  X2",
            Self::LastStop => "LAST STOP",
            Self::Encore => "ENCORE",
        }
    }
}
#[derive(Default)]
pub(super) struct Choir {
    // One bit per physical chamber. Reload cancellation cannot mint a hull.
    pub spent: u8,
    pub flying: [Option<Hull>; 2],
    pub notice: f32,
    pub aligned: u8,
    pub trick: Trick,
}

pub(super) fn hull() -> Geo {
    let mut m = Geo::default();
    m.mount(works::cartridge(true), Vec3::Z * 22., Quat::IDENTITY, 1.);
    m.wheel([0., 0., 4.], 13.95, 10.9, 15., 10, HONEY);
    m.wheel([0., 0., -23.], 14.1, 10.8, 6., 10, BONE);
    m.wheel([0., 0., 24.5], 7., 0., 1., 8, LIGHT);
    m
}

impl Choir {
    pub fn seated(&self, side: f32) -> bool {
        self.spent & (1 << u8::from(side < 0.)) != 0
    }

    pub fn pose(&self, index: usize, calm: bool, eye: Vec3) -> Option<Transform> {
        let h = self.flying[index]?;
        if h.pos.distance_squared(eye) < MIN_RANGE * MIN_RANGE {
            return None;
        }
        let side = if index == 0 { 1. } else { -1. };
        let rotation = Quat::from_euler(
            EulerRot::ZYX,
            side * 0.5,
            side * (0.48 + h.age * if calm { 1. } else { 8. }),
            h.age * 3.,
        );
        // Shorten the depth-tested mesh along its own ray only. The same
        // factor on its size preserves every projected vertex. Hit depth,
        // solid sweeps and the minimum live range all use the physical hull.
        let depth = h.draw_range / h.range;
        let scale = h.size() * h.scale * depth;
        Some(
            Transform::from_translation(h.pos.lerp(eye, 1. - depth))
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale)),
        )
    }
}

impl Fight {
    pub(super) fn eject(&mut self, map: &Map, eye: Vec3, aim: Vec3, _drift: Vec2) {
        let scoped = self.scoped();
        let c = &mut self.choir;
        c.notice = (c.notice - DT).max(0.);
        for (i, entry) in c.flying.iter_mut().enumerate() {
            let Some(h) = entry else { continue };
            h.age += DT;
            if h.age > 1.65 || !h.place(map, eye, aim, i, scoped) {
                *entry = None;
            }
        }
        // A pickup before a reload has already seated a fresh round.
        // During the stroke, the spent hulls belong to the moving fork.
        let left = self.supply.loading;
        if left == 0 || self.rack.mounted != 1 {
            c.spent &= !((1 << self.supply.mag[1]) - 1);
        }
        if c.spent == 0
            || left == 0
            || self.weapon_slot() != 1
            || reload::Stroke::at(1, left).fork() < 0.225
        {
            return;
        }
        // Keep the sight point when the breech opens. Moving sideways or
        // turning to catch a hull does not drag the far end of either cone.
        let focus = self.trace_round(map, eye, aim, 56.).0;
        let spent = std::mem::take(&mut self.choir.spent);
        for (i, slot) in self.choir.flying.iter_mut().enumerate() {
            if spent & (1 << i) == 0 {
                continue;
            }
            let mut h = Hull {
                pos: eye,
                bearing: aim,
                range: 0.81,
                draw_range: 0.81,
                scale: 1.,
                arc: 1.,
                age: 0.,
                focus,
                glint: None,
            };
            *slot = h.place(map, eye, aim, i, false).then_some(h);
        }
    }

    fn hulls_in_line(
        &self,
        map: &Map,
        eye: Vec3,
        aim: Vec3,
        muzzle: Vec3,
        limit: f32,
        firing: bool,
    ) -> [(f32, usize); 2] {
        let mut order = [(f32::INFINITY, 0); 2];
        for (i, entry) in self.choir.flying.iter().enumerate() {
            let Some(h) = entry else { continue };
            // Input is sampled on the next tick. A lit rim can drop just
            // outside the cone between seeing a tab and clicking on it.
            // Only a shot can use this short handoff. The sight can never
            // extend its own grace and the current depth still has to win.
            let recent = || {
                let (_, ray) = h.glint?;
                let v = h.pos - eye;
                let d = v.dot(aim);
                let reach = (RADIUS * h.scale + d * 0.056 * h.arc).min(0.68 * h.scale);
                let extra = (d * 0.026 * h.arc).min(0.25 * h.scale);
                (firing
                    && ray.dot(aim) >= 0.9999
                    && d >= MIN_RANGE
                    && (v - d * aim).length_squared() <= (reach + extra).powi(2))
                .then_some(d)
            };
            let Some(d) = catch_depth(eye, aim, h.pos, h.scale, h.arc).or_else(recent) else {
                continue;
            };
            if d > 0.
                && d < limit
                && trace::surface(map, eye, h.pos).is_none()
                && (eye == muzzle || trace::surface(map, muzzle, h.pos).is_none())
            {
                order[i] = (d, i);
            }
        }
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        // A Trestle follow-through must also clear the actual segment
        // from the first case to the second around a post.
        if order[1].0.is_finite() {
            let [a, b] = order.map(|(_, i)| self.choir.flying[i].unwrap().pos);
            if trace::surface(map, a, b).is_some() {
                order[1].0 = f32::INFINITY;
            }
        }
        order
    }
    pub(super) fn sight_brass(&mut self, map: &Map, eye: Vec3, aim: Vec3) {
        let cases = self.brass_marks(map, eye, aim, false);
        self.choir.aligned = 0;
        for i in cases.into_iter().flatten() {
            if let Some(h) = &mut self.choir.flying[i] {
                h.glint = Some((h.age, aim));
                self.choir.aligned += 1;
            }
        }
    }

    pub(super) fn brass_marks(
        &self,
        map: &Map,
        eye: Vec3,
        aim: Vec3,
        firing: bool,
    ) -> [Option<usize>; 2] {
        if !matches!(self.weapon_slot(), 0 | 6)
            || self.choir.flying.iter().all(Option::is_none)
            || self.swap_age < tool::LOCK
            || self.supply.loading > 0
            || self.fire > 0.
            || self.supply.mag[self.weapon_slot()] == 0
        {
            return [None; 2];
        }
        // The sight can clear a post while the off-centre barrel still
        // points into it. Only light up brass reachable from both places.
        let muzzle = self.origin(eye, aim, self.tip());
        if trace::surface(map, eye, muzzle).is_some() {
            return [None; 2];
        }
        let limit = self.trace_round(map, eye, aim, 220.).0.distance(eye);
        let [(first, a), (second, b)] = self.hulls_in_line(map, eye, aim, muzzle, limit, firing);
        if first.is_finite()
            && self.core_target(map, eye, aim, first).is_none()
            && self.return_target(map, eye, aim, first).is_none()
        {
            [
                Some(a),
                (self.weapon_slot() == 6 && second.is_finite()).then_some(b),
            ]
        } else {
            [None; 2]
        }
    }

    pub(super) fn trick_shot(&mut self, map: &Map, eye: Vec3, aim: Vec3) -> bool {
        if self.choir.flying.iter().all(Option::is_none)
            && self.guard.darts.is_empty()
            && self.encore.cores.iter().all(Option::is_none)
        {
            return false;
        }
        let pierce = self.weapon_slot() == 6;
        let limit = self.trace_round(map, eye, aim, 220.).0.distance(eye);
        let order = self.hulls_in_line(map, eye, aim, self.muzzle, limit, true);
        // The near face wins across cases, returns, hot cores and cover.
        let nearest = limit.min(order[0].0);
        let core = self.core_target(map, eye, aim, nearest);
        if let Some((_, i)) = self.return_target(map, eye, aim, core.map_or(nearest, |v| v.0)) {
            self.last_stop(map, eye, i);
            self.choir.trick = Trick::LastStop;
            self.choir.notice = 0.82;
            return true;
        }
        if let Some((_, i)) = core {
            self.fire_core(map, eye, aim, i);
            return true;
        }
        if !order[0].0.is_finite() {
            return false;
        }
        let pair = pierce && order[1].0.is_finite();
        self.choir.trick = if pair { Trick::Twin } else { Trick::Brass };
        self.choir.notice = 0.82;
        self.streak = 0.;
        let mut from = self.muzzle;
        let mut landed = false;
        for &(_, i) in &order[..1 + usize::from(pair)] {
            let h = self.choir.flying[i].take().unwrap();
            self.rack
                .streak(from, h.pos, if pierce { 0.084 } else { 0.046 }, 0.21);
            self.aim_end = h.pos;
            from = h.pos;
            let toward = h.focus - h.pos;
            let mut dir = toward.try_normalize().unwrap_or(aim);
            if dir.dot(aim) < 0.35 {
                dir = aim;
            }
            self.rack.ring(h.pos, dir, 1.05);
            self.fx
                .burst(h.pos, self.serial.wrapping_add(i as u32), fx::Kind::Hit);
            let across = Vec3::Z.cross(dir).normalize_or_zero();
            let up = dir.cross(across);
            let mut hits = [None; tool::PELLETS];
            for (j, &(x, y)) in tool::CONE.iter().enumerate() {
                let ray = (dir + (across * x + up * y) * 0.92).normalize_or_zero();
                let (point, victim, wall) = self.trace_round(map, h.pos, ray, 56.);
                self.rack
                    .streak(h.pos, point, if j == 0 { 0.045 } else { 0.029 }, 0.24);
                let seed = self.serial.wrapping_add((i * tool::PELLETS + j) as u32);
                if let Some((id, _)) = victim {
                    hits[j] = Some((id, eye.distance(point), point, seed));
                } else if wall {
                    self.marks.impact(map, h.pos, point, seed);
                }
            }
            landed |= self.impacts_from(hits, h.pos, breach::Impact::Choir);
        }
        self.landed = self.landed.saturating_add(u32::from(landed));
        self.cues.push(Cue::Choir(pair));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EYE: Vec3 = Vec3::new(50., 50., 1.6);
    fn rack(slot: usize, f: &mut Fight) {
        f.want = slot == 1;
        f.burst = f.want;
        f.rack.mounted = slot;
        f.rack.draw = slot;
        f.swap_age = 1.;
    }

    fn fire(both: bool) -> (Map, Fight) {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        rack(1, &mut f);
        f.trigger = true;
        f.supply.alt = both;
        f.triggers(
            &map,
            EYE,
            Control {
                front: Vec2::X,
                ..default()
            },
        );
        f.trigger = false;
        assert_eq!(f.choir.spent, if both { 3 } else { 2 });
        f.supply.reload = true;
        (map, f)
    }
    fn open(map: &Map, f: &mut Fight) {
        for _ in 0..50 {
            f.supplies(map, EYE);
            f.eject(map, EYE, Vec3::X, Vec2::ZERO);
        }
        assert_eq!(f.choir.spent, 0);
    }
    #[test]
    fn both_live_cases_clear_the_receiver_on_the_release_tick() {
        let (map, mut f) = fire(true);
        f.age = 2.;
        for _ in 0..50 {
            f.supplies(&map, EYE);
            f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
            if f.choir.spent == 0 {
                break;
            }
        }
        let opt = Options::default();
        let stroke = reload::Stroke::current(&f, &opt).unwrap();
        let gun = rig::display_pose(&f, &opt, Vec2::X).transform;
        let cases = f.choir.flying.map(|h| {
            let v = h.unwrap().pos - EYE;
            Vec2::new(-v.y, v.z) / v.x
        });
        // The camera-local model is uniformly shortened. Projection is
        // unchanged by that scale. Test the actual moving triangles.
        for group in works::GROUPS
            .iter()
            .filter(|g| g.slot == 1 && g.name != "hook")
        {
            let pose = gun.mul_transform(stroke.part(group));
            for face in group.shape().triangles() {
                let [a, b, c] = face.map(|v| {
                    let p = pose.transform_point(v);
                    p.xy() / -p.z
                });
                for point in cases {
                    let edges = [
                        (b - a).perp_dot(point - a),
                        (c - b).perp_dot(point - b),
                        (a - c).perp_dot(point - c),
                    ];
                    assert!(
                        edges.iter().any(|e| *e > 0.) && edges.iter().any(|e| *e < 0.),
                        "{} over {point:?}",
                        group.name
                    );
                }
            }
        }
    }

    fn crossing(map: &Map, f: &mut Fight) {
        open(map, f);
        for _ in 0..91 {
            f.eject(map, EYE, Vec3::X, Vec2::ZERO);
        }
    }

    #[test]
    fn a_bonus_shell_still_uses_the_two_physical_barrels() {
        for both in [false, true] {
            for limited in [false, true] {
                let (map, mut f) = episode::level("nightfall", 0.).unwrap();
                rack(1, &mut f);
                f.supply.limited = limited;
                f.supply.crates.fill(None);
                f.supply.reserve[1] = 0;
                f.pay_dodge(EYE);
                assert_eq!(f.supply.mag[1], 3);
                f.trigger = true;
                f.supply.alt = both;
                f.triggers(
                    &map,
                    EYE,
                    Control {
                        front: Vec2::X,
                        ..default()
                    },
                );
                f.trigger = false;
                assert_eq!(f.choir.spent, if both { 3 } else { 2 });
                f.supplies(&map, EYE);
                f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                let rounds = if both { 1 } else { 2 };
                assert_eq!(f.supply.mag[1], rounds);
                f.supply.reload = true;
                open(&map, &mut f);
                assert_eq!(f.choir.flying.each_ref().map(Option::is_some), [both, true]);
                for _ in 0..235 {
                    f.supplies(&map, EYE);
                    f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                }
                assert_eq!(f.supply.mag[1], if limited { rounds } else { 2 });
                f.supply.reload = true;
                open(&map, &mut f);
                assert!(f.choir.flying.iter().all(Option::is_none));
            }
        }
    }

    #[test]
    fn a_crate_or_dodge_during_the_stroke_keeps_the_original_cases() {
        for reward in 0..3 {
            let (map, mut f) = fire(true);
            f.supply.crates.fill(None);
            let mut first = None;
            for tick in 0..95 {
                if tick == 6 {
                    match reward {
                        1 => f.supply.crates[0] = Some(EYE - Vec3::Z * EYE.z),
                        2 => f.pay_dodge(EYE),
                        _ => {}
                    }
                }
                f.supplies(&map, EYE);
                f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                if first.is_none() && f.choir.flying.iter().all(Option::is_some) {
                    first = Some(tick);
                }
            }
            assert_eq!(f.supply.collected, u32::from(reward == 1));
            assert_eq!(f.supply.dodges, u32::from(reward == 2));
            assert_eq!(f.supply.mag[1], 2);
            assert_eq!(f.choir.spent, 0);
            assert_eq!(f.choir.flying.iter().flatten().count(), 2);
            assert!((36..=40).contains(&first.unwrap()));
        }
    }

    #[test]
    fn one_press_one_case_even_after_a_cancelled_reload() {
        let (map, mut f) = fire(false);
        for _ in 0..15 {
            f.supplies(&map, EYE);
            f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
        }
        assert!(f.choir.flying.iter().all(Option::is_none));
        f.supply.cancel();
        f.supply.reload = true;
        open(&map, &mut f);
        assert!(f.choir.flying[0].is_none());
        let at = f.choir.flying[1].unwrap().pos;
        f.supply.cancel();
        f.supply.reload = true;
        open(&map, &mut f);
        assert!(f.choir.flying[1].unwrap().pos.x > at.x + 2.);
        for _ in 0..200 {
            f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
        }
        assert!(f.choir.flying.iter().all(Option::is_none));
    }

    #[test]
    fn the_near_case_swallows_a_single_shot_and_the_rifle_fires_both_fans() {
        for (slot, pair) in [(0, false), (2, false), (4, false), (6, true)] {
            let (map, mut f) = fire(true);
            f.hp[0] = 10;
            f.centers[0] = EYE + Vec3::X * 12.;
            crossing(&map, &mut f);
            rack(slot, &mut f);
            let before = f.landed;
            f.shoot(&map, EYE, Vec3::X);
            assert_eq!(f.choir.flying.iter().flatten().count(), usize::from(!pair));
            assert_eq!(f.choir.trick == Trick::Twin, pair);
            assert_eq!(f.cues.last(), Some(&Cue::Choir(pair)));
            assert_eq!(f.landed, before + 1);
            assert!(f.hp[0] <= if pair { 6 } else { 8 });
        }
    }

    #[test]
    fn a_lit_pair_catches_an_airborne_hip_shot_but_turning_away_voids_the_mark() {
        for miss in [false, true] {
            let (map, mut f) = fire(true);
            open(&map, &mut f);
            f.supply.cancel();
            rack(6, &mut f);
            f.fire = 0.;
            f.flight.height = 1.5;
            for _ in 0..117 {
                f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
            }
            f.sight_brass(&map, EYE, Vec3::X);
            assert_eq!(f.choir.aligned, 2);
            assert!(f.rifle_spread() > 0.05);
            let dir = if miss {
                Vec2::from_angle(0.26)
            } else {
                Vec2::X
            };
            f.press_fire(dir.extend(0.));
            f.triggers(
                &map,
                EYE,
                Control {
                    front: dir,
                    ..default()
                },
            );
            assert_eq!(
                f.choir.flying.iter().flatten().count(),
                if miss { 2 } else { 0 }
            );
            assert_eq!(f.choir.trick == Trick::Twin, !miss);
            assert_eq!(f.supply.mag[6], 0);
        }
    }

    #[test]
    fn falling_past_a_lit_pair_honours_the_click_but_never_renews_a_miss() {
        for slot in [0, 6] {
            for delay in [0, 2, 7] {
                let (map, mut f) = fire(true);
                open(&map, &mut f);
                f.supply.cancel();
                rack(slot, &mut f);
                f.fire = 0.;
                f.flight.height = 1.5;
                let count = if slot == 6 { 2 } else { 1 };
                // Start late, once a real weapon change could have completed.
                for _ in 0..90 {
                    f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                }
                let mut reached = false;
                for _ in 0..80 {
                    f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                    f.sight_brass(&map, EYE, Vec3::X);
                    if reached && f.choir.aligned < count {
                        break;
                    }
                    reached |= f.choir.aligned == count;
                }
                assert!(reached && f.choir.aligned < count);
                for _ in 0..delay {
                    f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
                    f.sight_brass(&map, EYE, Vec3::X);
                }
                assert_eq!(
                    f.brass_marks(&map, EYE, Vec3::X, true)
                        .iter()
                        .flatten()
                        .count()
                        == count as usize,
                    delay < 7
                );
                if delay < 7 {
                    let side = Vec2::from_angle(0.15).extend(0.);
                    assert_eq!(
                        f.brass_marks(&map, EYE, side, true),
                        f.brass_marks(&map, EYE, side, false)
                    );
                    let dir = Vec2::from_angle(0.26).extend(0.);
                    assert_eq!(f.brass_marks(&map, EYE, dir, true), [None; 2]);
                    f.press_fire(Vec3::X);
                    f.triggers(
                        &map,
                        EYE,
                        Control {
                            front: Vec2::X,
                            ..default()
                        },
                    );
                    assert!(f.cues.contains(&Cue::Choir(slot == 6)));
                }
            }
        }
    }

    #[test]
    fn brass_respects_a_miss_a_nearer_guard_and_the_press() {
        let (map, mut f) = fire(true);
        crossing(&map, &mut f);
        rack(6, &mut f);
        f.shoot(&map, EYE, Vec3::Y);
        f.hp[0] = 8;
        f.centers[0] = EYE + Vec3::X * 2.7;
        f.shoot(&map, EYE, Vec3::X);
        assert!(f.choir.flying.iter().all(Option::is_some));
        for h in f.choir.flying.iter_mut().flatten() {
            h.pos = Vec3::new(63., 29., 1.6);
        }
        f.shoot(&map, Vec3::new(53., 29., 1.6), Vec3::X);
        assert_eq!(f.choir.notice, 0.);
        for h in f.choir.flying.iter_mut().flatten() {
            h.pos = Vec3::new(55.99, 29., 1.6);
        }
        f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
        assert!(f.choir.flying.iter().all(Option::is_none));
    }

    #[test]
    fn both_hulls_stay_in_reach_for_a_real_reaction_after_switching() {
        let (map, mut f) = fire(true);
        open(&map, &mut f);
        // The hulls also start near the muzzle, while the shotgun is
        // still in hand. Follow the actual draw before measuring the fall.
        f.choose_slot(6);
        f.fire = 0.;
        let mut window = Vec::new();
        for n in 0..178 {
            f.chamber();
            f.eject(&map, EYE, Vec3::X, Vec2::ZERO);
            f.sight_brass(&map, EYE, Vec3::X);
            if f.choir.aligned == 2 {
                window.push(n);
            }
        }
        assert!(window.len() >= 40 && window.len() <= 65, "{window:?}");
        assert_eq!(window.last().unwrap() - window[0] + 1, window.len());
        assert_eq!(f.choir.aligned, 0);
    }
    #[test]
    fn a_clear_sight_with_an_obstructed_barrel_has_no_gold_mark() {
        let (map, mut f) = episode::level("nf_siding", 0.).unwrap();
        rack(0, &mut f);
        f.hp = [0; MAX_FOES];
        let brass = Vec3::new(89.10909, 40.664543, 1.76);
        f.choir.flying[0] = Some(Hull {
            pos: brass,
            bearing: Vec3::X,
            range: 13.,
            draw_range: 13.,
            scale: 1.,
            arc: 1.,
            focus: brass,
            glint: None,
            age: 0.6,
        });
        let mut blocked = 0;
        let mut clear = 0;
        for i in -80..100 {
            let eye = Vec3::new(77.318306, 47.15691 + i as f32 * 0.02, 1.6);
            let d = (brass - eye).normalize();
            if trace::surface(&map, eye, brass).is_some() {
                continue;
            }
            let origin = f.origin(eye, d, f.tip());
            f.sight_brass(&map, eye, d);
            if trace::surface(&map, eye, origin).is_some()
                || trace::surface(&map, origin, brass).is_some()
            {
                blocked += 1;
                assert_eq!(f.choir.aligned, 0);
            } else {
                clear += 1;
                assert_eq!(f.choir.aligned, 1);
            }
        }
        assert!(blocked > 0 && clear > 0, "{blocked} and {clear}");
    }
    #[test]
    fn leeway_is_bounded_and_never_takes_a_shortcut_through_a_target() {
        let (map, mut f) = fire(false);
        crossing(&map, &mut f);
        rack(0, &mut f);
        let h = f.choir.flying[1].as_mut().unwrap();
        h.pos = EYE + Vec3::new(6., 0.52, 0.);
        assert_eq!(catch_depth(EYE, Vec3::X, h.pos, h.scale, h.arc), Some(6.));
        assert_eq!(
            catch_depth(EYE, Vec3::X, EYE + Vec3::new(6., 0.73, 0.), 1., 1.),
            None
        );
        assert_eq!(
            catch_depth(EYE, Vec3::X, EYE + Vec3::new(19., 0.75, 0.), 1., 1.),
            None
        );
        assert_eq!(
            catch_depth(EYE, Vec3::X, EYE + Vec3::new(-1., 0., 0.), 1., 1.),
            None
        );
        assert_eq!(
            catch_depth(EYE, Vec3::X, EYE + Vec3::new(0.44, 0., 0.), 1., 1.),
            None
        );
        assert!(
            f.hulls_in_line(&map, EYE, Vec3::X, EYE, 5.95, true)[0]
                .0
                .is_infinite()
        );
        assert_eq!(f.hulls_in_line(&map, EYE, Vec3::X, EYE, 6.1, true)[0].0, 6.);
        f.shoot(&map, EYE, Vec3::X);
        assert_eq!(f.cues.last(), Some(&Cue::Choir(false)));
    }
    #[test]
    fn moving_cases_follow_actual_displacement_even_when_input_is_reversed() {
        let (map, mut f) = fire(false);
        let dir = Vec2::Y * 8.;
        let mut eye = EYE;
        for _ in 0..50 {
            f.supplies(&map, eye);
            f.eject(&map, eye, Vec3::X, dir);
            eye += dir.extend(0.) * DT;
        }
        for _ in 0..91 {
            f.eject(&map, eye, Vec3::X, -dir);
            eye += dir.extend(0.) * DT;
        }
        let h = f.choir.flying[1].unwrap();
        assert!(catch_depth(eye, Vec3::X, h.pos, h.scale, h.arc).is_some());
        assert!(catch_depth(EYE, Vec3::X, h.pos, h.scale, h.arc).is_none());
    }

    #[test]
    fn run_reverse_slide_jump_dash_and_hook_keep_a_paid_follow_up_in_view() {
        for twin in [false, true] {
            let (mut map, _) = episode::level("nightfall", 0.).unwrap();
            map.sectors[0].obstacles.clear();
            let mut f = Fight {
                timers: [100.; MAX_FOES],
                ..default()
            };
            rack(1, &mut f);
            let mut p = SPAWN;
            let mut c = Control {
                front: Vec2::NEG_X,
                eye: crate::EYE_OFFSET,
                ..default()
            };
            f.trigger = !twin;
            f.supply.alt = twin;
            f.tick(&map, &mut p, c);
            f.supply.reload = true;
            for _ in 0..76 {
                f.tick(&map, &mut p, c);
                if f.choir.flying[1].is_some() {
                    break;
                }
            }
            let end = usize::from(!twin);
            let focus = f.choir.flying[end].unwrap().focus;
            let slot = if twin { 6 } else { 0 };
            f.choose_slot(slot);
            let ammo = f.supply.mag[slot];
            let mut ready = 0;
            let mut peak = 0_f32;
            for n in 0..107 {
                if twin {
                    f.supply.aim_held = true;
                    f.rack.hook_requested = n == 45;
                } else {
                    c.motion = match n {
                        0..20 | 59..74 => Vec2::Y,
                        20..59 | 74..94 => Vec2::NEG_Y,
                        _ => Vec2::X,
                    };
                    f.flight
                        .input(matches!(n, 38 | 70), n == 23, (23..38).contains(&n));
                    f.jump = n == 74;
                }
                f.tick(&map, &mut p, c);
                if !twin && n == 30 {
                    assert!(f.flight.sliding());
                }
                peak = peak.max(f.flight.height);
                assert_eq!(f.serial, 1);
                let eye = f.player_eye(&map, p, c.eye);
                for i in end..2 {
                    let h = f.choir.flying[i].unwrap();
                    let v = h.pos - eye;
                    assert!(v.x < -0.55 && v.y.abs() < -0.25 * v.x && v.z.abs() < -0.25 * v.x);
                    assert_eq!(h.focus, focus);
                    for calm in [false, true] {
                        assert_eq!(f.choir.pose(i, calm, eye).unwrap().translation, h.pos);
                    }
                }
                ready += usize::from(f.choir.aligned == 1 + u8::from(twin));
            }
            assert!(ready > 12);
            if twin {
                assert!(f.scoped() && f.cues.contains(&Cue::CatchLine));
                assert!(p.x < SPAWN.x - 4.);
            } else {
                assert!(peak > 3. && f.flight.jumped_twice);
                assert!(f.cues.contains(&Cue::Dash));
            }
            let mut expected = f.choir.flying[end].unwrap();
            expected.age += DT;
            if twin {
                f.press_fire(Vec3::NEG_X);
            } else {
                c.hold = true;
            }
            f.tick(&map, &mut p, c);
            let eye = f.player_eye(&map, p, c.eye);
            assert!(expected.place(&map, eye, Vec3::NEG_X, end, twin));
            assert_eq!(f.aim_end, expected.pos);
            assert!(f.choir.flying.iter().all(Option::is_none));
            assert_eq!((f.serial, f.supply.mag[slot]), (2, ammo - 1));
            assert!(f.cues.contains(&Cue::Choir(twin)));
        }
    }

    #[test]
    fn a_turn_keeps_the_rim_visible_but_the_player_must_aim_to_catch_it() {
        let (map, mut f) = fire(false);
        open(&map, &mut f);
        f.choose_slot(0);
        f.fire = 0.;
        let mut aim = Vec3::X;
        for n in 0..102 {
            f.chamber();
            aim = Vec2::from_angle(n as f32 * 0.025).extend(0.);
            f.eject(&map, EYE, aim, Vec2::ZERO);
            let v = f.choir.flying[1].unwrap().pos - EYE;
            assert!(v.dot(aim) > 0.55);
            assert!(v.dot(aim.cross(Vec3::Z)).abs() < 0.38 * v.dot(aim));
            assert!(v.z.abs() < 0.30 * v.dot(aim));
        }
        f.sight_brass(&map, EYE, aim);
        assert_eq!(f.choir.aligned, 0);
        f.shoot(&map, EYE, aim);
        let h = f.choir.flying[1].unwrap();
        assert_eq!(f.choir.notice, 0.);
        let aim = (h.pos - EYE).normalize();
        for _ in 0..41 {
            f.feedback(EYE);
            f.eject(&map, EYE, aim, Vec2::ZERO);
        }
        let at = f.choir.flying[1].unwrap().pos;
        let aim = (at - EYE).normalize();
        f.sight_brass(&map, EYE, aim);
        assert_eq!(f.choir.aligned, 1);
        f.shoot(&map, EYE, aim);
        assert_eq!(f.aim_end, at);
        assert!(f.choir.flying[1].is_none());
    }

    #[test]
    fn trestle_keeps_both_spinning_cases_inside_the_glass_through_a_turn() {
        let mesh = hull();
        for (yaw, pitch, reacquire) in [(0., -0.18, false), (1.7, 0.41, true), (-1.9, -0.12, true)]
        {
            let (map, _) = episode::level("nightfall", 0.).unwrap();
            let mut f = Fight {
                timers: [100.; MAX_FOES],
                ..default()
            };
            rack(1, &mut f);
            let mut p = SPAWN;
            let mut c = Control {
                front: Vec2::X,
                eye: crate::EYE_OFFSET,
                ..default()
            };
            f.supply.alt = true;
            f.tick(&map, &mut p, c);
            f.supply.reload = true;
            for _ in 0..76 {
                f.tick(&map, &mut p, c);
                if f.choir.flying.iter().all(Option::is_some) {
                    break;
                }
            }
            assert_eq!(f.choir.flying[1].unwrap().age, 0.);
            f.choose_slot(6);
            f.begin_scope();
            let mut settling = false;
            let mut full = 0;
            for n in 1..=if reacquire { 132 } else { 96 } {
                let turn = (n as f32 / 96.).min(1.);
                c.front = Vec2::from_angle(yaw * turn);
                c.pitch = pitch * turn;
                if reacquire {
                    c.motion = match n {
                        1..=30 => Vec2::Y,
                        31..=60 => Vec2::NEG_Y,
                        _ => Vec2::ZERO,
                    };
                }
                f.tick(&map, &mut p, c);
                if !f.scoped() {
                    assert!(n <= 40);
                    continue;
                }
                let eye = f.player_eye(&map, p, c.eye);
                let aim = c.front.extend(c.pitch).normalize();
                let right = aim.cross(Vec3::Z).normalize();
                let up = right.cross(aim);
                settling |= f.supply.braced < supply::SETTLE;
                full += usize::from(f.supply.braced == supply::SETTLE);
                for calm in [false, true] {
                    let mut opt = Options { calm, ..default() };
                    opt.prefs.lens = true;
                    let focal = 180. / (vfx::camera_fov(&f, &opt) * 0.5).tan();
                    let [a, b] = [0, 1].map(|i| {
                        let pose = f.choir.pose(i, calm, eye).unwrap();
                        let mut extent = f32::INFINITY;
                        for &point in &mesh.pos {
                            let v = pose.transform_point(Vec3::from_array(point)) - eye;
                            assert!(v.dot(aim) > 0.);
                            let pixel = Vec2::new(v.dot(right), v.dot(up)) * (focal / v.dot(aim));
                            assert!(pixel.length() < 146., "tick {n}, case {i}, {pixel:?}");
                            extent = extent.min(if i == 0 { pixel.x } else { -pixel.x });
                        }
                        extent
                    });
                    assert!(a + b > 0., "overlapping rims at tick {n}");
                }
                if n == 96 {
                    assert_eq!(f.choir.aligned, 0);
                }
            }
            assert!(settling && full >= 40);
            if reacquire {
                // Aim through the centre of the pair as it was actually drawn.
                let eye = f.player_eye(&map, p, c.eye);
                let [a, b] = f.choir.flying.map(|h| (h.unwrap().pos - eye).normalize());
                let aim = (a + b).normalize();
                c.front = aim.xy().normalize();
                c.pitch = aim.z / aim.xy().length();
                f.tick(&map, &mut p, c);
                assert_eq!(f.choir.aligned, 2);
            }
            f.press_fire(c.front.extend(c.pitch).normalize());
            f.tick(&map, &mut p, c);
            assert_eq!(f.serial, 2);
            assert_eq!(
                f.choir.flying.iter().flatten().count(),
                if reacquire { 0 } else { 2 }
            );
            assert_eq!(f.cues.contains(&Cue::Choir(true)), reacquire);
        }
    }

    #[test]
    fn grazing_the_boiler_wall_and_platform_header_leaves_both_spins_clear() {
        let mesh = hull();
        for (level, eye, aim, age) in [
            (
                "nightfall",
                Vec3::new(50., 17., 1.6),
                Vec2::from_angle(-0.24).extend(0.),
                96,
            ),
            (
                "nf_platform",
                Vec3::new(72., 50., 1.6),
                Vec3::new(1., 0., 0.82).normalize(),
                127,
            ),
        ] {
            let (map, _) = episode::level(level, 0.).unwrap();
            let (_, mut f) = fire(false);
            for _ in 0..76 {
                f.supplies(&map, eye);
                f.eject(&map, eye, aim, Vec2::ZERO);
                if f.choir.flying[1].is_some() {
                    break;
                }
            }
            assert_eq!(f.choir.flying[1].unwrap().age, 0.);
            for tick in 1..=age {
                f.eject(&map, eye, aim, Vec2::ZERO);
                let h = f.choir.flying[1].unwrap();
                if tick == age {
                    assert!(h.scale > 0.65 && h.scale < 1., "{level} scale {}", h.scale);
                }
                for calm in [false, true] {
                    let pose = f.choir.pose(1, calm, eye).unwrap();
                    for &point in &mesh.pos {
                        let v = pose.transform_point(Vec3::from_array(point));
                        if level == "nightfall" {
                            assert!(v.y > 16., "tick {tick}, {v:?}");
                        } else {
                            assert!(v.x < 76. || v.z < 5.6, "tick {tick}, {v:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn boiler_trim_clears_both_spins_without_moving_the_shot() {
        let mesh = hull();
        let eye = Vec3::new(49.75754, 16.65, 1.6);
        for initial in [Vec3::X, Vec3::NEG_Y] {
            let (map, mut f) = fire(true);
            for _ in 0..76 {
                f.supplies(&map, eye);
                f.eject(&map, eye, initial, Vec2::ZERO);
                if f.choir.spent == 0 {
                    break;
                }
            }
            // Turn along the panels after 66 frames, then withhold the shot
            // until expiry. Also check a point-blank throw into the wall.
            for tick in 0..=198 {
                if tick > 0 {
                    let aim = if initial == Vec3::X && tick >= 131 {
                        Vec2::from_angle(-0.35).extend(0.)
                    } else {
                        initial
                    };
                    f.eject(&map, eye, aim, Vec2::ZERO);
                }
                for i in 0..2 {
                    let h = f.choir.flying[i].unwrap();
                    if initial == Vec3::X && i == 0 && tick == 186 {
                        // Original physical centre on capture frame 171.
                        assert!(h.pos.distance(Vec3::new(52.61961, 16.07358, 1.22107)) < 0.001);
                    }
                    for calm in [false, true] {
                        let pose = f.choir.pose(i, calm, eye).unwrap();
                        let depth = pose.scale.x / (h.size() * h.scale);
                        assert!(depth > 0. && depth <= 1.);
                        let expected = eye + (h.pos - eye) * depth;
                        assert!(pose.translation.distance(expected) < 1e-5);
                        for &point in &mesh.pos {
                            let v = pose.transform_point(Vec3::from_array(point));
                            assert!(v.y > 16.19, "tick {tick}, case {i}, {v:?}");
                        }
                    }
                }
            }
            f.eject(&map, eye, initial, Vec2::ZERO);
            assert!(f.choir.flying.iter().all(Option::is_none));
        }
    }

    #[test]
    fn short_throws_keep_visual_and_hit_size_together_and_cannot_pierce_the_press() {
        let (mut map, mut f) = fire(false);
        map.sectors[0].ceiling_height = 1.87;
        let eye = Vec3::new(54., 29., 1.6);
        for n in 0..143 {
            f.supplies(&map, eye);
            f.eject(&map, eye, Vec3::X, Vec2::ZERO);
            if n < 50 {
                continue;
            }
            let h = f.choir.flying[1].unwrap();
            let pose = f.choir.pose(1, false, eye).unwrap();
            assert!(h.range >= MIN_RANGE && h.pos.x < 56.);
            assert!(h.pos.z + 31. * pose.scale.x <= 1.871);
            assert!(trace::surface(&map, eye, h.pos).is_none());
            assert_eq!(pose.translation, h.pos);
            assert!((pose.scale.x - h.size() * h.scale).abs() < 1e-6);
        }
        let h = f.choir.flying[1].unwrap();
        assert!(h.scale < 0.5);
        let miss = (Vec3::X - Vec3::Y * 0.13).normalize();
        assert!(catch_depth(eye, miss, h.pos, h.scale, h.arc).is_none());
        rack(0, &mut f);
        f.hp[0] = 9;
        f.centers[0] = eye + 10. * Vec3::X;
        f.shoot(&map, eye, (h.pos - eye).normalize());
        assert_eq!(f.aim_end, h.pos);
        assert!(f.choir.flying[1].is_none());
        assert_eq!(f.hp[0], 9);
        let (map, mut f) = fire(false);
        let eye = Vec3::new(55.7, 29., 1.6);
        for _ in 0..50 {
            f.supplies(&map, eye);
            f.eject(&map, eye, Vec3::X, Vec2::ZERO);
        }
        assert_eq!(f.choir.spent, 0);
        assert!(f.choir.flying.iter().all(Option::is_none));
    }
}
