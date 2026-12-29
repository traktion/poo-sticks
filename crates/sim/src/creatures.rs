//! Things that want a piece of the stick, and one or two that want to help.
use crate::game::{DT, Event, Game, Mode};
use crate::stick::Stick;
use crate::river::{Kind, River, SECTIONS, heading_of, right_of, wrap};
use glam::{Vec2, Vec3, Vec3Swizzles, vec3};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CreatureKind {
    Crow,
    Trout,
    Beaver,
    Dog,
    Otter,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CreatureState {
    Waiting,
    Active,
    Carrying,
    Leaving,
    Done,
}

#[derive(Clone, Copy, Debug)]
pub struct Creature {
    pub kind: CreatureKind,
    pub state: CreatureState,
    pub pos: Vec3,
    pub yaw: f32,
    pub home: Vec3,
    /// Where it started. A crow moves its home about as it circles.
    pub nest: Vec3,
    pub trigger_s: f32,
    /// Seconds in the current state.
    pub t: f32,
    pub target: Vec3,
    pub count: u32,
    /// Which stick it is after.
    pub prey: usize,
    /// Seconds left of blinking after a faceful of water.
    pub dazed: f32,
    /// How far through a jump a trout is, 0 to 1. Zero when it is not jumping.
    pub leap: f32,
    pub takeoff: Vec3,
    /// Seconds until it may jump again.
    pub rest: f32,
    /// Tells apart animals of one kind: coats, and which side they come in from.
    pub breed: usize,
}

pub fn populate(river: &River) -> Vec<Creature> {
    use CreatureKind::*;
    // (kind, trigger distance, offset from trigger to home, lateral as a multiple of half width)
    let mut plan: Vec<(CreatureKind, f32, f32, f32)> = vec![];
    for (i, sec) in SECTIONS.iter().enumerate() {
        let a = river.section_starts[i];
        let k = if i % 2 == 0 { 1.0 } else { -1.0 };
        plan.extend(match sec.kind {
            // Nothing bites in the very first pool.
            Kind::Pool if i == 0 => vec![],
            Kind::Pool => vec![(Trout, a + sec.len * 0.35, 8., 0.4 * k)],
            Kind::Stones => vec![(Otter, a + 40., 5., -0.5)],
            Kind::Cascade => vec![(Crow, a + 22., 12., 2.0)],
            Kind::Rapids => vec![(Crow, a + sec.len * 0.4, 14., -1.9 * k)],
            Kind::Gorge => vec![(Crow, a + sec.len * 0.25, 14., 1.9 * k)],
            Kind::Eddies => vec![(Trout, a + 10., 7., -0.4), (Trout, a + 68., 7., 0.5)],
            Kind::Shallows => vec![(Crow, a + 20., 12., 1.7 * k)],
            Kind::Beaver => vec![
                // One from each bank above the dam, one waiting at the gap, one below it.
                (Beaver, a + 14., 15., 0.85), (Beaver, a + 24., 17., -0.85), (Beaver, a + 37., 16., 0.3), (Beaver, a + 60., 14., -0.8),
                (Otter, a + 92., 5., 0.5),
            ],
            Kind::Meadow => vec![
                (Dog, a + sec.len * 0.1, 11., 1.5 * k), (Dog, a + sec.len * 0.2, 12., -1.4 * k),
                (Dog, a + sec.len * 0.45, 11., -1.5 * k), (Dog, a + sec.len * 0.58, 12., 1.4 * k),
            ],
            Kind::Finish => vec![],
        });
    }
    plan.iter()
        .enumerate()
        .map(|(i, &(kind, trigger_s, ahead, lateral))| {
            let s = trigger_s + ahead;
            let p = river.at(s, lateral * river.width(s));
            let l = river.locate(p, s);
            let y = match kind {
                Crow => river.ground(p, l) + 5.5,
                Trout => river.surface(s) - 0.3,
                Beaver | Otter => river.surface(s) - 0.05,
                Dog => river.ground(p, l),
            };
            let home = vec3(p.x, y, p.y);
            Creature {
                kind, state: CreatureState::Waiting, pos: home, yaw: river.sample(s).heading + 3.0,
                home, nest: home, trigger_s, t: 0.0, target: home, count: 0, prey: 0, dazed: 0.0, leap: 0.0, takeoff: home, rest: 0.0,
                breed: plan[..i].iter().filter(|p| p.0 == kind).count(),
            }
        })
        .collect()
}

fn go(c: &mut Creature, state: CreatureState) {
    c.state = state;
    c.t = 0.0;
}

/// Move over water or land towards `to`, following whichever surface is higher.
fn travel(river: &River, c: &mut Creature, to: Vec2, speed: f32, ride: f32, hint: f32) -> f32 {
    let delta = to - c.pos.xz();
    let dist = delta.length();
    if dist > 0.02 {
        c.yaw = wrap(c.yaw + wrap(heading_of(delta) - c.yaw) * (6.0 * DT).min(1.0));
        let step = delta / dist * (speed * DT).min(dist);
        c.pos.x += step.x;
        c.pos.z += step.y;
    }
    let l = river.locate(c.pos.xz(), hint);
    let y = (river.surface(l.s) + ride).max(river.ground(c.pos.xz(), l));
    c.pos.y += (y - c.pos.y) * 10.0 * DT;
    dist
}

/// Seconds a trout is in the air, how high it goes, and how near it comes before jumping.
const LEAP_TIME: f32 = 0.85;
const LEAP_RISE: f32 = 0.62;
const LEAP_REACH: f32 = 1.25;

const DOG_SPEED: f32 = 2.55;
const BEAVER_SPEED: f32 = 2.2;

/// Where a hunter swims to and how fast. It cuts the stick off rather than trailing after it, but
/// hangs back while blinking water out of its eyes or while its last victim gets its breath back.
fn hunt(river: &River, c: &Creature, prey: &Stick, speed: f32) -> (Vec2, f32) {
    let (at, v) = (prey.pos.xz(), prey.vel.xz());
    let gap = c.pos.xz().distance(at);
    if c.dazed > 0.0 {
        return (c.pos.xz() + river.flow(c.pos.xz(), river.locate(c.pos.xz(), prey.loc.s)), 0.8);
    }
    if prey.safe > 0.0 {
        let beside = right_of(prey.yaw) * if c.breed.is_multiple_of(2) { 2.4 } else { -2.4 };
        return (at + beside, speed.min(v.length() + 0.5));
    }
    (at + v * (gap / speed).min(1.6), speed)
}

/// The stick has wriggled free, or been dropped.
pub fn let_go(g: &mut Game, i: usize) {
    let c = &mut g.creatures[i];
    go(c, CreatureState::Leaving);
    g.sticks[c.prey].escape(&g.river);
}

/// How long a slap in the face puts a hunter off, and how many it will put up with.
const DAZE: f32 = 2.2;
const PATIENCE: u32 = 1;

/// Back where it lives, ready for the next stick, unless the player has already had their turn.
fn retire(c: &mut Creature) {
    if c.prey == 0 {
        go(c, CreatureState::Done);
    } else {
        c.home = c.nest;
        c.pos = c.nest;
        c.count = 0;
        c.prey = 0;
        go(c, CreatureState::Waiting);
    }
}

pub fn step(g: &mut Game) {
    use CreatureKind::*;
    use CreatureState::*;
    for i in 0..g.creatures.len() {
        let mut c = g.creatures[i];
        c.t += DT;
        c.dazed = (c.dazed - DT).max(0.0);
        // The player always comes first: an animal seen off by someone else will turn round for them.
        let ready = |n: usize, g: &Game| {
            let s = &g.sticks[n];
            // Crows ignore a stick that is not in the water, so running ashore is safe.
            g.afloat(n) && s.loc.s > c.trigger_s && s.loc.s < c.trigger_s + 30.0 && s.mode == Mode::Float
        };
        let spare = c.state == Waiting || (c.prey != 0 && c.state == Leaving && c.t > 1.5);
        let next = if spare && ready(0, g) {
            Some(0)
        } else if c.state == Waiting && c.kind != Otter {
            (1..g.sticks.len()).find(|&n| ready(n, g))
        } else {
            None
        };
        if let Some(n) = next {
            c.prey = n;
            c.count = 0;
            if c.kind == Crow {
                c.home = c.pos;
            }
            go(&mut c, Active);
            match c.kind {
                Crow => g.events.push((n, Event::Caw)),
                Dog => g.events.push((n, Event::Bark)),
                _ => {}
            }
            g.creatures[i] = c;
            continue;
        }
        if matches!(c.state, Waiting | Done) {
            g.creatures[i] = c;
            continue;
        }
        let prey = &mut g.sticks[c.prey];
        let river = &g.river;
        let free = matches!(prey.mode, Mode::Float | Mode::Foot);
        let gap = c.pos.xz().distance(prey.pos.xz());
        let v = prey.vel.xz();
        let l = prey.loc;
        // A paddle slap on the side it is coming from.
        let side = (c.pos.xz() - prey.pos.xz()).dot(right_of(prey.yaw));
        let splashed = (prey.taps[0] && side < 0.0) || (prey.taps[1] && side > 0.0);
        if matches!(c.kind, Dog | Beaver) && c.state == Active && prey.slap && splashed && c.dazed <= 0.0 && gap < 1.6 {
            c.dazed = DAZE;
            c.count += 1;
            prey.log.push(Event::Slapped);
            if c.count > PATIENCE {
                go(&mut c, Leaving);
            }
        }
        match (c.kind, c.state) {
            (Crow, Active) => {
                const DIVE: f32 = 1.9;
                // Aim is locked for the last half second, which is the moment to dodge.
                if c.t < DIVE - 0.55 {
                    let lead = prey.pos.xz() + v * (DIVE - c.t);
                    let y = river.surface(river.locate(lead, l.s).s) + 0.15;
                    c.target = vec3(lead.x, y, lead.y);
                }
                let k = (c.t / DIVE).min(1.0);
                let p = c.home.lerp(c.target, k * k * (3.0 - 2.0 * k));
                let delta = p.xz() - c.pos.xz();
                if delta.length() > 1e-4 {
                    c.yaw = heading_of(delta);
                }
                c.pos = p;
                if k >= 1.0 {
                    let near = c.pos.distance(prey.pos) < 0.55;
                    if near && free {
                        let along = prey.rng.range(-0.8, 0.8);
                        prey.damage(along, false);
                        prey.log.push(Event::Nip);
                    }
                    c.count += 1;
                    go(&mut c, Leaving);
                }
            }
            (Crow, Leaving) => {
                let f = Vec2::from_angle(c.yaw) * 5.0 * DT;
                c.pos += vec3(f.x, 2.6 * DT, f.y);
                if c.t > 2.6 {
                    if c.count < 2 && l.s < c.trigger_s + 45.0 {
                        c.home = c.pos;
                        go(&mut c, Active);
                        prey.log.push(Event::Caw);
                    } else if c.t > 6.0 {
                        retire(&mut c);
                    }
                }
            }
            (Trout, Active) => {
                if c.leap > 0.0 {
                    // Clean over the stick, with a nibble on the way, from `takeoff` to `target`.
                    let before = c.leap;
                    c.leap += DT / LEAP_TIME;
                    let k = c.leap.min(1.0);
                    let p = c.takeoff.xz().lerp(c.target.xz(), k);
                    let y = river.surface(river.locate(p, l.s).s) - 0.2 + (LEAP_RISE + 0.2) * 4.0 * k * (1.0 - k);
                    c.pos = vec3(p.x, y, p.y);
                    if before < 0.5 && k >= 0.5 && c.pos.xz().distance(prey.pos.xz()) < 0.55 && prey.mode == Mode::Float && !prey.airborne {
                        let along = prey.rng.range(-0.9, 0.2);
                        prey.damage(along, false);
                        prey.log.push(Event::Nip);
                    }
                    if k >= 1.0 {
                        prey.log.push(Event::Leap(c.pos));
                        c.leap = 0.0;
                        c.rest = 2.2;
                        if c.count >= 2 {
                            go(&mut c, Leaving);
                        }
                    }
                    g.creatures[i] = c;
                    continue;
                }
                let speed = if c.t < 1.2 { 1.4 } else { 2.1 };
                c.rest = (c.rest - DT).max(0.0);
                // Between jumps it hangs back a little, its back just breaking the surface.
                let to = prey.pos.xz();
                let pace = if gap < 1.6 && c.rest > 0.0 { v.length().min(speed) * 0.7 } else { speed.max(v.length().min(speed)) };
                travel(river, &mut c, to, pace, -0.13, l.s);
                // Trout are easily frightened.
                if gap < 2.0 && gap > 0.3 && splashed && prey.cadence > 0.35 {
                    go(&mut c, Leaving);
                } else if gap < LEAP_REACH && c.rest <= 0.0 && prey.mode == Mode::Float && !prey.airborne {
                    // Aimed at where the stick will be when it is half way over.
                    let over = to + v * LEAP_TIME * 0.5;
                    let from = c.pos.xz();
                    let on = over + (over - from).normalize_or(prey.forward()) * (over - from).length().max(0.5);
                    c.takeoff = c.pos;
                    c.target = vec3(on.x, c.pos.y, on.y);
                    c.yaw = heading_of(on - from);
                    c.leap = DT / LEAP_TIME;
                    c.count += 1;
                    prey.log.push(Event::Leap(c.pos));
                }
                if c.leap <= 0.0 && (c.t > 16.0 || !free) {
                    go(&mut c, Leaving);
                }
            }
            (Beaver, Active) => {
                let (to, speed) = hunt(river, &c, prey, BEAVER_SPEED);
                travel(river, &mut c, to, speed, -0.05, l.s);
                if gap < 0.7 && prey.mode == Mode::Float && !prey.airborne && prey.safe <= 0.0 && c.dazed <= 0.0 {
                    c.count = 0;
                    go(&mut c, Carrying);
                    prey.grab(i);
                    g.creatures[i] = c;
                    continue;
                }
                if c.t > 15.0 {
                    go(&mut c, Leaving);
                }
            }
            (Beaver, Carrying) => {
                let lodge = c.home.xz();
                let dist = travel(river, &mut c, lodge, 0.75, -0.05, l.s);
                if (c.t / 4.0) as u32 > c.count {
                    c.count += 1;
                    prey.damage(0.0, true);
                }
                if dist < 0.5 || c.t > 12.0 {
                    prey.damage(-0.5, true);
                    g.creatures[i] = c;
                    let_go(g, i);
                    continue;
                }
            }
            (Dog, Active) => {
                let (to, speed) = hunt(river, &c, prey, DOG_SPEED);
                travel(river, &mut c, to, speed, -0.12, l.s);
                if gap < 0.85 && free && !prey.airborne && c.t > 0.8 && prey.safe <= 0.0 && c.dazed <= 0.0 {
                    // Head for whichever bank is nearer.
                    let l = river.locate(c.pos.xz(), l.s);
                    let side = if l.d.abs() > 1.0 { l.d.signum() } else { (river.locate(c.home.xz(), l.s).d).signum() };
                    let p = river.at(l.s + 2.0, side * (river.width(l.s) + 5.0));
                    c.target = vec3(p.x, 0.0, p.y);
                    c.count = 0;
                    go(&mut c, Carrying);
                    prey.grab(i);
                    g.creatures[i] = c;
                    continue;
                }
                if c.t > 13.0 {
                    go(&mut c, Leaving);
                }
            }
            (Dog, Carrying) => {
                let bank = c.target.xz();
                let dist = travel(river, &mut c, bank, 1.6, -0.12, l.s);
                if dist < 0.4 {
                    prey.damage(0.0, false);
                    g.creatures[i] = c;
                    let_go(g, i);
                    continue;
                }
            }
            (Dog, Leaving) => {
                // Shakes itself dry, then ambles home pleased with itself.
                if c.t > 3.0 {
                    let home = c.home.xz();
                    travel(river, &mut c, home, 1.2, -0.12, l.s);
                }
                if c.t > 25.0 {
                    retire(&mut c);
                }
            }
            (Otter, Active) => {
                let f = prey.forward();
                let to = prey.pos.xz() - f * 0.55;
                let dist = travel(river, &mut c, to, 2.8, -0.04, l.s);
                if dist < 0.5 && prey.mode == Mode::Float {
                    if c.count == 0 {
                        c.count = 1;
                        c.t = 0.0;
                        prey.log.push(Event::Friend);
                    }
                    let t = Vec2::from_angle(river.sample(l.s).heading) * 1.5 * DT;
                    prey.vel.x += t.x;
                    prey.vel.z += t.y;
                }
                if c.t > 7.0 {
                    go(&mut c, Leaving);
                }
            }
            (Trout | Beaver | Otter, Leaving) => {
                let home = c.home.xz();
                let ride = if c.kind == Trout { -0.45 } else { -0.05 };
                travel(river, &mut c, home, 1.6, ride, l.s);
                if c.t > 8.0 {
                    retire(&mut c);
                }
            }
            _ => {}
        }
        g.creatures[i] = c;
    }
    // A pack spreads out instead of swimming through itself.
    for i in 1..g.creatures.len() {
        for j in 0..i {
            let (a, b) = (g.creatures[i], g.creatures[j]);
            let hunting = |c: &Creature| matches!(c.kind, Dog | Beaver) && matches!(c.state, Active | Leaving);
            let apart = a.pos.xz() - b.pos.xz();
            if hunting(&a) && hunting(&b) && apart.length_squared() < 0.8 {
                let push = apart.normalize_or(Vec2::X) * 0.7 * DT;
                g.creatures[i].pos += vec3(push.x, 0.0, push.y);
                g.creatures[j].pos -= vec3(push.x, 0.0, push.y);
            }
        }
    }
}
