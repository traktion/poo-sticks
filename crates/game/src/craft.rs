//! Building things out of separate rough stones and round timbers.
use crate::art::Build;
use bevy::prelude::*;
use sticks_sim::rng::Rng;

pub fn mix(a: Vec3, b: Vec3, t: f32) -> Vec3 {
    a.lerp(b, t.clamp(0.0, 1.0))
}

pub const MOSS: Vec3 = Vec3::new(0.62, 0.95, 0.28);

/// A stone's colour: mostly grey, some brown or pale, and mossier the more it faces the sky.
pub fn hue(rng: &mut Rng) -> Vec3 {
    let k = rng.range(0.85, 1.55);
    let warm = rng.range(-0.06, 0.12);
    Vec3::new(1.0 + warm, 1.0, 1.02 - warm) * k
}

/// One rough stone: a box with its corners knocked off. `ax` are its half extents along its own axes.
pub fn stone(b: &mut Build, at: Vec3, ax: [Vec3; 3], tint: Vec3, moss: f32, rng: &mut Rng) {
    let base = b.pos.len();
    let first = b.idx.len();
    let uv0 = Vec2::new(rng.f(), rng.f()) * 4.0;
    let bump: [f32; 8] = std::array::from_fn(|_| rng.range(0.72, 1.06));
    for (n, u, v) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
        for sign in [-1.0f32, 1.0] {
            let start = b.pos.len() as u32;
            for j in 0..3 {
                for i in 0..3 {
                    let mut c = [0.0f32; 3];
                    c[n] = sign;
                    c[u] = (i as f32 - 1.0) * sign;
                    c[v] = j as f32 - 1.0;
                    let edges = c.iter().filter(|x| x.abs() > 0.5).count();
                    // Corners are worn most, then edges; each corner by its own amount.
                    let corner = (c[0] > 0.0) as usize + 2 * (c[1] > 0.0) as usize + 4 * (c[2] > 0.0) as usize;
                    let k = match edges { 3 => 0.86 * bump[corner], 2 => 0.95, _ => 1.05 };
                    let p = ax[0] * c[0] * k + ax[1] * c[1] * k + ax[2] * c[2] * k;
                    let (lu, lv) = (ax[u].length(), ax[v].length());
                    let normal = (ax[n].normalize() * sign * 1.6 + ax[u].normalize() * c[u] * 0.6 + ax[v].normalize() * c[v] * 0.6).normalize();
                    let green = (normal.y * 0.9 + moss - 0.55).clamp(0.0, 0.85);
                    let col = mix(tint, MOSS, green);
                    b.vert(at + p, normal, uv0 + Vec2::new(c[u] * lu, c[v] * lv) * 0.55, [col.x, col.y, col.z, 1.0]);
                }
            }
            for j in 0..2 {
                for i in 0..2 {
                    let a = start + j * 3 + i;
                    b.quad(a, a + 1, a + 4, a + 3);
                }
            }
        }
    }
    debug_assert_eq!(b.pos.len(), base + 54);
    face_outwards(b, first, at);
}

/// Turn every triangle from `first` on to face away from `middle`.
pub fn face_outwards(b: &mut Build, first: usize, middle: Vec3) {
    for t in b.idx[first..].chunks_mut(3) {
        let p = [0, 1, 2].map(|k| Vec3::from(b.pos[t[k] as usize]));
        if (p[1] - p[0]).cross(p[2] - p[0]).dot((p[0] + p[1] + p[2]) / 3.0 - middle) < 0.0 {
            t.swap(1, 2);
        }
    }
}

pub fn dark_face(b: &mut Build, q: [Vec3; 4], k: f32) {
    let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y);
    let id = [0, 1, 2, 3].map(|i| b.vert(q[i], n, Vec2::new(i as f32 * 0.1, q[i].y), [k, k, k, 1.0]));
    b.quad(id[0], id[1], id[2], id[3]);
}

pub fn pole(b: &mut Build, rng: &mut Rng, p: Vec3, q: Vec3, r: f32) {
    let k = rng.range(0.85, 1.15);
    let bend = Vec3::new(rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)) * p.distance(q) * 0.008;
    b.tube(&[(p, r), ((p + q) / 2.0 + bend, r * 0.96), (q, r * 0.92)], 7, Vec2::new(0.5, 0.8), |_| [k, k, k * 0.95, 1.0]);
}

/// A rustic rail through `at(x)`: posts, two rails, and a saltire in every bay.
pub fn fence(b: &mut Build, rng: &mut Rng, posts: &[Vec3]) {
    for (i, &p) in posts.iter().enumerate() {
        pole(b, rng, p - Vec3::Y * 0.4, p + Vec3::Y * 1.08, 0.055);
        if let Some(&q) = posts.get(i + 1) {
            let up = |v: Vec3, y: f32| v + Vec3::Y * y;
            pole(b, rng, up(p, 1.0), up(q, 1.0), 0.045);
            pole(b, rng, up(p, 0.22), up(q, 0.22), 0.036);
            pole(b, rng, up(p, 0.24), up(q, 0.97), 0.03);
            pole(b, rng, up(p, 0.97), up(q, 0.24), 0.03);
        }
    }
}

/// Keeps vertex colours, and adds the tangents that normal maps need.
pub fn coloured(b: Build) -> Mesh {
    let mut m = b.mesh();
    let _ = m.generate_tangents();
    m
}
