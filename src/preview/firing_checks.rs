//! Armory combat tests. Use the real Boiler Floor collision map, without a renderer.
//! Weapon slots are zero-based. The first press spans x=56..61, y=26..32.
use super::*;

const KESTREL: usize = 0;
const GRAPNEL: usize = 1;
const RIVETER: usize = 2;
const FURNACE: usize = 3;
const DYNAMO: usize = 4;
const SAWBILL: usize = 5;
const TRESTLE: usize = 6;

fn boiler() -> Map {
    episode::level("nightfall", 0.).unwrap().0
}

fn armed(slot: usize) -> Fight {
    Fight {
        age: 1.,
        burst: slot == GRAPNEL,
        want: slot == GRAPNEL,
        rack: rack::Rack {
            mounted: slot,
            draw: slot,
            ..default()
        },
        timers: [100.; MAX_FOES],
        ..default()
    }
}

fn eye(x: f32, y: f32) -> Vec3 {
    Vec3::new(x, y, crate::EYE_OFFSET)
}

fn forward() -> Control {
    Control {
        front: Vec2::X,
        eye: crate::EYE_OFFSET,
        ..default()
    }
}

fn resolve(f: &mut Fight, map: &Map, from: Vec3) {
    for _ in 0..240 {
        if f.rack.projectiles.is_empty() {
            return;
        }
        f.ordnance(map, from);
    }
    panic!("projectile outlived its range");
}

#[test]
fn one_trigger_has_one_credit_and_only_the_flying_rounds_delay_damage() {
    let map = boiler();
    let from = eye(50., 50.);
    for (slot, damage) in [1_u8, 3, 1, 3, 2, 2, 3].into_iter().enumerate() {
        let mut f = armed(slot);
        f.centers[0] = from + 10. * Vec3::X;
        f.shoot(&map, from, Vec3::X);
        if matches!(slot, FURNACE | SAWBILL) {
            assert_eq!(f.hp, trio([3; 3]));
            assert_eq!(f.landed, 0);
            assert_eq!(f.rack.projectiles.len(), 1);
            resolve(&mut f, &map, from);
        }
        assert_eq!(f.hp, trio([3 - damage, 3, 3]), "slot {slot}");
        assert_eq!((f.serial, f.landed), (1, 1), "slot {slot}");
    }
}

#[test]
fn held_fire_obeys_each_cycle_and_releasing_does_not_queue_another_shot() {
    let map = boiler();
    let held = Control {
        front: Vec2::NEG_X,
        hold: true,
        ..forward()
    };
    for (slot, cycle) in [40, 78, 16, 90, 53, 47, 127].into_iter().enumerate() {
        let mut f = armed(slot);
        let mut p = SPAWN;
        f.tick(&map, &mut p, held);
        for _ in 1..cycle {
            f.tick(&map, &mut p, held);
        }
        assert_eq!(f.serial, 1, "early repeat in slot {slot}");
        f.tick(&map, &mut p, held);
        assert_eq!(f.serial, 2, "late repeat in slot {slot}");
        for _ in 0..=cycle {
            f.tick(&map, &mut p, forward());
        }
        assert_eq!(f.serial, 2, "shot after release in slot {slot}");
    }
}

#[test]
fn kestrel_holds_the_same_rhythm_through_a_reload_at_every_display_rate() {
    let map = boiler();
    for hz in [30, 60, 120, 165, 240] {
        for fan in [false, true] {
            let mut f = armed(KESTREL);
            f.supply.alt = fan;
            let mut p = SPAWN;
            let held = Control {
                front: Vec2::NEG_X,
                hold: true,
                ..forward()
            };
            let mut shots = Vec::new();
            for _ in 0..3 * hz {
                let start = f.combat_ticks;
                f.cues.clear();
                f.advance(1. / f64::from(hz), &map, &mut p, held);
                for (i, cue) in f.cues.iter().enumerate() {
                    if *cue == Cue::Shot {
                        shots.push(start + u32::from(f.cue_tick[i]));
                    }
                }
            }
            let expected = if fan {
                [0, 18, 36, 96, 136, 176, 243, 283, 323]
            } else {
                [0, 40, 80, 120, 160, 200, 267, 307, 347]
            };
            assert_eq!(shots, expected, "{hz} Hz, fan={fan}");
            assert_eq!(f.supply.mag[KESTREL], 3);
        }
    }
}

#[test]
fn kestrel_fan_rises_off_a_distant_target_and_can_be_steered_back() {
    let map = boiler();
    for (distance, steer, hits) in [
        (6., false, 3),
        (15., false, 2),
        (25., false, 1),
        (25., true, 3),
    ] {
        let mut f = armed(KESTREL);
        let mut p = SPAWN;
        f.hp = trio([8, 0, 0]);
        f.centers[0] = f.player_eye(&map, p, crate::EYE_OFFSET) + Vec3::X * distance;
        f.supply.pin[0] = 3.;
        f.supply.alt = true;
        for tick in 0..=36 {
            let mut c = forward();
            if steer {
                c.pitch = -f.supply.fan.first().copied().unwrap_or_default();
            }
            f.tick(&map, &mut p, c);
            if tick == 0 {
                assert_eq!(f.landed, 1);
                assert_eq!(f.supply.fan, &[0.08, 0.15]);
            }
        }
        assert_eq!(f.serial, 3);
        assert_eq!(f.landed, hits, "distance={distance}, steer={steer}");
        assert!(f.supply.fan.is_empty());
    }
}

#[test]
fn kestrel_reserves_only_loaded_rounds_and_rearms_fan_on_tick_150() {
    let map = boiler();
    for rounds in 1..=3 {
        let mut f = armed(KESTREL);
        let mut p = SPAWN;
        f.supply.mag[KESTREL] = rounds;
        f.supply.alt = true;
        let miss = Control {
            front: Vec2::NEG_X,
            ..forward()
        };
        f.tick(&map, &mut p, miss);
        assert_eq!(f.supply.fan.len(), usize::from(rounds - 1));
        if rounds > 1 {
            assert_eq!(f.supply.fan[0], 0.08);
        }
        f.pay_dodge(p.extend(crate::EYE_OFFSET));
        for _ in 1..150 {
            f.supply.alt = true;
            f.tick(&map, &mut p, miss);
        }
        assert_eq!(f.serial, u32::from(rounds));
        assert_eq!(f.supply.mag[KESTREL], 3);
        assert!(f.supply.alt_cool[KESTREL] > 0.);
        f.supply.alt = true;
        f.tick(&map, &mut p, miss);
        assert_eq!(f.serial, u32::from(rounds) + 1);
        assert_eq!(f.supply.fan.len(), 2);
    }
}

#[test]
fn cancelling_kestrel_fan_keeps_the_last_rounds_recovery() {
    let map = boiler();
    let held = Control {
        front: Vec2::NEG_X,
        hold: true,
        ..forward()
    };
    for switch in [true, false] {
        let mut f = armed(KESTREL);
        let mut p = SPAWN;
        f.supply.alt = true;
        f.tick(&map, &mut p, held);
        if switch {
            f.choose_slot(GRAPNEL);
        } else {
            f.supply.reload = true;
        }
        for _ in 1..60 {
            f.tick(&map, &mut p, held);
            assert!(f.supply.fan.is_empty());
            assert_eq!(f.serial, 1);
        }
        f.tick(&map, &mut p, held);
        if switch {
            assert_eq!((f.weapon_slot(), f.serial), (GRAPNEL, 2));
            assert_eq!(f.supply.mag[KESTREL], 5);
        } else {
            assert!(f.supply.loading > 0);
            assert_eq!(f.serial, 1);
        }
    }
}

#[test]
fn riveter_drops_a_tap_during_recovery_and_accepts_a_fresh_one_afterward() {
    let map = boiler();
    let mut f = armed(RIVETER);
    let mut p = SPAWN;
    f.centers = trio([eye(68., 50.), eye(59., 50.), eye(80., 50.)]);
    f.trigger = true;
    f.tick(&map, &mut p, forward());
    assert_eq!(f.hp, trio([3, 2, 3]));
    f.trigger = true;
    for _ in 0..17 {
        f.tick(&map, &mut p, forward());
    }
    assert_eq!(f.serial, 1);
    f.trigger = true;
    f.tick(&map, &mut p, forward());
    assert_eq!((f.hp, f.serial, f.landed), (trio([3, 1, 3]), 2, 2));
}

#[test]
fn every_ordered_swap_changes_at_the_bottom_and_stays_locked_until_raised() {
    let map = boiler();
    let held = Control {
        hold: true,
        ..forward()
    };
    for old in settings::PLAYABLE.map(sword::slot) {
        for new in settings::PLAYABLE.map(sword::slot) {
            if old == new {
                continue;
            }
            let mut f = armed(old);
            let mut p = SPAWN;
            f.choose_slot(new);
            for tick in 1..=39 {
                f.tick(&map, &mut p, held);
                assert_eq!(
                    f.weapon_slot(),
                    if tick < 15 { old } else { new },
                    "swap {old} -> {new}, tick {tick}"
                );
                assert_eq!(
                    f.serial + f.sword.swings,
                    u32::from(tick == 39),
                    "swap {old} -> {new}, tick {tick}"
                );
            }
            if new == SHRIKE {
                assert_eq!((f.sword.swings, f.serial), (1, 0));
            } else {
                assert_eq!(f.rack.fired, new);
            }
            assert_eq!(f.slot_before(), old);
        }
    }
}

#[test]
fn stored_guns_cannot_interrupt_a_reload_or_become_the_previous_weapon() {
    for slot in [RIVETER, DYNAMO, SAWBILL, rack::SLOTS, usize::MAX] {
        let mut f = armed(GRAPNEL);
        f.supply.loading = 24;
        f.rack.previous = Some(slot);
        f.choose_slot(slot);
        assert_eq!((f.weapon_slot(), f.target_slot()), (GRAPNEL, GRAPNEL));
        assert_eq!(f.supply.loading, 24);
        assert_eq!(f.slot_before(), SHRIKE);
        f.ready_blade();
        assert_eq!(f.slot_before(), KESTREL);
    }
}

#[test]
fn retargeting_during_descent_skips_the_intermediate_tool_and_preserves_reload() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    let mut p = SPAWN;
    let held = Control {
        hold: true,
        ..forward()
    };
    f.tick(&map, &mut p, held);
    f.choose_slot(GRAPNEL);
    for _ in 0..10 {
        f.tick(&map, &mut p, held);
    }
    f.choose_slot(KESTREL);
    for _ in 10..101 {
        f.tick(&map, &mut p, held);
        assert_ne!(f.weapon_slot(), GRAPNEL);
        assert_eq!(f.serial, 1);
    }
    f.tick(&map, &mut p, held);
    assert_eq!(
        (f.serial, f.rack.fired, f.slot_before()),
        (2, KESTREL, TRESTLE)
    );
}

#[test]
fn the_offset_barrel_and_its_path_to_the_sight_can_each_hit_a_jamb() {
    let map = boiler();
    // In both cases the reticle passes just above the press in plan.
    // In the first the muzzle itself clips it, in the second the outgoing ray does.
    for (from, barrel) in [(eye(55.34, 32.05), true), (eye(50., 32.04), false)] {
        for slot in [KESTREL, RIVETER, DYNAMO, TRESTLE] {
            let mut f = armed(slot);
            f.centers[0] = eye(66., from.y);
            let (at, hit, _) = f.trace_round(&map, from, Vec3::X, 30.);
            assert_eq!(hit.map(|h| h.0), Some(0));
            f.shoot(&map, from, Vec3::X);
            assert_eq!(f.hp, trio([3; 3]), "slot {slot}, from {from}");
            assert_eq!(f.landed, 0);
            assert!((f.aim_end.x - 56.).abs() < 0.001);
            assert_eq!(f.muzzle == f.aim_end, barrel);
            assert!(f.aim_end.x < at.x);
        }
    }
}

#[test]
fn trestle_bolt_sounds_once_at_each_stop_and_yields_to_reload_and_stow() {
    let m = boiler();
    let from = eye(39., 29.);
    for interrupt in [None, Some(TRESTLE), Some(KESTREL)] {
        let mut f = armed(TRESTLE);
        f.supply.mag[TRESTLE] = 1;
        f.triggers(
            &m,
            from,
            Control {
                hold: true,
                ..forward()
            },
        );
        assert_eq!(f.supply.mag[TRESTLE], 0);
        let mut action = Vec::new();
        for n in 1..=supply::LOAD[TRESTLE] + 2 {
            if n == 33 {
                match interrupt {
                    Some(TRESTLE) => f.supply.reload = true,
                    Some(slot) => f.choose_slot(slot),
                    None => {}
                }
            }
            f.cues.clear();
            f.feedback(from);
            f.supplies(&m, from);
            for &cue in &f.cues {
                if matches!(cue, Cue::BoltOpen | Cue::BoltLock) {
                    action.push((n, cue));
                }
            }
        }
        // R during a live stroke never restarts it. Stowing it leaves an empty chamber.
        if interrupt == Some(KESTREL) {
            assert!(action.is_empty());
            assert_eq!(f.supply.mag[TRESTLE], 0);
        } else {
            assert_eq!(
                action,
                vec![
                    (34, Cue::BoltOpen),
                    (supply::LOAD[TRESTLE] - 8, Cue::BoltLock)
                ]
            );
            assert_eq!(f.supply.mag[TRESTLE], 1);
        }
    }
}

#[test]
fn trestle_pays_for_a_quick_stop_and_a_settled_sight() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    f.supply.aim_held = true;
    f.supply.braced = supply::SETTLE;
    f.centers = trio([eye(44., 29.), eye(51., 29.), eye(63., 29.)]);
    f.run = 1.;
    let moving = f.rifle_spread();
    assert!(moving > 0.);
    f.flight.height = 0.5;
    assert!(f.rifle_spread() > moving);
    f.release_scope();
    f.begin_scope();
    f.supply.braced = supply::SETTLE;
    f.combat_delta(0.15, false);
    let focused = f.rifle_spread();
    assert!(focused > 0. && focused < moving);
    f.supply.aim_held = false;
    assert!(f.rifle_spread() > moving);
    f.supply.aim_held = true;
    for _ in 0..5 {
        f.combat_delta(0.25, false);
    }
    assert_eq!(f.flight.focus_left(), 0.);
    assert!(f.rifle_spread() > moving);
    f.flight.height = 0.;
    let from = eye(39., 29.);
    let mut pos = from.xy();
    f.supply.pin = [2.; MAX_FOES];
    for _ in 0..10 {
        f.tick(&map, &mut pos, forward());
    }
    assert_eq!(f.rifle_spread(), 0.);
    f.triggers(
        &map,
        from,
        Control {
            hold: true,
            ..forward()
        },
    );
    assert_eq!(f.hp, trio([0, 0, 3]));
    assert_eq!(f.serial, 1);
    assert!((f.aim_end - eye(56., 29.)).length() < 0.001);
    assert!(f.rifle_spread() > moving);
}

#[test]
fn trestle_unsteady_shots_stay_inside_the_displayed_cone() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    f.centers = trio([eye(45., 48.), eye(59., 41.), eye(69., 63.)]);
    let origin = eye(39., 29.);
    let hip = f.rifle_spread();
    assert!(hip > 0.);
    let mut sides = [false; 4];
    for n in 0..64 {
        f.serial = n;
        f.fire = 0.;
        f.supply.mag[TRESTLE] = 3;
        f.triggers(
            &map,
            origin,
            Control {
                hold: true,
                ..forward()
            },
        );
        let v = f.aim_end - origin;
        let r = v.yz().length() / v.x;
        assert!(v.x > 0. && r > 0. && r <= hip + 1e-5);
        sides[usize::from(v.y > 0.) + 2 * usize::from(v.z > 0.)] = true;
        assert_eq!(f.serial, n + 1);
    }
    assert!(sides.into_iter().all(|v| v));
    assert_eq!(armed(KESTREL).rifle_spread(), 0.);
}

#[test]
fn trestle_pierces_two_bodies_but_stops_before_a_third_behind_the_press() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    f.centers = trio([eye(44., 29.), eye(51., 29.), eye(63., 29.)]);
    f.shoot(&map, eye(39., 29.), Vec3::X);
    assert_eq!(f.hp, trio([0, 0, 3]));
    assert_eq!(f.landed, 1);
    assert!((f.aim_end.x - 56.).abs() < 0.001);
}

#[test]
fn furnace_hits_what_moves_into_the_lane_and_resolves_one_blast_with_falloff() {
    let map = boiler();
    let from = eye(50., 50.);
    let mut f = armed(FURNACE);
    f.centers = trio([eye(67., 50.), eye(65., 40.), eye(63., 59.)]);
    f.shoot(&map, from, Vec3::X);
    f.ordnance(&map, from);
    assert_eq!(f.hp, trio([3; 3]));
    f.centers[0] = eye(63., 56.);
    f.centers[1] = eye(65., 50.);
    resolve(&mut f, &map, from);
    assert_eq!(f.hp, trio([1, 0, 2]));
    assert_eq!(f.landed, 1);
    assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Blast).count(), 1);
}

#[test]
fn furnace_wall_blast_reaches_the_near_side_only_and_respects_its_radius() {
    let map = boiler();
    let from = eye(50., 29.);
    let mut f = armed(FURNACE);
    f.centers = trio([eye(54., 32.), eye(63., 29.), eye(54., 40.)]);
    f.shoot(&map, from, Vec3::X);
    resolve(&mut f, &map, from);
    assert_eq!(f.hp, trio([0, 3, 3]));
    assert_eq!(f.landed, 1);
    assert_eq!(f.rack.rings.len(), 1);
}

#[test]
fn dynamo_prefers_the_nearest_visible_neighbor_and_never_revisits() {
    let map = boiler();
    let from = eye(50., 50.);
    let mut f = armed(DYNAMO);
    // Both branches are in reach of the first target, but not of each other.
    f.centers = trio([eye(60., 50.), eye(70., 37.), eye(66., 60.)]);
    f.shoot(&map, from, Vec3::X);
    assert_eq!(f.hp, trio([1, 3, 2]));
    let mut f = armed(DYNAMO);
    // The third is out of direct reach but reachable through the second.
    f.centers = trio([eye(60., 50.), eye(72., 50.), eye(85., 50.)]);
    f.shoot(&map, from, Vec3::X);
    assert_eq!(f.hp, trio([1, 2, 2]));
    assert_eq!(f.landed, 1);
    let mut f = armed(DYNAMO);
    f.centers = trio([eye(53., 29.), eye(64., 29.), eye(77., 29.)]);
    f.shoot(&map, eye(45., 29.), Vec3::X);
    assert_eq!(f.hp, trio([1, 3, 3]));
}

// Launch normally, then put the saw one tick before an exact contact.
// This isolates reflection geometry from small changes to the wrist pose.
fn approaching(map: &Map, pos: Vec3, dir: Vec3) -> Fight {
    let mut f = armed(SAWBILL);
    f.shoot(map, eye(50., 50.), Vec3::X);
    let saw = &mut f.rack.projectiles[0];
    saw.pos = pos;
    saw.dir = dir.normalize();
    f
}

#[test]
fn sawbill_keeps_the_tangent_and_spends_one_bank_at_a_square_or_shallow_hit() {
    let map = boiler();
    for dir in [Vec3::X, Vec3::new(1., 3., 0.)] {
        let from = eye(55.8, 29.);
        let mut f = approaching(&map, from, dir);
        f.ordnance(&map, from);
        let saw = f.rack.projectiles[0];
        let expected = Vec3::new(-dir.x, dir.y, 0.).normalize();
        assert_eq!(saw.banks, 1);
        assert!(saw.dir.distance(expected) < 0.0001);
        assert!(saw.pos.x < 56.);
        f.ordnance(&map, from);
        assert_eq!(f.rack.projectiles[0].banks, 1);
        assert!(f.rack.projectiles[0].pos.x < saw.pos.x);
    }
}

#[test]
fn sawbill_never_spends_multiple_banks_at_the_same_corner() {
    let map = boiler();
    let from = eye(101.5, 83.5);
    let mut f = approaching(&map, from, Vec3::new(1., 1., 0.));
    // Two perpendicular walls meet at (102,84). A saw must either leave
    // the corner inside the room or be consumed at that contact.
    for _ in 0..4 {
        f.ordnance(&map, from);
        if let Some(saw) = f.rack.projectiles.first() {
            assert_eq!(saw.banks, 1);
            assert!(saw.pos.x < 102. && saw.pos.y < 84.);
        }
    }
    assert!(f.cues.iter().filter(|&&c| c == Cue::CatchLine).count() <= 1);
}

#[test]
fn sawbill_expires_at_the_fourth_wall_and_a_return_can_hit_only_once() {
    let map = boiler();
    let from = eye(55.5, 29.);
    // The west wall and the press are 36 apart. Four contacts fit in range.
    let mut f = approaching(&map, from, Vec3::X);
    resolve(&mut f, &map, from);
    assert_eq!(f.cues.iter().filter(|&&c| c == Cue::CatchLine).count(), 3);
    assert_eq!(f.landed, 0);

    let mut f = armed(SAWBILL);
    f.centers = trio([eye(43., 29.), eye(39., 29.), eye(63., 29.)]);
    let from = eye(50., 29.);
    f.shoot(&map, from, Vec3::X);
    resolve(&mut f, &map, from);
    assert_eq!(f.hp, trio([0, 3, 3]));
    assert_eq!(f.landed, 1);
    assert_eq!(f.cues.iter().filter(|&&c| c == Cue::CatchLine).count(), 1);
}

fn bolt(pos: Vec3, dir: Vec3) -> Bolt {
    Bolt {
        start: pos,
        pos,
        dir,
        passed: false,
    }
}

#[test]
fn shrike_rejects_rear_distant_and_occluded_targets() {
    let map = boiler();
    let from = eye(54., 29.);
    let mut f = armed(SHRIKE);
    f.centers = trio([eye(51., 29.), eye(54., 39.), eye(62., 29.)]);
    for n in 0..=11 {
        f.trigger = n == 0;
        f.sweep(&map, from, forward());
    }
    assert_eq!((f.sword.swings, f.sword.cuts), (1, 0));
    assert_eq!(f.hp, trio([3; 3]));
    f.centers = trio([eye(54., 50.), eye(56., 48.), eye(59., 50.)]);
    for _ in 0..38 {
        f.sweep(
            &map,
            eye(50., 50.),
            Control {
                hold: true,
                ..forward()
            },
        );
    }
    assert_eq!((f.sword.swings, f.sword.cuts), (2, 1));
    assert!(f.sword.rising);
    assert_eq!(f.hp, trio([0, 0, 3]));
}

#[test]
fn overkill_remembers_the_edge_direction_even_after_recovery() {
    let map = boiler();
    for rising in [false, true] {
        let mut f = armed(SHRIKE);
        let p = eye(50., 50.);
        f.centers[0] = eye(54., 50.);
        f.trigger = true;
        if rising {
            f.sword.frame = 37;
        }
        for _ in 0..=11 {
            f.sweep(&map, p, forward());
            f.trigger = false;
        }
        f.sword.cancel();
        let held = f.wreck.stills[0].unwrap();
        assert_eq!(held.count, 1);
        assert_eq!(held.cut, if rising { 1. } else { -1. });
    }
}

#[test]
fn parry_takes_priority_even_on_the_contact_tick_and_cannot_double_hit() {
    let map = boiler();
    let mut f = armed(SHRIKE);
    let mut p = SPAWN;
    f.centers[0] = eye(56., 50.);
    f.trigger = true;
    for _ in 0..11 {
        f.tick(&map, &mut p, forward());
    }
    assert_eq!(f.sword.frame, 10);
    f.shots.push(bolt(eye(53., 50.), Vec3::NEG_X));
    f.guard.input(true, true);
    f.tick(&map, &mut p, forward());
    assert_eq!(f.sword.cuts, 0);
    assert_eq!(f.hp[0], 3);
    assert!(f.shots.is_empty());
    assert_eq!((f.guard.caught, f.guard.darts.len()), (1, 1));
    for _ in 0..65 {
        f.tick(&map, &mut p, forward());
    }
    assert!(f.hp[0] < 3);
    assert_eq!((f.guard.hits, f.sword.cuts), (1, 0));
    assert_eq!((f.serial, f.landed), (0, 0));
}

#[test]
fn continuous_cuts_alternate_without_consuming_ammo_or_gun_accuracy() {
    let map = boiler();
    let mut f = armed(SHRIKE);
    f.supply.limited = true;
    let mut p = SPAWN;
    let start = (f.supply.mag, f.supply.reserve);
    for n in 0..120 {
        f.supply.reload = true;
        f.tick(
            &map,
            &mut p,
            Control {
                hold: true,
                ..forward()
            },
        );
        assert_eq!(f.sword.swings, n / 38 + 1);
        assert_eq!(f.sword.rising, (n / 38) % 2 == 1);
        assert_eq!(f.supply.loading, 0);
        assert_eq!((f.supply.mag, f.supply.reserve), start);
    }
    assert_eq!((f.serial, f.landed), (0, 0));
    f.choose_slot(KESTREL);
    for _ in 0..60 {
        f.tick(&map, &mut p, forward());
    }
    assert!(!f.holding_blade());
    assert_eq!((f.sword.swings, f.sword.cuts), (4, 0));
    assert_eq!(f.weapon_slot(), KESTREL);
}

#[test]
fn stowing_cancels_damage_without_resetting_the_blade_and_idle_leads_again() {
    let map = boiler();
    let mut f = armed(SHRIKE);
    let mut p = SPAWN;
    f.centers[0] = eye(56., 50.);
    f.trigger = true;
    for _ in 0..10 {
        f.tick(&map, &mut p, forward());
    }
    let pose = |f: &Fight| {
        f.sword
            .motion
            .pose(0., f.lower(), false, Vec3::ZERO, Vec3::ZERO)
    };
    let before = pose(&f);
    f.choose_slot(KESTREL);
    assert_eq!(before, pose(&f));
    for _ in 0..64 {
        f.tick(&map, &mut p, forward());
    }
    assert_eq!((f.hp[0], f.sword.cuts), (3, 0));
    f.choose_slot(SHRIKE);
    for _ in 0..66 {
        f.tick(&map, &mut p, forward());
    }
    f.trigger = true;
    f.tick(&map, &mut p, forward());
    assert_eq!(f.sword.swings, 2);
    assert!(!f.sword.rising);
}

#[test]
fn blade_is_first_and_supplies_go_to_the_last_gun() {
    let (map, mut f) = episode::level("nightfall", 0.).unwrap();
    f.retry(&map, default());
    assert_eq!(sword::slot(f.weapon_slot()), 0);
    for i in 0..8 {
        assert_eq!(sword::slot(sword::slot(i)), i);
    }
    assert_eq!(sword::slot(KESTREL), 7);
    f.supply.mag[TRESTLE] = 0;
    assert_eq!(f.ammo_recipient(), TRESTLE);
    f.rack.previous = Some(GRAPNEL);
    assert_eq!(f.ammo_recipient(), GRAPNEL);
}

fn launch(map: &Map, p: &mut Vec2, target: Vec3) -> Fight {
    let mut f = armed(GRAPNEL);
    f.centers[0] = target;
    f.rack.hook_requested = true;
    f.tick(map, p, forward());
    assert!(!f.rack.hook_requested);
    f
}

fn retract(f: &mut Fight, map: &Map, p: &mut Vec2) {
    for _ in 0..120 {
        if f.rack.line.is_none() {
            return;
        }
        f.tick(map, p, forward());
    }
    panic!("hook did not retract");
}

#[test]
fn grapnel_misses_out_of_range_and_retracts_without_dragging_point_blank() {
    let map = boiler();
    for x in [52., 92.] {
        let mut p = SPAWN;
        let mut f = launch(&map, &mut p, eye(x, 50.));
        assert!(f.rack.line.is_some());
        retract(&mut f, &map, &mut p);
        assert_eq!(p, SPAWN);
        assert!(!f.cues.contains(&Cue::CatchLine));
        assert_eq!(f.hp, trio([3; 3]));
    }
    let mut p = SPAWN;
    let mut f = launch(&map, &mut p, eye(88., 50.));
    assert_eq!(f.rack.line.unwrap().catch, Some(0));
    retract(&mut f, &map, &mut p);
    assert!(p.x > 83. && p.x < 84.);
    assert!(f.rack.hook_cool > 0.);
    f.rack.hook_requested = true;
    f.tick(&map, &mut p, forward());
    assert!(f.rack.line.is_none());
    assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Winch).count(), 1);
}

#[test]
fn grapnel_stops_short_of_terrain_and_cannot_launch_through_a_blocked_barrel() {
    let map = boiler();
    let mut p = Vec2::new(50., 29.);
    let mut f = launch(&map, &mut p, eye(65., 29.));
    let line = f.rack.line.unwrap();
    assert!(line.catch.is_none());
    assert!((line.end.x - 56.).abs() < 0.001);
    retract(&mut f, &map, &mut p);
    assert!(p.x > 53. && p.x < 54.);
    assert_eq!(f.hp, trio([3; 3]));
    // The wrist is now left of the sight. Aim just under the opposite jamb.
    let mut p = Vec2::new(55.34, 25.95);
    let f = launch(&map, &mut p, eye(65., 25.95));
    assert!(f.rack.line.is_none());
    assert!(!f.cues.contains(&Cue::Winch));
}

#[test]
fn mid_pull_swap_target_loss_and_new_cover_all_cut_tension() {
    for reason in ["switch", "target", "cover"] {
        let mut map = boiler();
        // Lower the press to open a clear lane and raise it during the pull.
        map.sectors[0].obstacles[0].top = 0.3;
        let mut p = Vec2::new(50., 29.);
        let mut f = launch(&map, &mut p, eye(73., 29.));
        for _ in 0..30 {
            f.tick(&map, &mut p, forward());
            if p.x > 50. {
                break;
            }
        }
        assert!(p.x > 50. && p.x < 56.);
        let before = p;
        match reason {
            "switch" => f.choose_slot(KESTREL),
            "target" => f.hp[0] = 0,
            "cover" => map.sectors[0].obstacles[0].top = 6.,
            _ => unreachable!(),
        }
        retract(&mut f, &map, &mut p);
        assert_eq!(p, before, "{reason}");
    }
}

#[test]
fn death_clears_the_line_and_live_rounds_and_retry_resets_the_rack() {
    let map = boiler();
    let mut p = SPAWN;
    let mut f = launch(&map, &mut p, eye(73., 50.));
    assert!(f.rack.line.is_some());
    let from = p.extend(crate::EYE_OFFSET);
    let mut saw = armed(SAWBILL);
    saw.shoot(&map, from, Vec3::X);
    f.rack.projectiles = saw.rack.projectiles;
    // Incoming bolts only advance after combat has started. The hook here
    // is still in flight and has not initiated the fight on its own.
    f.started = true;
    f.hull = 20;
    f.shots.push(bolt(from + Vec3::X, Vec3::NEG_X));
    f.tick(&map, &mut p, forward());
    assert_eq!(f.stage(), Stage::Lost);
    assert!(f.rack.line.is_none() && f.rack.projectiles.is_empty());
    assert!(f.rack.hook_cool > 0.);
    f.retry(&map, default());
    assert_eq!((f.weapon_slot(), f.target_slot()), (SHRIKE, SHRIKE));
    assert!(f.rack.previous.is_none() && !f.rack.hook_requested);
    assert_eq!((f.fire, f.rack.hook_cool), (0., 0.));
    assert_eq!((f.serial, f.landed, f.stage()), (0, 0, Stage::Scout));
}

#[test]
fn retry_mid_swap_discards_a_live_rocket_and_forgets_the_queued_slot() {
    let map = boiler();
    let mut f = armed(FURNACE);
    let mut p = SPAWN;
    f.trigger = true;
    f.tick(&map, &mut p, forward());
    f.choose_slot(SHRIKE);
    assert_eq!(f.rack.projectiles.len(), 1);
    assert_eq!(
        (f.weapon_slot(), f.target_slot(), f.serial),
        (FURNACE, SHRIKE, 1)
    );
    f.retry(&map, default());
    for _ in 0..60 {
        f.tick(&map, &mut p, forward());
    }
    assert!(f.rack.projectiles.is_empty());
    assert_eq!(
        (f.weapon_slot(), f.target_slot(), f.serial),
        (SHRIKE, SHRIKE, 0)
    );
    assert_eq!(f.hp, trio([3; 3]));
    assert_eq!(f.fire, 0.);
    assert!(!f.cues.contains(&Cue::Blast));
}

#[test]
fn the_wrist_timer_starts_on_release_and_clicks_once_per_pull() {
    let map = boiler();
    for x in [52., 73., 88., 92.] {
        let mut p = SPAWN;
        let mut f = launch(&map, &mut p, eye(x, 50.));
        assert!(f.rack.casting());
        let mut active = 0;
        while f.rack.casting() {
            assert_eq!(f.rack.spool(), 0.);
            assert_eq!(f.rack.hook_cool, 0.);
            f.tick(&map, &mut p, forward());
            active += 1;
            assert!(active < 120);
        }
        let ticks = if x == 52. || x == 92. { 39 } else { 102 };
        assert_eq!(f.rack.hook_cool, ticks as f32 * DT);
        assert_eq!(f.rack.spool(), 0.);
        let mut prev = 0.;
        for n in 1..=ticks {
            if n == 14 {
                f.choose_slot(SHRIKE);
            }
            f.rack.hook_requested = n < ticks;
            f.tick(&map, &mut p, forward());
            assert!(f.rack.spool() > prev);
            assert!(!f.rack.casting());
            prev = f.rack.spool();
        }
        assert_eq!(f.rack.spool(), 1.);
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::HookReady).count(), 1);
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Winch).count(), 1);
        // A short miss can finish before the weapon finishes drawing.
        // The wrist is ready, but a holstered gun must still block a new cast.
        if f.swap_age < tool::LOCK {
            f.rack.hook_requested = true;
            f.tick(&map, &mut p, forward());
            assert!(!f.rack.casting());
            for _ in 0..40 {
                f.tick(&map, &mut p, forward());
            }
        }
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::HookReady).count(), 1);
        f.rack.hook_requested = true;
        f.tick(&map, &mut p, forward());
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Winch).count(), 2);
    }
}
#[test]
fn swapping_or_parrying_mid_pull_cannot_bypass_the_latch() {
    let map = boiler();
    for swap in [false, true] {
        let mut p = SPAWN;
        let mut f = launch(&map, &mut p, eye(88., 50.));
        for _ in 0..36 {
            f.tick(&map, &mut p, forward());
        }
        assert!(p.x > SPAWN.x && f.rack.casting());
        if swap {
            f.choose_slot(KESTREL);
        } else {
            f.guard.input(true, true);
        }
        f.tick(&map, &mut p, forward());
        assert!(!f.rack.casting());
        assert!(f.rack.hook_cool > 0.83);
        let release = p;
        for _ in 0..8 {
            f.tick(&map, &mut p, forward());
        }
        assert_eq!(p, release);
        assert!(f.rack.hook_cool < 0.80);
    }
}

fn plunge() -> Control {
    Control {
        pitch: -1.55,
        ..forward()
    }
}

#[test]
fn one_paid_shell_or_rocket_launches_and_can_dash_without_refunding_damage() {
    let map = boiler();
    let mut peaks = [0f32; 2];
    for (j, slot) in [GRAPNEL, FURNACE].into_iter().enumerate() {
        let mut f = armed(slot);
        let mut p = SPAWN;
        let mag = f.supply.mag[slot];
        f.trigger = true;
        f.tick(&map, &mut p, plunge());
        assert_eq!(f.supply.mag[slot], mag - 1);
        if slot == FURNACE {
            assert_eq!(f.hull, 100);
            assert_eq!(f.rack.projectiles.len(), 1);
            assert!(!f.flight.airborne());
        }
        let cost = if slot == FURNACE { 20 } else { 6 };
        for n in 0..165 {
            f.jump = n == 15;
            f.tick(&map, &mut p, forward());
            peaks[j] = peaks[j].max(f.flight.height);
            if n == 14 {
                assert!(f.flight.airborne());
            }
        }
        assert_eq!(f.hull, 100 - cost);
        assert_eq!(f.taken, 1);
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Pain).count(), 1);
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dash).count(), 1);
        assert!(p.x > SPAWN.x + 4.);
        assert!(!f.flight.airborne());
        assert!(f.rack.projectiles.is_empty());
    }
    assert!(peaks[0] > 3.6 && peaks[1] > peaks[0] + 1.5, "{peaks:?}");
}

#[test]
fn an_empty_or_level_grapnel_cannot_jump_and_the_choke_only_kicks_once() {
    let map = boiler();
    for (rounds, pressed, down, cost) in
        [(0, true, true, 0), (2, false, false, 0), (2, true, true, 6)]
    {
        let mut f = armed(GRAPNEL);
        f.supply.mag[GRAPNEL] = rounds;
        f.supply.alt = pressed;
        f.trigger = !pressed;
        let mut p = SPAWN;
        f.tick(&map, &mut p, if down { plunge() } else { forward() });
        assert_eq!(f.hull, 100 - cost);
        assert_eq!(f.flight.airborne(), cost > 0);
        if cost > 0 {
            assert_eq!(f.supply.mag[GRAPNEL], 0);
        }
    }
}

#[test]
fn blast_requires_proximity_and_an_unblocked_line_from_the_impact() {
    let map = boiler();
    for (x, y, paid) in [
        (56.1, 29., false),
        (62., 29., false),
        (55., 29., true),
        (60., 50., false),
    ] {
        let mut f = armed(FURNACE);
        let from = eye(55., 29.);
        f.furnace_jump(&map, from, Vec3::new(x, y, 0.5));
        assert_eq!(f.flight.airborne(), paid, "{x} {y}");
        assert_eq!(f.hull, if paid { 80 } else { 100 });
    }
}
#[test]
fn lethal_recoil_clears_the_fight_once_and_retry_resets_the_player() {
    let map = boiler();
    for slot in [GRAPNEL, FURNACE] {
        let mut p = SPAWN;
        let mut f = armed(slot);
        f.hull = if slot == GRAPNEL { 6 } else { 20 };
        f.trigger = true;
        for _ in 0..10 {
            f.tick(&map, &mut p, plunge());
        }
        assert_eq!(f.stage(), Stage::Lost);
        assert_eq!(f.hull, 0);
        assert!(!f.cues.contains(&Cue::Clear));
        assert_eq!(f.cues.iter().filter(|x| **x == Cue::Loss).count(), 1);
        assert!(f.rack.projectiles.is_empty());
        f.retry(&map, default());
        assert_eq!((f.hull, f.flight.height), (100, 0.));
    }
}
#[test]
fn a_remote_fuse_launches_and_a_sword_can_cut_and_parry_aloft() {
    let map = boiler();
    let mut f = armed(FURNACE);
    let mut p = SPAWN;
    f.trigger = true;
    f.tick(&map, &mut p, forward());
    assert_eq!(f.hull, 100);
    f.supply.alt = true;
    f.tick(&map, &mut p, forward());
    assert!(f.flight.airborne() && f.rack.projectiles.is_empty());
    assert_eq!(f.hull, 80);
    let mut blade = armed(SHRIKE);
    blade.flight.input(true, false, false);
    blade.trigger = true;
    for _ in 0..13 {
        blade.tick(&map, &mut p, forward());
    }
    assert!(blade.flight.airborne());
    assert_eq!(blade.sword.swings, 1);
    blade.guard.input(true, true);
    blade.tick(&map, &mut p, forward());
    assert!(blade.flight.airborne() && blade.guard.open > 0);
    assert_eq!(blade.supply.mag, supply::CLIP);
}

#[test]
fn only_trestle_rings_on_a_visible_damaging_socket_hit() {
    let map = boiler();
    for (slot, cover, head) in [
        (TRESTLE, false, true),
        (TRESTLE, true, true),
        (TRESTLE, false, false),
        (KESTREL, false, true),
    ] {
        let mut f = armed(slot);
        f.hp = trio([6, 0, 0]);
        f.route.sheet.actors[0].kind = episode::Kind::Sentry;
        f.facing[0] = std::f32::consts::PI;
        f.centers[0] = eye(63., if cover { 29. } else { 50. });
        let lens = rig::body(&f, 0, false)
            .mul_transform(rig::neck_pose(&f, 0, false))
            .mul_transform(rig::pupil_pose(&f, 0));
        let p = if head {
            lens.transform_point(Vec3::Z * 0.1)
        } else {
            f.centers[0] - Vec3::Z * 0.67
        };
        let dir = -(lens.rotation * Vec3::Z);
        let from = p - 13. * dir;
        assert_eq!(f.head_contact(0, from, dir).is_some(), head);
        f.shoot(&map, from, dir);
        assert_eq!(
            f.cues.iter().filter(|&&c| c == Cue::Headshot).count(),
            usize::from(head && slot == TRESTLE && !cover)
        );
        assert_eq!(f.hp[0] < 6, !cover);
    }
}

#[test]
fn a_scoped_press_retains_its_line_across_a_render_frame_without_a_tick() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    f.supply.braced = supply::SETTLE;
    f.flight.height = 1.;
    f.begin_scope();
    f.combat_delta(0.15, false);
    f.press_fire(Vec3::X);
    let sample = f.aimed_trigger.unwrap();
    let mut p = SPAWN;
    f.advance(0.002, &map, &mut p, forward());
    assert_eq!(f.serial, 0);
    f.release_scope();
    f.press_fire(Vec3::Y);
    f.advance(
        0.007,
        &map,
        &mut p,
        Control {
            front: Vec2::Y,
            ..forward()
        },
    );
    let eye = f.player_eye(&map, p, crate::EYE_OFFSET);
    assert!((f.aim_end - eye).normalize().distance(sample) < 0.0001);
    assert_eq!(f.serial, 1);
    assert!(f.aimed_trigger.is_none());
    f.press_fire(Vec3::X);
    assert!(f.aimed_trigger.is_none());
}

#[test]
fn carving_a_closed_housing_cannot_pin_the_drive_or_refund_a_trade() {
    let map = boiler();
    let mut f = armed(SHRIKE);
    f.set_hunt(&map, 10); // Surveyor, lens closed
    let from = eye(50., 50.);
    f.centers[0] = from + Vec3::X * 4.;
    f.hp[1..].fill(0);
    f.hull = 40;
    f.started = true;
    f.timers[0] = 2.;
    f.hunt.actors[0].locked = true;
    for n in 0..=11 {
        f.trigger = n == 0;
        f.sweep(&map, from, forward());
    }
    assert_eq!(f.sword.cuts, 1);
    assert_eq!(f.hp[0], 8);
    assert!(f.hunt.actors[0].locked);
    assert_eq!(f.supply.pin[0], 0.);
    assert_eq!(f.last_breach, None);
    // A follow-up still has the full stroke to finish the last two points.
    f.hp[0] = 2;
    f.trigger = false;
    for _ in 0..38 {
        f.sweep(
            &map,
            from,
            Control {
                hold: true,
                ..forward()
            },
        );
    }
    assert_eq!(f.hp[0], 0);
    assert_eq!(f.hull, 40);
    assert_eq!(f.repair_total, 0);
    assert!(f.wreck.stills[0].is_some());
}

#[test]
fn a_closed_plate_counts_barrels_before_the_first_pellet_bites() {
    let map = boiler();
    for (hp, tight, pin, choir, cost) in [
        (6, false, false, false, 1),
        (6, true, false, false, 2),
        (6, false, true, false, 3),
        (6, false, false, true, 3),
        (3, false, false, false, 1),
        (3, true, false, false, 2),
        (2, false, false, false, 2),
    ] {
        let mut f = armed(GRAPNEL);
        f.set_hunt(&map, 2);
        f.hp[0] = hp;
        f.supply.tight = tight;
        f.supply.pin[0] = if pin { 0.4 } else { 0. };
        f.started = true;
        f.timers[0] = 2.;
        f.hull = 40;
        let to = f.centers[0];
        let kind = if choir {
            breach::Impact::Choir
        } else {
            breach::Impact::Shot
        };
        assert!(f.impacts_from([Some((0, 6., to, 14)); 9], to - Vec3::X * 6., kind));
        assert_eq!(f.hp[0], hp - cost);
        assert!(f.last_breach.is_none());
        assert_eq!(f.hull, 40);
    }
}

#[test]
fn a_rifle_round_can_pierce_two_hulls_but_armor_costs_an_extra_cartridge() {
    let map = boiler();
    let mut f = armed(TRESTLE);
    f.set_hunt(&map, 2);
    f.hp = trio([6, 6, 0]);
    f.centers = trio([eye(56., 50.), eye(63., 50.), eye(67., 50.)]);
    f.facing = [std::f32::consts::PI; MAX_FOES];
    let aim = Vec3::X;
    f.supply.pin[1] = 0.5;
    // The bill on the second machine crosses the torso of the first.
    // Pick a ray that really passes through both bodies below the skulls.
    let from = (0..=18)
        .map(|n| eye(50., 50.) - Vec3::Z * (n as f32 * 0.05))
        .find(|&p| {
            (0..2).all(|i| f.sight(i, p, aim).is_some() && f.head_contact(i, p, aim).is_none())
        })
        .expect("overlap of the two lower bodies");
    assert!(!f.joint_open(0) && !f.joint_open(1));
    for hp in [[4, 3, 0], [2, 0, 0], [0, 0, 0]] {
        f.shoot(&map, from, aim);
        assert_eq!(f.hp, trio(hp));
        assert!(!f.cues.contains(&Cue::Headshot));
        assert_eq!(f.last_breach, None);
    }
}
