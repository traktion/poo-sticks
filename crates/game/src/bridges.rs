//! The bridges and the stepping stones, laid stone by stone from photographs. Parnell's Bridge, Foley's
//! Bridge, the timber footbridge and the stepping stones follow pictures of the real ones; the Old Bridge
//! and the Ivy Bridge follow their listed-building records.
//!
//! Local axes: x downstream, y up from the water, z across to the right bank.
use crate::{art::Build, craft::{MOSS, coloured, dark_face, fence, face_outwards, hue, mix, pole, stone}, world::v3};
use bevy::prelude::*;
use sticks_sim::{Arch, River, SolidKind, river::{Bridge, FOOTBRIDGE_DECK, STONE_LEN}, rng::{Rng, noise}};

const PARAPET: f32 = 0.75;

struct Shape<'a> {
    br: &'a Bridge,
    /// Half the span of the arch, half the width across the parapets, and how far the walls run.
    open: f32,
    hz: f32,
    reach: f32,
}

impl Shape<'_> {
    fn deck(&self, z: f32) -> f32 {
        self.br.crown - self.br.fall * (z / self.reach).powi(2)
    }
    /// Underside of the arch, or far below ground outside it.
    fn under(&self, z: f32) -> f32 {
        let x = z.abs() / self.open;
        if x >= 1.0 {
            return -9.0;
        }
        match self.br.arch {
            Arch::Elliptical | Arch::Round => 0.1 + (self.br.crown - 0.75) * (1.0 - x * x).sqrt(),
            // Two arcs that meet at a point.
            Arch::Pointed => {
                let e = 0.6_f32;
                0.1 + (self.br.crown - 0.75) * ((1.0 + e).powi(2) - (x + e).powi(2)).max(0.0).sqrt() / (1.0 + 2.0 * e).sqrt()
            }
            Arch::Segmental => {
                let (spring, top) = (0.7, self.br.crown - 0.8);
                let rise = top - spring;
                let r = (self.open * self.open + rise * rise) / (2.0 * rise);
                (r * r - z * z).sqrt() - (r - rise) + spring
            }
        }
    }
    /// The walls splay outwards at the ends.
    fn side(&self, z: f32) -> f32 {
        self.hz + 1.2 * ((z.abs() - self.open - 1.5).max(0.0) / 3.0).powi(2)
    }
    /// Evenly spaced points round the arch, each with its outward direction, from bank to bank.
    fn ring(&self, gap: f32) -> Vec<(Vec2, Vec2)> {
        let n = 800;
        let foot = |z: f32| Vec2::new(z, self.under(z.clamp(-self.open * 0.99999, self.open * 0.99999)));
        let mut line = vec![Vec2::new(-self.open, -0.5)];
        line.extend((0..=n).map(|i| foot((i as f32 / n as f32 * 2.0 - 1.0) * self.open)));
        line.push(Vec2::new(self.open, -0.5));
        let total: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
        let count = (total / gap).round();
        let (step, mut next, mut run) = (total / count, 0.5 * total / count, 0.0);
        let mut out = vec![];
        for w in line.windows(2) {
            let len = w[0].distance(w[1]);
            while next < run + len {
                let along = (w[1] - w[0]) / len;
                out.push((w[0] + along * (next - run), Vec2::new(-along.y, along.x)));
                next += step;
            }
            run += len;
        }
        out
    }
}

/// The masonry of a bridge, and any creeper growing on it.
pub fn stone_bridge(half_width: f32, br: &Bridge) -> (Mesh, Option<Mesh>) {
    let mut rng = Rng::new(br.name.bytes().map(u64::from).sum());
    let mut b = Build::default();
    let hz = match br.arch { Arch::Segmental => 1.9, Arch::Elliptical => 2.4, Arch::Round => 1.0, Arch::Pointed => 1.7 };
    let sh = Shape { br, open: half_width + 0.3, hz, reach: half_width + 4.5 };
    core(&sh, &mut b);
    // How far the arch stones reach up from the opening, and their width and colour.
    let (ring, wide) = match br.arch { Arch::Segmental => (0.62, 0.17), Arch::Round => (0.4, 0.17), Arch::Elliptical => (0.5, 0.24), Arch::Pointed => (0.45, 0.22) };
    let grey = match br.arch { Arch::Segmental => Vec3::new(0.86, 0.8, 0.86), Arch::Round => Vec3::new(1.0, 1.0, 1.03), _ => Vec3::new(1.0, 0.97, 0.9) };

    for side in [-1.0f32, 1.0] {
        // Random rubble, coursed after a fashion and cut to fit the arch and the parapet.
        let mut y = -0.5;
        while y < br.crown + PARAPET {
            let h = rng.range(0.22, 0.42);
            let mid = y + h / 2.0;
            let fits = |z: f32| z.abs() < sh.reach && mid + h * 0.3 < sh.deck(z) + PARAPET && {
                // Measured square to the curve, near enough, by looking a little to either side as well.
                [-ring, -ring * 0.5, 0.0, ring * 0.5, ring].iter().all(|o| {
                    let u = sh.under(z + o);
                    u < -5.0 && (z + o).abs() > sh.open || mid > u + (ring * ring - o * o).max(0.0).sqrt() * 0.9
                })
            };
            let mut z = -sh.reach - rng.range(0.0, 0.3);
            while z < sh.reach {
                if !fits(z) {
                    z += 0.04;
                    continue;
                }
                let want = rng.range(0.2, 0.62);
                let mut w = 0.04;
                while w < want && fits(z + w) {
                    w += 0.04;
                }
                let c = z + w / 2.0;
                let at = Vec3::new(side * (sh.side(c) - 0.13), mid, c);
                // Damp moss creeps up from the water and down from the coping.
                let moss = 0.75 * noise(c * 0.8 + side * 9.0, mid * 0.8) - 0.18 + 0.25 * (1.0 - mid).clamp(0.0, 1.0);
                rubble(&mut b, at, Vec3::X * 0.17, h, Vec3::Z * w * 0.5, |r| hue(r) * grey, moss, &mut rng);
                z += w;
            }
            y += h;
        }
        // The arch ring stands slightly proud of the wall.
        for (p, n) in sh.ring(wide) {
            let long = ring * rng.range(0.82, 1.06);
            let c = p + n * long * 0.5;
            let along = Vec3::new(0.0, -n.x, n.y);
            let warm = if br.arch == Arch::Segmental && rng.chance(0.6) { Vec3::new(1.3, 0.92, 0.86) } else { grey };
            let tint = hue(&mut rng) * warm;
            stone(&mut b, Vec3::new(side * (sh.side(c.x) - 0.11), c.y, c.x),
                [Vec3::X * 0.2, Vec3::new(0.0, n.y, n.x) * long * 0.52, along * wide * 0.52], tint, 0.0, &mut rng);
        }
        coping(&sh, side, &mut b, &mut rng);
        if br.arch == Arch::Round {
            // Foley's Bridge is studded with round boulders, in an arc about the arch and along the parapet.
            let arc: Vec<Vec2> = sh.ring(0.72).iter().filter(|(p, _)| p.y > 0.5).map(|(p, n)| p + n * (ring + 0.2)).collect();
            let row = (-4..=4).map(|i| i as f32 * 1.25).map(|z| Vec2::new(z, sh.deck(z) + 0.42));
            for p in arc.into_iter().chain(row) {
                let r = rng.range(0.16, 0.25);
                boulder(&mut b, Vec3::new(side * (sh.side(p.x) + 0.07), p.y, p.x), r, &mut rng);
            }
        }
    }
    // The underside: courses running through from face to face.
    for (p, n) in sh.ring(0.27) {
        let mut x = -hz + 0.05;
        while x < hz - 0.05 {
            let w = rng.range(0.28, 0.6).min(hz - 0.05 - x + 0.02);
            let c = p + n * (0.11 + rng.range(-0.02, 0.03));
            let tint = hue(&mut rng) * grey * 0.75;
            stone(&mut b, Vec3::new(x + w / 2.0, c.y, c.x), [Vec3::X * w * 0.52, Vec3::new(0.0, n.y, n.x) * 0.14, Vec3::new(0.0, -n.x, n.y) * 0.145], tint, 0.0, &mut rng);
            x += w;
        }
    }
    if br.arch == Arch::Pointed {
        // Four square turrets with pyramid caps stand just clear of the parapet ends.
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0f32)] {
            turret(Vec3::new(sx * (hz + 1.9), sh.deck(sh.reach) - 0.8, sz * (sh.reach + 0.3)), &mut b, &mut rng);
        }
    }
    let leaves = creeper(&sh, ring, &mut rng);
    (coloured(b), leaves)
}

/// Dark mortar behind the stones, so that nothing shows through the joints, and the road on top.
fn core(sh: &Shape, b: &mut Build) {
    // The arch here is a little larger than the real one, leaving room for the stones that line it.
    let open = sh.open + 0.12;
    let cuts: Vec<f32> = (0..=16).map(|i| -sh.reach + (sh.reach - open) * i as f32 / 16.0)
        .chain((1..=48).map(|i| -open + open * i as f32 / 24.0))
        .chain((1..=16).map(|i| open + (sh.reach - open) * i as f32 / 16.0)).collect();
    for z in [-open, open] {
        let q = [Vec3::new(-sh.hz, -0.8, z), Vec3::new(sh.hz, -0.8, z), Vec3::new(sh.hz, 0.9, z), Vec3::new(-sh.hz, 0.9, z)];
        dark_face(b, q, 0.25);
        dark_face(b, [q[1], q[0], q[3], q[2]], 0.25);
    }
    for w in cuts.windows(2) {
        let (z0, z1) = (w[0], w[1]);
        let arch = (z0 + z1).abs() / 2.0 < open;
        let under = |z: f32| if arch { sh.under(z * sh.open / open * 0.99999) + 0.12 } else { -0.8 };
        let (d0, d1, u0, u1) = (sh.deck(z0), sh.deck(z1), under(z0), under(z1));
        let (s0, s1) = (sh.side(z0) - 0.025, sh.side(z1) - 0.025);
        for side in [-1.0f32, 1.0] {
            for (x0, x1, lo0, lo1) in [(s0, s1, u0, u1), (s0 - 0.35, s1 - 0.35, d0, d1)] {
                let q = [Vec3::new(x0 * side, lo0, z0), Vec3::new(x1 * side, lo1, z1), Vec3::new(x1 * side, d1 + PARAPET, z1), Vec3::new(x0 * side, d0 + PARAPET, z0)];
                dark_face(b, q, 0.6);
                dark_face(b, [q[1], q[0], q[3], q[2]], 0.6);
            }
        }
        b.face([Vec3::new(-s0, d0, z0), Vec3::new(-s1, d1, z1), Vec3::new(s1, d1, z1), Vec3::new(s0, d0, z0)], 0.4);
        dark_face(b, [Vec3::new(s0, u0, z0), Vec3::new(s1, u1, z1), Vec3::new(-s1, u1, z1), Vec3::new(-s0, u0, z0)], 0.25);
    }
}

/// Fills a slot in a wall with one squarish stone, or two or three smaller ones, so that no course runs
/// far. `deep` and `along` are half extents; `h` is the full height.
fn rubble(b: &mut Build, at: Vec3, deep: Vec3, h: f32, along: Vec3, tint: impl Fn(&mut Rng) -> Vec3, moss: f32, rng: &mut Rng) {
    let mut lay = |at: Vec3, h: f32, along: Vec3, rng: &mut Rng| {
        let tilt = rng.range(-0.07, 0.07);
        let (up, dir) = (Vec3::Y + along.normalize() * tilt, along - Vec3::Y * tilt * along.length());
        let tint = tint(rng);
        stone(b, at + deep * rng.range(-0.12, 0.12), [deep, up * h * 0.54, dir * 1.06], tint, moss, rng);
    };
    let split = rng.range(0.35, 0.65);
    let stacked = h > 0.24 && rng.chance(0.55);
    if !stacked {
        lay(at, h, along, rng);
        return;
    }
    let low = at - Vec3::Y * h * (1.0 - split) / 2.0;
    let high = at + Vec3::Y * h * split / 2.0;
    lay(low, h * split, along, rng);
    if along.length() > 0.2 {
        let k = rng.range(0.35, 0.65);
        lay(high - along * (1.0 - k), h * (1.0 - split), along * k, rng);
        lay(high + along * k, h * (1.0 - split), along * (1.0 - k), rng);
    } else {
        lay(high, h * (1.0 - split), along, rng);
    }
}

fn coping(sh: &Shape, side: f32, b: &mut Build, rng: &mut Rng) {
    let jagged = sh.br.arch == Arch::Segmental;
    let mut z = -sh.reach;
    while z < sh.reach {
        // Parnell's Bridge has a row of upright lumps, big and small by turns; the rest have flat slabs.
        let (w, h) = if jagged { (rng.range(0.16, 0.34), rng.range(0.09, 0.19)) } else { (rng.range(0.35, 0.7), rng.range(0.06, 0.1)) };
        let c = z + w / 2.0;
        let slope = Vec3::new(0.0, sh.deck(c + 0.1) - sh.deck(c - 0.1), 0.2).normalize();
        let up = slope.cross(Vec3::X).normalize();
        let up = if up.y < 0.0 { -up } else { up };
        let at = Vec3::new(side * (sh.side(c) - 0.2), sh.deck(c) + PARAPET + h * 0.7, c);
        let moss = match sh.br.arch { Arch::Segmental => -0.35, Arch::Round => 0.25 * noise(c * 0.7, side * 4.0) + 0.1, _ => -0.1 };
        let tint = hue(rng) * if jagged { 1.15 } else { 1.0 };
        let lean = if jagged { rng.range(-0.25, 0.25) } else { 0.0 };
        stone(b, at, [Vec3::X * rng.range(0.24, 0.3), (up + slope * lean) * h, slope * w * 0.52], tint, moss, rng);
        z += w;
    }
}

fn boulder(b: &mut Build, at: Vec3, r: f32, rng: &mut Rng) {
    let start = b.pos.len();
    let turn = Quat::from_euler(EulerRot::XYZ, rng.range(-0.6, 0.6), rng.range(-0.6, 0.6), rng.range(-0.6, 0.6));
    b.ellipsoid(at, Vec3::new(r, r * rng.range(0.8, 1.0), r * rng.range(0.95, 1.2)), turn, 7);
    let tint = hue(rng) * 1.05;
    for i in start..b.pos.len() {
        let c = mix(tint, MOSS, (b.nor[i][1] * 0.8 - 0.15).clamp(0.0, 0.7));
        b.col[i] = [c.x, c.y, c.z, 1.0];
        b.uv[i] = [b.uv[i][0] * r * 1.5 + at.z, b.uv[i][1] * r * 1.5 + at.y];
    }
}

fn turret(c: Vec3, b: &mut Build, rng: &mut Rng) {
    let (r, top, cap) = (0.62, 3.3, 1.5);
    let mut y = -2.0;
    while y < top + cap {
        let h = rng.range(0.17, 0.26);
        // Square to the eaves, then in to a point.
        let half = if y < top { r } else { (r + 0.1) * (1.0 - (y + h / 2.0 - top) / cap).max(0.06) };
        for (n, along) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::NEG_X), (Vec3::NEG_X, Vec3::NEG_Z), (Vec3::NEG_Z, Vec3::X)] {
            let mut u = -half;
            while u < half - 0.01 {
                let mut w = rng.range(0.25, 0.5);
                if half - u - w < 0.14 {
                    w = half - u;
                }
                let deep = half.min(0.22) * 0.5;
                let tint = hue(rng);
                stone(b, c + n * (half - deep) + along * (u + w / 2.0) + Vec3::Y * (y + h / 2.0), [n * deep * 1.1, Vec3::Y * h * 0.55, along * w * 0.53], tint, -0.15, rng);
                u += w;
            }
        }
        y += h;
    }
    for (n, a) in [(Vec3::X, Vec3::Z), (Vec3::Z, Vec3::X)] {
        for s in [-1.0f32, 1.0] {
            let p = c + n * s * (r - 0.12);
            let q = [p - a * r * 0.85 - Vec3::Y * 2.0, p + a * r * 0.85 - Vec3::Y * 2.0, p + a * r * 0.85 + Vec3::Y * top, p - a * r * 0.85 + Vec3::Y * top];
            dark_face(b, q, 0.3);
            dark_face(b, [q[1], q[0], q[3], q[2]], 0.3);
        }
    }
}

/// Straggling creepers. The Ivy Bridge earns its name; Parnell's has a few tufts.
fn creeper(sh: &Shape, ring: f32, rng: &mut Rng) -> Option<Mesh> {
    let (tries, least) = match sh.br.arch {
        Arch::Pointed => (2600, 0.46),
        Arch::Segmental => (1300, 0.6),
        Arch::Round => (900, 0.62),
        Arch::Elliptical => return None,
    };
    let mut b = Build::default();
    for _ in 0..tries {
        let side = if rng.chance(0.5) { 1.0 } else { -1.0f32 };
        let z = rng.range(-sh.reach, sh.reach);
        let y = rng.range(0.3, sh.deck(z) + PARAPET + 0.05);
        // More towards the banks, where it climbs from.
        let grow = noise(z * 0.7 + side * 13.0, y * 0.45) + 0.22 * (z.abs() / sh.reach - 0.6);
        if grow < least || y < sh.under(z) + ring * 0.6 {
            continue;
        }
        let n = Vec3::X * side;
        let turn = rng.range(-0.9, 0.9f32);
        let down = (-Vec3::Y * turn.cos() + Vec3::Z * turn.sin() + n * rng.range(0.05, 0.4)).normalize();
        let size = 0.36;
        let p = Vec3::new(side * (sh.side(z) + rng.range(0.07, 0.16)), y, z);
        let start = b.nor.len();
        b.card(p - down * size * 0.5, down * size, down.cross(n).normalize() * size, p - n, 0.004, rng.f());
        let lit = (n + Vec3::Y * 0.35 + Vec3::new(rng.range(-0.6, 0.6), rng.range(-0.4, 0.6), rng.range(-0.6, 0.6))).normalize();
        b.nor[start..].fill(lit.into());
    }
    (!b.idx.is_empty()).then(|| b.mesh())
}

/// The timber footbridge: a stone pier in midstream, two long bearers, and rustic lattice rails.
pub fn footbridge(river: &River) -> (Mesh, Mesh) {
    let mut rng = Rng::new(16);
    let mut b = Build::default();
    let top = FOOTBRIDGE_DECK - 0.32;
    let (lx, lz) = (0.85, 0.52);
    let mut y = -1.7;
    while y < top {
        let h = rng.range(0.24, 0.4).min(top - y + 0.02);
        for (n, a, half, deep) in [(Vec3::X, Vec3::Z, lz, lx), (Vec3::NEG_X, Vec3::Z, lz, lx), (Vec3::Z, Vec3::X, lx, lz), (Vec3::NEG_Z, Vec3::X, lx, lz)] {
            let mut u = -half;
            while u < half - 0.01 {
                let mut w = rng.range(0.22, 0.5);
                if half - u - w < 0.14 {
                    w = half - u;
                }
                let moss = 0.5 * (0.7 - y).clamp(0.0, 1.0);
                rubble(&mut b, n * (deep - 0.16) + a * (u + w / 2.0) + Vec3::Y * (y + h / 2.0), n * 0.18, h, a * w * 0.5,
                    |r| hue(r) * if r.chance(0.2) { 1.35 } else { 0.85 }, moss, &mut rng);
                u += w;
            }
        }
        y += h.max(0.05);
    }
    for (n, a, half, deep) in [(Vec3::X, Vec3::Z, lz, lx), (Vec3::NEG_X, Vec3::Z, lz, lx), (Vec3::Z, Vec3::X, lx, lz), (Vec3::NEG_Z, Vec3::X, lx, lz)] {
        let p = n * (deep - 0.03);
        let q = [p - a * half * 0.9 - Vec3::Y * 1.7, p + a * half * 0.9 - Vec3::Y * 1.7, p + a * half * 0.9 + Vec3::Y * top, p - a * half * 0.9 + Vec3::Y * top];
        dark_face(&mut b, q, 0.5);
        dark_face(&mut b, [q[1], q[0], q[3], q[2]], 0.5);
    }
    let pier = coloured(b);

    let mut b = Build::default();
    let reach = river.width(river.footbridge_s) + 2.6;
    let half = 0.85;
    let y = FOOTBRIDGE_DECK;
    for x in [-half + 0.12, 0.0, half - 0.12] {
        for s in [-1.0f32, 1.0] {
            pole(&mut b, &mut rng, Vec3::new(x, y - 0.17, 0.0), Vec3::new(x, y - 0.17, s * reach), 0.13);
        }
    }
    let mut z = -reach;
    while z < reach {
        let k = rng.range(1.3, 1.9);
        let first = b.idx.len();
        let mid = Vec3::new(0.0, y + rng.range(-0.006, 0.006), z + 0.07);
        let ax = [Vec3::X * (half + 0.08), Vec3::Y * 0.03, Vec3::Z * 0.072];
        for (n, u, v) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for s in [-1.0f32, 1.0] {
                let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)].map(|(i, j)| {
                    b.vert(mid + ax[n] * s + ax[u] * i + ax[v] * j, ax[n].normalize() * s, Vec2::new(i * ax[u].length() + z, j * ax[v].length()) * 0.8, [k, k, k, 1.0])
                });
                b.quad(q[0], q[1], q[2], q[3]);
            }
        }
        face_outwards(&mut b, first, mid);
        z += 0.158;
    }
    let bays = (reach * 2.0 / 1.25).round() as i32;
    for x in [-half, half] {
        let posts: Vec<Vec3> = (0..=bays).map(|i| Vec3::new(x, y, -reach + 2.0 * reach * i as f32 / bays as f32)).collect();
        fence(&mut b, &mut rng, &posts);
        for w in posts.windows(2) {
            // A stave through the middle of each cross, and a heavy top rail over all.
            let m = (w[0] + w[1]) / 2.0;
            pole(&mut b, &mut rng, m + Vec3::Y * 0.22, m + Vec3::Y * 1.0, 0.032);
            pole(&mut b, &mut rng, w[0] + Vec3::Y * 1.08, w[1] + Vec3::Y * 1.08, 0.075);
        }
    }
    (pier, coloured(b))
}

/// Long dressed blocks with pointed upstream ends, standing shoulder to shoulder on the lip of the weir.
pub fn stepping_stones(river: &River) -> Mesh {
    let mut b = Build::default();
    // Each block is three solids in a row: go by the middle one.
    let all: Vec<_> = river.solids.iter().filter(|o| o.kind == SolidKind::SteppingStone).collect();
    for m in all.iter().filter(|o| (o.s - river.stones_s).abs() < 0.2) {
        let mut rng = Rng::new((m.seed * 1e6) as u64);
        let f = Vec2::from_angle(river.sample(m.s).heading);
        let (fwd, across) = (v3(f, 0.0), v3(f.perp(), 0.0));
        let base = v3(m.pos, river.surface(river.stones_s - 1.0));
        let (l, w, top) = (STONE_LEN / 2.0, 0.33, m.top + rng.range(-0.012, 0.012));
        // The plan, anticlockwise from above: blunt downstream, tapering to a short nose upstream.
        let plan = [(-l, 0.13), (-l + 0.34, w), (l - 0.12, w), (l, w - 0.1), (l, 0.1 - w), (l - 0.12, -w), (-l + 0.34, -w), (-l, -0.13)]
            .map(|(u, v)| Vec2::new(u + rng.range(-0.015, 0.015), v + rng.range(-0.015, 0.015)));
        let p = |q: Vec2, y: f32| base + fwd * q.x + across * q.y + Vec3::Y * y;
        let shade = rng.range(1.25, 1.6);
        let worn = |k: f32| { let c = Vec3::new(1.03, 1.0, 0.95) * k; [c.x, c.y, c.z, 1.0] };
        let first = b.idx.len();
        let uv0 = Vec2::new(rng.f(), rng.f()) * 3.0;
        let c = b.vert(base + Vec3::Y * (top + 0.008), Vec3::Y, uv0, worn(shade));
        let rim: Vec<u32> = plan.iter().map(|&q| b.vert(p(q * 0.95, top), Vec3::Y, uv0 + q * 0.5, worn(shade * 0.97))).collect();
        for i in 0..8 {
            let j = (i + 1) % 8;
            b.idx.extend([c, rim[i], rim[j]]);
            // A small worn bevel, then the sides, black and mossy where they stay wet.
            let e = plan[j] - plan[i];
            let n = (fwd * e.y - across * e.x).normalize();
            let n = if n.dot(fwd * (plan[i].x + plan[j].x) + across * (plan[i].y + plan[j].y)) < 0.0 { -n } else { n };
            let rows = [(0.95, top, 0.9, 0.7), (1.0, top - 0.035, 0.7, 0.25), (1.0, 0.03, 0.3, 0.0), (1.0, -0.7, 0.16, 0.0), (1.0, -1.7, 0.16, 0.0)];
            for r in rows.windows(2) {
                let q = [(i, r[0]), (j, r[0]), (j, r[1]), (i, r[1])].map(|(k, (s, y, shade, up))| {
                    let green = if y > 0.0 && y < top - 0.01 { 0.35 } else { 0.0 };
                    let c = mix(Vec3::ONE, MOSS, green) * shade;
                    b.vert(p(plan[k] * s, y), (n + Vec3::Y * up).normalize(), uv0 + Vec2::new(if k == i { 0.0 } else { e.length() }, y) * 0.5, [c.x, c.y, c.z, 1.0])
                });
                b.quad(q[0], q[1], q[2], q[3]);
            }
        }
        face_outwards(&mut b, first, base - Vec3::Y * 0.5);
    }
    coloured(b)
}
