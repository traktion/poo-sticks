//! The course: the real line and fall of the Shimna, plus everything in it.
//!
//! The centreline, height profile, landmarks and valley come from survey data through
//! `tools/build_course.py`. Widths, depths, rocks and rapids are designed to suit them.
//!
//! Conventions: metres, y up, plan positions are `Vec2(x, z)`. `s` is distance downstream along
//! the centreline and `d` is distance to the right of it when facing downstream.
use crate::rng::{Rng, noise};
use glam::{Vec2, vec2};

pub const DS: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Pool,
    Rapids,
    Stones,
    Cascade,
    Eddies,
    Gorge,
    Shallows,
    Beaver,
    Meadow,
    Finish,
}

#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub name: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
    pub len: f32,
    pub speed: f32,
    pub half_width: f32,
    pub depth: f32,
    /// 0 is calm and puzzle-like, 1 is fast and furious. Drives the music.
    pub pace: f32,
}

const fn sec(
    name: &'static str, hint: &'static str, kind: Kind, len: f32, speed: f32, half_width: f32, depth: f32, pace: f32,
) -> Section {
    Section { name, hint, kind, len, speed, half_width, depth, pace }
}

/// Divided to follow the surveyed gradient: fast where the Shimna really is steep. The last section
/// takes up whatever length is left.
pub const SECTIONS: &[Section] = &[
    sec("The Storm Pool", "Tap left and right in turn to paddle", Kind::Pool, 70., 0.9, 5.0, 1.0, 0.2),
    sec("The Alder Shallows", "Follow the deep green thread. If you ground, get up and run", Kind::Shallows, 75., 1.0, 5.4, 0.12, 0.3),
    sec("The Kingfisher Pool", "Enjoy the quiet. You can hear what is coming", Kind::Pool, 70., 0.9, 5.2, 1.2, 0.2),
    sec("The Long Stair", "Nine metres down, a step at a time. Land straight", Kind::Cascade, 145., 2.1, 4.6, 1.0, 0.9),
    sec("The Fern Pool", "Slap the water beside a trout to scare it", Kind::Pool, 55., 1.0, 5.2, 1.2, 0.2),
    sec("The Mountain Run", "Hit the stone ramps straight and fast to fly for a prize", Kind::Rapids, 130., 2.1, 4.5, 0.9, 0.8),
    sec("The Footbridge", "Mind the pier in the middle", Kind::Rapids, 110., 2.0, 4.7, 0.9, 0.75),
    sec("The Quiet Reach", "Nothing to do but float and look about", Kind::Pool, 110., 1.1, 5.4, 1.3, 0.1),
    sec("The Slow Turns", "Whirlpools hold drifters. Fast paddling breaks free", Kind::Eddies, 120., 1.0, 5.8, 1.6, 0.15),
    sec("The White Steps", "Hold a side to dig in: it brakes and pivots you", Kind::Cascade, 78., 2.1, 4.6, 1.0, 0.85),
    sec("Altavaddy Pool", "One more breath before the Spinkwee joins", Kind::Pool, 55., 0.9, 5.0, 1.0, 0.2),
    sec("Meeting of the Waters", "The Spinkwee joins from the right. Land straight", Kind::Cascade, 73., 2.1, 4.6, 1.0, 0.9),
    sec("Stepping Stones", "Point your nose at the gap before you reach it", Kind::Stones, 62., 0.9, 5.2, 0.8, 0.15),
    sec("Below the Stones", "Hold a side to dig in: it brakes and pivots you", Kind::Rapids, 80., 2.0, 4.5, 0.8, 0.8),
    sec("The Gravel Braids", "Follow the deep green thread, or run for it", Kind::Shallows, 90., 1.0, 5.6, 0.12, 0.3),
    sec("The River Path", "Dogs! Stop paddling, then slap the water beside them as they lunge", Kind::Meadow, 110., 1.3, 5.4, 0.9, 0.5),
    sec("Hermitage Pool", "Whirlpools hold drifters. Fast paddling breaks free", Kind::Eddies, 128., 0.9, 5.8, 1.6, 0.1),
    sec("Hermitage Ravine", "Hit the stone ramps straight and fast to fly for a prize", Kind::Gorge, 114., 2.5, 3.7, 1.0, 1.0),
    sec("The Salmon Pool", "Slap the water beside a trout to scare it", Kind::Pool, 98., 1.0, 5.4, 1.3, 0.2),
    sec("The Quickening", "Look for the smooth tongue between the rocks", Kind::Rapids, 90., 2.1, 4.5, 0.9, 0.8),
    sec("Beaver Lodge", "Slap beside a beaver to startle it. If grabbed, tap like mad", Kind::Beaver, 115., 0.85, 5.6, 1.3, 0.4),
    sec("The Old Bridge", "Built in 1726. More dogs! One well-timed slap each side", Kind::Meadow, 125., 1.3, 5.2, 0.9, 0.5),
    sec("The Long Pool", "Catch your breath. You can hear what is coming", Kind::Pool, 65., 1.0, 5.2, 1.3, 0.2),
    sec("Foley's Gorge", "Thirteen metres down. Keep your nose downstream", Kind::Gorge, 215., 2.5, 3.8, 1.0, 1.0),
    sec("The White Mile", "It only feels like a mile", Kind::Rapids, 110., 2.2, 4.4, 0.9, 0.9),
    sec("The Still Reach", "Keep to the quick water between the whirlpools", Kind::Eddies, 130., 0.95, 5.8, 1.6, 0.1),
    sec("The Low Shoals", "If you ground, get up and run", Kind::Shallows, 85., 1.1, 5.6, 0.12, 0.35),
    sec("Ivy Bridge Run", "Last rapids. Keep your leaves on!", Kind::Rapids, 105., 2.3, 4.5, 0.9, 1.0),
    sec("The Old Oak", "Home", Kind::Finish, 40., 0.9, 5.5, 1.2, 0.1),
];

/// Height of the footbridge's deck above the water.
pub const FOOTBRIDGE_DECK: f32 = 2.1;
/// How long the stepping stones are, along the stream, and how far the water drops below them.
pub const STONE_LEN: f32 = 1.5;
const WEIR: f32 = 0.85;

const COURSE: &str = include_str!("../data/course.txt");
const VALLEY: &str = include_str!("../data/valley.txt");

/// Heights of the surrounding land, on a regular grid.
pub struct Valley {
    origin: Vec2,
    cell: f32,
    cols: usize,
    rows: usize,
    h: Vec<f32>,
}

impl Valley {
    fn load() -> Self {
        let mut lines = VALLEY.lines().filter(|l| !l.starts_with('#'));
        let v: Vec<f32> = numbers(lines.next().unwrap_or_default());
        let h: Vec<f32> = lines.flat_map(numbers).map(|c| c / 100.0).collect();
        let (cols, rows) = (v[3] as usize, v[4] as usize);
        assert_eq!(h.len(), cols * rows, "valley.txt is incomplete");
        Self { origin: vec2(v[0], v[1]), cell: v[2], cols, rows, h }
    }

    /// Smooth (cubic B-spline) height, so that the grid does not show as facets.
    pub fn height(&self, p: Vec2) -> f32 {
        let q = (p - self.origin) / self.cell;
        let (i, t) = (q.floor(), q - q.floor());
        let w = |t: f32| {
            let u = 1.0 - t;
            [u * u * u, 3.0 * t * t * t - 6.0 * t * t + 4.0, 3.0 * u * u * u - 6.0 * u * u + 4.0, t * t * t].map(|x| x / 6.0)
        };
        let (wx, wy) = (w(t.x), w(t.y));
        let mut sum = 0.0;
        for (b, wy) in wy.iter().enumerate() {
            let y = (i.y as i32 + b as i32 - 1).clamp(0, self.rows as i32 - 1) as usize;
            for (a, wx) in wx.iter().enumerate() {
                let x = (i.x as i32 + a as i32 - 1).clamp(0, self.cols as i32 - 1) as usize;
                sum += self.h[y * self.cols + x] * wx * wy;
            }
        }
        sum
    }
}

fn numbers(l: &str) -> Vec<f32> {
    l.split_whitespace().filter_map(|w| w.parse().ok()).collect()
}

/// A mapped landmark: distance downstream, distance to the right of the mapped line, name.
#[derive(Clone, Copy, Debug)]
pub struct Feature {
    pub s: f32,
    pub d: f32,
    pub name: &'static str,
}

/// The stream that joins from the right, as points from its mouth upstream.
pub struct Side {
    pub path: Vec<Vec2>,
    /// Where it meets the main river.
    pub s: f32,
    /// Water height at each point of `path`.
    levels: Vec<f32>,
}

impl Side {
    pub const HALF_WIDTH: f32 = 1.9;

    /// Distance from the stream's centre, and distance up it.
    pub fn locate(&self, p: Vec2) -> (f32, f32) {
        let mut best = (f32::MAX, 0.0);
        let mut run = 0.0;
        for w in self.path.windows(2) {
            let e = w[1] - w[0];
            let n = e.length();
            let t = ((p - w[0]).dot(e) / (n * n)).clamp(0.0, 1.0);
            let d = p.distance(w[0] + e * t);
            if d < best.0 {
                best = (d, run + n * t);
            }
            run += n;
        }
        best
    }

    /// Climbs from the main river as steeply as a cascade can, until it reaches the hillside.
    fn level_with(&mut self, mouth: f32, valley: &Valley) {
        let (mut up, mut level) = (0.0, mouth);
        self.levels = vec![mouth];
        for w in self.path.windows(2) {
            up += w[0].distance(w[1]);
            level = (mouth + 0.24 * (up - 2.0).max(0.0)).min(valley.height(w[1]) - 0.4).max(level);
            self.levels.push(level);
        }
    }

    /// Water surface height `up` metres from the mouth.
    pub fn surface(&self, up: f32) -> f32 {
        let mut run = 0.0;
        for (i, w) in self.path.windows(2).enumerate() {
            let n = w[0].distance(w[1]);
            if up <= run + n {
                return self.levels[i] + (self.levels[i + 1] - self.levels[i]) * ((up - run) / n).clamp(0.0, 1.0);
            }
            run += n;
        }
        self.levels[self.levels.len() - 1]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub pos: Vec2,
    pub heading: f32,
    /// Water surface height, including waterfalls.
    pub h: f32,
    /// Smoothed surface height, used to shape the banks.
    pub bank_h: f32,
    pub w: f32,
    pub depth: f32,
    pub speed: f32,
    /// 0..1 white water.
    pub foam: f32,
    pub section: usize,
    /// Height and steepness of the rocky bank before the open hillside begins.
    pub wall: f32,
    pub wall_run: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SolidKind {
    Rock,
    SteppingStone,
    /// The stone pier under the timber footbridge.
    Pier,
    Log,
    Dam,
}

/// Everything solid is an upright cylinder in plan. Long things are chains of them.
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub kind: SolidKind,
    pub pos: Vec2,
    pub s: f32,
    pub r: f32,
    /// Height of the top above the water.
    pub top: f32,
    pub seed: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    /// Middle of the upstream edge.
    pub pos: Vec2,
    pub s: f32,
    pub heading: f32,
    pub len: f32,
    pub half_width: f32,
    pub rise: f32,
    pub base: f32,
}

impl Ramp {
    /// Height of the slab at `p`, if `p` is over it.
    pub fn top(&self, p: Vec2) -> Option<f32> {
        let f = Vec2::from_angle(self.heading);
        let r = p - self.pos;
        let (u, v) = (r.dot(f), r.dot(f.perp()));
        (u >= 0.0 && u <= self.len && v.abs() <= self.half_width)
            .then(|| self.base - 0.12 + (self.rise + 0.12) * u / self.len)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Weed {
    pub pos: Vec2,
    pub s: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Whirl {
    pub pos: Vec2,
    pub s: f32,
    pub r: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Bridge {
    pub s: f32,
    pub name: &'static str,
    pub arch: Arch,
    /// Height of the top of the deck above the water, mid-stream.
    pub crown: f32,
    /// How much lower the deck is at its ends.
    pub fall: f32,
}

/// The arches of the real bridges, as photographs and their listed-building records show them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arch {
    /// Parnell's Bridge, 1842: a wide segment of a circle under a level parapet.
    Segmental,
    /// The Old Bridge, 1726: broad and elliptical.
    Elliptical,
    /// Foley's Bridge, 1787: a small semicircular humpback studded with round stones.
    Round,
    /// The Ivy Bridge, 1780: pointed, with four free-standing turrets.
    Pointed,
}

#[derive(Clone, Copy, Debug)]
pub struct Loc {
    pub s: f32,
    pub d: f32,
}

pub struct River {
    pub samples: Vec<Sample>,
    pub solids: Vec<Solid>,
    pub ramps: Vec<Ramp>,
    pub weeds: Vec<Weed>,
    pub whirls: Vec<Whirl>,
    pub bridges: Vec<Bridge>,
    pub falls: Vec<(f32, f32)>,
    pub section_starts: Vec<f32>,
    pub length: f32,
    pub finish_s: f32,
    pub valley: Valley,
    pub side: Side,
    /// Stepping stones and Hermitage.
    pub stones_s: f32,
    /// The timber footbridge.
    pub footbridge_s: f32,
    pub hermitage: Feature,
}

/// Where the cave beside the Hermitage opens, in metres to the right of the cell as seen from the river.
pub const CAVE_X: f32 = -2.62;

/// The shelf in the ravine side that the Hermitage stands on.
#[derive(Clone, Copy, Debug)]
pub struct Ledge {
    pub s: f32,
    /// -1 on the left bank, 1 on the right.
    pub side: f32,
    /// How far back from the water's edge the middle of the cell is.
    pub over: f32,
    pub level: f32,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Default for River {
    fn default() -> Self {
        Self::new()
    }
}

impl River {
    pub fn new() -> Self {
        let mut line: Vec<(Vec2, f32)> = vec![];
        let mut side_path = vec![];
        let mut features = vec![];
        for l in COURSE.lines() {
            let Some((word, rest)) = l.split_once(' ') else { continue };
            match word {
                "line" => { let v = numbers(rest); line.push((vec2(v[0], v[1]), v[2])) }
                "side" => { let v = numbers(rest); side_path.push(vec2(v[0], v[1])) }
                "feature" => {
                    let mut it = rest.splitn(3, ' ');
                    let mut n = || it.next().and_then(|w| w.parse().ok()).unwrap_or(0.0);
                    let (s, d) = (n(), n());
                    features.push(Feature { s, d, name: it.next().unwrap_or_default() });
                }
                _ => {}
            }
        }
        let feature = |name: &str| *features.iter().find(|f| f.name == name).unwrap_or_else(|| panic!("course.txt has no {name}"));
        let track = even_steps(&line);
        let n = track.len();
        let length = (n - 1) as f32 * DS;

        let mut section_starts = vec![];
        let mut run = 0.0;
        for s in SECTIONS {
            section_starts.push(run);
            run += s.len;
        }
        let section_at = |s: f32| section_starts.iter().rposition(|&a| s >= a).unwrap_or(0);
        let blurred = |s: f32, f: &dyn Fn(&Section) -> f32| {
            (-6..=6).map(|i| f(&SECTIONS[section_at((s + i as f32).max(0.0))])).sum::<f32>() / 13.0
        };
        let bridge = |name, arch, crown, fall| Bridge { s: feature(name).s, name, arch, crown, fall };
        let bridges = vec![
            bridge("Parnell's Bridge", Arch::Segmental, 4.4, 0.1),
            bridge("Old Bridge", Arch::Elliptical, 3.9, 0.7),
            bridge("Foley's Bridge", Arch::Round, 5.0, 1.8),
            bridge("Ivy Bridge", Arch::Pointed, 5.4, 0.9),
        ];
        let stones_s = feature("Stepping Stones").s;
        let footbridge_s = feature("Footbridge").s;
        let hermitage = feature("Hermitage");

        // The survey gives the overall fall. Where it is steeper than running water can be, the
        // excess is saved up and spent in waterfalls.
        let weir = stones_s + STONE_LEN / 2.0 + 0.1;
        let mut rng = Rng::new(1787);
        let mut falls: Vec<(f32, f32)> = vec![];
        let mut base = Vec::with_capacity(n);
        let (mut level, mut spent, mut next) = (0.0_f32, 0.0_f32, 0.7);
        for (i, q) in track.iter().enumerate() {
            let s = i as f32 * DS;
            let kind = SECTIONS[section_at(s)].kind;
            let white = matches!(kind, Kind::Cascade | Kind::Rapids | Kind::Gorge);
            let steepest = if white { 0.028 } else { 0.012 };
            let owed = level - spent - q.1;
            level -= owed.clamp(0.0, steepest * DS);
            base.push(level);
            let clear = white
                && s > 40.0
                && white == matches!(SECTIONS[section_at(s + 7.0)].kind, Kind::Cascade | Kind::Rapids | Kind::Gorge)
                && falls.last().is_none_or(|f| s - f.0 > 11.0)
                && bridges.iter().map(|b| b.s).chain([footbridge_s]).all(|b| (b - s).abs() > 8.0);
            // The stepping stones stand along the lip of a weir. Whatever it uses up beyond the real fall is
            // paid back by a flatter river below.
            if s >= weir && s < weir + DS {
                falls.push((s, WEIR));
                spent += WEIR;
            } else if owed > next && clear {
                let drop = owed.min(1.25);
                falls.push((s, drop));
                spent += drop;
                next = rng.range(0.55, 1.1);
            }
        }

        let mut samples = Vec::with_capacity(n);
        for (i, q) in track.iter().enumerate() {
            let s = i as f32 * DS;
            let ahead = track[(i + 1).min(n - 1)].0 - track[i.max(1) - 1].0;
            let fall_drop: f32 = falls.iter().map(|&(a, d)| d * smoothstep(a, a + 0.9, s)).sum();
            let near_fall = falls
                .iter()
                .map(|&(a, _)| smoothstep(a - if (a - weir).abs() < DS { 1.2 } else { 4.0 }, a, s) * (1.0 - smoothstep(a + 1.0, a + 5.0, s)))
                .fold(0.0, f32::max);
            let pace = blurred(s, &|x| x.pace);
            // Banks: ravine walls, softer elsewhere, and level with the ends of each bridge.
            let mut wall = blurred(s, &|x| wall_of(x.kind).0);
            let mut wall_run = blurred(s, &|x| wall_of(x.kind).1);
            let mut near = |at: f32, height: f32, run: f32, reach: f32| {
                let k = 1.0 - smoothstep(5.0, reach, (s - at).abs());
                wall += (height - wall) * k;
                wall_run += (run - wall_run) * k;
            };
            near(hermitage.s, 5.6, 1.5, 30.0);
            near(footbridge_s, FOOTBRIDGE_DECK - 0.5, 1.2, 12.0);
            for b in &bridges {
                near(b.s, b.crown - b.fall - 0.3, 1.6, 14.0);
            }
            samples.push(Sample {
                pos: q.0,
                heading: heading_of(ahead),
                h: base[i] - fall_drop,
                bank_h: 0.0,
                w: blurred(s, &|x| x.half_width) + 0.7 * (noise(s / 9.0, 3.0) - 0.5),
                depth: blurred(s, &|x| x.depth),
                speed: blurred(s, &|x| x.speed) + 1.3 * near_fall,
                foam: (pace * 0.45 + near_fall).min(1.0),
                section: section_at(s),
                wall,
                wall_run,
            });
        }
        for i in 0..n {
            let (a, b) = (i.saturating_sub(10), (i + 11).min(n));
            samples[i].bank_h = samples[a..b].iter().map(|x| x.h).sum::<f32>() / (b - a) as f32;
        }

        let mut river = Self {
            samples,
            solids: vec![],
            ramps: vec![],
            weeds: vec![],
            whirls: vec![],
            bridges,
            falls,
            finish_s: length - 22.0,
            section_starts,
            length,
            valley: Valley::load(),
            side: Side { path: side_path, s: 0.0, levels: vec![] },
            stones_s,
            footbridge_s,
            hermitage,
        };
        river.side.s = river.locate_global(river.side.path[0]).s;
        let mouth = river.surface(river.side.s);
        river.side.level_with(mouth, &river.valley);
        river.populate();
        river
    }

    fn solid(&mut self, kind: SolidKind, s: f32, d: f32, r: f32, top: f32, seed: f32) {
        let pos = self.at(s, d);
        self.solids.push(Solid { kind, pos, s, r, top, seed });
    }

    fn scatter_rocks(&mut self, rng: &mut Rng, a: f32, b: f32, spacing: f32, r0: f32, r1: f32) {
        let mut s = a;
        let mut last_d = 0.0;
        while s < b {
            let w = self.sample(s).w;
            let mut d = rng.range(-w * 0.85, w * 0.85);
            // Avoid lining rocks up directly behind one another.
            if (d - last_d).abs() < 1.6 {
                d = if d > 0.0 { d - w } else { d + w };
            }
            last_d = d;
            let r = rng.range(r0, r1);
            let clear = !self.falls.iter().any(|f| (f.0 - s).abs() < 2.5)
                && !self.ramps.iter().any(|q| {
                    s > q.s - 4.0 && s < q.s + 9.0 && self.locate(q.pos, q.s).d - d < 2.2
                        && d - self.locate(q.pos, q.s).d < 2.2
                });
            if clear {
                self.solid(SolidKind::Rock, s, d, r, r * rng.range(0.5, 0.9), rng.f());
            }
            s += spacing * rng.range(0.6, 1.4);
        }
    }

    /// A slab to jump from, moved downstream if need be to stay clear of falls and bridges.
    fn ramp(&mut self, mut s: f32, d: f32, rise: f32) {
        while self.falls.iter().any(|f| f.0 > s - 3.5 && f.0 < s + 6.5) || self.bridges.iter().map(|b| b.s).chain([self.footbridge_s]).any(|b| b > s - 5.0 && b < s + 12.0) {
            s += 1.0;
        }
        let q = *self.sample(s);
        if !matches!(SECTIONS[q.section].kind, Kind::Gorge | Kind::Rapids) {
            return;
        }
        let pos = self.at(s, d);
        self.ramps.push(Ramp { pos, s, heading: q.heading, len: 2.6, half_width: 1.0, rise, base: q.h });
    }

    fn weed(&mut self, s: f32, d: f32, r: f32) {
        let pos = self.at(s, d);
        self.weeds.push(Weed { pos, s, r });
    }

    fn populate(&mut self) {
        let mut rng = Rng::new(1726); // the year the Old Bridge was built
        let ends: Vec<f32> = self.section_starts.iter().skip(1).copied().chain([self.length]).collect();
        for (i, sec) in SECTIONS.iter().enumerate() {
            let (a, b) = (self.section_starts[i], ends[i]);
            let len = b - a;
            // Alternate which side things favour, so repeated kinds do not play alike.
            let flip = if i % 2 == 0 { 1.0 } else { -1.0 };
            match sec.kind {
                Kind::Pool => self.scatter_rocks(&mut rng, a.max(26.0), b - 4., 11., 0.35, 0.7),
                Kind::Cascade => self.scatter_rocks(&mut rng, a + 4., b - 3., 6.5, 0.35, 0.75),
                Kind::Stones => {
                    // One row, where the real ones are, with one stone missing.
                    let s = self.stones_s;
                    let w = self.sample(s).w;
                    let mut d = -w + 0.4;
                    while d < w {
                        if (d - 1.6).abs() > 1.05 {
                            // Long dressed blocks, pointing upstream.
                            let (at, seed) = (s + rng.range(-0.04, 0.04), rng.f());
                            for k in [-1.0, 0.0, 1.0] {
                                self.solid(SolidKind::SteppingStone, at + k * (STONE_LEN / 2.0 - 0.31), d, 0.31, 0.22, seed);
                            }
                        }
                        d += 1.02;
                    }
                    self.scatter_rocks(&mut rng, a + 4., s - 6., 9., 0.3, 0.5);
                    self.scatter_rocks(&mut rng, s + 5., b - 3., 8., 0.3, 0.6);
                }
                Kind::Rapids => {
                    self.ramp(a + len * 0.3, -0.8 * flip, 0.7);
                    if len > 95.0 {
                        self.ramp(a + len * 0.72, 0.9 * flip, 0.85);
                    }
                    self.scatter_rocks(&mut rng, a + 5., b - 5., 4.8, 0.4, 0.95);
                }
                Kind::Gorge => {
                    let mut s = a + 18.0;
                    let mut side = flip;
                    while s < b - 14.0 {
                        self.ramp(s, side * rng.range(0.3, 1.0), rng.range(0.7, 1.0));
                        side = -side;
                        s += rng.range(30.0, 42.0);
                    }
                    self.scatter_rocks(&mut rng, a + 5., b - 4., 5.0, 0.4, 0.95);
                }
                Kind::Eddies => {
                    // Whirlpools, and a fallen trunk to thread around.
                    let mut s = a + 16.0;
                    let mut side = -flip;
                    while s < b - 10.0 {
                        let pos = self.at(s, side * rng.range(1.8, 2.6));
                        self.whirls.push(Whirl { pos, s, r: 2.3, spin: -1.5 * side });
                        side = -side;
                        s += rng.range(20.0, 26.0);
                    }
                    let s = a + len * 0.47;
                    for k in 0..7 {
                        self.solid(SolidKind::Log, s + k as f32 * 0.12, flip * (-5.6 + k as f32 * 0.62), 0.32, 0.25, 0.5);
                    }
                }
                Kind::Shallows => self.scatter_rocks(&mut rng, a + 5., b - 5., 7.5, 0.25, 0.5),
                Kind::Beaver => {
                    // Weed beds, then a dam with a gap.
                    for (o, d) in [(12., -2.), (20., 2.4), (30., -0.5), (38., -3.2), (62., 2.8), (78., -2.), (88., 1.5)] {
                        self.weed(a + o, d, 1.7);
                    }
                    let s = a + 50.;
                    let w = self.sample(s).w + 0.5;
                    let mut d = -w;
                    while d <= w {
                        if (d + 2.0).abs() > 1.1 {
                            self.solid(SolidKind::Dam, s + rng.range(-0.12, 0.12), d, 0.42, 0.45, rng.f());
                        }
                        d += 0.55;
                    }
                }
                Kind::Meadow => {
                    self.scatter_rocks(&mut rng, a + 8., b - 6., 9., 0.3, 0.7);
                    self.weed(a + len * 0.44, 2.5 * flip, 1.5);
                    self.weed(a + len * 0.73, -2.6 * flip, 1.5);
                }
                Kind::Finish => {}
            }
        }
        // Only the pier, and the stones that have lodged behind it, stand near the footbridge.
        let f = self.footbridge_s;
        self.solids.retain(|o| (o.s - f).abs() > 5.0);
        for o in [-0.35, 0.35] {
            self.solid(SolidKind::Pier, f + o, 0.0, 0.6, FOOTBRIDGE_DECK, 0.0);
        }
        for (o, d, r, seed) in [(1.7, -0.35, 0.42, 0.1), (1.9, 0.5, 0.34, 0.35), (2.6, 0.1, 0.38, 0.6), (3.4, 0.45, 0.28, 0.85)] {
            self.solid(SolidKind::Rock, f + o, d, r, r * 0.7, seed);
        }
        self.solids.sort_by(|a, b| a.s.total_cmp(&b.s));
    }

    pub fn sample(&self, s: f32) -> &Sample {
        let i = (s / DS).round().max(0.0) as usize;
        &self.samples[i.min(self.samples.len() - 1)]
    }

    fn lerp(&self, s: f32, f: impl Fn(&Sample) -> f32) -> f32 {
        let x = (s / DS).clamp(0.0, (self.samples.len() - 1) as f32);
        let i = (x as usize).min(self.samples.len() - 2);
        let t = x - i as f32;
        f(&self.samples[i]) * (1.0 - t) + f(&self.samples[i + 1]) * t
    }

    /// Water surface height at `s`.
    pub fn surface(&self, s: f32) -> f32 {
        self.lerp(s, |x| x.h)
    }

    pub fn width(&self, s: f32) -> f32 {
        self.lerp(s, |x| x.w)
    }

    pub fn ledge(&self) -> Ledge {
        let s = self.hermitage.s;
        Ledge { s, side: self.hermitage.d.signum(), over: 2.9, level: self.surface(s) + 3.8 }
    }

    /// Plan position of river coordinates.
    pub fn at(&self, s: f32, d: f32) -> Vec2 {
        let i = ((s / DS).max(0.0) as usize).min(self.samples.len() - 1);
        let q = &self.samples[i];
        let f = Vec2::from_angle(q.heading);
        q.pos + f * (s - i as f32 * DS) + f.perp() * d
    }

    /// River coordinates of `p`, searching near a previous `s`.
    pub fn locate(&self, p: Vec2, hint: f32) -> Loc {
        let n = self.samples.len() as i32;
        let mid = (hint / DS) as i32;
        self.nearest(p, (mid - 60).clamp(0, n - 1), (mid + 60).clamp(0, n - 1), 1)
    }

    /// Distance downstream of the first section of this kind.
    pub fn first(&self, kind: Kind) -> f32 {
        SECTIONS.iter().position(|s| s.kind == kind).map_or(0.0, |i| self.section_starts[i])
    }

    /// River coordinates of `p` with no prior knowledge.
    pub fn locate_global(&self, p: Vec2) -> Loc {
        let n = self.samples.len() as i32;
        let c = self.nearest(p, 0, n - 1, 12);
        self.locate(p, c.s)
    }

    fn nearest(&self, p: Vec2, a: i32, b: i32, step: usize) -> Loc {
        let i = (a..=b)
            .step_by(step)
            .min_by(|&i, &j| {
                let d = |k: i32| self.samples[k as usize].pos.distance_squared(p);
                d(i).total_cmp(&d(j))
            })
            .unwrap_or(a);
        let q = &self.samples[i as usize];
        let f = Vec2::from_angle(q.heading);
        let r = p - q.pos;
        Loc { s: i as f32 * DS + r.dot(f).clamp(-DS, DS), d: r.dot(f.perp()) }
    }

    /// Water depth at river coordinates. Zero or less is dry land.
    pub fn depth(&self, l: Loc) -> f32 {
        let q = self.sample(l.s);
        let x = l.d / q.w;
        let mut depth = q.depth * (1.0 - x * x);
        if SECTIONS[q.section].kind == Kind::Shallows && x.abs() < 1.0 {
            // A navigable thread that wanders from bank to bank.
            let thread = 0.55 * q.w * (l.s / 8.0).sin();
            depth += 0.55 * (-((l.d - thread) / 1.0).powi(2)).exp() * (1.0 - x * x);
        }
        depth
    }

    pub fn ground(&self, p: Vec2, l: Loc) -> f32 {
        let q = self.sample(l.s);
        let over = l.d.abs() - q.w;
        if over < 0.0 {
            return self.surface(l.s) - self.depth(l) + 0.05 * (noise(p.x * 1.7, p.y * 1.7) - 0.5);
        }
        let surface = self.surface(l.s);
        let base = surface + (q.bank_h - surface) * smoothstep(0.0, 3.0, over);
        let bank = base
            + 0.35 * smoothstep(0.0, 1.6, over)
            + q.wall * (1.0 - (-(over - 0.6).max(0.0) / q.wall_run).exp())
            + 0.02 * (over - 3.0).max(0.0);
        // The surveyed hillside takes over from the bank as it rises above it.
        let hill = surface + (self.valley.height(p) - surface) * smoothstep(0.5, 14.0, over);
        let k = (0.5 + 0.5 * (hill - bank) / 1.2).clamp(0.0, 1.0);
        let mut y = bank + (hill - bank) * k + 1.2 * k * (1.0 - k)
            + (noise(p.x * 0.35, p.y * 0.35) - 0.5) * 0.9 * smoothstep(0.5, 6.0, over);
        let ledge = self.ledge();
        let along = (l.s - ledge.s).abs();
        if along < 10.0 && l.d * ledge.side > 0.0 {
            // Cut back into the hill, leaving a bank behind.
            let cut = (1.0 - smoothstep(6.0, 9.5, along)) * (1.0 - smoothstep(5.0, 6.6, over));
            y -= (y - ledge.level).max(0.0) * cut;
            // A hollow for the cave beside it.
            let cave = (l.s - ledge.s + CAVE_X * ledge.side).abs();
            let hollow = (1.0 - smoothstep(1.0, 1.7, cave)) * (1.0 - smoothstep(2.9, 3.5, over));
            y -= (y - surface - 0.35).max(0.0) * hollow;
        }
        if (l.s - self.side.s).abs() < 70.0 && l.d > 0.0 {
            let (away, up) = self.side.locate(p);
            let bed = self.side.surface(up) - 0.4 + 0.1 * away * away;
            y = bed + (y - bed) * smoothstep(1.4, 3.6, away);
        }
        y
    }

    pub fn solids_near(&self, s: f32, reach: f32) -> &[Solid] {
        let a = self.solids.partition_point(|x| x.s < s - reach);
        let b = self.solids.partition_point(|x| x.s <= s + reach);
        &self.solids[a..b]
    }

    /// Horizontal water velocity at `p`.
    pub fn flow(&self, p: Vec2, l: Loc) -> Vec2 {
        let q = self.sample(l.s);
        let t = Vec2::from_angle(q.heading);
        let x = (l.d / q.w).abs().min(1.0);
        let u = q.speed * (1.18 * (1.0 - x.powf(2.6))).max(0.06);
        let mut v = t * u;
        // Secondary circulation carries floating things back off the banks.
        v -= t.perp() * l.d.signum() * 0.35 * q.speed * smoothstep(0.75, 1.0, x);
        for o in self.solids_near(l.s, 4.5) {
            let r = p - o.pos;
            let dist = r.length().max(o.r);
            if dist < o.r * 4.0 {
                // Potential flow around a cylinder, plus a dead-water wake behind it.
                let n = r / dist;
                let k = (o.r / dist).powi(2);
                v -= (n * 2.0 * t.dot(n) - t) * u * k;
                let (along, side) = (r.dot(t), r.dot(t.perp()).abs());
                if along > 0.0 {
                    let wake = (1.0 - along / (o.r * 4.0)).max(0.0) * (1.0 - side / (o.r * 1.2)).max(0.0);
                    v *= 1.0 - 0.85 * wake;
                }
            }
        }
        // The Spinkwee shoves everything across towards the far bank.
        let mouth = (l.s - self.side.s) / 3.5;
        if mouth.abs() < 2.5 && l.d > -1.0 {
            v -= t.perp() * 0.9 * (-mouth * mouth).exp() * smoothstep(-1.0, q.w, l.d);
        }
        for w in &self.whirls {
            let r = p - w.pos;
            let dist = r.length();
            if dist < w.r {
                let f = 1.0 - dist / w.r;
                let k = (f * 2.5).min(1.0);
                let dir = r.normalize_or_zero();
                v = v * (1.0 - 0.95 * k) + (dir.perp() * w.spin * (0.4 + dist / w.r) - dir * 0.45) * k;
            }
        }
        v
    }

    /// Extra drag from river plants, per second.
    pub fn weed_drag(&self, p: Vec2) -> f32 {
        self.weeds
            .iter()
            .map(|w| 1.8 * (1.0 - smoothstep(w.r * 0.6, w.r, p.distance(w.pos))))
            .fold(0.0, f32::max)
    }

    pub fn start(&self) -> (Vec2, f32) {
        (self.at(8.0, 0.8), self.sample(8.0).heading)
    }
}

/// Height of the bank and how quickly it gets there.
fn wall_of(kind: Kind) -> (f32, f32) {
    match kind {
        Kind::Gorge => (4.4, 2.2),
        Kind::Cascade => (1.8, 2.5),
        Kind::Rapids | Kind::Eddies => (1.3, 3.0),
        Kind::Meadow | Kind::Finish => (0.25, 3.0),
        _ => (0.7, 3.0),
    }
}

/// Resamples the surveyed line every `DS` metres along a smooth curve through its points.
fn even_steps(line: &[(Vec2, f32)]) -> Vec<(Vec2, f32)> {
    let get = |i: i32| line[i.clamp(0, line.len() as i32 - 1) as usize];
    let mut out = vec![line[0]];
    let (mut last, mut run) = (line[0].0, 0.0);
    for i in 0..line.len() as i32 - 1 {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 1..=40 {
            let t = k as f32 / 40.0;
            let p = 0.5 * (b.0 * 2.0 + (c.0 - a.0) * t + (a.0 * 2.0 - b.0 * 5.0 + c.0 * 4.0 - d.0) * t * t
                + (b.0 * 3.0 - a.0 - c.0 * 3.0 + d.0) * t * t * t);
            let step = p.distance(last);
            run += step;
            if run >= DS {
                run -= DS;
                out.push((p.lerp(last, run / step), b.1 + (c.1 - b.1) * t));
            }
            last = p;
        }
    }
    out
}

pub fn heading_of(v: Vec2) -> f32 {
    v.y.atan2(v.x)
}

pub fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + t / 2.0).rem_euclid(t) - t / 2.0
}

pub fn right_of(yaw: f32) -> Vec2 {
    vec2(-yaw.sin(), yaw.cos())
}
