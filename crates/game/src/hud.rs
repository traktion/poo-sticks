//! Sparse on purpose: the river is the thing to look at.
use crate::{Happenings, Phase, Sim, director::{Clock, MainCam}, speech::Speech};
use bevy::prelude::*;
use sticks_sim::{CreatureKind, Event, Mode, SECTIONS};

#[derive(Component)]
pub struct Leaves;
#[derive(Component)]
pub struct Banner;
#[derive(Component)]
pub struct Hint;
#[derive(Component)]
pub struct ProgressFill;
#[derive(Component)]
pub struct Struggle;
#[derive(Component)]
pub struct StruggleFill;
#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct PlayOnly;

#[derive(Component)]
pub struct Score;
/// The big golden announcement for a ramp.
#[derive(Component)]
pub struct Prize;
/// What a stick is saying, floating over its head.
#[derive(Component)]
pub struct Bubble {
    who: usize,
    left: f32,
}

const GOLD: Color = Color::srgb(1.0, 0.78, 0.22);
const CREAM: Color = Color::srgb(0.96, 0.94, 0.86);

fn text(s: &str, size: f32) -> impl Bundle {
    (
        Text::new(s), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(CREAM), TextLayout::justify(Justify::Center),
        TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) },
    )
}

pub fn spawn(mut commands: Commands, sim: Res<Sim>) {
    commands.spawn((Leaves, PlayOnly, text("", 22.0))).insert((TextLayout::justify(Justify::Left), Node { position_type: PositionType::Absolute, left: px(24), top: px(18), ..default() }));
    commands.spawn((Score, PlayOnly, text("", 30.0), UiTransform::default())).insert((TextLayout::justify(Justify::Left), Node { position_type: PositionType::Absolute, left: px(24), top: px(44), ..default() }));
    commands
        .spawn(Node { position_type: PositionType::Absolute, width: percent(100), top: percent(25), justify_content: JustifyContent::Center, ..default() })
        .with_child((Prize, text("", 46.0), UiTransform::default()));
    for who in 0..sim.0.sticks.len() {
        commands.spawn((Bubble { who, left: 0.0 }, Visibility::Hidden, text("", 20.0), Node { position_type: PositionType::Absolute, ..default() }));
    }
    commands
        .spawn((PlayOnly, Node { position_type: PositionType::Absolute, left: percent(30), width: percent(40), top: px(26), height: px(5), ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.4))))
        .with_child((ProgressFill, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.62, 0.8, 0.42))));
    commands
        .spawn(Node {
            position_type: PositionType::Absolute, width: percent(100), top: percent(14), flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center, row_gap: px(6), ..default()
        })
        .with_children(|p| {
            p.spawn((Banner, text("", 40.0)));
            p.spawn((Hint, text("", 22.0)));
        });
    commands
        .spawn((Struggle, Visibility::Hidden, Node {
            position_type: PositionType::Absolute, left: percent(35), width: percent(30), bottom: percent(18), height: px(16), padding: UiRect::all(px(3)), ..default()
        }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55))))
        .with_child((StruggleFill, Node { width: percent(0), height: percent(100), ..default() }, BackgroundColor(Color::srgb(0.95, 0.6, 0.2))));
    commands.spawn((Panel, Visibility::Hidden, text("", 28.0), Node {
        position_type: PositionType::Absolute, width: percent(100), top: percent(50), justify_content: JustifyContent::Center, ..default()
    }));
}

#[derive(Default)]
pub struct Message {
    title: String,
    hint: String,
    left: f32,
}

#[allow(clippy::type_complexity)]
pub fn update(
    time: Res<Time>, phase: Res<State<Phase>>, sim: Res<Sim>, events: Res<Happenings>, clock: Res<Clock>, mut msg: Local<Message>,
    mut texts: ParamSet<(
        Query<&mut Text, With<Leaves>>,
        Query<(&mut Text, &mut TextColor, &mut TextShadow), With<Banner>>,
        Query<(&mut Text, &mut TextColor, &mut TextShadow), With<Hint>>,
        Query<(&mut Text, &mut Visibility), With<Panel>>,
    )>,
    mut fills: ParamSet<(Query<&mut Node, With<ProgressFill>>, Query<&mut Node, With<StruggleFill>>)>,
    mut vis: ParamSet<(Query<&mut Visibility, (With<Struggle>, Without<Panel>)>, Query<&mut Visibility, (With<PlayOnly>, Without<Panel>)>)>,
) {
    let g = &sim.0;
    let playing = *phase.get() == Phase::Play;
    let mut say = |title: &str, hint: &str, secs: f32| *msg = Message { title: title.into(), hint: hint.into(), left: secs };
    for (_, e) in events.0.iter().filter(|(who, _)| *who == 0) {
        match *e {
            Event::Section(i) if playing => say(SECTIONS[i].name, SECTIONS[i].hint, 5.0),
            Event::Stumble => say("", "On your feet! Up to run, Space to jump, back to the water", 4.0),
            Event::Grabbed => {
                if let Mode::Held(i) = g.mode {
                    let who = if g.creatures[i].kind == CreatureKind::Dog { "Good dog. Bad dog!" } else { "The beaver wants you for his dam!" };
                    say(who, "Tap left, right, left, right to wriggle free", 4.0);
                }
            }
            Event::Slapped => say("", "Splash! Right in the face", 1.6),
            Event::Friend => say("", "An otter gives you a push", 3.0),
            Event::RobinLift => say("", "A robin has come to help", 3.5),
            _ => {}
        }
    }
    msg.left -= time.delta_secs();
    let (mut title, mut hint, mut a) = (msg.title.clone(), msg.hint.clone(), (msg.left / 0.8).clamp(0.0, 1.0));
    match phase.get() {
        Phase::Intro => {
            let t = clock.t;
            title = "Poo Sticks".into();
            hint = "Enter to skip".into();
            a = ((t - 2.0) / 1.5).clamp(0.0, 1.0) * ((8.5 - t) / 1.5).clamp(0.0, 1.0);
        }
        Phase::Loading => {
            title = "Poo Sticks".into();
            hint = "Growing a forest...".into();
            a = 1.0;
        }
        Phase::Play => {}
        _ => a = 0.0,
    }
    if let Ok(mut t) = texts.p0().single_mut() {
        t.0 = format!("{} twigs  {} leaves", g.twigs_left(), g.leaves_left());
    }
    if let Ok((mut t, mut c, mut s)) = texts.p1().single_mut() {
        t.0 = title;
        c.0 = CREAM.with_alpha(a);
        s.color.set_alpha(0.75 * a);
    }
    if let Ok((mut t, mut c, mut s)) = texts.p2().single_mut() {
        t.0 = hint;
        c.0 = CREAM.with_alpha(a);
        s.color.set_alpha(0.75 * a);
    }
    if let Ok((mut t, mut v)) = texts.p3().single_mut() {
        *v = if *phase.get() == Phase::Results { Visibility::Inherited } else { Visibility::Hidden };
        let n = g.leaves_left();
        let verdict = match n {
            0 => "Bare as a broom handle, but home",
            1..=15 => "A bit battered, and home",
            16..=35 => "Still leafy. Well paddled!",
            _ => "Hardly a leaf out of place. Magnificent!",
        };
        let secs = g.time as u32;
        t.0 = format!("{verdict}\n{} twigs   {n} leaves   {}:{:02}\nRamps {} of {}   +{}\nScore {}\n\nEnter to go again\n\nRiver: OpenStreetMap contributors, ODbL\nValley: OSNI / LPS, Open Government Licence v3.0", g.twigs_left(), secs / 60, secs % 60, g.flown.count_ones(), g.river.ramps.len(), g.bonus, g.score());
    }
    if let Ok(mut n) = fills.p0().single_mut() {
        n.width = percent(g.progress() * 100.0);
    }
    if let Ok(mut n) = fills.p1().single_mut() {
        n.width = percent(g.struggle.min(1.0) * 100.0);
    }
    let held = matches!(g.mode, Mode::Held(_)) && playing;
    if let Ok(mut v) = vis.p0().single_mut() {
        *v = if held { Visibility::Inherited } else { Visibility::Hidden };
    }
    for mut v in &mut vis.p1() {
        *v = if playing { Visibility::Inherited } else { Visibility::Hidden };
    }
}

#[derive(Default)]
pub struct Win {
    title: String,
    age: f32,
    points: u32,
    shown: f32,
}

/// Announce a ramp so that nobody could mistake what the points were for.
#[allow(clippy::type_complexity)]
pub fn prizes(
    time: Res<Time>, phase: Res<State<Phase>>, sim: Res<Sim>, events: Res<Happenings>, mut win: Local<Win>,
    mut prize: Query<(&mut Text, &mut TextColor, &mut TextShadow, &mut UiTransform), (With<Prize>, Without<Score>)>,
    mut score: Query<(&mut Text, &mut TextColor, &mut UiTransform), (With<Score>, Without<Prize>)>,
) {
    let g = &sim.0;
    let dt = time.delta_secs();
    win.age += dt;
    for (_, e) in events.0.iter().filter(|(who, _)| *who == 0) {
        match *e {
            Event::Ramp(p) => {
                win.points = p;
                win.title = format!("RAMP JUMP!  +{p}\n{} of {} ramps", g.flown.count_ones(), g.river.ramps.len());
                win.age = 0.0;
            }
            Event::Landed(p) => {
                win.title = format!("RAMP JUMP!  +{}\n+{p} for a clean landing!", win.points);
                win.age = 0.12;
            }
            _ => {}
        }
    }
    let live = !win.title.is_empty() && *phase.get() == Phase::Play;
    let a = if live { ((3.2 - win.age) / 0.6).clamp(0.0, 1.0) } else { 0.0 };
    // Pops in larger than life, then settles.
    let pop = 1.0 + 0.7 * (-win.age * 9.0).exp();
    if let Ok((mut t, mut c, mut s, mut tr)) = prize.single_mut() {
        if t.0 != win.title {
            t.0 = win.title.clone();
        }
        c.0 = GOLD.with_alpha(a);
        s.color.set_alpha(0.85 * a);
        tr.scale = Vec2::splat(pop);
    }
    // The total runs up to its new value, golden while it does.
    let total = g.score() as f32;
    win.shown = if total < win.shown || win.shown == 0.0 { total } else { (win.shown + dt * 420.0).min(total) };
    if let Ok((mut t, mut c, mut tr)) = score.single_mut() {
        t.0 = format!("{:.0}", win.shown);
        c.0 = CREAM.mix(&GOLD, a);
        tr.scale = Vec2::splat(1.0 + 0.12 * a * (time.elapsed_secs() * 12.0).sin().abs());
    }
}

pub fn bubbles(
    time: Res<Time>, phase: Res<State<Phase>>, sim: Res<Sim>, speech: Res<Speech>, cam: Query<(&Camera, &Transform), With<MainCam>>,
    mut q: Query<(&mut Bubble, &mut Text, &mut TextColor, &mut TextShadow, &mut Node, &mut Visibility, &ComputedNode)>,
) {
    let g = &sim.0;
    let Ok((camera, at)) = cam.single() else { return };
    let playing = matches!(phase.get(), Phase::Play | Phase::Outro);
    for (mut b, mut t, mut c, mut s, mut n, mut v, size) in &mut q {
        b.left -= time.delta_secs();
        let who = b.who;
        for line in speech.0.iter().filter(|l| l.who == who && !l.text.is_empty()) {
            t.0 = if line.who == 0 { line.text.clone() } else { format!("{}: {}", g.fellows[line.who - 1].name, line.text) };
            b.left = if line.text.len() > 12 { 2.8 } else { 2.0 };
        }
        // The player answers from below, so that the two lines never cross.
        let p = g.sticks[b.who].pos + Vec3::Y * if b.who == 0 { -0.15 } else { 0.62 };
        let far = p.distance(at.translation);
        let spot = camera.world_to_viewport(&GlobalTransform::from(*at), p).ok().filter(|_| playing && b.left > 0.0 && far < 22.0 && g.afloat(b.who));
        *v = if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if let Some(spot) = spot {
            let w = size.size() * size.inverse_scale_factor();
            let room = camera.logical_viewport_size().unwrap_or(Vec2::splat(4000.0)) - w - 8.0;
            n.left = px((spot.x - w.x / 2.0).min(room.x).max(8.0));
            n.top = px(if b.who == 0 { spot.y + 40.0 } else { spot.y - w.y }.min(room.y).max(8.0));
            let a = (b.left / 0.4).clamp(0.0, 1.0);
            c.0 = CREAM.with_alpha(a);
            s.color.set_alpha(0.8 * a);
        }
    }
}
