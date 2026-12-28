//! The Hermitage, built from a photograph taken across the river: a round cell of rubble under a low
//! slate dome, smothered in ivy, on a ledge half way up the ravine side. To its left stand a cave and
//! the stump of an old pier; to its right a timber walkway leads off along the rock.
//!
//! Local axes, as seen from the river: x to the right, y up from the floor, z towards the viewer.
use crate::{art::Build, craft::{MOSS, coloured, dark_face, face_outwards, fence, hue, mix, pole, stone}, world::v3};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use sticks_sim::{River, rng::{Rng, noise}};

/// Outside radius of the cell, thickness of its wall, height to the eaves and rise of the dome.
const R: f32 = 1.95;
const THICK: f32 = 0.42;
const EAVES: f32 = 2.6;
const DOME: f32 = 1.4;
/// How far the cliff runs to either side of the cell.
const LEFT: f32 = -9.0;
const RIGHT: f32 = 7.5;

/// Openings as (angle from the river, half width, foot, where the arch springs, its point).
const WINDOWS: [f32; 2] = [-0.46, 0.46];
const OPENINGS: [(f32, f32, f32, f32, f32); 4] = [
    (WINDOWS[0], 0.42, 0.22, 1.55, 2.25),
    (WINDOWS[1], 0.42, 0.22, 1.55, 2.25),
    (FRAC_PI_2 + 0.05, 0.46, 0.0, 1.5, 2.15),
    (-FRAC_PI_2 - 0.05, 0.46, 0.0, 1.5, 2.15),
];

pub struct Parts {
    /// Where the middle of the floor is. Everything below is relative to this.
    pub origin: Vec3,
    pub stone: Mesh,
    pub cliff: Mesh,
    pub timber: Mesh,
    pub iron: Mesh,
    pub ivy: Mesh,
    pub bushes: Mesh,
    pub ferns: Vec<Transform>,
    /// Loose boulders in world space: position on the plan, height, radius, how far they stand up, turn.
    pub boulders: Vec<(Vec2, f32, f32, f32, f32)>,
    /// A big tree beside the upper path.
    pub tree: Vec2,
}

struct Site<'a> {
    river: &'a River,
    s: f32,
    side: f32,
    origin: Vec3,
    right: Vec3,
    out: Vec3,
}

impl Site<'_> {
    /// A point in the cell's own square axes.
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.right * x + Vec3::Y * y + self.out * z
    }
    /// A point that follows the bend of the bank: `over` is metres back from the water's edge.
    fn bank(&self, x: f32, over: f32, y: f32) -> Vec3 {
        let s = self.s - x * self.side;
        let p = self.river.at(s, self.side * (self.river.width(s) + over));
        v3(p, self.origin.y + y) - self.origin
    }
    fn ground(&self, x: f32, over: f32) -> f32 {
        let p = (self.bank(x, over, 0.0) + self.origin).xz();
        self.river.ground(p, self.river.locate(p, self.s)) - self.origin.y
    }
    fn round(&self, a: f32) -> Vec3 {
        self.right * a.sin() + self.out * a.cos()
    }
}

/// Half the angle an opening takes out of the wall at height `y`, if it reaches that far.
fn gap(o: (f32, f32, f32, f32, f32), y: f32) -> Option<f32> {
    let (_, half, foot, spring, tip) = o;
    if y < foot || y > tip {
        return None;
    }
    let k = ((y - spring) / (tip - spring)).max(0.0);
    Some(half * (1.0 - k.powf(1.7)).max(0.0) / (R - THICK / 2.0))
}

fn within(a: f32, y: f32) -> bool {
    OPENINGS.iter().any(|&o| gap(o, y).is_some_and(|g| ((a - o.0 + PI).rem_euclid(TAU) - PI).abs() < g))
}

fn cell(site: &Site, b: &mut Build, rng: &mut Rng) {
    // Courses of rubble, each run ending cleanly at the jambs of the doors and windows. The first few
    // are below the floor, where the wall stands on the rock.
    let mut y = -0.75;
    while y < EAVES {
        let h = rng.range(0.15, 0.24);
        let mid = y + h / 2.0;
        let mut cuts: Vec<(f32, f32)> = OPENINGS.iter().filter_map(|&o| gap(o, mid).map(|g| (o.0 - g, o.0 + g))).collect();
        cuts.sort_by(|p, q| p.0.total_cmp(&q.0));
        let runs: Vec<(f32, f32)> = if cuts.is_empty() {
            let a = rng.range(0.0, TAU);
            vec![(a, a + TAU)]
        } else {
            (0..cuts.len()).map(|i| (cuts[i].1, if i + 1 < cuts.len() { cuts[i + 1].0 } else { cuts[0].0 + TAU })).collect()
        };
        for (a0, a1) in runs {
            let mut a = a0;
            while a < a1 - 1e-3 {
                let mut w = rng.range(0.2, 0.46) / R;
                if a1 - a - w < 0.12 / R {
                    w = a1 - a;
                }
                let m = a + w / 2.0;
                let n = site.round(m);
                let across = n.cross(Vec3::Y);
                let tint = hue(rng);
                let r = R - THICK / 2.0 + rng.range(-0.03, 0.05);
                stone(b, n * r + Vec3::Y * mid,
                    [across * w * R * 0.53, (Vec3::Y + across * rng.range(-0.05, 0.05)) * h * 0.56, n * THICK * 0.54], tint, 0.0, rng);
                a += w;
            }
        }
        y += h;
    }
    // Mortar in the heart of the wall, and a plain dark lining to the dome, so no light leaks through.
    const N: usize = 120;
    let skin = |b: &mut Build, r0: f32, r1: f32, y0: f32, y1: f32, holes: bool| {
        for i in 0..N {
            let (a, c) = (i as f32 / N as f32 * TAU, (i + 1) as f32 / N as f32 * TAU);
            // A little wider than the openings, so that it never shows in them.
            if holes && [-0.03, 0.0, 0.03, 0.06].iter().any(|e| within(a + e, (y0 + y1) / 2.0)) {
                continue;
            }
            let q = [site.round(a) * r0 + Vec3::Y * y0, site.round(c) * r0 + Vec3::Y * y0, site.round(c) * r1 + Vec3::Y * y1, site.round(a) * r1 + Vec3::Y * y1];
            for q in [q, [q[1], q[0], q[3], q[2]]] {
                dark_face(b, q, 0.3);
            }
        }
    };
    for j in 0..30 {
        let (y0, y1) = (-0.4 + j as f32 * 0.1, -0.3 + j as f32 * 0.1);
        skin(b, R - THICK / 2.0, R - THICK / 2.0, y0, y1, true);
    }
    let dome = |t: f32| (0.03 + (R + 0.1) * (1.0 - t.powf(1.75)), EAVES + DOME * (1.0 - (1.0 - t).powf(1.3)));
    for j in 0..10 {
        let ((r0, y0), (r1, y1)) = (dome(j as f32 / 10.0), dome((j + 1) as f32 / 10.0));
        skin(b, (r0 - 0.16).max(0.0), (r1 - 0.16).max(0.0), y0 - 0.06, y1 - 0.06, false);
    }
    // The dome: small slates laid in rings, every ring lapping the one below.
    let rings = 13;
    for j in 0..rings {
        let ((r0, y0), (r1, y1)) = (dome(j as f32 / rings as f32), dome((j + 1) as f32 / rings as f32));
        let (r, y) = ((r0 + r1) / 2.0, (y0 + y1) / 2.0);
        let slope = Vec2::new(r1 - r0, y1 - y0);
        let count = ((r * TAU) / rng.range(0.24, 0.3)).ceil().max(3.0) as usize;
        let turn = rng.f();
        for i in 0..count {
            let a = (i as f32 + turn + rng.range(-0.15, 0.15)) / count as f32 * TAU;
            let n = site.round(a);
            let across = n.cross(Vec3::Y);
            let up = (n * slope.x + Vec3::Y * slope.y).normalize();
            let face = across.cross(up).normalize();
            let face = if face.y < 0.0 { -face } else { face };
            let at = n * r + Vec3::Y * y + face * rng.range(-0.05, 0.02);
            let tint = hue(rng) * Vec3::new(0.92, 0.94, 1.08);
            let w = r * TAU / count as f32;
            stone(b, at, [across * w * rng.range(0.5, 0.62), up * slope.length() * rng.range(0.56, 0.78), face * rng.range(0.06, 0.11)], tint, -0.38, rng);
        }
    }
    stone(b, Vec3::Y * (EAVES + DOME), [site.right * 0.2, Vec3::Y * 0.07, site.out * 0.17], Vec3::splat(1.1), -0.2, rng);
    // Flagged floor, carried out through both doorways and down to the rock beneath.
    let mut z = -R;
    while z < R {
        let half = 0.24;
        let reach = (R * R - z * z).max(0.0).sqrt() - 0.12 + if (z + half).abs() < 0.5 { 0.75 } else { 0.0 };
        let mut x = -reach;
        while x < reach {
            let w = rng.range(0.4, 0.8).min(reach - x + 0.1);
            let k = if x.hypot(z) < R { 0.62 } else { 0.95 };
            let tint = hue(rng) * k;
            stone(b, site.at(x + w / 2.0, -0.13 + rng.range(-0.008, 0.008), z + half), [site.right * w * 0.54, Vec3::Y * 0.13, site.out * half * 1.1], tint, -0.6, rng);
            x += w;
        }
        z += half * 2.0;
    }
    // A stone seat round the back, facing the view.
    for i in 0..9 {
        let a = PI + (i as f32 - 4.0) * 0.23;
        let n = site.round(a);
        stone(b, n * 1.3 + Vec3::Y * 0.21, [n.cross(Vec3::Y) * 0.17, Vec3::Y * 0.21, n * 0.24], Vec3::splat(0.6), -0.6, rng);
    }
    // It is dim in there: hardly any sky reaches the walls, and less the higher you look.
    for i in 0..b.pos.len() {
        let p = Vec3::from(b.pos[i]);
        let r = p.dot(site.right).hypot(p.dot(site.out));
        if r < R - THICK * 0.7 && p.y > -0.05 && p.y < EAVES + 0.3 {
            let k = 0.2 - 0.15 * (p.y / 1.6).clamp(0.0, 1.0);
            for c in &mut b.col[i][..3] {
                *c *= k;
            }
        }
    }
    // Window sills: a long flat slab across each.
    for a in WINDOWS {
        let n = site.round(a);
        stone(b, n * (R - 0.16) + Vec3::Y * 0.78, [n.cross(Vec3::Y) * 0.5, Vec3::Y * 0.05, n * 0.3], Vec3::new(1.5, 1.45, 1.35), -0.4, rng);
    }
}

/// How far back from the water the cliff face stands at height `t` (0 foot, 1 top), before roughening.
fn face_over(x: f32, t: f32) -> f32 {
    // The pier stands proud; the rock falls away at the ends.
    let pier = (1.0 - ((x + 4.6) / 1.7).powi(4)).max(0.0);
    let under = 0.25 * (1.0 - (x / 2.4).powi(2)).max(0.0);
    0.5 + 0.5 * t - 0.2 * pier - under * t
}

const CAVE: (f32, f32) = (sticks_sim::river::CAVE_X, 0.55);

fn cliff(site: &Site, foot: f32) -> Mesh {
    let mut b = Build::default();
    const STEP: f32 = 0.16;
    let cols = ((RIGHT - LEFT) / STEP) as usize;
    const UP: usize = 28;
    const BACK: usize = 7;
    let rows = UP + BACK;
    for i in 0..=cols {
        let x = LEFT + i as f32 * STEP;
        // Run the ends down and back into the hillside.
        let end = ((x - LEFT) / 2.2).min((RIGHT - x) / 2.2).clamp(0.0, 1.0);
        let end = end * end * (3.0 - 2.0 * end);
        let top = -0.12 - 1.6 * (1.0 - end) + 0.25 * (noise(x * 0.9, 3.0) - 0.5) * ((x.abs() - 2.0).clamp(0.0, 1.0));
        for j in 0..=rows {
            let t = (j as f32 / UP as f32).min(1.0);
            let y = foot + (top - foot) * t;
            // Beds of rock, dipping gently: each stands out or back as a whole, and is cracked across.
            let bed = (y + x * 0.12) * 3.1 + noise(x * 0.4, 9.0);
            let ledge = noise(bed.floor() * 7.3, (x * 0.8 + bed.floor() * 2.0).floor() * 3.1) - 0.5;
            let grain = noise(x * 2.3 + 11.0, y * 4.7) - 0.5;
            let mut over = face_over(x, t) + 0.34 * ledge + 0.16 * grain + 1.3 * (1.0 - end);
            let mut shade = 1.0 + 0.5 * grain + 0.35 * ledge;
            // The cave: a tall narrow arch between the pier and the cell.
            let (cx, half) = CAVE;
            let u = (x - cx) / half;
            let v = (y - foot - 0.9) / 1.9;
            let mouth = 1.0 - (u.abs().powi(2) + if v > 0.45 { ((v - 0.45) / 0.55).powi(2) } else { 0.0 });
            if mouth > 0.0 && v > 0.0 && j < UP {
                let k = (mouth * 3.0).min(1.0);
                over += 1.7 * k;
                shade *= 1.0 - 0.93 * k;
            }
            if j > UP {
                over += (j - UP) as f32 * 0.45;
            }
            let p = site.bank(x, over, y);
            // Moss in drifts, thicker low down and on the ledges; bare pale rock on the pier.
            let bare = (1.0 - ((x + 4.6) / 2.0).powi(2)).clamp(0.0, 1.0);
            let green = ((noise(x * 0.8 + 3.0, y * 0.9) - 0.42) * 2.6 + 0.35 * (1.0 - t) + if j > UP { 0.5 } else { 0.0 } - 0.7 * bare * t).clamp(0.0, 0.9);
            let wet = 1.0 - 0.45 * (1.0 - t * 5.0).clamp(0.0, 1.0);
            let c = mix(Vec3::new(1.18, 1.16, 1.14) * (1.0 + 0.4 * bare), MOSS, green * shade.min(1.0)) * shade.max(0.03) * wet;
            b.vert(p, Vec3::Y, Vec2::new(x + over * 0.7, y + over * 0.8) * 0.42, [c.x, c.y, c.z, 1.0]);
        }
    }
    let ring = rows as u32 + 1;
    for i in 0..cols as u32 {
        for j in 0..rows as u32 {
            let a = i * ring + j;
            b.quad(a, a + ring, a + ring + 1, a + 1);
        }
    }
    b.smooth_normals();
    coloured(b)
}

/// The ruined pier: a stump of coursed rubble with a broken top. It stands back a little further than
/// the real one, so that it does not hide the cell from anyone floating down.
fn pier(site: &Site, b: &mut Build, rng: &mut Rng) {
    let (x0, x1, depth) = (-5.75, -3.45, 1.5);
    let mut y = -1.15f32;
    while y < 1.85 {
        let h = rng.range(0.13, 0.27);
        let up = ((y - 0.2) / 1.65).clamp(0.0, 1.0);
        for back in 0..2 {
            let mut x = x0 + 0.5 * up * up + rng.range(0.0, 0.15);
            while x < x1 - 0.45 * up * up {
                let w = rng.range(0.22, 0.62);
                // The top has crumbled unevenly.
                if y < 0.5 + 0.95 * noise(x * 1.7 + 2.0, 5.0 + back as f32) {
                    let at = site.bank(x + w / 2.0, 1.55 + back as f32 * (depth - 0.4) * 0.8 + rng.range(-0.05, 0.05), y + h / 2.0);
                    let tint = hue(rng) * 1.12;
                    stone(b, at, [site.right * w * 0.54, Vec3::Y * h * 0.56, site.out * depth * 0.36], tint, 0.12, rng);
                }
                x += w;
            }
        }
        y += h;
    }
    // A low broken parapet joins it to the cell.
    let mut x = -3.5;
    while x < -1.75 {
        let w = rng.range(0.22, 0.4);
        let h = rng.range(0.12, 0.24);
        let tint = hue(rng);
        stone(b, site.bank(x + w / 2.0, 1.05, h - 0.14), [site.right * w * 0.52, Vec3::Y * h, site.out * 0.2], tint, 0.1, rng);
        x += w;
    }
}

fn timber(site: &Site, foot: f32, rng: &mut Rng) -> Mesh {
    let mut b = Build::default();
    // The walkway, from the right-hand doorway along the rock face.
    let (x0, x1) = (R + 0.1, 6.3);
    let (near, far) = (0.75, 2.75);
    let deck = |x: f32| 0.02 - 0.05 * (x - x0);
    let mut x = x0;
    while x < x1 {
        let y = deck(x) + rng.range(-0.008, 0.008);
        let k = rng.range(0.75, 1.2);
        let (c, d) = (site.bank(x + 0.08, near - 0.08, y), site.bank(x + 0.08, far, y));
        let mid = (c + d) / 2.0;
        let first = b.idx.len();
        let ax = [site.right * 0.075, Vec3::Y * 0.03, (d - c) / 2.0];
        for (n, u, v) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for s in [-1.0f32, 1.0] {
                let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|(i, j)| {
                    b.vert(mid + ax[n] * s + ax[u] * i + ax[v] * j, ax[n].normalize() * s, Vec2::new(i * ax[u].length(), j * ax[v].length()) * 0.8 + x, [k, k, k * 0.95, 1.0])
                });
                b.quad(q[0], q[1], q[2], q[3]);
            }
        }
        face_outwards(&mut b, first, mid);
        x += 0.165;
    }
    for over in [near + 0.08, far - 0.3] {
        pole(&mut b, rng, site.bank(x0 - 0.2, over, deck(x0) - 0.13), site.bank(x1, over, deck(x1) - 0.13), 0.1);
    }
    for x in [3.3, 5.6] {
        pole(&mut b, rng, site.bank(x, near + 0.02, foot + 0.3), site.bank(x, near + 0.02, deck(x)), 0.07);
        // A strut back to the rock.
        pole(&mut b, rng, site.bank(x, near + 0.5, deck(x) - 1.3), site.bank(x, near + 0.02, deck(x) - 0.2), 0.045);
    }
    let rail: Vec<Vec3> = (0..4).map(|i| x0 + 0.15 + i as f32 * 1.35).map(|x| site.bank(x, near, deck(x))).collect();
    fence(&mut b, rng, &rail);
    // A handrail behind the parapet, and the fence along the path above.
    let hand: Vec<Vec3> = [-3.5, -2.6, -1.9].iter().map(|&x| site.bank(x, 1.35, -0.12)).collect();
    for (i, &p) in hand.iter().enumerate() {
        pole(&mut b, rng, p, p + Vec3::Y * 0.8, 0.035);
        if let Some(&q) = hand.get(i + 1) {
            pole(&mut b, rng, p + Vec3::Y * 0.76, q + Vec3::Y * 0.76, 0.032);
        }
    }
    let upper: Vec<Vec3> = (0..11).map(|i| -11.0 + i as f32 * 1.9).map(|x| site.bank(x, 6.9, site.ground(x, 6.9))).collect();
    fence(&mut b, rng, &upper);
    coloured(b)
}

fn iron(site: &Site) -> Mesh {
    let mut b = Build::default();
    for a in WINDOWS {
        let n = site.round(a);
        let across = n.cross(Vec3::Y);
        let c = n * (R - THICK / 2.0);
        for i in -4..=4 {
            let p = c + across * i as f32 * 0.092;
            b.tube(&[(p + Vec3::Y * 0.2, 0.011), (p + Vec3::Y * 0.76, 0.011)], 5, Vec2::ONE, |_| [1.0; 4]);
        }
        b.tube(&[(c - across * 0.45 + Vec3::Y * 0.3, 0.014), (c + across * 0.45 + Vec3::Y * 0.3, 0.014)], 5, Vec2::ONE, |_| [1.0; 4]);
    }
    coloured(b)
}

/// Ivy leaves lie against whatever they climb, hanging down and lapping over one another.
fn ivy(site: &Site, foot: f32, rng: &mut Rng) -> Mesh {
    let mut b = Build::default();
    let mut leaf = |rng: &mut Rng, p: Vec3, n: Vec3, size: f32| {
        let side = n.cross(Vec3::Y).normalize_or(Vec3::X);
        let turn = rng.range(-0.9, 0.9);
        let down = (-Vec3::Y * turn.cos() + side * turn.sin() + n * rng.range(0.05, 0.4)).normalize();
        let across = down.cross(n).normalize_or(side);
        let p = p + n * rng.range(0.03, 0.13);
        let start = b.nor.len();
        b.card(p - down * size * 0.5, down * size, across * size, p - n, 0.004, rng.f());
        // Light it as part of the wall, with a little scatter from leaf to leaf.
        let lit = (n + Vec3::Y * 0.35 + Vec3::new(rng.range(-0.6, 0.6), rng.range(-0.4, 0.6), rng.range(-0.6, 0.6))).normalize();
        b.nor[start..].fill(lit.into());
    };
    // On the cell: solid on the piers and shoulders, clear of the openings, thinning on to the dome.
    let mut placed = 0;
    while placed < 1050 {
        let a = rng.range(-2.0, 2.0);
        let y = rng.range(-0.8, EAVES + 0.35);
        let clump = noise(a * 2.6 + 4.0, y * 0.9);
        let bare = y > EAVES && rng.chance(0.6);
        // Keep a leaf's width away from the edges of each opening.
        let e = 0.07;
        if bare || clump < 0.22 || within(a, y) || within(a - e, y) || within(a + e, y) || within(a, y - 0.12) && y < 2.4 && rng.chance(0.6) {
            continue;
        }
        let n = site.round(a);
        let r = R + if y > EAVES { 0.1 - (y - EAVES) * 0.55 } else { 0.0 };
        leaf(rng, n * r + Vec3::Y * y, n, 0.36);
        placed += 1;
    }
    // Over the cliff: a skirt below the cell, down beside the cave, and up the shoulder of the pier.
    let mut placed = 0;
    while placed < 1250 {
        let x = rng.range(LEFT + 1.5, RIGHT - 1.5);
        let t = rng.f();
        let y = foot + (-0.12 - foot) * t;
        let drift = noise(x * 0.75 + 20.0, y * 0.7 + 1.0);
        let cell = (1.0 - (x / 2.6).powi(2)).max(0.0) * t;
        let gully = (1.0 - ((x + 3.5) / 0.9).powi(2)).max(0.0) * t;
        let bare = (1.0 - ((x + 4.8) / 1.3).powi(2)).max(0.0);
        let want = (drift - 0.5) * 2.2 + cell * 0.75 + gully * 0.5 - bare * 0.8;
        let mouth = (x - CAVE.0).abs() < CAVE.1 * 0.9 && y > foot + 0.8 && y < foot + 2.75;
        if mouth || !rng.chance(want.clamp(0.0, 1.0)) {
            continue;
        }
        let p = site.bank(x, face_over(x, t) - 0.1, y);
        leaf(rng, p, (site.out + Vec3::Y * 0.25).normalize(), 0.38);
        placed += 1;
    }
    for _ in 0..330 {
        let y = rng.range(-0.4, 1.0);
        let front = rng.chance(0.45);
        // Ragged: thick at the corner, straggling out across the face.
        let x = -3.45 - 1.5 * rng.f().powi(2);
        if noise(x * 1.8, y * 1.5 + 8.0) < 0.42 {
            continue;
        }
        let (p, n) = if front {
            (site.bank(x, 1.02, y), site.out)
        } else {
            (site.bank(-3.5 - 0.35 * (y / 1.6).max(0.0), rng.range(1.0, 2.3), y), site.right)
        };
        leaf(rng, p, n, 0.36);
    }
    b.mesh()
}

/// Rhododendrons: glossy mounds of leaf either side.
fn bushes(site: &Site, foot: f32, rng: &mut Rng) -> Mesh {
    let mut b = Build::default();
    for (x, over, y, size) in [(7.4, 2.4, 0.9, 1.7), (8.6, 3.6, 2.0, 2.0), (6.6, 0.9, foot + 1.5, 1.0), (-9.2, 1.6, foot + 1.8, 1.3), (-2.9, 5.6, 1.9, 0.8)] {
        let c = site.bank(x, over, y);
        for _ in 0..(150.0 * size) as usize {
            let (a, h) = (rng.range(0.0, TAU), rng.range(-0.5, 1.0f32));
            let ring = (1.0 - h * h).max(0.0).sqrt();
            let n = Vec3::new(a.cos() * ring, h * 0.8, a.sin() * ring);
            let along = (n + Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.6, 0.3), rng.range(-0.5, 0.5))).normalize() * rng.range(0.5, 0.8);
            let across = along.cross(Vec3::new(rng.range(-0.5, 0.5), 1.0, rng.range(-0.5, 0.5))).normalize_or(Vec3::X) * 0.6;
            b.card(c + n * size * rng.range(0.55, 0.85), along, across, c - Vec3::Y * 0.4, 0.02, rng.f());
        }
    }
    b.mesh()
}

pub fn build(river: &River) -> Parts {
    let mut rng = Rng::new(1770);
    let ledge = river.ledge();
    let (s, side) = (ledge.s, ledge.side);
    let plan = river.at(s, side * (river.width(s) + ledge.over));
    let origin = v3(plan, ledge.level + 0.12);
    let out = v3(river.at(s, 0.0) - plan, 0.0).normalize();
    let site = Site { river, s, side, origin, right: (-out).cross(Vec3::Y), out };
    // The foot of the cliff, just under the water.
    let foot = river.surface(s) - 0.35 - origin.y;

    let mut b = Build::default();
    cell(&site, &mut b, &mut rng);
    pier(&site, &mut b, &mut rng);
    let fern = |x: f32, over: f32, y: f32, size: f32, turn: f32| {
        // Rooted in the wall and hanging out over the water.
        let tip = Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + out * 0.8).normalize());
        Transform::from_translation(origin + site.bank(x, over, y)).with_rotation(tip * Quat::from_rotation_y(turn)).with_scale(Vec3::splat(size))
    };
    let ferns = vec![
        fern(-0.75, 0.55, -0.85, 1.9, 0.3), fern(0.75, 0.55, -0.75, 1.9, 2.0), fern(1.35, 0.6, -0.95, 1.5, 4.0), fern(-0.1, 0.6, -1.4, 1.7, 1.0),
        fern(-6.3, 0.7, -1.2, 1.8, 5.0), fern(3.9, 0.8, -1.3, 1.9, 3.0), fern(-3.4, 0.7, -2.2, 1.5, 2.6), fern(2.6, 0.7, -2.0, 1.6, 0.9),
    ];
    // Rough steps climb past the pier to the upper path.
    let mut boulders = vec![];
    for i in 0..26 {
        let t = i as f32 / 25.0;
        let x = -6.3 - 1.9 * t + rng.range(-0.25, 0.25) + if i % 2 == 0 { 0.65 } else { -0.65 };
        let over = 1.5 + 4.2 * t;
        let p = site.bank(x, over, 0.0) + origin;
        let r = rng.range(0.24, 0.46);
        // The cliff's shelf stands above the soil at the bottom of the flight.
        let y = if over < 3.6 { site.ground(x, over).max(-0.35 + 0.25 * t) } else { site.ground(x, over) };
        boulders.push((p.xz(), y + origin.y, r, r * rng.range(0.7, 1.1), rng.range(0.0, TAU)));
    }
    // And more hold up the bank behind the cell and along the walkway.
    for i in 0..18 {
        let x = -3.4 + i as f32 * 0.55;
        let over = 5.3 + rng.range(-0.2, 0.35);
        let p = site.bank(x, over, 0.0) + origin;
        let r = rng.range(0.3, 0.55);
        boulders.push((p.xz(), site.ground(x, over) + origin.y - 0.1, r, r * 0.8, rng.range(0.0, TAU)));
    }
    Parts {
        origin, stone: coloured(b), cliff: cliff(&site, foot), timber: timber(&site, foot, &mut rng), iron: iron(&site),
        ivy: ivy(&site, foot, &mut rng), bushes: bushes(&site, foot, &mut rng), ferns, boulders,
        tree: (site.bank(-4.3, 6.1, 0.0) + origin).xz(),
    }
}
