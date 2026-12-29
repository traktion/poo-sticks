use sticks_sim::{bot::Bot, game::DT, *};

struct Run {
    game: Game,
    splits: Vec<(usize, f32, u32)>,
    knocks: u32,
    /// Sections the player was grabbed in, and animals of each biting kind that went for them.
    grabs: Vec<usize>,
    hunters: std::collections::HashSet<usize>,
    slaps: u32,
    ramps: u32,
    landings: u32,
    /// Who, and how far down the river.
    greeted: std::collections::BTreeMap<usize, u32>,
    /// The same things happening to everybody else.
    others: [u32; 4],
    cries: std::collections::BTreeMap<String, u32>,
    foot: f32,
    air: f32,
}

fn play(limit: f32, mut drive: impl FnMut(&Game) -> Input) -> Run {
    let mut r = Run {
        game: Game::new(), splits: vec![], knocks: 0, grabs: vec![], hunters: Default::default(), slaps: 0, ramps: 0, landings: 0,
        greeted: Default::default(), others: [0; 4], cries: Default::default(), foot: 0.0, air: 0.0,
    };
    while r.game.time < limit && r.game.mode != Mode::Finished {
        let i = drive(&r.game);
        r.game.step(i);
        for s in &r.game.sticks {
            assert!(s.pos.is_finite() && s.yaw.is_finite(), "physics blew up at {:?}", s.loc);
            assert!(s.speed() < 40.0, "runaway speed at {:?}", s.loc);
        }
        if r.game.mode == Mode::Foot { r.foot += DT; }
        if r.game.airborne { r.air += DT; }
        for (n, c) in r.game.creatures.iter().enumerate() {
            if c.prey == 0 && c.state == CreatureState::Active && matches!(c.kind, CreatureKind::Dog | CreatureKind::Beaver) {
                r.hunters.insert(n);
            }
        }
        for (who, e) in std::mem::take(&mut r.game.events) {
            if who > 0 {
                match e {
                    Event::Knock(_) => r.others[0] += 1,
                    Event::Grabbed => r.others[1] += 1,
                    Event::Ramp(_) => r.others[2] += 1,
                    Event::Greeted(0) => { r.greeted.insert(who, r.game.loc.s as u32); }
                    Event::Greeted(_) => r.others[3] += 1,
                    _ => {}
                }
                continue;
            }
            match e {
                Event::Section(i) => r.splits.push((i, r.game.time, r.game.leaves_left())),
                Event::Knock(_) => r.knocks += 1,
                Event::Grabbed => r.grabs.push(r.game.section),
                Event::Slapped => r.slaps += 1,
                Event::Ramp(_) => r.ramps += 1,
                Event::Landed(_) => r.landings += 1,
                Event::Cry(c) => *r.cries.entry(format!("{c:?}")).or_default() += 1,
                _ => {}
            }
        }
    }
    r
}

fn report(name: &str, r: &Run) {
    let g = &r.game;
    println!(
        "{name}: {:?} t={:.0}s s={:.0}/{:.0} twigs={} leaves={} score={} bonus={} knocks={} grabs={} of {} hunters, slaps={} ramps={}/{} clean={} rescues={} foot={:.0}s air={:.1}s",
        g.mode, g.time, g.loc.s, g.river.finish_s, g.twigs_left(), g.leaves_left(), g.score(), g.bonus, r.knocks, r.grabs.len(), r.hunters.len(),
        r.slaps, r.ramps, g.river.ramps.len(), r.landings, g.rescues, r.foot, r.air
    );
    println!("   greeted {} of {}; others: {} knocks, {} grabs, {} ramps, {} greetings; cries {:?}\n   met at {:?}", r.greeted.len(), g.fellows.len(), r.others[0], r.others[1], r.others[2], r.others[3], r.cries, r.greeted);
    for (i, t, l) in &r.splits {
        println!("   {t:6.1}s {l:2} leaves  {} grabs  {}", r.grabs.iter().filter(|g| *g == i).count(), SECTIONS[*i].name);
    }
}

/// Watches what is coming and slaps the water in its face, as the hints suggest.
fn wily(bot: &mut Bot, rest: &mut f32, g: &Game) -> Input {
    let mut i = bot.drive(&g.river, g, DT);
    *rest += DT;
    let hunter = g.creatures.iter().filter(|c| {
        c.prey == 0 && c.state == CreatureState::Active && c.dazed <= 0.0 && matches!(c.kind, CreatureKind::Dog | CreatureKind::Beaver)
    }).map(|c| c.pos - g.pos).min_by(|a, b| a.length().total_cmp(&b.length()));
    if let Some(d) = hunter && g.mode == Mode::Float && d.length() < 2.6 {
        (i.left, i.right) = (false, false);
        if d.length() < 1.5 && *rest > 0.4 {
            let right = d.x * -g.yaw.sin() + d.z * g.yaw.cos() > 0.0;
            (i.left, i.right) = (!right, right);
        }
    }
    if i.left || i.right { *rest = 0.0; }
    i
}

#[test]
fn a_player_can_finish_with_something_left() {
    let mut bot = Bot::default();
    let r = play(3000.0, |g| bot.drive(&g.river, g, DT));
    report("bot", &r);
    assert_eq!(r.game.mode, Mode::Finished);
    assert!((1080.0..2300.0).contains(&r.game.time), "should take about twenty to thirty-five minutes");
    assert!((8..70).contains(&r.game.leaves_left()), "neither ruinous nor a stroll");
    assert!(r.ramps >= 2 && r.game.bonus >= r.ramps * 200, "ramps pay out");
    assert!(r.greeted.len() * 3 >= r.game.fellows.len() * 2, "most of the others should be met");
    assert!(r.others[0] > 10 && r.others[1] > 0, "the others hit rocks and get caught too");
}

#[test]
fn animals_usually_catch_an_ordinary_player_but_not_a_wily_one() {
    // Different paddling rates meet the animals at different moments.
    let ordinary: Vec<Run> = std::thread::scope(|s| {
        let jobs: Vec<_> = [0.22, 0.25, 0.28, 0.32].map(|beat| s.spawn(move || {
            let mut bot = Bot::new(beat, false);
            play(3000.0, |g| bot.drive(&g.river, g, DT))
        })).into();
        jobs.into_iter().map(|j| j.join().unwrap()).collect()
    });
    let (mut bot, mut rest) = (Bot::default(), 0.0);
    let clever = play(3000.0, |g| wily(&mut bot, &mut rest, g));
    let rate = |r: &Run| r.grabs.len() as f32 / r.hunters.len().max(1) as f32;
    for r in &ordinary { report("ordinary", r); }
    report("wily", &clever);
    // Dog and beaver country: two dog sections and the lodge.
    let (mut caught, mut visits) = (0, 0);
    for r in &ordinary {
        for (i, sec) in SECTIONS.iter().enumerate().filter(|(_, s)| matches!(s.kind, Kind::Meadow | Kind::Beaver)) {
            visits += 1;
            caught += r.grabs.contains(&i) as u32;
            let _ = sec;
        }
    }
    let mean = ordinary.iter().map(rate).sum::<f32>() / ordinary.len() as f32;
    println!("caught at least once in {caught} of {visits} visits; {mean:.2} grabs per hunter against {:.2}", rate(&clever));
    assert!(caught * 4 >= visits * 3, "an ordinary player should usually have to escape");
    assert!(rate(&clever) < mean * 0.6, "good timing should pay");
}

#[test]
fn drifting_is_worse_than_playing() {
    let mut bot = Bot::default();
    let played = play(3000.0, |g| bot.drive(&g.river, g, DT));
    let drifted = play(4800.0, |_| Input::default());
    report("drift", &drifted);
    assert!(drifted.game.score() < played.game.score());
}

#[test]
fn paddling_turns_the_way_a_canoe_does() {
    let mut g = Game::new();
    let before = g.yaw;
    for i in 0..60 { g.step(Input { left: i < 10, ..Default::default() }); }
    assert!(river::wrap(g.yaw - before) > 0.05, "a left stroke should turn the nose right");
    let mut g = Game::new();
    for _ in 0..120 { g.step(Input { left: true, ..Default::default() }); }
    assert!(river::wrap(g.yaw - before) < -0.05, "digging in on the left should turn the nose left");
}

#[test]
fn every_solid_leaves_a_way_through() {
    let river = River::new();
    for i in 40..(river.finish_s / 0.5) as usize {
        let s = i as f32 * 0.5;
        let w = river.width(s);
        let mut widest: f32 = 0.0;
        let mut open = 0.0;
        let mut d = -w + 0.3;
        while d < w - 0.3 {
            let p = river.at(s, d);
            let blocked = river.solids_near(s, 1.5).iter().any(|o| o.pos.distance(p) < o.r);
            open = if blocked { 0.0 } else { open + 0.1 };
            widest = widest.max(open);
            d += 0.1;
        }
        assert!(widest > 1.1, "only {widest:.1} m clear at s={s}");
    }
}

#[test]
fn the_course_follows_the_survey() {
    let r = River::new();
    let kind = |s: f32| SECTIONS[r.sample(s).section].name;
    // Landmarks fall in the parts of the river named after them, in their real order.
    assert_eq!(kind(r.side.s), "Meeting of the Waters");
    assert_eq!(kind(r.stones_s), "Stepping Stones");
    assert_eq!(kind(r.hermitage.s), "Hermitage Ravine");
    assert_eq!(r.bridges.iter().map(|b| kind(b.s)).collect::<Vec<_>>(), ["The Storm Pool", "The Old Bridge", "Foley's Gorge", "Ivy Bridge Run"]);
    assert_eq!(kind(r.footbridge_s), "The Footbridge");
    assert!(r.surface(r.stones_s - 1.0) - r.surface(r.stones_s + 2.5) > 0.7, "the stepping stones stand on a weir");
    assert!((2865.0..2910.0).contains(&r.length), "{}", r.length);
    // The water ends as far below its start as the terrain model says, and never climbs.
    let drop = r.surface(0.0) - r.surface(r.length);
    println!("{:.0} m long, {drop:.1} m fall, waterfalls: {:.1?}", r.length, r.falls);
    assert!((65.0..69.0).contains(&drop), "fell {drop}");
    assert!(r.samples.windows(2).all(|w| w[1].h <= w[0].h + 1e-4));
    // Evenly spaced and smooth enough for the banks not to fold over themselves.
    for w in r.samples.windows(2) {
        assert!((w[0].pos.distance(w[1].pos) - river::DS).abs() < 0.08);
        let bend = river::wrap(w[1].heading - w[0].heading).abs();
        assert!(bend < river::DS / (w[0].w + 4.5), "the drawn bank folds: radius {:.1}", river::DS / bend);
    }
    // The land is never below the water beside it.
    for i in 0..(r.length / 4.0) as usize {
        for over in [2.0, 6.0, 15.0, 30.0] {
            for side in [-1.0, 1.0] {
                let s = i as f32 * 4.0;
                let p = r.at(s, side * (r.width(s) + over));
                let l = r.locate_global(p);
                if r.side.locate(p).0 < 5.0 { continue; } // the Spinkwee's own bed
                assert!(l.d.abs() < r.width(l.s) || r.ground(p, l) > r.surface(l.s) - 0.45, "low ground at s={s} over={over}");
            }
        }
    }
}

#[test]
fn trout_jump_where_they_can_be_seen() {
    let mut g = Game::new();
    let first = g.creatures.iter().position(|c| c.kind == CreatureKind::Trout).unwrap();
    let s = g.creatures[first].trigger_s - 3.0;
    let river = River::new();
    g.sticks[0].place(&river, s, 0.0);
    let (mut splashes, mut nips, mut nips_in_air, mut top) = (0, 0, 0, f32::MIN);
    for _ in 0..(25.0 / DT) as usize {
        // Paddling steadily scares fish, so drift.
        g.step(Input::default());
        let c = g.creatures[first];
        if c.leap > 0.0 {
            top = top.max(c.pos.y - river.surface(g.loc.s));
        }
        for (who, e) in std::mem::take(&mut g.events) {
            match e {
                Event::Leap(_) if who == 0 => splashes += 1,
                Event::Nip if who == 0 => { nips += 1; nips_in_air += (c.leap > 0.0) as u32; }
                _ => {}
            }
        }
    }
    println!("{splashes} splashes, {nips} nips, {top:.2} m up");
    assert!(splashes >= 2 && splashes % 2 == 0, "it should come out of the water and go back in");
    assert!(top > 0.45, "too low to notice: {top}");
    assert!(nips > 0 && nips == nips_in_air, "every nibble should be in plain sight");
}
