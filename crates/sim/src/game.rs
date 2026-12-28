//! The whole river at once: the player, everyone else afloat, the creatures, and the score.
use crate::bot::Bot;
use crate::creatures::{self, Creature, CreatureKind, CreatureState};
use crate::river::River;
pub use crate::stick::{Arm, Cry, DT, Event, HALF_LEN, Input, Mode, Stick, Twig};
use glam::{Vec2, Vec3Swizzles, vec3};
use std::ops::{Deref, DerefMut};

/// Somebody else on the river.
pub struct Fellow {
    pub name: &'static str,
    /// Set off once the player has come this far.
    pub wake_s: f32,
    /// Ambles along ahead to be caught up, or comes past from behind.
    pub ahead: bool,
    pub afloat: bool,
    done: bool,
    bot: Bot,
}

/// How far in front, and behind, the others join in: too far to see, and out of shot.
const AHEAD: f32 = 46.0;
const BEHIND: f32 = 16.0;

const NAMES: [&str; 24] = [
    "Rowan", "Hazel", "Twiggy", "Alder", "Sprig", "Bramble", "Woody", "Willow", "Spindle", "Ash", "Splinter", "Birch", "Knot", "Holly", "Barky", "Sorrel",
    "Clover", "Fern", "Mossy", "Acorn", "Nettle", "Reed", "Thorn", "Maple",
];

pub struct Game {
    pub river: River,
    pub creatures: Vec<Creature>,
    /// The player is the first; `fellows[i]` is `sticks[i + 1]`.
    pub sticks: Vec<Stick>,
    pub fellows: Vec<Fellow>,
    pub section: usize,
    /// What happened, and to which stick.
    pub events: Vec<(usize, Event)>,
    accumulator: f32,
}

/// The player's own stick is what most callers mean by "the game's position", mode and so on.
impl Deref for Game {
    type Target = Stick;
    fn deref(&self) -> &Stick {
        &self.sticks[0]
    }
}
impl DerefMut for Game {
    fn deref_mut(&mut self) -> &mut Stick {
        &mut self.sticks[0]
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    pub fn new() -> Self {
        let river = River::new();
        let (p, yaw) = river.start();
        let mut sticks = vec![Stick::new(&river, p, yaw, 30, 42)];
        let mut fellows = vec![];
        for (i, name) in NAMES.into_iter().enumerate() {
            // Two are already bobbing about in the first pool.
            let wake_s = if i < 2 { 0.0 } else { 50.0 + (i as f32 - 1.0) * (river.finish_s - 190.0) / (NAMES.len() - 2) as f32 };
            let ahead = i % 2 == 0 || i < 2;
            fellows.push(Fellow { name, wake_s, ahead, afloat: false, done: false, bot: Bot::new(if ahead { 0.5 } else { 0.25 }, ahead) });
            let s = [15.0, 25.0].get(i).copied().unwrap_or(wake_s + AHEAD);
            let mut stick = Stick::new(&river, river.at(s, 0.0), river.sample(s).heading, 6 + i * 5 % 4, 100 + i as u64);
            stick.place(&river, s, if i % 4 < 2 { -1.2 } else { 1.2 });
            stick.pep = if ahead { 0.85 } else { 1.3 };
            sticks.push(stick);
        }
        let creatures = creatures::populate(&river);
        Self { river, creatures, sticks, fellows, section: 0, events: vec![(0, Event::Section(0))], accumulator: 0.0 }
    }

    pub fn progress(&self) -> f32 {
        (self.loc.s / self.river.finish_s).clamp(0.0, 1.0)
    }
    pub fn score(&self) -> u32 {
        let speed_bonus = ((2300.0 - self.time).max(0.0) * 2.0) as u32;
        self.twigs_left() as u32 * 150 + self.leaves_left() * 50 + self.bonus
            + if self.mode == Mode::Finished { speed_bonus } else { 0 }
    }
    /// Whether this stick is on the river at all just now.
    pub fn afloat(&self, i: usize) -> bool {
        i == 0 || self.fellows[i - 1].afloat
    }

    /// Advance by real time, in fixed steps.
    pub fn advance(&mut self, dt: f32, input: Input) {
        self.accumulator = (self.accumulator + dt).min(0.1);
        while self.accumulator >= DT {
            self.accumulator -= DT;
            self.step(input);
        }
    }

    pub fn step(&mut self, input: Input) {
        for i in 0..self.sticks.len() {
            let input = if i > 0 { self.steer(i) } else { Some(input) };
            // Once the player is home the others carry on without them.
            let Some(input) = input.filter(|_| self.sticks[i].mode != Mode::Finished) else { continue };
            let hold = match self.sticks[i].mode {
                Mode::Held(c) => {
                    let c = &self.creatures[c];
                    Some((c.pos + vec3(c.yaw.cos() * 0.55, 0.1, c.yaw.sin() * 0.55), c.yaw))
                }
                _ => None,
            };
            let before = self.sticks[i].loc.s;
            self.sticks[i].step(&self.river, input, hold);
            if let Mode::Held(c) = self.sticks[i].mode
                && self.sticks[i].struggle >= 1.0
            {
                creatures::let_go(self, c);
            }
            if self.sticks[i].stuck() && !self.sticks.iter().any(|s| s.mode == Mode::Robin) {
                self.sticks[i].call_robin(&self.river);
            }
            self.thrill(i, before);
        }
        self.jostle();
        creatures::step(self);
        self.greet();
        self.react();
        if self.mode != Mode::Finished {
            let sec = self.river.sample(self.loc.s).section;
            if sec > self.section {
                self.section = sec;
                self.events.push((0, Event::Section(sec)));
            }
            if self.loc.s >= self.river.finish_s && matches!(self.mode, Mode::Float | Mode::Foot) {
                self.mode = Mode::Finished;
                self.events.push((0, Event::Finish));
                self.say(0, Cry::Yay, true);
            }
        }
    }

    /// Bring fellow sticks into play around the player, and paddle for those that are.
    fn steer(&mut self, i: usize) -> Option<Input> {
        let me = self.sticks[0].loc.s;
        let (f, stick) = (&mut self.fellows[i - 1], &mut self.sticks[i]);
        if f.done {
            return None;
        }
        if !f.afloat {
            if me < f.wake_s {
                return None;
            }
            // A player who starts part way down has missed the earlier ones.
            if me > f.wake_s + 20.0 {
                f.done = true;
                return None;
            }
            if !f.ahead {
                stick.place(&self.river, (me - BEHIND).max(4.0), if i.is_multiple_of(4) { 1.0 } else { -1.0 });
                stick.vel = self.river.flow(stick.plan(), stick.loc).extend(0.0).xzy();
            }
            stick.hush = 2.0;
            f.afloat = true;
        }
        let lead = stick.loc.s - me;
        if !matches!(stick.mode, Mode::Held(_)) && (stick.loc.s > self.river.length - 8.0 || !(-45.0..95.0).contains(&lead)) {
            f.afloat = false;
            f.done = true;
            return None;
        }
        if !f.ahead {
            // Keen to get past, then no longer in such a hurry.
            stick.pep = if lead < 2.0 { 1.3 + (-lead / 60.0).clamp(0.0, 0.4) } else { 1.1 };
        }
        let mut input = f.bot.drive(&self.river, stick, DT);
        // Dawdles with both hands trailing until the player catches up.
        if f.ahead && stick.met & 1 == 0 && lead > 0.5 && stick.mode == Mode::Float && !input.left && !input.right {
            (input.left, input.right) = (true, true);
        }
        Some(input)
    }

    /// Keep sticks from lying through one another.
    fn jostle(&mut self) {
        for i in 0..self.sticks.len() {
            for j in i + 1..self.sticks.len() {
                if !(self.afloat(i) && self.afloat(j)) {
                    continue;
                }
                let (a, b) = (&self.sticks[i], &self.sticks[j]);
                if a.pos.distance_squared(b.pos) > 1.2 || a.mode != Mode::Float || b.mode != Mode::Float {
                    continue;
                }
                let mut near = (f32::MAX, Vec2::ZERO, 0.0, 0.0);
                for u in -2..=2 {
                    for v in -2..=2 {
                        let (u, v) = (u as f32 * HALF_LEN / 2.0, v as f32 * HALF_LEN / 2.0);
                        let gap = a.plan() + a.forward() * u - b.plan() - b.forward() * v;
                        if gap.length() < near.0 {
                            near = (gap.length(), gap, u, v);
                        }
                    }
                }
                let (dist, gap, u, v) = near;
                if dist < 0.2 {
                    let push = gap.normalize_or(Vec2::X) * (0.2 - dist) * 40.0 * DT;
                    for (k, dir, arm) in [(i, 1.0, u), (j, -1.0, v)] {
                        let s = &mut self.sticks[k];
                        s.vel += vec3(push.x, 0.0, push.y) * dir;
                        s.spin += s.forward().perp_dot(push) * dir * arm * 4.0;
                    }
                }
            }
        }
    }

    /// Sticks say hello as they pass, once for each pair.
    fn greet(&mut self) {
        let sociable = |s: &Stick| matches!(s.mode, Mode::Float | Mode::Foot) && s.fear < 0.3;
        for i in 0..self.sticks.len() {
            for j in i + 1..self.sticks.len() {
                let (a, b) = (&self.sticks[i], &self.sticks[j]);
                if a.met & (1 << j) != 0 || !self.afloat(i) || !self.afloat(j) || !sociable(a) || !sociable(b) {
                    continue;
                }
                if (a.loc.s - b.loc.s).abs() > 2.5 || a.pos.distance(b.pos) > 5.5 || b.hush > 0.0 {
                    continue;
                }
                self.sticks[i].met |= 1 << j;
                self.sticks[j].met |= 1 << i;
                self.sticks[i].reply = Some(1.4);
                self.sticks[i].wave = 2.8;
                self.sticks[j].wave = 2.0;
                self.sticks[j].log.push(Event::Greeted(i));
                self.say(j, Cry::Hello, true);
            }
            if let Some(t) = &mut self.sticks[i].reply {
                *t -= DT;
                if *t < 0.0 {
                    self.sticks[i].reply = None;
                    self.say(i, Cry::Hello, true);
                }
            }
        }
    }

    /// Speak, unless still busy with the last remark.
    pub fn say(&mut self, i: usize, cry: Cry, urgent: bool) {
        let s = &mut self.sticks[i];
        if urgent || s.hush <= 0.0 {
            s.hush = 1.3;
            s.log.push(Event::Cry(cry));
        }
    }

    /// Falls and fast white water are fun. Being hunted is not.
    fn thrill(&mut self, i: usize, before: f32) {
        let s = &self.sticks[i];
        if s.mode == Mode::Float {
            let fall = self.river.falls.iter().find(|f| f.0 > before && f.0 <= s.loc.s).map(|f| f.1);
            let rough = self.river.sample(s.loc.s).foam > 0.5 && s.speed() > 1.9;
            if s.fear > 0.3 {
            } else if let Some(drop) = fall {
                let cry = if drop > 0.95 { Cry::Woah } else if self.sticks[i].rng.chance(0.5) { Cry::Whee } else { Cry::Whoop };
                self.say(i, cry, false);
            } else if rough && s.hush < -3.0 && self.sticks[i].rng.chance(DT * 0.8) {
                let cry = if self.sticks[i].rng.chance(0.7) { Cry::Whee } else { Cry::Whoop };
                self.say(i, cry, false);
            }
        }
        let s = &self.sticks[i];
        let hunter = self
            .creatures
            .iter()
            .filter(|c| c.prey == i && c.state == CreatureState::Active && c.kind != CreatureKind::Otter)
            .map(|c| c.pos.distance(s.pos))
            .fold(f32::MAX, f32::min);
        let fear = if matches!(s.mode, Mode::Held(_)) { 1.0 } else { ((7.0 - hunter) / 5.0).clamp(0.0, 1.0) };
        let (held, hush) = (matches!(s.mode, Mode::Held(_)), s.hush);
        self.sticks[i].fear += (fear - self.sticks[i].fear) * (6.0 * DT);
        if held && hush < -0.5 {
            self.say(i, Cry::Help, false);
        } else if !held && hunter < 1.6 && hush < -0.3 {
            self.say(i, Cry::Eek, false);
        } else if !held && hunter < 7.0 && hush < -1.4 {
            self.say(i, Cry::Worry, false);
        }
    }

    /// Collect what happened to each stick, and what it thinks about it.
    fn react(&mut self) {
        for i in 0..self.sticks.len() {
            for e in std::mem::take(&mut self.sticks[i].log) {
                self.events.push((i, e));
                match e {
                    Event::Ramp(_) => self.say(i, Cry::Whoop, true),
                    Event::Grabbed => self.say(i, Cry::Help, true),
                    Event::Escaped => self.say(i, Cry::Phew, true),
                    Event::Friend => self.say(i, Cry::Giggle, true),
                    Event::Knock(p) if p > 0.45 => self.say(i, Cry::Ow, false),
                    _ => {}
                }
            }
            for e in std::mem::take(&mut self.sticks[i].log) {
                self.events.push((i, e));
            }
        }
    }
}
