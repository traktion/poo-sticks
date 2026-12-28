//! A competent but unremarkable player, used to test the course, to demo it, and to paddle
//! for the other sticks on the river.
use crate::river::{Kind, Loc, River, SECTIONS, heading_of, wrap};
use crate::stick::{Input, Mode, Stick};

pub struct Bot {
    /// Seconds between strokes.
    beat: f32,
    /// Paddles only to steer.
    lazy: bool,
    think: f32,
    clock: f32,
    side: bool,
    aim: f32,
}

impl Default for Bot {
    fn default() -> Self {
        Self::new(0.28, false)
    }
}

impl Bot {
    pub fn new(beat: f32, lazy: bool) -> Self {
        Self { beat, lazy, think: 0.0, clock: 0.0, side: false, aim: 0.0 }
    }

    pub fn drive(&mut self, river: &River, g: &Stick, dt: f32) -> Input {
        self.clock += dt;
        let mut input = Input::default();
        let beat = self.clock % self.beat < self.beat * 0.43;
        if self.clock >= self.beat {
            self.clock %= self.beat;
            self.side = !self.side;
        }
        match g.mode {
            Mode::Held(_) => {
                input.left = beat && self.side;
                input.right = beat && !self.side;
            }
            Mode::Foot => {
                let err = wrap(g.heading_to_water(river) - g.yaw);
                input.left = err < -0.15;
                input.right = err > 0.15;
                input.up = err.abs() < 1.2;
                input.jump = g.speed() > 1.8 && beat;
            }
            Mode::Float => {
                self.think -= dt;
                if self.think <= 0.0 {
                    self.think = 0.08;
                    self.aim = self.choose(river, g);
                }
                let ahead = 2.6 + g.speed() * 0.6;
                let target = river.at(g.loc.s + ahead, self.aim);
                let err = wrap(heading_of(target - g.plan()) - g.yaw - g.spin * 0.25);
                if err.abs() > 0.22 {
                    // Tapping one side turns the nose to the other.
                    input.left = beat && err > 0.0;
                    input.right = beat && err < 0.0;
                } else if !self.lazy && (g.speed() < 1.1 || g.pep > 1.0) || (self.aim - g.loc.d).abs() > 1.0 {
                    input.left = beat && self.side;
                    input.right = beat && !self.side;
                }
            }
            _ => {}
        }
        input
    }

    /// Pick the lateral line with the most room over the next few metres.
    fn choose(&self, river: &River, g: &Stick) -> f32 {
        let s0 = g.loc.s;
        let mut best = (f32::MAX, 0.0);
        for j in -12..=12 {
            let d = j as f32 * 0.35;
            let mut cost = (d - g.loc.d).abs() * 0.35 + d.abs() * 0.06 + (d - self.aim).abs() * 0.15;
            for k in 1..=9 {
                let s = s0 + k as f32;
                let near = 1.4 - k as f32 * 0.1;
                let p = river.at(s, d);
                if d.abs() > river.width(s) - 0.8 {
                    cost += 2.0 * near;
                }
                for o in river.solids_near(s, 1.0) {
                    cost += (1.15 - (o.pos.distance(p) - o.r)).max(0.0) * 3.0 * near;
                }
                for w in &river.whirls {
                    cost += (1.0 - p.distance(w.pos) / w.r).max(0.0) * 3.0 * near;
                }
                if SECTIONS[river.sample(s).section].kind == Kind::Shallows {
                    cost += (0.4 - river.depth(Loc { s, d })).max(0.0) * 5.0 * near;
                }
            }
            if cost < best.0 {
                best = (cost, d);
            }
        }
        best.1
    }
}
