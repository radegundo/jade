//! Squad calls carry a search area once, after a sustained sighting.
use super::*;

const CONFIRM: u8 = 24;
const GRID: f32 = 12.;

pub(in crate::nightfall::hunt) fn relay(f: &Fight, map: &Map) -> [Option<Echo>; MAX_FOES] {
    let mut heard = [None; MAX_FOES];
    if !f.started || (f.hunt.mode < 2 && f.express().is_none()) {
        return heard;
    }
    for (sender, a) in f.hunt.actors.iter().enumerate() {
        // Use the last observed position, never the player's current position.
        // Equal to CONFIRM for one tick. Further calls require reacquisition.
        if !f.active(sender) || !a.seen || a.sight_ticks != CONFIRM || f.supply.pin[sender] > 0. {
            continue;
        }
        let cell = ((a.last.xy() / GRID).floor() + Vec2::splat(0.5)) * GRID;
        let Some(p) = f
            .hunt
            .paths
            .as_ref()
            .and_then(|paths| paths.listen_at(cell))
        else {
            continue;
        };
        let at = p.extend(trace::ground(map, p) + crate::EYE_OFFSET);
        for (i, best) in heard.iter_mut().enumerate() {
            if i == sender || !f.active(i) || f.supply.pin[i] > 0. {
                continue;
            }
            let (origin, ear) = (f.centers[sender], f.centers[i]);
            let d = origin.distance(ear);
            if d >= 48. {
                continue;
            }
            let reach = if trace::surface(map, origin, ear).is_none() {
                48.
            } else {
                27.
            };
            if d >= reach {
                continue;
            }
            let strength = 0.82 - 0.40 * d / reach;
            if best.is_none_or(|old: Echo| strength > old.strength) {
                *best = Some(Echo {
                    at,
                    left: 1.55,
                    hold: STICK,
                    strength,
                    ally: true,
                });
            }
        }
    }
    heard
}

impl Agent {
    pub(in crate::nightfall::hunt) fn answering(&self) -> bool {
        self.echo.is_some_and(|e| e.ally && e.hold > 0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pair() -> (Map, Fight, Vec3) {
        let (m, mut f) = episode::level("nf_gallery", 0.).unwrap();
        f.set_hunt(&m, 10);
        f.started = true;
        f.age = 1.;
        f.timers = [5.; MAX_FOES];
        // The observer is in the west room. Its partner is through the doorway.
        let eye = Vec3::new(59., 38.25, crate::EYE_OFFSET);
        f.centers[0] = Vec3::new(62., 48., 2.03);
        f.centers[1] = Vec3::new(78., 50., 2.);
        f.facing[0] = (eye - f.centers[0]).xy().to_angle();
        f.facing[1] = 0.;
        let sector = |p: Vec3| crate::map::find_player_sector(p.xy(), &m).unwrap();
        assert_ne!(sector(f.centers[0]), sector(f.centers[1]));
        assert!(trace::surface(&m, f.centers[0], eye).is_none());
        assert!(trace::surface(&m, f.centers[1], eye).is_some());
        assert!(trace::surface(&m, f.centers[0], f.centers[1]).is_none());
        assert!(f.active(0) && f.active(1) && !f.active(2));
        (m, f, eye)
    }
    fn observe(f: &mut Fight, m: &Map, i: usize, p: Vec3, shot: bool) -> Option<Vec3> {
        let mut a = f.hunt.actors[i];
        let choice = a.perceive(f, m, i, p, shot);
        f.hunt.actors[i] = a;
        choice
    }
    fn confirm(f: &mut Fight, m: &Map, eye: Vec3) {
        for _ in 0..CONFIRM {
            assert!(relay(f, m).iter().all(Option::is_none));
            assert_eq!(observe(f, m, 0, eye, false), Some(eye));
        }
        f.hunt.calls = relay(f, m);
        assert!(
            f.hunt.calls[0].is_none() && f.hunt.calls[1].is_some() && f.hunt.calls[2].is_none()
        );
    }
    #[test]
    fn one_call_needs_an_uninterrupted_sighting() {
        let (m, mut f, eye) = pair();
        for _ in 0..CONFIRM - 1 {
            assert_eq!(observe(&mut f, &m, 0, eye, false), Some(eye));
        }
        let hidden = Vec3::new(83., 34., crate::EYE_OFFSET - 1.);
        assert!(trace::surface(&m, f.centers[0], hidden).is_some());
        observe(&mut f, &m, 0, hidden, false);
        assert_eq!(f.hunt.actors[0].sight_ticks, 0);
        confirm(&mut f, &m, eye);
        for _ in 0..500 {
            observe(&mut f, &m, 0, eye, false);
            assert!(relay(&f, &m).iter().all(Option::is_none));
        }
    }

    #[test]
    fn a_squad_call_does_not_authorize_a_mortar_or_another_call() {
        let (m, mut f, eye) = pair();
        f.hunt.id[1] = 12;
        confirm(&mut f, &m, eye);
        let point = observe(&mut f, &m, 1, eye, false).expect("partner searching");
        assert_ne!(point, eye);
        assert!(point.xy().distance(eye.xy()) < 12.);
        assert!(f.hunt.actors[1].answering());
        f.timers[1] = 0.60 + DT;
        f.hp[0] = 0;
        for tick in 1..220 {
            f.hunt.calls = relay(&f, &m);
            assert!(f.hunt.calls.iter().all(Option::is_none));
            let choice = observe(&mut f, &m, 1, eye, false);
            f.hunt_attack(1, &m, eye, Vec2::Y);
            let listener = f.hunt.actors[1];
            assert!(!listener.seen && listener.memory == 0. && listener.last == Vec3::ZERO);
            assert!(listener.drop.is_none() && listener.rounds == 0 && listener.aim == Vec3::ZERO);
            if tick < 180 {
                assert_eq!(choice, Some(point));
            }
            if tick > 190 {
                assert!(choice.is_none());
            }
        }
    }

    #[test]
    fn two_hidden_spots_have_one_report_and_disabled_units_stay_quiet() {
        let (m, mut f, p) = pair();
        confirm(&mut f, &m, p);
        let first = f.hunt.calls[1].unwrap();
        // Another sighting in the same 12-unit cell, already behind the doorway for the listener.
        let (m, mut f, p) = pair();
        confirm(&mut f, &m, p - Vec3::X);
        let second = f.hunt.calls[1].unwrap();
        assert_eq!(first.at, second.at);
        f.supply.pin[0] = 0.5;
        assert!(relay(&f, &m)[1].is_none());
        f.supply.pin[0] = 0.;
        f.supply.pin[1] = 0.25;
        assert!(relay(&f, &m)[1].is_none());
        f.supply.pin[1] = 0.;
        f.hp[1] = 0;
        assert!(relay(&f, &m)[1].is_none());
        f.hp[1] = 4;
        f.centers[1] = Vec3::new(117., 50., 2.);
        assert!(relay(&f, &m)[1].is_none());
        f.centers[1] = Vec3::new(78., 50., 2.);
        f.hunt.mode = 1;
        assert!(relay(&f, &m)[1].is_none());
    }

    #[test]
    fn a_recent_visual_fix_and_a_near_shot_outweigh_a_call() {
        let (m, mut f, eye) = pair();
        let spotted = Vec3::new(87., 50., crate::EYE_OFFSET);
        assert_eq!(observe(&mut f, &m, 1, spotted, false), Some(spotted));
        confirm(&mut f, &m, eye);
        let call = f.hunt.calls[1].unwrap();
        f.hunt.actors[1].next = 222;
        assert_eq!(observe(&mut f, &m, 1, eye, false), Some(spotted));
        assert!(f.hunt.actors[1].echo.is_none());
        assert_eq!(f.hunt.actors[1].next, 222);
        f.hunt.calls = [None; MAX_FOES];
        // Near gunfire beats the second-hand hint. A second shot just one
        // tick later cannot flip the search point. The aim fix never moves.
        let close = Vec3::new(69., 50., crate::EYE_OFFSET);
        let second = Vec3::new(86., 34., crate::EYE_OFFSET - 1.);
        assert_eq!(observe(&mut f, &m, 1, close, true), Some(spotted));
        let gun = f.hunt.actors[1].echo.unwrap();
        assert!(!gun.ally && gun.strength > call.strength && gun.at != call.at);
        observe(&mut f, &m, 1, second, true);
        assert_eq!(f.hunt.actors[1].echo.unwrap().at, gun.at);
        for _ in 0..40 {
            observe(&mut f, &m, 1, eye, false);
        }
        assert_eq!(observe(&mut f, &m, 1, eye, false), Some(gun.at));
        assert_eq!(f.hunt.actors[1].last, spotted);
        assert!(!f.hunt.actors[1].seen);
    }

    #[test]
    fn a_pinned_witness_must_reconfirm_after_release() {
        let (m, mut f, eye) = pair();
        for _ in 0..CONFIRM - 1 {
            observe(&mut f, &m, 0, eye, false);
        }
        f.supply.pin[0] = 0.1;
        observe(&mut f, &m, 0, eye, false);
        assert!(f.hunt.actors[0].seen);
        assert_eq!(f.hunt.actors[0].sight_ticks, 0);
        f.supply.pin[0] = 0.;
        confirm(&mut f, &m, eye);
    }

    #[test]
    fn noise_that_lost_to_a_report_cannot_interrupt_the_first_turn() {
        let (m, mut f, eye) = pair();
        confirm(&mut f, &m, eye);
        let guess = observe(&mut f, &m, 1, eye, false).unwrap();
        f.hunt.calls = [None; MAX_FOES];
        f.run = 1.;
        f.dash_age = 1.;
        let behind = Vec3::new(69., 50., crate::EYE_OFFSET);
        // A nearer step is louder but the listener has just turned.
        f.hunt.actors[1].footfalls = 0.22;
        assert_eq!(observe(&mut f, &m, 1, behind, false), Some(guess));
        assert!(f.hunt.actors[1].answering());
        // Nearby gunfire can break that hold immediately.
        let shot = observe(&mut f, &m, 1, behind, true).unwrap();
        assert_ne!(shot, guess);
        assert!(!f.hunt.actors[1].answering());
        assert!(!f.hunt.actors[1].seen);
    }

    #[test]
    fn a_call_turns_the_listener_before_it_can_acquire_the_player() {
        let (m, mut f, eye) = pair();
        confirm(&mut f, &m, eye);
        let visible = Vec3::new(62., 50., crate::EYE_OFFSET);
        assert!(trace::surface(&m, f.centers[1], visible).is_none());
        let target = f.hunt.calls[1].unwrap().at.xy();
        for tick in 0..140 {
            let from = f.centers[1].xy();
            let prev = f.facing[1];
            f.hunt_move(&m, visible, Vec2::X);
            let a = f.hunt.actors[1];
            if a.seen {
                assert!(tick > 20);
                assert_eq!(a.last, visible);
                assert!(a.echo.is_none());
                return;
            }
            assert!(a.memory == 0. && a.last == Vec3::ZERO);
            assert!(
                Vec2::from_angle(prev)
                    .angle_to(Vec2::from_angle(f.facing[1]))
                    .abs()
                    <= 5.2 * DT + 0.0001
            );
            if tick < 12 {
                assert_eq!(a.goal, target);
                assert!(a.answering());
                let d = (target - from).normalize();
                assert!(d.dot(Vec2::from_angle(f.facing[1])) > d.dot(Vec2::from_angle(prev)));
            }
        }
        panic!("no reacquisition after a reachable report");
    }
}
