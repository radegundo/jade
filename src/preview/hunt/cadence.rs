//! Stagger new attacks at the beginning of a tell. Nothing here changes
//! a committed strike, moves a target, or makes an existing bullet harmless.
use super::*;

impl Fight {
    pub(super) fn defer_tell(&self, slot: usize, map: &Map, eye: Vec3) -> bool {
        let mut others = (0..MAX_FOES).filter(|&j| j != slot && self.active(j));
        if self.hunt.mode < 2 && self.express().is_none() {
            return others.any(|j| (0.32..=0.60).contains(&self.timers[j]));
        }
        // At most two demands at the start of a new warning. A volley,
        // sweep, charge or marked patch of ground can outlive its timer.
        let mut occupied = 0;
        for j in others {
            let a = &self.hunt.actors[j];
            if self.supply.pin[j] > 0. || a.link.is_some() {
                continue;
            }
            // A charge closing through another fighter's three-shot fan can
            // arrive on the middle beat. Let the last round leave first.
            let pending_fan = self.timers[j] <= 0.60
                && (self.hunt.id[j] == 8 || (self.hunt.id[j] == 16 && !a.rounds.is_multiple_of(2)));
            if (pending_fan || a.salvo > 0)
                && charge(
                    self.hunt.id[slot],
                    self.hunt.actors[slot].rounds.wrapping_add(1),
                )
                .1 > 0.
            {
                return true;
            }
            if self.timers[j] <= 0.60 {
                // Leave a longer gap for attacks that take away a lane.
                // Two calls cannot start on the same simulation tick.
                let wide = |id| matches!(id, 3 | 7 | 8 | 10..=12 | 16);
                let gap = if wide(self.hunt.id[slot]) || wide(self.hunt.id[j]) {
                    0.42
                } else {
                    0.28
                };
                if self.timers[j] >= 0.60 - gap {
                    return true;
                }
                occupied += 1;
            } else if a.salvo > 0
                || (a.rounds > 0
                    && a.report.is_none()
                    && self.attack_age(j).is_some()
                    && (self.hunt.id[j] != 11 || self.sent[j] < machinery::CHAIN_END))
            {
                occupied += 1;
            }
        }
        if self.steam.armed
            && self.route.sheet.vent.is_some_and(|v| {
                v.gap(eye.xy()).length_squared() <= 9.
                    && matches!(
                        v.phase(self.steam.clock),
                        vent::Phase::Warning | vent::Phase::Blast
                    )
            })
        {
            occupied += 1;
        }
        if occupied != 1 {
            return occupied > 1;
        }
        // Count a close passage only when the current flight still crosses
        // the player's body before cover. No knowledge enters an actor's aim.
        self.shots.iter().any(|b| {
            !b.passed
                && (eye - b.pos).dot(b.dir) > 0.
                && trace::sphere(b.pos, b.dir, eye, 1.2).is_some_and(|d| {
                    d <= counter::SPEED * 0.45
                        && trace::surface(map, b.pos, b.pos + b.dir * d).is_none()
                        && trace::surface(map, b.pos, eye).is_none()
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn booth() -> (Map, Fight, Vec3) {
        let (map, mut f) = episode::level("nightfall", 0.).unwrap();
        f.set_hunt(&map, 10);
        f.started = true;
        f.timers = [1.0; MAX_FOES];
        assert_eq!(f.hunt.id, trio([9, 10, 11]));
        (map, f, SPAWN.extend(crate::EYE_OFFSET))
    }
    #[test]
    fn one_heavy_tell_can_join_late_but_a_third_waits() {
        let (m, mut f, eye) = booth();
        f.timers[0] = 0.24;
        assert!(f.defer_tell(1, &m, eye));
        f.timers[0] = 0.13;
        assert!(!f.defer_tell(1, &m, eye));
        f.timers[1] = 0.11;
        assert!(f.defer_tell(2, &m, eye));
        f.supply.pin[0] = 0.3;
        assert!(!f.defer_tell(2, &m, eye));
        f.supply.pin[0] = 0.;
        f.hp[1] = 0;
        assert!(!f.defer_tell(2, &m, eye));
    }
    #[test]
    fn a_charge_waits_out_a_fan_but_a_bolt_can_answer_it() {
        let (m, mut f, eye) = booth();
        f.hunt.id = trio([8, 6, 9]);
        f.timers[0] = 0.10;
        assert!(f.defer_tell(1, &m, eye));
        assert!(!f.defer_tell(2, &m, eye));
        f.timers[0] = 2.8;
        f.hunt.actors[0].salvo = 1;
        assert!(f.defer_tell(1, &m, eye));
        f.hunt.actors[0].salvo = 0;
        assert!(!f.defer_tell(1, &m, eye));
        f.timers[0] = 0.10;
        f.hunt.id[0] = 16;
        assert!(!f.defer_tell(1, &m, eye));
        f.hunt.actors[0].rounds = 1;
        assert!(f.defer_tell(1, &m, eye));
        f.supply.pin[0] = 0.6;
        assert!(!f.defer_tell(1, &m, eye));
    }

    #[test]
    fn a_shell_keeps_its_place_until_spent() {
        let (m, mut f, eye) = booth();
        f.hunt.id[0] = 12;
        let a = &mut f.hunt.actors[0];
        a.rounds = 1;
        a.drop = Some([eye; 3]);
        f.sent[0] = 0.61;
        f.hunt.actors[1].salvo = 1;
        assert!(f.defer_tell(2, &m, eye));
        f.hunt.actors[0].hit = true;
        assert!(!f.defer_tell(2, &m, eye));
        f.hunt.actors[0].hit = false;
        f.sent[0] = 0.78;
        assert!(!f.defer_tell(2, &m, eye));
    }
    #[test]
    fn only_a_bolt_on_course_reserves_the_second_response() {
        let (m, mut f, eye) = booth();
        f.timers[1] = 0.1;
        let p = eye + Vec3::X * 5.;
        f.shots.push(Bolt {
            pos: p,
            start: p,
            dir: Vec3::NEG_X,
            passed: false,
        });
        assert!(f.defer_tell(2, &m, eye));
        f.shots[0].dir = Vec3::X;
        assert!(!f.defer_tell(2, &m, eye));
        f.shots[0].dir = Vec3::NEG_X;
        f.shots[0].pos.y += 2.5;
        assert!(!f.defer_tell(2, &m, eye));
        f.shots[0].pos = p;
        f.shots[0].passed = true;
        assert!(!f.defer_tell(2, &m, eye));
    }
    #[test]
    fn a_nearby_steam_warning_uses_space_only_while_active() {
        let (m, mut f, eye) = booth();
        let grate = vent::Vent {
            at: eye.xy(),
            quarter: 0,
            idle: 120,
            warning: 80,
            blast: 40,
            cooldown: 60,
        };
        f.route.sheet.vent = Some(grate);
        f.timers[1] = 0.09;
        f.steam.armed = true;
        for (tick, wait) in [(0, false), (120, true), (210, true), (245, false)] {
            f.steam.clock = tick;
            assert_eq!(f.defer_tell(0, &m, eye), wait);
        }
        f.steam.clock = 135;
        assert!(!f.defer_tell(0, &m, eye + Vec3::X * 12.));
    }
    #[test]
    fn platform_door_has_room_for_a_response_after_the_first_pair() {
        let (map, base) = episode::level("nf_platform", 0.).unwrap();
        let mut sheet = base.route.sheet;
        let gate = sheet.gates[1];
        sheet.gates = vec![gate];
        sheet.spawn = gate.center() - Vec2::X * 5.;
        for (actor, offset) in sheet.actors.iter_mut().zip([-4., 0., 4.]) {
            actor.at = gate.center() + Vec2::new(4., offset);
            actor.kind = episode::Kind::Sentry;
            actor.lane = 0.;
            actor.first = 0.90;
            actor.wake = None;
        }
        sheet.validate("nf_platform", &map).unwrap();
        let mut p = sheet.spawn;
        let mut f = Fight::load_sheet(sheet, &map, 0.);
        f.set_hunt(&map, 10);
        f.supply.limited = true;
        f.started = true;
        let mut heard = [None; 3];
        let mut released = [false; 3];
        let mut impacts = Vec::new();
        for tick in 0..480 {
            let prev = f.taken;
            f.cues.clear();
            f.tick(
                &map,
                &mut p,
                Control {
                    front: Vec2::X,
                    eye: crate::EYE_OFFSET,
                    ..default()
                },
            );
            for (k, c) in f.cues.iter().enumerate() {
                match *c {
                    Cue::Tell(i) => heard[i] = Some(tick),
                    Cue::Launch => {
                        let who = usize::from(f.emitter[k]);
                        assert!(tick - heard[who].take().unwrap() >= 71);
                        released[who] = true;
                    }
                    _ => {}
                }
            }
            impacts.extend((prev..f.taken).map(|_| tick));
            if f.ended() {
                break;
            }
        }
        assert!(released.iter().all(|r| *r), "{released:?}");
        assert!(impacts.len() >= 2, "{impacts:?}");
        // The old schedule allowed hits on ticks 141, 172 and 190.
        assert!(impacts.windows(3).all(|x| x[2] - x[0] >= 72), "{impacts:?}");
    }
    #[test]
    fn a_failed_search_gives_a_bearing_instead_of_a_route() {
        let (m, mut f) = episode::level("nf_gallery", 0.).unwrap();
        f.set_hunt(&m, 2);
        f.hp.fill(0);
        let exit = f.route.sheet.exit.unwrap();
        f.hunt.board = Some(Boarding {
            deck: 0.,
            origin: SPAWN,
            exit,
            turn: None,
            tick: 1,
        });
        assert!(f.boarding_blocked() && f.boarding_hint().is_none());
        f.hp[0] = 1;
        assert!(!f.boarding_blocked());
    }
}
