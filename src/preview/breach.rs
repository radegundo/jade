//! A hit on an open part and the shortcut shown in Practice follow the
//! same rule. The part is posed by the enemy rig at simulation time.
//! All damage still enters through a traced shot, sweep or parry.
use super::*;

struct Entry {
    label: &'static str,
    hint: &'static str,
    payoff: &'static str,
    radius: f32,
}
const fn entry(
    label: &'static str,
    hint: &'static str,
    payoff: &'static str,
    radius: f32,
) -> Entry {
    Entry {
        label,
        hint,
        payoff,
        radius,
    }
}

// Slightly forgiving at the rim. The smallest detailed parts are only a
// few pixels across at the far end of a court.
const BOOK: [Entry; hunt::COUNT as usize + 1] = [
    entry("", "", "", 0.),
    entry(
        "TAIL BELLOWS",
        "SIDESTEP THE RUSH / HIT ITS TAIL",
        "BELLOWS TORN",
        0.57,
    ),
    entry(
        "STEERING JAW",
        "HIT THE SIDE JAW AS SPUR COMMITS",
        "STEERING LOST",
        0.56,
    ),
    entry("CROWN", "JUMP THE WAVE / HIT THE CROWN", "BELL SPLIT", 0.58),
    entry(
        "HINGE",
        "PARRY THE CUT OR HIT THE TOP PIN",
        "BLADES PARTED",
        0.59,
    ),
    entry(
        "LANTERN",
        "SHOOT BETWEEN THE FORKED SHOTS",
        "LIGHTS OUT",
        0.42,
    ),
    entry(
        "BELLY SCOOP",
        "DUCK THE DIVE / SHOOT UNDERNEATH",
        "DIVE BROKEN",
        0.51,
    ),
    entry(
        "ASH GILLS",
        "BURST THE GILLS TO CLEAR THE ASH",
        "ASH PURGED",
        0.52,
    ),
    entry(
        "THROAT",
        "RETURN A NOTE OR SHOOT THE HORN",
        "CHIME SILENCED",
        0.42,
    ),
    entry(
        "LENS",
        "HIT THE LOCKED LENS OR PARRY",
        "PRISM SHATTERED",
        0.60,
    ),
    entry(
        "TORCH TANK",
        "PASS THE FLAME / SHOOT THE TANK",
        "TANK RUPTURE",
        0.64,
    ),
    entry(
        "BRAKE PAWL",
        "PARRY THE CHAIN OR SHOOT THE PAWL",
        "CHAIN SNAPPED",
        0.52,
    ),
    entry(
        "PISTON",
        "GET ABOVE THE MORTAR / HIT THE CAP",
        "PISTON JAMMED",
        0.66,
    ),
    entry(
        "MEND CABLE",
        "CUT THE REPAIR LINE WITH A SHOT",
        "CABLE SEVERED",
        0.54,
    ),
    entry(
        "REAR RIBS",
        "BLAST THE SHUTTERS OR HIT THE BACK",
        "ARMOR STRIPPED",
        0.61,
    ),
    entry(
        "CATCH BASKET",
        "FEED IT A ROCKET / HIT THE CLAMP",
        "CATCH DETONATED",
        0.52,
    ),
    entry(
        "RETURN RING",
        "PASS THE RAM / HIT THE REAR RING",
        "TURRET SHEARED",
        0.75,
    ),
];

pub(super) fn hint(id: u8) -> &'static str {
    BOOK[id as usize].hint
}

pub(super) struct Cue {
    pub label: &'static str,
    pub hint: &'static str,
    pub armed: bool,
    pub point: Vec3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Impact {
    Shot,
    Choir,
    Blade,
    Rocket,
    Parry,
    Note,
    Beam,
    LastStop,
}

// Closest contact between a normalized sight ray and the part of the
// Tender's actual repair line between the bodies. Never extend the wire.
fn cable_hit(origin: Vec3, dir: Vec3, [a, b]: [Vec3; 2]) -> Option<f32> {
    let edge = b - a;
    let across = edge - dir * edge.dot(dir);
    let at = (origin - a).dot(across) / across.length_squared().max(1e-6);
    if !(0.0..=1.0).contains(&at) {
        return None;
    }
    let point = a + edge * at;
    if point.distance(a) < 1.65 || point.distance(b) < 1.65 {
        return None;
    }
    trace::sphere(origin, dir, point, 0.28)
}

pub(super) struct Volley<'a> {
    pub groups: usize,
    pub sites: &'a [Vec3],
}

impl Fight {
    pub(super) fn breach_cue(&self, i: usize) -> Cue {
        let id = self.hunt.id[i];
        let entry = &BOOK[id as usize];
        Cue {
            label: entry.label,
            hint: entry.hint,
            armed: self.joint_open(i),
            point: rig::weak_parts::point(self, i, self.sensor_calm),
        }
    }

    pub(super) fn recent_breach(&self) -> Option<(&'static str, f32)> {
        let (id, age) = self.last_breach?;
        let left = 0.84 - (self.age - age);
        (left > 0.).then_some((BOOK[id as usize].payoff, left))
    }

    // Some faces are inset into the broad collision volume. Facing and the
    // real ray are required even when the broad hull itself is impossible
    // to miss. In particular a head-on shot cannot claim the back of a tank.
    pub(super) fn joint_contact(&self, i: usize, from: Vec3, dir: Vec3) -> Option<f32> {
        if self.hunt.id[i] == 0 || !self.joint_open(i) {
            return None;
        }
        let entry = &BOOK[self.hunt.id[i] as usize];
        let normal = rig::weak_parts::normal(self, i, self.sensor_calm);
        let point = self.breach_cue(i).point;
        // Lattice's two side wings cover the rear grille from a
        // grazing angle, even with its ribs lit.
        let limit = if self.hunt.id[i] == 14 { 0.57 } else { 0. };
        let joint = if normal.dot((from - point).normalize_or_zero()) > limit {
            trace::sphere(from, dir, point, entry.radius)
        } else {
            None
        };
        let cable = self
            .live_cable(i)
            .and_then(|line| cable_hit(from, dir, line));
        match (joint, cable) {
            (Some(j), Some(c)) => Some(j.min(c)),
            _ => joint.or(cable),
        }
    }

    // Re-check the actual leg of the shot, not a second ray from the
    // player's current position. This also handles a fan fired from brass.
    fn struck_part(&self, i: usize, from: Vec3, at: Vec3) -> bool {
        let d = at - from;
        let Some(dir) = d.try_normalize() else {
            return false;
        };
        self.joint_contact(i, from, dir)
            .is_some_and(|t| (t - d.length()).abs() < 0.022)
    }

    // A counter either breaks the machine outright, or shears its plate
    // and leaves exactly two light hits of resistance on a fresh machine.
    // The following pin consumes this opening before another pellet arrives.
    pub(super) fn counter_hit(
        &mut self,
        i: usize,
        from: Vec3,
        at: Vec3,
        via: Impact,
        strength: usize,
        distance: f32,
    ) -> bool {
        self.counter_group(
            i,
            from,
            at,
            via,
            distance,
            Volley {
                groups: strength,
                sites: &[at],
            },
        )
    }

    pub(super) fn counter_group(
        &mut self,
        i: usize,
        from: Vec3,
        at: Vec3,
        via: Impact,
        distance: f32,
        volley: Volley<'_>,
    ) -> bool {
        let strength = volley.groups;
        let id = self.hunt.id[i];
        if id == 0 || !self.active(i) || self.drill || self.supply.pin[i] > 0. {
            return false;
        }
        let open = self.joint_open(i);
        let part = open
            && matches!(via, Impact::Shot | Impact::Choir | Impact::LastStop)
            && self.struck_part(i, from, at);
        let air = self.flight.airborne();
        let finish = match (id, via) {
            (4 | 11, Impact::Parry) => true,
            (8, Impact::Note | Impact::LastStop) => true,
            (9, Impact::Beam) => true,
            (3, Impact::Blade) if air && open => true,
            (4, Impact::Blade) if open => true,
            (7, Impact::Choir) if open => true,
            (12, Impact::Blade) if open && air && from.z > self.centers[i].z => true,
            (14, Impact::Rocket) if self.shutters(i) && strength >= 2 => true,
            (15, Impact::Blade) if open => true,
            // A well-timed light hit to the steering or heat plant stalls
            // the mechanism. A heavy hit drives the same part through it.
            _ if part => {
                strength >= 2
                    || matches!(id, 1 | 5 | 6 | 8 | 9 | 10 | 13 | 14 | 15 | 16)
                    || (id == 3 && air)
            }
            _ => return false,
        };
        let damage = if finish {
            self.hp[i]
        } else {
            self.hunt.actors[i].rated().saturating_sub(2).max(1)
        };
        self.throw_clutch(i);
        self.last_breach = Some((id, self.age));
        self.contact[i] = at;
        self.fx
            .burst(at, self.serial.wrapping_add(53), fx::Kind::Hit);
        // The blade already paid for the catch. A lethal return cannot
        // repair a second time when the target is standing nearby.
        let close = distance < 15.
            && !matches!(
                via,
                Impact::Parry | Impact::Beam | Impact::Note | Impact::LastStop
            );
        // Preserve the actual pellet order for the red cut. A free
        // interrupt is not surplus force on its own. A heavy group that
        // drives the plate through the body can leave another group over.
        let cost = if matches!(via, Impact::Shot | Impact::Choir)
            && matches!(id, 1 | 5 | 6 | 8 | 9 | 10 | 13 | 14 | 15 | 16)
        {
            1
        } else {
            2
        };
        let excess = if strength > cost.min(self.hp[i] as usize) {
            volley.sites
        } else {
            &[]
        };
        self.apply_wound(i, excess, damage, close);
        true
    }
}
