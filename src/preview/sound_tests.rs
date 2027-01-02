use super::*;

fn fx() -> Packet {
    Packet {
        levels: Levels {
            music: 0,
            ambience: 0,
            ..default()
        },
        ..default()
    }
}
fn render(m: &mut Mixer, n: usize) -> Vec<[f32; 2]> {
    (0..n).map(|_| m.sample()).collect()
}
fn peak(v: &[[f32; 2]]) -> f32 {
    v.iter().flatten().map(|x| x.abs()).fold(0., f32::max)
}
fn visit(d: &mut Director, f: &Fight, o: &Options) -> Packet {
    d.plan(Scene {
        f,
        opt: o,
        pos: SPAWN,
        front: Vec2::X,
        title: false,
        row: 0,
        menu: None,
        focused: true,
        lower: false,
    })
}

#[test]
fn every_sample_has_an_attack_and_a_clean_tail_and_loops_are_circular() {
    let labels = [
        Rail, Kiln, Plate, Crown, Wall, Shatter, Rush, Ready, Charge, Flank, Bolt, Pain, Mend,
        Relay, Switch, Clear, Loss, Clock, LastCall, Board, Select, Latch, Doors, Traction,
        Arrival, Step, Collapse, Skid, Flyby, Ratchet, Rebound, Riposte, Valve, Steam, Glide,
    ];
    let mut count = 0;
    for kind in labels {
        for v in 0..match kind {
            Rail | Plate => 3,
            Charge | Flank => 6,
            Kiln | Arrival | Rebound => 2,
            Step => 6,
            _ => 1,
        } {
            let b = kind.samples(v);
            assert!(b.len().is_multiple_of(2));
            assert_eq!(read(b, 0), 0.);
            assert_eq!(read(b, b.len() / 2 - 1), 0.);
            assert!((0..800).any(|i| read(b, i).abs() > 0.05), "{kind:?} {v}");
            count += 1;
        }
    }
    for (b, n) in [
        (pcm!("pressure"), SCORE),
        (pcm!("pulse"), INTRO),
        (pcm!("boiler"), ROOM),
        (pcm!("gallery"), ROOM),
        (pcm!("platform"), ROOM),
    ] {
        assert_eq!(b.len(), 4 * n);
        for c in 0..2 {
            assert!((read(b, c) - read(b, (n - 1) * 2 + c)).abs() < 0.001);
        }
        count += 1;
    }
    assert_eq!(count, 62);
}
#[test]
fn input_events_land_on_their_own_simulation_tick_even_in_a_long_frame() {
    for tick in [0, 1, 3, 7, 18, 29] {
        let mut p = fx();
        let mut m = Mixer::new();
        m.update(&p);
        render(&mut m, 4800);
        p.add(Rail, tick, 0., 1., 0);
        m.update(&p);
        let x = render(&mut m, (tick as usize + 1) * 400);
        let start = x.iter().position(|v| v[0].abs() > 0.016).unwrap();
        assert!((tick as usize * 400..tick as usize * 400 + 96).contains(&start));
    }
}
#[test]
fn ten_primary_attacks_and_a_shotgun_burst_have_one_strike_each() {
    let mut d = Director::default();
    let mut f = Fight {
        started: true,
        ..default()
    };
    let opt = Options::default();
    for serial in 1..=11 {
        f.serial = serial;
        f.cues = if serial == 11 {
            vec![
                Cue::Burst,
                Cue::Hit,
                Cue::Hit,
                Cue::Hit,
                Cue::Break,
                Cue::Repair,
            ]
        } else {
            vec![Cue::Shot, Cue::Hit]
        };
        f.cue_tick[0] = 1;
        let p = visit(&mut d, &f, &opt);
        let count = |kind| p.events().iter().filter(|x| x.kind == kind).count();
        assert_eq!(count(if serial == 11 { Kiln } else { Rail }), 1);
        assert_eq!(count(Plate), 1);
        assert_eq!(count(Wall), 0);
        assert_eq!(count(Mend), usize::from(serial == 11));
        assert_eq!(p.events()[0].offset, 400);
        f.cues.clear();
        assert!(visit(&mut d, &f, &opt).events().is_empty());
    }
}
#[test]
fn an_eye_keeps_its_voice_under_load_and_stops_when_destroyed() {
    let mut p = fx();
    p.combat = true;
    p.warning[0] = true;
    for _ in 0..VOICES {
        p.add(Step, 0, 0., 1., 0);
    }
    p.tell(Charge, 0, 0, -0.6, 1.);
    let mut m = Mixer::new();
    m.update(&p);
    p.count = 0;
    for _ in 0..MAX_NOTES {
        p.add(Kiln, 0, 0., 1., 0);
    }
    m.update(&p);
    let sound = render(&mut m, 2400);
    assert!(
        peak(&sound) > 0.5
            && peak(&sound) <= 0.752
            && sound.iter().flatten().all(|n| n.is_finite())
    );
    assert_eq!(m.voices.iter().flatten().count(), VOICES);
    assert!(m.duck < 0.46);
    let tells = |m: &Mixer| {
        m.voices
            .iter()
            .flatten()
            .filter(|v| v.event.emitter == Some(0))
            .count()
    };
    assert_eq!(tells(&m), 1);
    p.warning[0] = false;
    p.count = 0;
    m.update(&p);
    render(&mut m, 240);
    assert_eq!(tells(&m), 0);
}
#[test]
fn mute_and_pause_release_the_mix_including_pending_echoes() {
    let mut m = Mixer::new();
    let mut p = fx();
    p.add(Kiln, 0, 0., 1., 0);
    p.add(Bolt, 2, 0., 1., 1);
    m.update(&p);
    assert!(peak(&render(&mut m, 900)) > 0.01);
    p.quiet = true;
    p.count = 0;
    m.update(&p);
    render(&mut m, 4800);
    assert_eq!(peak(&render(&mut m, 1200)), 0.);
    p.quiet = false;
    p.restart = true;
    m.update(&p);
    assert_eq!(peak(&render(&mut m, 9600)), 0.);
}
#[test]
fn closed_station_kills_loops_and_a_new_run_reopens_them() {
    let mut d = Director::default();
    let mut m = Mixer::new();
    let mut f = Fight {
        started: true,
        ..default()
    };
    let o = Options::default();
    for loss in [true, false] {
        let p = visit(&mut d, &f, &o);
        m.update(&p);
        assert!(peak(&render(&mut m, 5000)) > 0.01);
        if loss {
            f.hull = 0;
        } else {
            f.hp = [0; MAX_FOES];
        }
        let p = visit(&mut d, &f, &o);
        assert!(p.results && !p.combat);
        m.update(&p);
        render(&mut m, 4900);
        assert_eq!(peak(&render(&mut m, 1600)), 0.);
        f = Fight::default();
    }
}
#[test]
fn last_train_gives_four_ticks_then_three_double_bells_once() {
    let mut f = Fight {
        started: true,
        ..default()
    };
    f.route.sheet.deadline = 38.;
    let mut d = Director::default();
    let o = Options::default();
    visit(&mut d, &f, &o);
    let mut chimes = Vec::new();
    for n in 0..=38 * 60 {
        f.elapsed = n as f32 / 60.;
        f.age = f.elapsed;
        let p = visit(&mut d, &f, &o);
        for e in p.events() {
            chimes.push(e.kind);
        }
    }
    assert_eq!(
        chimes,
        [Clock, Clock, Clock, Clock, LastCall, LastCall, LastCall]
    );
}
#[test]
fn left_right_mono_and_independent_effects_mute() {
    for dir in [Vec2::Y, Vec2::NEG_Y] {
        let pan = bearing(Vec2::X, dir);
        assert_eq!(pan, -dir.y);
        for mono in [false, true] {
            let mut m = Mixer::new();
            let mut p = fx();
            p.levels.mono = mono;
            m.update(&p);
            render(&mut m, 6400);
            p.add(Charge, 0, pan, 1., 1);
            m.update(&p);
            let x = render(&mut m, 1500);
            assert!(peak(&x) > 0.01);
            if mono {
                assert!(x.iter().all(|v| (v[0] - v[1]).abs() < 0.000001));
            } else {
                let left = x.iter().map(|v| v[0].abs()).sum::<f32>();
                let right = x.iter().map(|v| v[1].abs()).sum::<f32>();
                assert_eq!(left > right, dir == Vec2::Y);
            }
            p.levels.effects = 0;
            p.count = 0;
            m.update(&p);
            render(&mut m, 4800);
            assert_eq!(peak(&render(&mut m, 1600)), 0.);
        }
    }
}
#[test]
fn gallery_wall_softens_the_score_but_preserves_alerts() {
    let mut p = Packet {
        room: 1,
        combat: true,
        ..default()
    };
    let mut open = Mixer::new();
    let mut under = Mixer::new();
    open.update(&p);
    p.lower = true;
    under.update(&p);
    let treble = |x: Vec<[f32; 2]>| {
        x[16000..]
            .windows(2)
            .map(|v| (v[1][0] - v[0][0]).powi(2))
            .sum::<f32>()
    };
    assert!(treble(render(&mut under, 32000)) < treble(render(&mut open, 32000)) * 0.5);
    let mut p = fx();
    p.room = 1;
    p.add(Flank, 0, 0.5, 1., 0);
    let mut a = Mixer::new();
    let mut b = Mixer::new();
    a.update(&p);
    p.lower = true;
    b.update(&p);
    assert_eq!(render(&mut a, 900), render(&mut b, 900));
}
#[test]
fn recorder_and_audio_callback_share_the_sample_clock_and_signal() {
    let mut bus = Bus::new();
    let mut stream = bus.source().decoder();
    let mut mixer = Mixer::new();
    assert_eq!(stream.channels().get(), 2);
    assert_eq!(stream.sample_rate().get(), 48000);
    for i in 0..96 {
        let mut p = Packet {
            room: i / 32,
            combat: i > 12,
            quiet: i >= 90,
            ..default()
        };
        if i % 11 == 0 {
            p.add(Rail, 1, 0., 1., i);
        }
        if i % 7 == 0 {
            p.add(Step, 0, 0.1, 1., i);
        }
        bus.publish(p);
        mixer.update(&p);
        for _ in 0..800 {
            assert_eq!(
                mixer.sample(),
                [stream.next().unwrap(), stream.next().unwrap()]
            );
        }
    }
    assert!(!bus.silent());
}
#[test]
fn unplugging_clears_the_backlog_and_resume_requires_a_fresh_event() {
    let mut b = Bus::new();
    let mut p = fx();
    p.add(Kiln, 0, 0., 1., 1);
    for _ in 0..120 {
        b.publish(p);
    }
    assert_eq!(b.pipe.queue.lock().unwrap().len(), MAX_QUEUE);
    b.changed = Instant::now() - Duration::from_secs(2);
    b.publish(p);
    assert!(b.silent());
    let mut feed = b.source().decoder();
    assert!(feed.by_ref().take(6400).all(|a| a == 0.));
    b.publish(p);
    assert!(!b.silent());
    assert!(feed.by_ref().take(1000).any(|a| a.abs() > 0.05));
}

#[test]
fn the_door_tail_crosses_the_load_but_a_rail_shot_does_not() {
    let mut m = Mixer::new();
    let mut p = fx();
    p.add(Doors, 0, 0., 1., 0);
    p.add(Rail, 0, 0., 1., 0);
    m.update(&p);
    render(&mut m, 4800);
    p.room = 1;
    p.restart = true;
    p.count = 0;
    m.update(&p);
    render(&mut m, 400);
    let active: Vec<_> = m.voices.iter().flatten().map(|x| x.event.kind).collect();
    assert_eq!(active, [Doors]);
    p.quiet = true;
    m.update(&p);
    render(&mut m, 4800);
    assert_eq!(peak(&render(&mut m, 1600)), 0.);
}

#[test]
fn a_resumed_eye_continues_the_right_phrase_once() {
    for slow in [false, true] {
        let mut d = Director::default();
        let mut f = Fight {
            started: true,
            paused: true,
            ..default()
        };
        f.route.support.longer_tells = slow;
        f.timers[1] = 0.20;
        let opt = Options::default();
        let p = visit(&mut d, &f, &opt);
        assert!(p.quiet && p.count == 0);
        f.paused = false;
        let p = visit(&mut d, &f, &opt);
        let note = p.events().iter().find(|e| e.emitter == Some(1)).unwrap();
        assert_eq!(note.kind, Charge);
        let mut voice = Voice::start(*note);
        assert_eq!(voice.pos, if slow { 38400 } else { 19200 });
        assert!(voice.next().unwrap()[0].abs() < 0.01);
        assert!(visit(&mut d, &f, &opt).events().is_empty());
    }
}
#[test]
fn the_train_latches_only_once_even_if_we_continue_immediately() {
    for cue in [Cue::Clear, Cue::Loss] {
        let mut d = Director::default();
        let o = Options::default();
        let mut f = Fight::default();
        f.route.sheet.exit = Some(SPAWN + Vec2::new(0., -12.));
        visit(&mut d, &f, &o);
        f.route.timeout = cue == Cue::Loss;
        f.route.extracted = cue == Cue::Clear;
        f.cues.push(cue);
        let p = visit(&mut d, &f, &o);
        let notes: Vec<_> = p.events().iter().filter(|e| e.kind == Doors).collect();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].pan > 0.7);
        assert_eq!(notes[0].offset, 2400);
        f.cues.clear();
        if f.route.extracted {
            f.route.travel_to = Some(0);
        }
        assert!(
            !visit(&mut d, &f, &o)
                .events()
                .iter()
                .any(|e| e.kind == Doors)
        );
    }
}
#[test]
fn every_preview_is_a_reversible_effect_and_the_stereo_check_reaches_both_ears() {
    fn energy(samples: &[[f32; 2]], ch: usize) -> f32 {
        samples.iter().map(|q| q[ch] * q[ch]).sum()
    }
    for i in 0..settings::FIRST_RIFF {
        let mut p = fx();
        p.audition = Some(i);
        p.preview(i);
        assert!(p.count > 0 && p.events().iter().all(|e| e.demo == Some(i)));
        let mut m = Mixer::new();
        m.update(&p);
        let x = render(&mut m, 96000);
        assert!(peak(&x) > 0.05 && peak(&x) < 0.752);
        if i == 0 {
            assert!(energy(&x[..31000], 0) > energy(&x[..31000], 1) * 5.);
            assert!(energy(&x[37000..], 1) > energy(&x[37000..], 0) * 5.);
        }
        let mut mute = fx();
        mute.quiet = true;
        mute.preview(i);
        assert!(mute.events().is_empty());
        mute.quiet = false;
        mute.levels.effects = 0;
        mute.preview(i);
        assert!(mute.events().is_empty());
    }
}
#[test]
fn closing_the_desk_cancels_even_the_delayed_right_channel_test() {
    let mut m = Mixer::new();
    let mut p = fx();
    p.audition = Some(0);
    p.preview(0);
    m.update(&p);
    render(&mut m, 1000);
    m.update(&fx());
    render(&mut m, 12800);
    // The undriven room reflection can persist at sub-PCM values.
    assert!(peak(&render(&mut m, 78000)) < 1. / 32768.);
    assert!(m.voices.iter().all(Option::is_none));
}
#[test]
fn ten_arrivals_leave_no_stuck_voices_or_discontinuities() {
    let mut engine = Mixer::new();
    let mut p = Packet {
        levels: default(),
        ..default()
    };
    let mut peak_delta = 0_f32;
    let mut last = [0_f32; 2];
    let mut starts = 0;
    for i in 0..10 {
        for frame in 0..150 {
            p.count = 0;
            p.transition = (30..57).contains(&frame);
            p.restart = frame == 57;
            p.combat = frame < 25;
            if frame == 30 {
                p.add(Doors, 0, 0., 1., 0);
            }
            if frame == 57 {
                p.room = (i + 1) % 3;
                if p.room > 0 {
                    p.add(Arrival, 0, 0., 1., p.room - 1);
                }
                starts += 1;
            }
            engine.update(&p);
            let block = render(&mut engine, 800);
            for c in 0..2 {
                peak_delta = peak_delta.max((block[0][c] - last[c]).abs());
            }
            assert!(peak(&block) < 0.752);
            last = block[799];
        }
        assert!(engine.voices.iter().all(Option::is_none));
    }
    assert_eq!(starts, 10);
    assert!(peak_delta < 0.24, "boundary {peak_delta}");
}
#[test]
fn silence_modes_force_an_essential_caption_and_show_the_right_output() {
    let mut o = Options::default();
    assert_eq!(o.audio_status(true), "NO DEVICE");
    assert!(o.needs_captions(true));
    assert!(!o.needs_captions(false));
    o.prefs.levels.effects = 0;
    assert!(o.needs_captions(false));
    assert_eq!(o.audio_status(false), "FX OFF");
    o.prefs.levels.master = 0;
    assert_eq!(o.audio_status(false), "OFF");
    o.prefs.levels = default();
    o.prefs.levels.mono = true;
    assert_eq!(o.audio_status(false), "MONO");
    o.muted = true;
    assert_eq!(o.audio_status(false), "OFF");
    assert!(o.needs_captions(false));
}

#[test]
fn a_live_warning_crosses_the_stereo_field_without_a_second_attack() {
    for slow in [false, true] {
        let mut d = Director::default();
        let mut m = Mixer::new();
        let mut f = Fight {
            started: true,
            ..default()
        };
        f.route.support.longer_tells = slow;
        f.timers[1] = 0.5;
        f.centers[1] = (SPAWN + Vec2::Y * 12.).extend(1.7);
        f.cues = vec![Cue::Tell(1)];
        let o = Options::default();
        let mut p = visit(&mut d, &f, &o);
        p.levels = fx().levels;
        assert_eq!(p.tracking[1].unwrap()[0], -1.);
        m.update(&p);
        let energy = |y: &[[f32; 2]], c: usize| y.iter().map(|a| a[c] * a[c]).sum::<f32>();
        let a = render(&mut m, 4800);
        assert!(energy(&a, 0) > energy(&a, 1) * 3.);
        f.cues.clear();
        let mut turn = d.plan(Scene {
            f: &f,
            opt: &o,
            pos: SPAWN,
            front: Vec2::NEG_X,
            title: false,
            row: 0,
            menu: None,
            focused: true,
            lower: false,
        });
        turn.levels = p.levels;
        assert_eq!(turn.tracking[1].unwrap()[0], 1.);
        assert!(turn.events().is_empty());
        m.update(&turn);
        let current = |m: &Mixer| {
            *m.voices
                .iter()
                .flatten()
                .find(|v| v.event.emitter == Some(1))
                .unwrap()
        };
        let before = current(&m);
        assert_eq!(before.pos, 4800);
        m.sample();
        let after = current(&m);
        assert!(
            after.gains[0] < before.gains[0] && (after.gains[0] - before.gains[0]).abs() < 0.002
        );
        render(&mut m, 1600);
        let b = render(&mut m, 6400);
        assert!(energy(&b, 1) > energy(&b, 0) * 2., "{slow}");
        assert_eq!(current(&m).pos, 12801);
        assert_eq!(m.voices.iter().flatten().count(), 1);
    }
}

#[test]
fn isolated_shots_have_consistent_energy_and_early_attacks() {
    for (kind, variants) in [(Rail, 3), (Kiln, 2)] {
        let mut levels = Vec::new();
        for v in 0..variants {
            let b = kind.samples(v);
            let first = (0..400).position(|k| read(b, k).abs() > 0.05).unwrap();
            assert!(first < 96);
            let rms = ((0..5760).map(|k| read(b, k).powi(2)).sum::<f32>() / 5760.).sqrt();
            levels.push(20. * rms.log10());
        }
        let lo = levels.iter().copied().fold(f32::INFINITY, f32::min);
        let hi = levels.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(hi - lo <= 3., "{kind:?} {levels:?}");
    }
}

#[test]
fn each_station_takes_a_fresh_downbeat_then_resumes_the_live_riff() {
    let mut m = Mixer::new();
    for room in 0..3 {
        let mut p = Packet {
            room,
            scouting: true,
            ..default()
        };
        m.update(&p);
        render(&mut m, 10881 + room * 3156);
        p.scouting = false;
        p.combat = true;
        m.update(&p);
        assert_eq!(m.music_position, room * RIFF);
        let x = render(&mut m, 9600);
        assert!(peak(&x) > 0.08);
        let here = m.music_position;
        p.quiet = true;
        p.combat = false;
        m.update(&p);
        render(&mut m, 24000);
        assert_eq!(m.music_position, here);
        p.quiet = false;
        p.combat = true;
        m.update(&p);
        assert_eq!(m.music_position, here);
        render(&mut m, 1080);
        p.quiet = true;
        m.update(&p);
        render(&mut m, 3020);
        p.quiet = false;
        m.update(&p);
        assert_eq!(m.music_position, here + 4100);
        p.combat = false;
        p.scouting = true;
        m.update(&p);
        render(&mut m, 9600);
        p.scouting = false;
        p.combat = true;
        m.update(&p);
        assert_eq!(m.music_position, room * RIFF);
    }
}
#[test]
fn music_preview_respects_buses_cancels_and_leaves_combat_untouched() {
    for slot in settings::FIRST_RIFF..settings::AUDITIONS.len() {
        let mut p = Packet {
            audition: Some(slot),
            ..default()
        };
        p.levels.ambience = 0;
        p.levels.effects = 0;
        p.preview(slot);
        assert_eq!(p.demo_music, Some(slot - settings::FIRST_RIFF));
        assert_eq!(p.count, 0);
        let mut m = Mixer::new();
        m.update(&p);
        let y = render(&mut m, 4800);
        assert!(peak(&y) > 0.055);
        assert_eq!(m.music_position, 0);
        let start = (slot - settings::FIRST_RIFF) * RIFF;
        let reference = (1000..y.len())
            .map(|n| y[n][0] * read(pcm!("pressure"), (start + n) * 2))
            .sum::<f32>();
        assert!(reference > 1.);
        m.update(&p);
        render(&mut m, PREVIEW_EDGE + 128);
        assert_eq!(m.preview.as_ref().unwrap().age, 128);
        p.audition = None;
        p.demo_music = None;
        m.update(&p);
        render(&mut m, PREVIEW_EDGE);
        assert!(m.preview.is_none() && m.next_preview.is_none());
        p.audition = Some(slot);
        p.levels.music = 0;
        p.preview(slot);
        assert!(p.demo_music.is_none());
        m.update(&p);
        render(&mut m, 9600);
        assert_eq!(peak(&render(&mut m, 4800)), 0.);
        p.levels.music = 100;
        p.quiet = true;
        p.preview(slot);
        assert!(p.demo_music.is_none());
    }
}

#[test]
fn the_preview_and_score_have_exact_endpoints() {
    let slot = settings::AUDITIONS.len() - 1;
    let mut p = Packet {
        audition: Some(slot),
        ..default()
    };
    p.preview(slot);
    let mut m = Mixer::new();
    m.update(&p);
    for _ in 0..PREVIEW_LEN - 1 {
        m.sample();
    }
    assert!(m.preview.is_some());
    m.sample();
    assert!(m.preview.is_none());
    p.demo_music = None;
    p.audition = None;
    p.combat = true;
    m.update(&p);
    m.music_position = SCORE - 3;
    m.air_position = ROOM - 1;
    m.intro_position = INTRO - 2;
    render(&mut m, 5);
    assert_eq!(
        (m.music_position, m.air_position, m.intro_position),
        (2, 4, 3)
    );
}

#[test]
fn each_guard_keeps_its_own_catch_through_both_warning_lengths() {
    for sound in [Charge, Flank] {
        let mut recorded = Vec::new();
        for machine in 0..3 {
            for long in [false, true] {
                let mut p = Packet {
                    long_tells: long,
                    ..default()
                };
                p.tell(sound, 0, machine, 0., 1.);
                let e = p.events()[0];
                assert_eq!(e.emitter, Some(machine));
                let b = e.kind.samples(e.variant);
                assert_eq!(b.len() / 2, if long { 57840 } else { 29040 });
                assert!(!recorded.contains(&b));
                recorded.push(b);
            }
        }
    }
}

#[test]
fn warnings_make_room_in_the_score_without_losing_the_riff() {
    let mut m = Mixer::new();
    let mut p = Packet {
        combat: true,
        warning: trio([true, false, false]),
        ..default()
    };
    m.update(&p);
    render(&mut m, 4800);
    assert!((0.65..0.66).contains(&m.duck));
    p.warning[2] = true;
    m.update(&p);
    render(&mut m, 4800);
    assert!((0.43..0.45).contains(&m.duck));
    p.warning.fill(false);
    m.update(&p);
    render(&mut m, 24000);
    assert!(m.duck > 0.99);
    assert_eq!(m.music_position, 33600);
}

#[test]
fn simultaneous_warnings_reach_either_speaker_with_the_other_silent() {
    // All renders use the same warning flags, room and first beat. Subtract
    // a take with one emitter absent to isolate it in the final, limited mix.
    fn volley(mask: u8, moving: bool, slow: bool) -> Vec<[f32; 2]> {
        let mut p = Packet {
            combat: true,
            long_tells: slow,
            warning: trio([true, true, false]),
            ..default()
        };
        if mask & 1 != 0 {
            p.tell(Charge, 1, 0, -1., 1.);
        }
        if mask & 2 != 0 {
            p.tell(if moving { Flank } else { Charge }, 1, 1, 1., 1.);
        }
        let mut m = Mixer::new();
        m.update(&p);
        render(&mut m, RATE / 4)
    }
    let start = RATE / 120;
    for moving in [false, true] {
        for slow in [false, true] {
            let both = volley(3, moving, slow);
            assert!(peak(&both) <= 0.752);
            for solo in [1, 2] {
                let one = volley(solo, moving, slow);
                for ch in [0, 1] {
                    let delta = |i: usize| (both[i][ch] - one[i][ch]).abs();
                    assert!((0..start).all(|i| delta(i) < 1e-6));
                    assert!((start..start + RATE / 60).any(|i| delta(i) > 0.003));
                    let energy: f32 = (start..both.len()).map(|i| delta(i).powi(2)).sum();
                    let rms = (energy / (both.len() - start) as f32).sqrt();
                    assert!(rms > 0.004, "missing cue {moving} {slow} {solo} {ch} {rms}");
                }
            }
        }
    }
}

#[test]
fn the_counter_lands_on_its_tick_and_never_plays_a_second_dash_chime() {
    let mut d = Director::default();
    let mut f = Fight {
        started: true,
        dash: 0.1,
        ..default()
    };
    let o = Options::default();
    visit(&mut d, &f, &o);
    f.age += 0.1;
    f.dash = 0.;
    f.cues = vec![Cue::Brace, Cue::Return(1)];
    f.cue_tick[0] = 1;
    f.cue_tick[1] = 7;
    let p = visit(&mut d, &f, &o);
    let list: Vec<_> = p
        .events()
        .iter()
        .map(|e| (e.kind, e.offset, e.variant))
        .collect();
    assert_eq!(list, [(Ratchet, 400, 0), (Rebound, 2800, 1)]);
    assert_ne!(Rebound.samples(0), Rebound.samples(1));
    let quiet = visit(&mut d, &f, &Options { muted: true, ..o });
    assert!(quiet.events().is_empty());
}
#[test]
fn a_return_hit_does_not_replace_a_simultaneous_gun_miss() {
    let f = Fight {
        started: true,
        cues: vec![Cue::Shot, Cue::ReturnHit, Cue::Hit, Cue::Hit, Cue::Hit],
        ..default()
    };
    let p = visit(&mut Director::default(), &f, &Options::default());
    let kinds: Vec<_> = p.events().iter().map(|v| v.kind).collect();
    assert_eq!(kinds, [Rail, Wall, Riposte]);
}

#[test]
fn the_score_dips_on_the_actual_catch_and_keeps_its_place() {
    for step in [0, 1, 7, 23] {
        let mut p = Packet {
            combat: true,
            ..default()
        };
        p.add(Rebound, step, 0., 1., 0);
        let mut m = Mixer::new();
        m.update(&p);
        render(&mut m, usize::from(step) * 400);
        assert_eq!(m.catch_frames, 0);
        let place = m.music_position;
        render(&mut m, 400);
        assert_eq!(m.music_position, place + 400);
        assert_eq!(m.catch_frames, RATE * 9 / 100 - 400);
        assert!(m.duck < 0.26);
        m.update(&Packet {
            quiet: true,
            ..default()
        });
        assert_eq!(m.catch_frames, 0);
    }
}
#[test]
fn the_return_plays_one_heavy_hit_from_the_struck_guard() {
    let mut f = Fight {
        started: true,
        cues: vec![Cue::ReturnHit, Cue::Hit, Cue::Hit, Cue::Hit],
        ..default()
    };
    f.cue_tick[0] = 1;
    f.emitter[0] = 2;
    f.centers[2] = Vec3::new(54., 46., 1.8);
    let p = listen(
        &mut Director::default(),
        &f,
        &Options::default(),
        Vec2::splat(50.),
        Vec2::X,
    );
    let events = p.events();
    assert_eq!(events.len(), 1);
    assert_eq!((events[0].kind, events[0].offset), (Riposte, 400));
    assert!(events[0].pan > 0.3);
    f.cues = vec![Cue::Brace];
    let p = visit(&mut Director::default(), &f, &Options::default());
    assert!(
        p.events()
            .iter()
            .all(|e| !matches!(e.kind, Rebound | Riposte))
    );
}

fn siding() -> (Map, Fight) {
    episode::level(drill::SIDING, 0.).unwrap()
}

fn listen(d: &mut Director, f: &Fight, opt: &Options, pos: Vec2, front: Vec2) -> Packet {
    d.plan(Scene {
        f,
        opt,
        pos,
        front,
        title: false,
        row: 0,
        menu: None,
        focused: true,
        lower: false,
    })
}

fn grate_notes(p: &Packet) -> impl Iterator<Item = &Note> {
    p.events()
        .iter()
        .filter(|n| matches!(n.kind, Valve | Steam))
}

#[test]
fn the_siding_valve_fires_once_on_each_phase_tick_through_pause_and_retry() {
    for hz in [4, 30, 60, 120, 240] {
        let (map, mut f) = siding();
        let grate = f.route.sheet.vent.unwrap();
        let mut pos = grate.at - Vec2::X * 5.;
        let mut director = Director::default();
        let opt = Options::default();
        let c = Control {
            front: Vec2::Y,
            eye: 1.6,
            ..default()
        };
        for _ in 0..2 {
            assert!(
                grate_notes(&listen(&mut director, &f, &opt, pos, c.front))
                    .next()
                    .is_none()
            );
            f.timers.fill(200.);
            f.trigger = true;
            let mut observed = Vec::new();
            while f.combat_ticks < 800 {
                f.cues.clear();
                let first = f.combat_ticks;
                f.advance(1. / f64::from(hz), &map, &mut pos, c);
                let packet = listen(&mut director, &f, &opt, pos, c.front);
                for n in grate_notes(&packet) {
                    assert!(n.offset.is_multiple_of(RATE / 120));
                    observed.push((first + 1 + (n.offset / (RATE / 120)) as u32, n.kind));
                    assert_eq!(n.pan, 1.);
                    assert!((n.level - grate.proximity(pos)).abs() < 1e-6);
                    f.paused = true;
                    f.advance(0.25, &map, &mut pos, c);
                    let paused = listen(&mut director, &f, &opt, pos, c.front);
                    assert!(paused.quiet && paused.events().is_empty());
                    f.paused = false;
                    assert!(
                        grate_notes(&listen(&mut director, &f, &opt, pos, c.front))
                            .next()
                            .is_none()
                    );
                }
            }
            assert_eq!(
                observed,
                [(180, Valve), (288, Steam), (642, Valve), (750, Steam)]
            );
            f.retry(&map, default());
            assert!(f.steam.onset.is_none());
        }
    }
}

#[test]
fn muted_or_distant_valve_edges_do_not_replay_when_the_listener_returns() {
    for mode in 0..4 {
        let (_, mut f) = siding();
        let at = f.route.sheet.vent.unwrap().at;
        let mut director = Director::default();
        let mut opt = Options::default();
        match mode {
            0 => opt.muted = true,
            1 => opt.prefs.levels.effects = 0,
            2 => opt.prefs.levels.master = 0,
            _ => {}
        }
        let pos = if mode == 3 { at + 40. * Vec2::X } else { at };
        f.steam.onset = Some((9, Valve));
        assert!(
            grate_notes(&listen(&mut director, &f, &opt, pos, Vec2::X))
                .next()
                .is_none()
        );
        opt = Options::default();
        assert!(
            grate_notes(&listen(&mut director, &f, &opt, at, Vec2::X))
                .next()
                .is_none()
        );
        f.steam.onset = Some((7, Steam));
        let p = listen(&mut director, &f, &opt, at, Vec2::X);
        let notes: Vec<_> = grate_notes(&p)
            .map(|n| (n.kind, n.offset, n.pan, n.level))
            .collect();
        assert_eq!(notes, [(Steam, 7 * 400, 0., 1.)]);
    }
}

#[test]
fn the_grate_tracks_turns_folds_to_mono_and_survives_a_full_combat_packet() {
    let (_, mut f) = siding();
    let at = f.route.sheet.vent.unwrap().at;
    let pos = at - Vec2::Y * 4.;
    let energy = |x: &[[f32; 2]], ch: usize| x.iter().map(|a| a[ch].powi(2)).sum::<f32>();
    for sound in [Valve, Steam] {
        for mono in [false, true] {
            let mut opt = Options::default();
            opt.prefs.levels = Levels {
                mono,
                ..fx().levels
            };
            let mut d = Director::default();
            let mut m = Mixer::new();
            f.steam.onset = None;
            f.cues.clear();
            m.update(&listen(&mut d, &f, &opt, pos, Vec2::X));
            render(&mut m, 6400);
            f.steam.onset = Some((0, sound));
            m.update(&listen(&mut d, &f, &opt, pos, Vec2::X));
            let left = render(&mut m, 5400);
            let rotated = listen(&mut d, &f, &opt, pos, Vec2::NEG_X);
            assert!(grate_notes(&rotated).next().is_none());
            m.update(&rotated);
            render(&mut m, 2200);
            let right = render(&mut m, 5400);
            for block in [&left, &right] {
                assert!(peak(block) > 0.01 && peak(block) <= 0.752);
                assert!(block.iter().flatten().all(|v| v.is_finite()));
                if mono {
                    assert!(block.iter().all(|v| (v[0] - v[1]).abs() < 1e-6));
                }
            }
            if !mono {
                assert!(energy(&left, 0) > energy(&left, 1) * 2.);
                assert!(energy(&right, 1) > energy(&right, 0) * 2.);
            }
            opt.prefs.levels.effects = 0;
            m.update(&listen(&mut d, &f, &opt, pos, Vec2::X));
            render(&mut m, 6400);
            assert!(!m.voices.iter().flatten().any(|v| v.event.kind == sound));
            assert_eq!(peak(&render(&mut m, 1600)), 0.);
        }
        let mut d = Director::default();
        f.cues = vec![Cue::Launch; 2 * MAX_NOTES];
        f.steam.onset = Some((29, sound));
        let packet = listen(&mut d, &f, &Options::default(), pos, Vec2::X);
        assert_eq!(packet.count, MAX_NOTES);
        assert_eq!(grate_notes(&packet).count(), 1);
        assert_eq!(packet.events()[0].offset, 11600);
        let mut m = Mixer::new();
        m.update(&packet);
        assert_eq!(m.voices.iter().flatten().count(), VOICES);
        assert!(m.voices.iter().flatten().any(|v| v.event.kind == sound));
        let block = render(&mut m, 18000);
        assert!(peak(&block) <= 0.752 && block.iter().flatten().all(|v| v.is_finite()));
    }
}

#[test]
fn the_rail_catches_once_on_the_contact_tick_and_releases_with_the_boot() {
    let mut f = Fight {
        age: 1.,
        dash_age: 0.2,
        dash_dir: Vec2::Y,
        ..default()
    };
    let mut opt = Options::default();
    let mut director = Director::default();
    visit(&mut director, &f, &opt);
    f.cues.push(Cue::Glide);
    f.cue_tick[0] = 1;
    f.slide.weight = 0.25;
    f.step = 3.2;
    let p = visit(&mut director, &f, &opt);
    let events = p.events();
    assert_eq!(events.iter().filter(|e| e.kind == Glide).count(), 1);
    let slip = events.iter().find(|e| e.kind == Glide).unwrap();
    assert_eq!(slip.offset, 400);
    assert!(!events.iter().any(|e| matches!(e.kind, Skid | Step)));
    assert!(Glide.priority() < Flank.priority());
    let mut mixer = Mixer::new();
    mixer.update(&p);
    render(&mut mixer, 1200);
    assert!(mixer.voices.iter().flatten().any(|v| v.event.kind == Glide));
    for silent in [true, false] {
        opt.muted = silent;
        opt.prefs.levels.effects = if silent { 100 } else { 0 };
        let p = visit(&mut director, &f, &opt);
        assert!(p.events().iter().all(|e| e.kind != Glide));
    }
    f.cues.clear();
    f.slide.weight = 0.;
    let release = visit(&mut director, &f, &Options::default());
    mixer.update(&release);
    render(&mut mixer, 1200);
    assert!(!mixer.voices.iter().flatten().any(|v| v.event.kind == Glide));
}

#[test]
fn the_blast_keeps_the_steel_attack_and_leaves_room_for_the_next_warning() {
    for take in 0..2 {
        let bank = Rebound.samples(take);
        let last = bank.len() / 2;
        assert!((RATE..RATE * 5 / 4).contains(&last));
        assert!((0..25).any(|i| read(bank, i).abs() > 0.05));
        let rms = |a: usize, b: usize| {
            ((a..b).map(|i| read(bank, i).powi(2)).sum::<f32>() / (b - a) as f32).sqrt()
        };
        let body = rms(RATE / 100, RATE / 10);
        let tail = rms(RATE * 3 / 4, RATE);
        assert!(
            body > 0.15 && tail > 0.001 && tail < body * 0.25,
            "{body} {tail}"
        );
        for mono in [false, true] {
            for tick in [7, 60] {
                let mix = |warning: bool| {
                    let mut m = Mixer::new();
                    let mut p = fx();
                    p.levels.mono = mono;
                    p.combat = true;
                    p.warning[0] = true;
                    m.update(&p);
                    render(&mut m, 4800);
                    p.add(Rebound, 0, -0.08, 1., take);
                    if warning {
                        p.tell(Charge, tick, 0, 0.68, 1.);
                    }
                    m.update(&p);
                    render(&mut m, RATE)
                };
                let (blast, both) = (mix(false), mix(true));
                let at = usize::from(tick) * 400;
                assert_eq!(&blast[..at], &both[..at]);
                assert!(peak(&both) <= 0.752 && both.iter().flatten().all(|v| v.is_finite()));
                if mono {
                    assert!(both.iter().all(|v| (v[0] - v[1]).abs() < 1e-6));
                }
                let delta = |i: usize| both[i][1] - blast[i][1];
                assert!((at..at + 800).any(|i| delta(i).abs() > 0.003));
                let n = RATE / 5;
                let audible =
                    ((at..at + n).map(|i| delta(i).powi(2)).sum::<f32>() / n as f32).sqrt();
                assert!(audible > 0.004, "{take} {tick} {mono} {audible}");
            }
        }
    }
}

#[test]
fn hearing_magazines_and_ammo_rewards_does_not_depend_on_pan() {
    let mut caught = std::collections::BTreeSet::new();
    for cue in [
        Cue::Eject,
        Cue::Seat,
        Cue::BoltOpen,
        Cue::BoltLock,
        Cue::Loaded,
        Cue::Dry,
        Cue::Pickup,
        Cue::Dodge,
        Cue::CatchLine,
        Cue::Swap,
        Cue::Repair,
        Cue::Return(0),
    ] {
        let f = Fight {
            started: true,
            cues: vec![cue],
            ..default()
        };
        for mono in [false, true] {
            let mut p = visit(&mut Director::default(), &f, &Options::default());
            p.levels = fx().levels;
            p.levels.mono = mono;
            let mut m = Mixer::new();
            m.update(&p);
            let audio = render(&mut m, RATE / 3);
            let energy = audio.iter().map(|x| (x[0] + x[1]).powi(2)).sum::<f32>();
            assert!(energy > 0.1);
            if mono {
                let profile: Vec<i32> = audio
                    .chunks(1200)
                    .map(|samples| {
                        (samples.iter().map(|p| p[0] * p[0]).sum::<f32>() * 1000.).round() as i32
                    })
                    .collect();
                assert!(caught.insert(profile), "{cue:?}");
            }
        }
    }
}

#[test]
fn penetrating_socket_hits_are_audible_after_the_report_and_apart() {
    let mut f = Fight::default();
    let mut d = Director::default();
    let opt = Options::default();
    visit(&mut d, &f, &opt);
    f.cues = vec![
        Cue::Load(6),
        Cue::Hit,
        Cue::Headshot,
        Cue::Hit,
        Cue::Headshot,
    ];
    let p = visit(&mut d, &f, &opt);
    let bells: Vec<_> = p
        .events()
        .iter()
        .filter(|x| x.kind == Crown)
        .map(|x| x.offset)
        .collect();
    assert_eq!(bells, [9 * 400, 17 * 400]);
    assert_ne!(Crown.samples(0), Plate.samples(0));
    assert_ne!(Crown.samples(0), Clear.samples(0));
}
