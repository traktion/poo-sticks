//! The camera as a second, clumsier swimmer. In calm water it keeps station behind the stick man; in
//! rapids it is thrown about, loses him to the edge of the frame, and gets dragged under.
use crate::world::v3;
use bevy::prelude::*;
use sticks_sim::{Event, Game, Mode, river::{heading_of, wrap}, rng::Rng};

pub struct Chase {
    pos: Vec3,
    vel: Vec3,
    look: Vec3,
    /// His position and speed with the paddle strokes, bobbing and bumps ironed out.
    calm_at: Vec3,
    calm_v: Vec3,
    dir: f32,
    /// How rough the ride is, 0 to 1.
    pub rough: f32,
    dunk: f32,
    dunk_v: f32,
    /// Seconds still to spend under water, and until the next wave takes the camera down.
    gulp: f32,
    next_gulp: f32,
    next_slop: f32,
    shake: f32,
    roll: f32,
    roll_v: f32,
    kick: f32,
    under: f32,
    rng: Rng,
    ready: bool,
}

impl Default for Chase {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO, vel: Vec3::ZERO, look: Vec3::ZERO, calm_at: Vec3::ZERO, calm_v: Vec3::ZERO, dir: 0.0, rough: 0.0, dunk: 0.0, dunk_v: 0.0, gulp: 0.0, next_gulp: 2.0, next_slop: 1.0,
            shake: 0.0, roll: 0.0, roll_v: 0.0, kick: 0.0, under: 0.0, rng: Rng::new(77), ready: false,
        }
    }
}

/// What the lens should show this frame.
pub struct View {
    pub at: Transform,
    pub under: f32,
    /// Water thrown over the glass just now, 0 to 1.
    pub hit: f32,
    pub fov: f32,
}

pub const FOV: f32 = 1.05;
/// The stick man may stray this far from the middle of the view, in radians across and up.
const STRAY: Vec2 = Vec2::new(0.60, 0.38);

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth wandering in -1..1.
fn wander(t: f32, seed: f32) -> f32 {
    ((t * 1.7 + seed).sin() + (t * 2.9 + seed * 2.3).sin() * 0.7 + (t * 4.7 + seed * 3.1).sin() * 0.4) / 2.1
}

impl Chase {
    /// 0 in still water, 1 in full rapids.
    fn wild(&self) -> f32 {
        let t = ((self.rough - 0.09) / 0.27).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn follow(&mut self, g: &Game, events: &[(usize, Event)], t: f32, dt: f32) -> View {
        let r = &g.river;
        // The heading of the river over a few metres, so that no single kink in it shows.
        let river_dir = heading_of(r.at(g.loc.s + 5.0, 0.0) - r.at(g.loc.s, 0.0));
        let want = match g.mode {
            Mode::Foot => g.yaw,
            Mode::Held(_) => heading_of(Vec2::new(g.vel.x, g.vel.z) + Vec2::from_angle(river_dir) * 0.1),
            // Downstream. Rough water makes it lean towards wherever he is pointed as well.
            _ => river_dir + wrap(g.yaw - river_dir).clamp(-1.2, 1.2) * 0.3 * self.wild(),
        };
        if !self.ready || self.pos.distance(g.pos) > 14.0 {
            self.dir = want;
            self.pos = g.pos + Vec3::Y * 1.6 - v3(Vec2::from_angle(want) * 2.8, 0.0);
            self.vel = g.vel;
            self.look = g.pos;
            (self.calm_at, self.calm_v) = (g.pos, g.vel);
            self.ready = true;
        }
        let speed = g.speed();
        let afloat = matches!(g.mode, Mode::Float);
        // Only the water makes the ride rough: how white it is and how fast it runs, never how hard he paddles.
        let (here, behind) = (r.sample(g.loc.s), r.sample(g.loc.s - 2.5));
        let (foam, race) = (here.foam.max(behind.foam), here.speed.max(behind.speed));
        let churn = if afloat { (foam * 0.9 + (race - 1.6).max(0.0) * 0.26).clamp(0.0, 1.0) } else { 0.0 };
        // Trouble comes on quickly and takes a while to settle.
        self.rough += (churn - self.rough) * (1.0 - (-dt * if churn > self.rough { 3.5 } else { 0.9 }).exp());
        // `rough` drives the thrashing. `wild` says how far to let go of the steady calm-water camera:
        // not at all in the pools, part way in quick water, and completely in rapids.
        let wild = self.wild();
        let rough = self.rough * lerp(0.0, 1.0, wild);
        self.calm_v += (g.vel.with_y(0.0) - self.calm_v) * (1.0 - (-0.9 * dt).exp());
        self.calm_at += self.calm_v * dt;
        let level = Vec3::new(g.pos.x, if afloat { r.surface(g.loc.s) } else { g.pos.y }, g.pos.z);
        self.calm_at += (level - self.calm_at) * (1.0 - (-1.3 * dt).exp());
        let him = self.calm_at.lerp(g.pos, wild);
        let his_v = self.calm_v.lerp(g.vel.with_y(0.0), wild);
        let speed = lerp(self.calm_v.length(), speed, wild);

        // ---- where it is trying to be
        self.dir = wrap(self.dir + wrap(want - self.dir) * (1.0 - (-lerp(1.1, lerp(2.2, 1.3, rough), wild) * dt).exp()));
        let f = Vec2::from_angle(self.dir);
        let back = 2.25 + 0.2 * speed + 0.55 * rough * wander(t * 0.6, 4.0);
        let height = lerp(1.25 + 0.06 * speed, 0.78, rough) + if g.mode == Mode::Foot { 0.35 } else { 0.0 };
        let aside = 1.5 * rough * wander(t * 0.8, 1.0);
        let swell = rough * 0.24 * wander(t * 1.5, 7.0);
        let mut eye = him + v3(-f * back + f.perp() * aside, height + swell);
        // Ride up over rocks and banks rather than passing through them.
        let floor = |at: Vec3, clear: f32| {
            let plan = at.xz();
            let l = r.locate(plan, g.loc.s);
            let mut y = r.ground(plan, l) + clear;
            for o in r.solids_near(l.s, 3.0) {
                let d = o.pos.distance(plan) - o.r;
                if d < 0.6 && o.top < 2.0 {
                    y = y.max(r.surface(l.s) + o.top + 0.45 - d.max(0.0) * 1.2);
                }
            }
            (y, l)
        };
        eye.y = eye.y.max(floor(eye, 0.35).0);

        // ---- a spring that goes slack and bouncy in white water
        let (k, zeta) = (lerp(16.0, lerp(60.0, 24.0, rough), wild), lerp(1.0, 0.45, rough));
        // Matching his speed in calm water stops it trailing; in rapids the water has other ideas.
        let ride = his_v * lerp(1.0, 0.72, rough);
        self.vel += ((eye - self.pos) * k + (ride - self.vel) * 2.0 * zeta * k.sqrt()) * dt;
        self.pos += self.vel * dt;
        // Go round anything too tall to ride over.
        for o in r.solids_near(g.loc.s, 6.0).iter().filter(|o| o.top >= 2.0) {
            let off = self.pos.xz() - o.pos;
            let past = o.r + 0.35 - off.length();
            if past > 0.0 {
                self.pos += v3(off.normalize_or(Vec2::from_angle(self.dir).perp()) * past, 0.0);
            }
        }
        // The cliff below the Hermitage comes right down to the water, so stay off that bank.
        let (ledge, l) = (r.ledge(), r.locate(self.pos.xz(), g.loc.s));
        let past = l.d * ledge.side - r.width(l.s) + 0.2;
        if (l.s - ledge.s).abs() < 9.5 && past > 0.0 {
            let bank = v3(Vec2::from_angle(r.sample(l.s).heading).perp() * ledge.side, 0.0);
            self.pos -= bank * past;
            self.vel -= bank * self.vel.dot(bank).max(0.0);
        }
        let ahead = him + v3(f * lerp(1.6, 0.9, rough) + f.perp() * 1.9 * rough * wander(t * 1.15, 9.0), 0.25 + 0.55 * rough * wander(t * 1.4, 3.0));
        self.look = self.look + (ahead - self.look) * (1.0 - (-lerp(5.0, lerp(9.0, 3.4, rough), wild) * dt).exp()) + his_v * dt * lerp(1.0, lerp(0.0, 0.35, rough), wild);

        // ---- being hit by things
        let mut hit = 0.0f32;
        for (who, e) in events {
            let near = (1.0 - g.sticks[*who].pos.distance(self.pos) / 7.0).clamp(0.0, 1.0);
            match *e {
                Event::Splash(p) if *who == 0 && p > lerp(0.7, 0.25, wild) => {
                    self.gulp = self.gulp.max(0.25 + 0.5 * p);
                    hit = hit.max(0.5 + 0.5 * p);
                }
                Event::Splash(p) => hit = hit.max(p * near),
                Event::Knock(p) if *who == 0 => {
                    self.shake = self.shake.max(p * lerp(0.13, 1.0, wild));
                    hit = hit.max(p * 0.6);
                }
                Event::Grabbed if *who == 0 => {
                    self.shake = 0.8;
                    hit = hit.max(0.7);
                }
                Event::Slapped if *who == 0 => hit = hit.max(0.55),
                Event::Stroke(_) if *who == 0 && rough > 0.3 => hit = hit.max(0.18 * rough),
                Event::Ramp(_) if *who == 0 => self.kick = 1.0,
                _ => {}
            }
        }
        if rough > 0.35 && afloat {
            self.next_gulp -= dt * rough;
            self.next_slop -= dt * rough;
            if self.next_gulp < 0.0 {
                self.next_gulp = self.rng.range(1.9, 4.4);
                self.gulp = self.rng.range(0.3, 0.75);
                self.roll_v += self.rng.range(-1.6, 1.6);
            }
            if self.next_slop < 0.0 {
                self.next_slop = self.rng.range(0.7, 2.2);
                hit = hit.max(self.rng.range(0.35, 0.85));
            }
        }
        self.gulp -= dt;
        let (low, l) = floor(self.pos, 0.12);
        let water = r.surface(l.s);
        let inside = l.d.abs() < r.width(l.s);
        let sink = if self.gulp > 0.0 && inside { water - 0.22 - self.pos.y } else { 0.0 };
        self.dunk_v += ((sink - self.dunk) * 70.0 - self.dunk_v * 9.0) * dt;
        self.dunk += self.dunk_v * dt;
        self.shake *= (-5.0 * dt).exp();
        self.kick *= (-1.3 * dt).exp();
        let jolt = Vec3::new((t * 61.0).sin(), (t * 53.0).cos(), (t * 47.0).sin()) * (0.09 * self.shake + 0.012 * rough);
        let mut at = self.pos + jolt + Vec3::Y * (self.dunk + (t * 2.1).sin() * lerp(0.006, 0.02, wild));
        at.y = at.y.max(low);

        // ---- where it is looking
        let lean = -g.spin.clamp(-1.0, 1.0) * 0.035 * wild + 0.17 * rough * wander(t * 0.9, 2.0);
        self.roll_v += ((lean - self.roll) * 22.0 - self.roll_v * 4.0) * dt;
        self.roll += self.roll_v * dt;
        let mut tr = Transform::from_translation(at).looking_at(self.look + Vec3::Y * self.dunk * 0.2, Vec3::Y);
        // However bad it gets, never lose him altogether.
        let to = tr.rotation.inverse() * (g.pos - at);
        let off = Vec2::new(to.x.atan2(-to.z), to.y.atan2(to.xz().length()));
        let excess = off - off.clamp(-STRAY, STRAY);
        tr.rotate_y(-excess.x);
        tr.rotate_local_x(excess.y);
        tr.rotate_local_z(self.roll);

        let was = self.under;
        self.under = if inside { ((water - at.y) / 0.12 + 0.5).clamp(0.0, 1.0) } else { 0.0 };
        if was > 0.5 && self.under < 0.5 {
            // Water streams off the glass as it comes up for air.
            hit = 1.0;
        }
        View { at: tr, under: self.under, hit, fov: FOV + 0.11 * rough + 0.16 * self.kick }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sticks_sim::{SECTIONS, bot::Bot, game::DT};

    /// Rides the whole river behind the computer player.
    #[test]
    fn the_camera_struggles_but_keeps_him_in_shot() {
        #[derive(Default)]
        struct Tally { frames: f32, lost: f32, under: f32, dunks: f32, hits: f32, aside: f32, stray: f32, turn: f32, jerk: f32, roll: f32 }
        let (mut g, mut bot, mut c) = (Game::new(), Bot::default(), Chase::default());
        let mut tiers: [Tally; 3] = Default::default();
        let (mut last, mut look, mut turn, mut was) = (Vec2::ZERO, Quat::IDENTITY, Vec3::ZERO, false);
        let half = Vec2::new(((FOV / 2.0).tan() * 16.0 / 9.0).atan(), FOV / 2.0);
        const FPS: f32 = 30.0;
        while g.mode != Mode::Finished && g.time < 2000.0 {
            let mut events = vec![];
            for _ in 0..4 {
                let i = bot.drive(&g.river, &g, DT);
                g.step(i);
                events.append(&mut g.events);
            }
            let v = c.follow(&g, &events, g.time, DT * 4.0);
            assert!(v.at.translation.is_finite() && v.at.rotation.is_finite());
            let (ledge, l) = (g.river.ledge(), g.river.locate(v.at.translation.xz(), g.loc.s));
            assert!((l.s - ledge.s).abs() > 9.0 || l.d * ledge.side < g.river.width(l.s) + 0.1, "the camera is inside the cliff");
            let to = v.at.rotation.inverse() * (g.pos - v.at.translation);
            let off = Vec2::new(to.x.atan2(-to.z), to.y.atan2(-to.z));
            let step = v.at.rotation * look.inverse();
            let now = (if step.w < 0.0 { -step } else { step }).to_scaled_axis() * FPS;
            let pace = SECTIONS[g.river.sample(g.loc.s).section].pace;
            let k = &mut tiers[if pace < 0.38 { 0 } else if pace < 0.7 { 1 } else { 2 }];
            if g.mode == Mode::Float {
                k.frames += 1.0;
                k.lost += (off.x.abs() > half.x || off.y.abs() > half.y) as u8 as f32;
                k.under += (v.under > 0.5) as u8 as f32;
                k.dunks += (v.under > 0.5 && !was) as u8 as f32;
                k.hits += (v.hit > 0.3) as u8 as f32;
                k.aside += off.x.abs();
                k.stray += off.distance(last) * FPS;
                k.turn += now.length();
                k.jerk += (now - turn).length() * FPS;
                k.roll += v.at.right().y.abs();
            }
            (last, look, turn, was) = (off, v.at.rotation, now, v.under > 0.5);
        }
        for (name, k) in ["calm", "brisk", "wild"].iter().zip(&tiers) {
            let n = k.frames;
            println!(
                "{name}: {:.0} s, lost {:.1}%, under {:.1}%, {:.1} dunks and {:.1} splashes a minute, {:.3} rad aside, stray {:.3}, turn {:.3} rad/s, jerk {:.2}, roll {:.4}",
                n / FPS, 100.0 * k.lost / n, 100.0 * k.under / n, k.dunks / n * 1800.0, k.hits / n * 1800.0, k.aside / n, k.stray / n, k.turn / n, k.jerk / n, k.roll / n
            );
        }
        let mean = |f: fn(&Tally) -> f32| [0, 1, 2].map(|i| f(&tiers[i]) / tiers[i].frames);
        assert!(mean(|k| k.lost).into_iter().all(|x| x < 0.05), "he must stay in shot");
        let dunks = mean(|k| k.dunks * 1800.0);
        assert!(dunks[2] > 6.0 && dunks[0] < 1.0, "only rapids should swamp the camera");
        assert!(mean(|k| k.under)[2] < 0.25, "but not blind the player");
        for m in [mean(|k| k.aside), mean(|k| k.stray), mean(|k| k.turn), mean(|k| k.roll)] {
            assert!(m[0] < m[1] && m[1] < m[2], "each tier should be livelier than the last: {m:?}");
        }
    }

    /// How much the lens moves over calm stretches: turning, jerkiness, surging, tilt and change of zoom.
    fn unrest(beat: Option<f32>) -> [f32; 5] {
        let (mut sum, mut n) = ([0.0f32; 5], 0.0);
        let river = sticks_sim::River::new();
        for name in ["The Storm Pool", "Hermitage Pool", "The Salmon Pool", "The Long Pool", "The Still Reach"] {
            let i = SECTIONS.iter().position(|s| s.name == name).unwrap();
            let (a, b) = (river.section_starts[i] + 12.0, river.section_starts[i + 1] - 8.0);
            let (mut g, mut c) = (Game::new(), Chase::default());
            g.sticks[0].place(&river, a, 0.0);
            let (mut look, mut turn, mut at, mut vel, mut fov, mut side, mut clock) = (Quat::IDENTITY, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, FOV, false, 0.0);
            let mut frame = 0;
            while g.time < 25.0 && g.loc.s < b {
                let mut events = vec![];
                for _ in 0..4 {
                    let mut input = sticks_sim::Input::default();
                    if let Some(beat) = beat {
                        // Someone hammering the paddles and steering only when they must.
                        clock += DT;
                        if clock > beat {
                            clock = 0.0;
                            side = !side;
                        }
                        let ahead = g.river.at(g.loc.s + 4.0, 0.0) - g.plan();
                        let err = wrap(heading_of(ahead) - g.yaw - g.spin * 0.25);
                        let down = clock < beat * 0.5;
                        input.left = down && if err.abs() > 0.3 { err > 0.0 } else { side };
                        input.right = down && if err.abs() > 0.3 { err < 0.0 } else { !side };
                    }
                    g.step(input);
                    events.append(&mut g.events);
                }
                let v = c.follow(&g, &events, g.time, DT * 4.0);
                let step = v.at.rotation * look.inverse();
                let now = (if step.w < 0.0 { -step } else { step }).to_scaled_axis() * 30.0;
                let speed = (v.at.translation - at) * 30.0;
                frame += 1;
                if frame > 60 && g.mode == Mode::Float {
                    let k = [now.length(), (now - turn).length() * 30.0, (speed - vel).length() * 30.0, v.at.right().y.abs(), (v.fov - fov).abs() * 30.0];
                    for (a, b) in sum.iter_mut().zip(k) {
                        *a += b;
                    }
                    n += 1.0;
                }
                (look, turn, at, vel, fov) = (v.at.rotation, now, v.at.translation, speed, v.fov);
            }
        }
        sum.map(|x| x / n)
    }

    /// The lens answers to the water, not to the paddles.
    #[test]
    fn paddling_hard_in_still_water_does_not_rock_the_camera() {
        let drift = unrest(None);
        for beat in [0.28, 0.16, 0.1] {
            let k = unrest(Some(beat));
            println!("a stroke every {beat} s: turn {:.3}, jerk {:.2}, surge {:.2}, tilt {:.4}, zoom {:.4} (drifting: {drift:.3?})", k[0], k[1], k[2], k[3], k[4]);
            assert!(k[0] < 0.06 && k[1] < 0.4 && k[2] < 1.2 && k[3] < 0.004 && k[4] < 0.001, "the paddles are rocking the lens");
        }
    }
}
