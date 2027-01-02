use super::*;

fn boiler() -> Map {
    episode::level("nightfall", 0.).unwrap().0
}

fn grapnel() -> Fight {
    Fight {
        age: 1.,
        burst: true,
        want: true,
        timers: [100.; MAX_FOES],
        rack: rack::Rack {
            mounted: 1,
            draw: 1,
            ..default()
        },
        ..default()
    }
}

fn sight(pitch: f32) -> Control {
    Control {
        front: Vec2::X,
        pitch,
        eye: crate::EYE_OFFSET,
        ..default()
    }
}

#[test]
fn shallow_shot_costs_once_and_the_double_reaches_higher_and_farther() {
    let map = boiler();
    let launch = |double: bool| {
        let mut f = grapnel();
        let mut p = SPAWN;
        f.trigger = !double;
        f.supply.alt = double;
        f.tick(&map, &mut p, sight(-0.55));
        assert_eq!(f.supply.mag[1], u8::from(!double));
        assert_eq!(f.choir.spent, if double { 3 } else { 2 });
        assert_eq!(f.pellet_walls, [true; tool::PELLETS]);
        assert_eq!(f.rack.rings[0].dir, Vec3::Z);
        assert!(f.rack.rings[0].pos.distance(f.aim_end) < 0.1);
        assert!(f.flight.velocity.x < -16.);
        let mut peak = 0_f32;
        for _ in 0..110 {
            f.tick(&map, &mut p, sight(0.));
            peak = peak.max(f.flight.height);
        }
        assert!(!f.flight.airborne());
        assert_eq!((f.serial, f.hull, f.taken), (1, 94, 1));
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Pain).count(), 1);
        (peak, SPAWN.x - p.x)
    };
    let (low, near) = launch(false);
    let (high, far) = launch(true);
    assert!(near > 8. && far > near + 4., "{near} {far}");
    assert!(high > low + 0.8, "{low} {high}");
}

#[test]
fn a_wall_kick_turns_inward_motion_out_and_keeps_the_tangent() {
    let map = boiler();
    let mut f = grapnel();
    let mut p = Vec2::new(54., 29.);
    f.flight.height = 0.7;
    f.flight.up = -8.;
    f.flight.jumped_twice = true;
    f.flight.velocity = Vec2::new(13., 35.);
    f.shoot(&map, f.player_eye(&map, p, 0.), Vec3::X);
    assert_eq!((f.hull, f.taken), (94, 1));
    assert_eq!(f.rack.rings[0].dir, Vec3::NEG_X);
    assert!(f.flight.up > 16. && f.flight.velocity.x < -20.);
    assert_eq!(f.flight.velocity.y, 35.);
    for _ in 0..10 {
        f.tick(&map, &mut p, sight(0.));
    }
    assert!(p.x < 52.3 && p.y > 31.5 && f.flight.height > 1.8);
    assert!(f.flight.jumped_twice);
}

#[test]
fn a_slide_or_jump_can_feed_takeoff_without_spending_the_air_step_or_dash() {
    let map = boiler();
    for skid in [false, true] {
        let mut f = grapnel();
        let mut p = SPAWN;
        f.flight.input(!skid, skid, skid);
        f.trigger = true;
        let launch = Control {
            motion: Vec2::X,
            front: Vec2::NEG_X,
            ..sight(-1.5)
        };
        f.tick(&map, &mut p, launch);
        assert!(f.flight.airborne() && !f.flight.sliding());
        assert!(f.flight.velocity.x > if skid { 60. } else { 40. });
        if !skid {
            assert!(f.flight.up > 23.);
        }
        assert!(!f.flight.jumped_twice);
        f.flight.input(true, false, false);
        f.tick(&map, &mut p, sight(0.));
        assert!(f.flight.jumped_twice);
        for _ in 0..2 {
            f.jump = true;
            f.tick(&map, &mut p, sight(0.));
        }
        assert_eq!(f.cues.iter().filter(|&&c| c == Cue::Dash).count(), 1);
        assert_eq!((f.hull, f.taken), (94, 1));
    }
}

#[test]
fn a_raised_deck_works_but_a_low_header_does_not_charge() {
    let mut map = boiler();
    // Use the Boiler press as a boxcar to test its real upper face without
    // depending on the train layout or on a hardcoded world floor.
    map.sectors[0].obstacles[0].top = 4.;
    let p = Vec2::new(58.5, 29.);
    for (roof, paid) in [(12., true), (6., false)] {
        map.sectors[0].ceiling_height = roof;
        let mut f = grapnel();
        f.flight.deck = 4.;
        let eye = f.player_eye(&map, p, 0.);
        f.shoot(&map, eye, Vec3::new(1., 0., -1.6).normalize());
        assert!((f.aim_end.z - 4.).abs() < 0.001);
        assert_eq!(f.flight.up > 20., paid);
        assert_eq!(f.hull, if paid { 94 } else { 100 });
    }
}

#[test]
fn muzzle_grazes_and_outer_pellets_cannot_kick_on_their_own() {
    let map = boiler();
    let mut f = grapnel();
    // The reticle clears the post at y=32. The offset muzzle does not.
    f.shoot(&map, Vec3::new(54., 32.08, 1.6), Vec3::X);
    assert!((f.aim_end.x - 56.).abs() < 0.001 && f.aim_end.y < 32.);
    assert_eq!(f.taken, 0);
    // Step just far enough for the centre to clear. The fan still clips.
    f.shoot(&map, Vec3::new(54., 32.24, 1.6), Vec3::X);
    assert!(!f.pellet_walls[0] && f.pellet_walls[7]);
    assert_eq!((f.hull, f.taken), (100, 0));
    assert!(!f.flight.airborne());
}

#[test]
fn no_impulse_from_a_body_open_boundary_fabricated_contact_or_blocked_floor() {
    let map = boiler();
    let mut f = grapnel();
    let eye = Vec3::new(53.5, 29., 1.6);
    f.centers[0] = Vec3::new(55.7, 29., 1.6);
    f.hp[0] = 8;
    f.shoot(&map, eye, Vec3::X);
    assert_eq!(f.landed, 1);
    f.shoot(&map, Vec3::new(100., 50., 1.6), Vec3::X);
    assert!((f.aim_end.x - 102.).abs() < 0.001);
    f.shoot(&map, Vec3::new(50., 50., 10.), Vec3::Z);
    assert!((f.aim_end.z - 12.).abs() < 0.001);
    f.shoot(&map, SPAWN.extend(1.6), Vec3::new(1., 0., -0.3).normalize());
    assert!(f.aim_end.distance(SPAWN.extend(1.6)) > FLOOR_REACH);
    f.hp = [0; MAX_FOES];
    let near = Vec3::new(55., 29., 1.6);
    for end in [near - Vec3::Z, Vec3::new(57., 29., 0.)] {
        f.grapnel_jump(&map, near, (end - near).normalize(), end);
    }
    assert_eq!((f.hull, f.taken), (100, 0));
    assert!(f.rack.rings.is_empty() && !f.flight.airborne());
}

#[test]
fn at_body_clearance_the_muzzle_and_sight_share_the_wall() {
    let map = boiler();
    for double in [false, true] {
        let mut f = grapnel();
        let mut p = Vec2::new(20.65, 50.);
        f.supply.alt = double;
        f.trigger = !double;
        let look = Control {
            front: Vec2::NEG_X,
            ..sight(0.)
        };
        f.tick(&map, &mut p, look);
        assert!(f.rack.obstructed);
        assert!((f.aim_end.x - 20.).abs() < 0.002);
        assert_eq!(
            (f.hull, f.taken, f.supply.mag[1]),
            (94, 1, u8::from(!double))
        );
        // The choke draws an extra muzzle ring. Count just the wall
        // contact, which points back toward the player on either shot.
        assert_eq!(f.rack.rings.len(), 1 + usize::from(double));
        assert_eq!(f.rack.rings.iter().filter(|r| r.dir == Vec3::X).count(), 1);
        assert!(f.flight.velocity.x > 20.);
        for _ in 0..10 {
            f.tick(&map, &mut p, look);
        }
        // The simulation runs twice per 60 Hz frame. Check five frames
        // into the rebound, then check the climb over the next five.
        assert!(p.x > 22.35 && f.flight.height > 1.15);
        for _ in 0..10 {
            f.tick(&map, &mut p, look);
        }
        assert!(p.x > 24.2 && f.flight.height > 2.);
    }
}
