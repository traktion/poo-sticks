//! One stick: buoyancy, drag, paddling, collisions, ramps, and running about on land. The player's
//! stick man and everyone else on the river are the same thing with different hands on the paddles.
use crate::river::{Loc, River, heading_of, right_of, wrap};
use crate::rng::Rng;
use glam::{Vec2, Vec3, vec3};

pub const DT: f32 = 1.0 / 120.0;
pub const HALF_LEN: f32 = 0.45;
const RADIUS: f32 = 0.07;
const GRAVITY: f32 = 9.81;
const INERTIA: f32 = 0.11;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Float,
    Foot,
    /// Held by the creature with this index.
    Held(usize),
    Robin,
    Finished,
}

/// What a stick has to say for itself.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cry {
    Whoop,
    Whee,
    Woah,
    Worry,
    Eek,
    Help,
    Ow,
    Phew,
    Hello,
    Giggle,
    Yay,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Stroke(f32),
    Splash(f32),
    Knock(f32),
    LeafLost(Vec3),
    TwigLost(Vec3),
    Stumble,
    /// Flew off the top of a stone slab, for this many points.
    Ramp(u32),
    /// Came down from it nose first, for this many more.
    Landed(u32),
    Cry(Cry),
    /// Slapped the water in a hunter's face.
    Slapped,
    /// Exchanged greetings with this stick.
    Greeted(usize),
    Launch,
    Caw,
    Nip,
    /// A trout broke the surface here, going up or coming down.
    Leap(Vec3),
    Bark,
    Grabbed,
    Escaped,
    Friend,
    RobinLift,
    Section(usize),
    Finish,
}

#[derive(Clone, Copy, Debug)]
pub struct Twig {
    /// Position along the stick, -1 tail to 1 head.
    pub along: f32,
    pub angle: f32,
    pub len: f32,
    pub leaves: u8,
    pub alive: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Arm {
    pub held: f32,
    /// 1 at the start of a stroke, falling to 0.
    pub stroke: f32,
    pub back: bool,
    pub planted: bool,
}

pub struct Stick {
    pub twigs: Vec<Twig>,
    pub mode: Mode,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub spin: f32,
    pub loc: Loc,
    /// [left, right]
    pub arms: [Arm; 2],
    /// Builds with steady alternate paddling, 0..1.
    pub cadence: f32,
    pub airborne: bool,
    pub submerged: f32,
    pub struggle: f32,
    pub time: f32,
    pub robin_from: Vec3,
    pub robin_to: Vec3,
    pub robin_t: f32,
    pub rescues: u32,
    /// Points won on the ramps.
    pub bonus: u32,
    /// One bit for each ramp already flown.
    pub flown: u64,
    /// Seconds before anything may grab this stick again.
    pub safe: f32,
    /// Seconds of waving left.
    pub wave: f32,
    /// 0 carefree, 1 terrified. Set by whatever is hunting it.
    pub fear: f32,
    /// How hard it paddles compared with the player.
    pub pep: f32,
    /// One bit for each stick already greeted.
    pub met: u64,
    /// Seconds until it may speak again.
    pub hush: f32,
    /// Seconds until it answers a greeting, if it owes one.
    pub reply: Option<f32>,
    pub log: Vec<Event>,
    /// Which paddles went in during this step, and whether that was a lone, deliberate slap.
    pub taps: [bool; 2],
    pub slap: bool,
    pub rng: Rng,
    alternated: bool,
    /// The slab last touched, how far up it, and how long ago.
    slab: (usize, f32, f32),
    flying: bool,
    prev: Input,
    last_side: usize,
    since_tap: f32,
    best_s: f32,
    since_progress: f32,
    beached: f32,
    hurt_cooldown: f32,
    run: f32,
}

impl Stick {
    pub fn new(river: &River, p: Vec2, yaw: f32, twigs: usize, seed: u64) -> Self {
        let loc = river.locate_global(p);
        let mut rng = Rng::new(seed);
        let twigs = (0..twigs)
            .map(|i| Twig {
                along: -0.8 + 1.4 * i as f32 / (twigs.max(2) - 1) as f32,
                angle: i as f32 * 2.4 + rng.range(-0.3, 0.3),
                len: rng.range(0.16, 0.3),
                leaves: 3,
                alive: true,
            })
            .collect();
        Self {
            pos: vec3(p.x, river.surface(loc.s) + 0.05, p.y),
            twigs,
            mode: Mode::Float,
            vel: Vec3::ZERO,
            yaw,
            spin: 0.0,
            best_s: loc.s,
            loc,
            arms: [Arm::default(); 2],
            cadence: 0.0,
            airborne: false,
            submerged: 0.0,
            struggle: 0.0,
            time: 0.0,
            robin_from: Vec3::ZERO,
            robin_to: Vec3::ZERO,
            robin_t: 0.0,
            rescues: 0,
            bonus: 0,
            flown: 0,
            safe: 0.0,
            wave: 0.0,
            fear: 0.0,
            pep: 1.0,
            met: 0,
            hush: 0.0,
            reply: None,
            log: vec![],
            taps: [false; 2],
            slap: false,
            alternated: false,
            slab: (0, 0.0, 9.0),
            flying: false,
            rng,
            prev: Input::default(),
            last_side: 0,
            since_tap: 9.0,
            since_progress: 0.0,
            beached: 0.0,
            hurt_cooldown: 0.0,
            run: 0.0,
        }
    }

    /// Set down afresh at a point on the river.
    pub fn place(&mut self, river: &River, s: f32, d: f32) {
        let p = river.at(s, d);
        self.loc = Loc { s, d };
        self.pos = vec3(p.x, river.surface(s) + 0.05, p.y);
        self.yaw = river.sample(s).heading;
        self.vel = Vec3::ZERO;
        self.best_s = s;
        self.since_progress = 0.0;
    }

    pub fn plan(&self) -> Vec2 {
        self.pos.xz()
    }
    pub fn forward(&self) -> Vec2 {
        Vec2::from_angle(self.yaw)
    }
    pub fn speed(&self) -> f32 {
        self.vel.xz().length()
    }
    pub fn twigs_left(&self) -> usize {
        self.twigs.iter().filter(|t| t.alive).count()
    }
    pub fn leaves_left(&self) -> u32 {
        self.twigs.iter().filter(|t| t.alive).map(|t| t.leaves as u32).sum()
    }
    /// Advance one step. `hold` is the mouth this stick is in, if any: where it is and its yaw.
    pub fn step(&mut self, river: &River, input: Input, hold: Option<(Vec3, f32)>) {
        self.time += DT;
        self.since_tap += DT;
        self.hurt_cooldown -= DT;
        self.safe -= DT;
        self.wave = (self.wave - DT).max(0.0);
        self.hush -= DT;
        self.slab.2 += DT;
        self.cadence = (self.cadence - DT * 0.55).max(0.0);
        self.loc = river.locate(self.plan(), self.loc.s);

        self.taps = [input.left && !self.prev.left, input.right && !self.prev.right];
        self.slap = false;
        self.alternated = false;
        for side in 0..2 {
            if self.taps[side] {
                self.slap = self.since_tap > 0.34;
                if side != self.last_side && self.since_tap < 0.6 {
                    self.alternated = true;
                    self.cadence = (self.cadence + 0.2).min(1.0);
                }
                self.last_side = side;
                self.since_tap = 0.0;
            }
        }
        match (self.mode, hold) {
            (Mode::Float, _) => self.float(river, input),
            (Mode::Foot, _) => self.foot(river, input),
            (Mode::Held(_), Some((mouth, yaw))) => self.held(mouth, yaw),
            (Mode::Robin, _) => self.robin(river),
            _ => {}
        }
        self.prev = input;
        self.track_progress();
    }

    fn float(&mut self, river: &River, input: Input) {
        let taps = self.taps;
        let f = self.forward();
        let right = right_of(self.yaw);
        let mut v = self.vel.xz();
        let mut acc = Vec2::ZERO;
        let mut torque = 0.0;
        let surface = self.surface_here(river);

        if !self.airborne {
            // Drag along the length of the stick. A stick slips easily lengthways and poorly
            // sideways, and shear between fast and slow water turns it, as in a real stream.
            let weed = river.weed_drag(self.plan());
            for i in -2..=2 {
                let a = i as f32 * HALF_LEN / 2.0;
                let p = self.plan() + f * a;
                let l = river.locate(p, self.loc.s);
                let rel = river.flow(p, l) * (1.0 - 0.35 * weed.min(1.8)) - (v + right * self.spin * a);
                let (along, across) = (rel.dot(f), rel.dot(right));
                let fa = along * (0.8 + 0.5 * along.abs() + weed);
                let fc = across * (2.0 + 1.6 * across.abs() + weed);
                acc += (f * fa + right * fc) / 5.0;
                torque += a * fc / 5.0;
            }
            torque -= self.spin * 0.13;

            for side in 0..2 {
                let sign = if side == 0 { -1.0 } else { 1.0 };
                let down = if side == 0 { input.left } else { input.right };
                let arm = &mut self.arms[side];
                if taps[side] {
                    arm.stroke = 1.0;
                    arm.back = input.down;
                    self.log.push(Event::Stroke(sign));
                }
                arm.held = if down { arm.held + DT } else { 0.0 };
                arm.planted = arm.held > 0.28;
                if arm.stroke > 0.0 && !arm.planted {
                    arm.stroke = (arm.stroke - DT / 0.24).max(0.0);
                    let dir = if arm.back { -0.8 } else { 1.0 };
                    let push = dir * 2.0 * self.pep * (1.0 + 1.1 * self.cadence);
                    acc += f * push;
                    torque -= sign * push * 0.115;
                } else if arm.planted {
                    // Digging in: slows the stick and swings the nose towards that side.
                    arm.stroke = 0.0;
                    acc -= v * 1.1;
                    torque += sign * 0.42;
                }
            }
        } else {
            for a in &mut self.arms {
                a.stroke = (a.stroke - DT / 0.24).max(0.0);
                a.planted = false;
            }
        }

        // Stone slabs act as ramps.
        let mut support = f32::MIN;
        for (i, r) in river.ramps.iter().enumerate().filter(|(_, r)| (r.s - self.loc.s).abs() < 6.0) {
            let Some(top) = r.top(self.plan()) else { continue };
            if top - self.pos.y > 0.25 {
                // Met the side of the slab, not its toe.
                let side = Vec2::from_angle(r.heading).perp();
                let away = (self.plan() - r.pos).dot(side).signum();
                v += side * away * 14.0 * DT;
            } else if top > surface {
                support = top;
                if self.pos.y < top + 0.1 {
                    self.slab = (i, (self.plan() - r.pos).dot(Vec2::from_angle(r.heading)) / r.len, 0.0);
                }
                if self.pos.y < top + 0.05 {
                    acc -= Vec2::from_angle(r.heading) * GRAVITY * 0.55 * r.rise / r.len;
                }
            }
        }

        v += acc * DT;
        self.spin += torque / INERTIA * DT;
        self.spin = self.spin.clamp(-5.0, 5.0);
        self.yaw = wrap(self.yaw + self.spin * DT);
        self.vel.x = v.x;
        self.vel.z = v.y;
        self.collide(river);
        self.pos.x += self.vel.x * DT;
        self.pos.z += self.vel.z * DT;
        self.loc = river.locate(self.plan(), self.loc.s);

        // Vertical: gravity, a buoyant spring to the moving surface, ramps and the river bed.
        let new_surface = self.surface_here(river);
        let surface_vel = (new_surface - surface) / DT;
        let was_air = self.airborne;
        self.vel.y -= GRAVITY * DT;
        let sink = new_surface - self.pos.y;
        if sink > -0.03 {
            let k = (sink + 0.03).min(0.3);
            let rel = self.vel.y - surface_vel.clamp(-4.0, 2.0);
            if was_air && rel < -0.9 {
                self.log.push(Event::Splash((-rel / 5.0).min(1.0)));
                self.submerged = (-rel / 5.0).min(1.0);
            }
            self.vel.y += (k * 330.0 - rel * 13.0) * DT;
        }
        self.pos.y += self.vel.y * DT;
        if support > f32::MIN && self.pos.y < support + 0.03 {
            let climb = (support + 0.03 - self.pos.y) / DT;
            self.vel.y = climb.clamp(0.0, 0.45 * self.speed());
            self.pos.y = support + 0.03;
        }
        self.airborne = self.pos.y > new_surface.max(support) + 0.14;
        if self.airborne && !was_air {
            self.log.push(Event::Launch);
            let (i, up, ago) = self.slab;
            // Off the top end, not the side, and each slab pays out once.
            if ago < 0.25 && up > 0.72 && self.flown & (1 << i) == 0 {
                self.flown |= 1 << i;
                self.flying = true;
                let pace = ((self.speed() - 1.0) / 3.0).clamp(0.0, 1.0);
                self.prize(false, 200 + 10 * (pace * 20.0) as u32);
            }
        }
        if was_air && !self.airborne && self.flying {
            self.flying = false;
            let off = wrap(self.yaw - river.sample(self.loc.s).heading).abs();
            if off < 0.45 {
                self.prize(true, 100);
            }
        }
        self.submerged = (self.submerged - DT * 1.4).max(0.0);

        let ground = river.ground(self.plan(), self.loc) + 0.04;
        if self.pos.y < ground {
            self.pos.y = ground;
            self.vel.y = self.vel.y.max(0.0);
            let k = 1.0 - 2.6 * DT;
            self.vel.x *= k;
            self.vel.z *= k;
        }
        let depth = self.surface_here(river) - ground;
        self.beached = if depth < 0.09 && !self.airborne { self.beached + DT } else { 0.0 };
        if self.beached > 0.5 {
            self.stand_up();
        }
    }

    pub fn stand_up(&mut self) {
        self.mode = Mode::Foot;
        self.beached = 0.0;
        self.spin = 0.0;
        self.run = 0.0;
        self.airborne = false;
        self.arms = [Arm::default(); 2];
        self.log.push(Event::Stumble);
    }

    fn foot(&mut self, river: &River, input: Input) {
        let turn = input.right as i32 as f32 - input.left as i32 as f32;
        self.yaw = wrap(self.yaw + turn * 2.7 * DT);
        // Up runs. Alternate tapping also scrambles along, so two keys are enough to play.
        if self.alternated {
            self.run = (self.run + 0.7).min(2.4);
        }
        let want: f32 = if input.up { 2.4 } else if input.down { -0.8 } else { 0.0 };
        let rate = if want.abs() > self.run.abs() { 5.0 } else { 1.8 };
        self.run += (want - self.run) * rate * DT;

        let p = self.plan();
        let ground = river.ground(p, self.loc) + 0.04;
        let ahead = p + self.forward() * 0.3;
        let slope = (river.ground(ahead, river.locate(ahead, self.loc.s)) + 0.04 - ground) / 0.3;
        let v = self.forward() * self.run * (1.0 - slope.clamp(0.0, 0.85));
        let grounded = self.pos.y <= ground + 0.02;
        if grounded {
            self.vel.x = v.x;
            self.vel.z = v.y;
            if input.jump && !self.prev.jump {
                self.vel.y = 2.9;
                self.vel.x += self.forward().x * 0.9;
                self.vel.z += self.forward().y * 0.9;
                self.log.push(Event::Launch);
            }
        }
        self.collide(river);
        self.vel.y -= GRAVITY * DT;
        self.pos += self.vel * DT;
        self.loc = river.locate(self.plan(), self.loc.s);
        let ground = river.ground(self.plan(), self.loc) + 0.04;
        if self.pos.y < ground {
            self.pos.y = ground;
            self.vel.y = 0.0;
        }
        let surface = self.surface_here(river);
        if surface - ground > 0.24 && self.pos.y < surface {
            self.mode = Mode::Float;
            self.airborne = false;
            self.submerged = 0.5;
            self.log.push(Event::Splash(0.6));
        }
    }

    fn held(&mut self, mouth: Vec3, yaw: f32) {
        self.struggle = (self.struggle - 0.16 * DT).max(0.0);
        if self.alternated {
            self.struggle += 0.11;
        }
        self.vel = (mouth - self.pos) / DT.max(0.05);
        self.pos = mouth;
        self.yaw = wrap(yaw + std::f32::consts::FRAC_PI_2);
        self.spin = 0.0;
    }

    pub fn grab(&mut self, by: usize) {
        self.mode = Mode::Held(by);
        self.struggle = 0.0;
        self.airborne = false;
        self.flying = false;
        self.arms = [Arm::default(); 2];
        self.log.push(Event::Grabbed);
    }

    /// Wriggled, dropped or thrown clear.
    pub fn escape(&mut self, river: &River) {
        self.loc = river.locate(self.pos.xz(), self.loc.s);
        let on_land = river.depth(self.loc) < 0.12 || self.loc.d.abs() > river.width(self.loc.s);
        let t = Vec2::from_angle(river.sample(self.loc.s).heading);
        self.vel = vec3(t.x * 1.8, 0.6, t.y * 1.8);
        self.struggle = 0.0;
        self.safe = 5.0;
        self.log.push(Event::Escaped);
        if on_land {
            self.stand_up();
        } else {
            self.yaw = heading_of(t);
            self.mode = Mode::Float;
        }
    }

    /// Has made no headway for so long that somebody ought to help.
    pub fn stuck(&self) -> bool {
        self.since_progress > if self.mode == Mode::Foot { 26.0 } else { 15.0 }
    }

    pub fn call_robin(&mut self, river: &River) {
        self.since_progress = 0.0;
        // Set down in the clearest water a little way downstream.
        let s = (self.best_s.max(self.loc.s) + 5.0).min(river.finish_s - 1.0);
        let mut best = (f32::MIN, s, 0.0);
        for i in 0..8 {
            for j in -4..=4 {
                let (s, d) = (s + i as f32, j as f32 * 0.7);
                let p = river.at(s, d);
                let gap = river
                    .solids_near(s, 5.0)
                    .iter()
                    .map(|o| o.pos.distance(p) - o.r)
                    .fold(3.0, f32::min);
                let whirl = river.whirls.iter().any(|w| w.pos.distance(p) < w.r + 0.3);
                let depth = river.depth(Loc { s, d });
                let score = gap + depth.min(0.5) * 4.0 - if whirl { 5.0 } else { 0.0 } - d.abs() * 0.1;
                if score > best.0 {
                    best = (score, s, d);
                }
            }
        }
        let p = river.at(best.1, best.2);
        self.robin_from = self.pos;
        self.robin_to = vec3(p.x, river.surface(best.1) + 0.1, p.y);
        self.robin_t = 0.0;
        self.rescues += 1;
        self.mode = Mode::Robin;
        self.airborne = false;
        self.arms = [Arm::default(); 2];
        self.log.push(Event::RobinLift);
    }

    /// The robin arrives for the first quarter of `robin_t`, then carries the stick.
    fn robin(&mut self, river: &River) {
        self.robin_t += DT / 5.0;
        let t = ((self.robin_t - 0.25) / 0.75).clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        let mut p = self.robin_from.lerp(self.robin_to, e);
        p.y += (e * std::f32::consts::PI).sin() * 1.6;
        self.pos = p;
        self.vel = Vec3::ZERO;
        self.loc = river.locate(self.plan(), self.loc.s);
        let target = river.sample(self.loc.s).heading;
        self.yaw = wrap(self.yaw + wrap(target - self.yaw) * 1.5 * DT);
        self.spin = 0.0;
        if self.robin_t >= 1.0 {
            self.mode = Mode::Float;
            self.best_s = self.loc.s;
        }
    }

    fn collide(&mut self, river: &River) {
        let mut v = self.vel.xz();
        let f = self.forward();
        let right = right_of(self.yaw);
        let half = if self.mode == Mode::Foot { 0.0 } else { HALF_LEN };
        let surface = self.surface_here(river);
        let mut hit: Option<(f32, f32)> = None;
        for o in river.solids_near(self.loc.s, 2.5) {
            if self.pos.y > surface + o.top {
                continue;
            }
            let p = self.pos.xz();
            let a = (o.pos - p).dot(f).clamp(-half, half);
            let r = p + f * a - o.pos;
            let dist = r.length();
            let reach = o.r + RADIUS;
            if dist >= reach {
                continue;
            }
            let n = if dist > 1e-3 { r / dist } else { -f };
            let arm = a * n.dot(right);
            let vn = (v + right * self.spin * a).dot(n);
            if vn < 0.0 {
                let j = -1.25 * vn / (1.0 + arm * arm / INERTIA);
                v += n * j;
                self.spin += arm * j / INERTIA;
                if hit.is_none_or(|h| -vn > h.0) {
                    hit = Some((-vn, a / HALF_LEN));
                }
            }
            self.pos.x += n.x * (reach - dist);
            self.pos.z += n.y * (reach - dist);
        }
        self.vel.x = v.x;
        self.vel.z = v.y;
        if let Some((force, along)) = hit
            && force > 0.5
            && self.hurt_cooldown <= 0.0
        {
            self.hurt_cooldown = 0.5;
            self.log.push(Event::Knock((force / 3.0).min(1.0)));
            if self.mode == Mode::Float && force > 1.5 {
                self.damage(along, false);
                if force > 3.4 {
                    self.damage(along, false);
                }
            }
        }
    }

    fn prize(&mut self, landing: bool, points: u32) {
        self.bonus += points;
        self.log.push(if landing { Event::Landed(points) } else { Event::Ramp(points) });
    }

    /// Lose a leaf, or a whole twig, near `along`.
    pub fn damage(&mut self, along: f32, whole_twig: bool) {
        let pos = self.pos;
        let near = self
            .twigs
            .iter_mut()
            .filter(|t| t.alive)
            .min_by(|a, b| (a.along - along).abs().total_cmp(&(b.along - along).abs()));
        let Some(t) = near else { return };
        if whole_twig || t.leaves == 0 {
            t.alive = false;
            self.log.push(Event::TwigLost(pos));
        } else {
            t.leaves -= 1;
            self.log.push(Event::LeafLost(pos));
        }
    }

    fn track_progress(&mut self) {
        if self.loc.s > self.best_s + 1.5 || matches!(self.mode, Mode::Held(_) | Mode::Robin) {
            self.best_s = if matches!(self.mode, Mode::Held(_)) { self.loc.s } else { self.best_s.max(self.loc.s) };
            self.since_progress = 0.0;
        } else {
            self.since_progress += DT;
        }
    }

    pub fn surface_here(&self, river: &River) -> f32 {
        let q = river.sample(self.loc.s);
        let chop = 0.015 + 0.05 * q.foam;
        let p = self.pos;
        river.surface(self.loc.s)
            + chop * ((p.x * 1.9 + self.time * 3.1).sin() + (p.z * 2.3 - self.time * 2.6).sin()) * 0.5
    }

    /// Heading from the stick back to the middle of the river, for the "run that way" prompt.
    pub fn heading_to_water(&self, river: &River) -> f32 {
        heading_of(river.at(self.loc.s + 2.5, 0.0) - self.plan())
    }
}

use glam::Vec3Swizzles;
