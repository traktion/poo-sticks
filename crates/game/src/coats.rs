//! Painted coats: fur, feathers and scales, each with its own relief.
//!
//! Every body is a loft along x, so a coat is a map with `u` running round the body (0.25 is the spine,
//! 0.75 the belly, 0 and 0.5 the flanks) and `v` from tail to nose.
use crate::art::Canvas;
use bevy::prelude::*;
use std::f32::consts::TAU;

const N: usize = 512;

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263).rotate_left(7);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// Value noise that joins up round the body: `across` whole cells in u.
fn weave(u: f32, v: f32, across: i32, along: f32, seed: i32) -> f32 {
    let (x, y) = (u * across as f32, v * along);
    let (ix, iy) = (x.floor(), y.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (s(x - ix), s(y - iy));
    let h = |a: i32, b: i32| hash((ix as i32 + a).rem_euclid(across), iy as i32 + b + seed * 1000);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    lerp(lerp(h(0, 0), h(1, 0), fx), lerp(h(0, 1), h(1, 1), fx), fy)
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One texel: colour, height of the relief, and how long the hair is.
#[derive(Clone, Copy)]
struct Texel {
    rgb: Vec3,
    height: f32,
    hair: f32,
}

pub struct Coat {
    pub colour: Handle<Image>,
    pub relief: Handle<Image>,
}

fn paint(images: &mut Assets<Image>, bump: f32, f: impl Fn(f32, f32) -> Texel) -> Coat {
    let px: Vec<Texel> = (0..N * N).map(|i| f((i % N) as f32 / N as f32, (i / N) as f32 / N as f32)).collect();
    let (mut c, mut n) = (Canvas::new(N, [0.0; 3]), Canvas::new(N, [0.0; 3]));
    for y in 0..N {
        for x in 0..N {
            let t = px[y * N + x];
            c.px[y * N + x] = [t.rgb.x, t.rgb.y, t.rgb.z, t.hair];
            let h = |a: usize, b: usize| px[b.min(N - 1) * N + a % N].height;
            let d = Vec3::new((h(x + N - 1, y) - h(x + 1, y)) * bump, (h(x, y + 1) - h(x, y.saturating_sub(1))) * bump, 1.0).normalize();
            n.px[y * N + x] = [d.x * 0.5 + 0.5, d.y * 0.5 + 0.5, d.z * 0.5 + 0.5, 1.0];
        }
    }
    Coat { colour: images.add(c.image(true, true)), relief: images.add(n.image(false, true)) }
}

/// Fur over a pattern of (colour, hair length). `curl` bends the strands into waves.
fn fur(images: &mut Assets<Image>, curl: f32, seed: i32, pattern: impl Fn(f32, f32, f32) -> (Vec3, f32)) -> Coat {
    paint(images, 1.5, |u, v| {
        let bend = curl * (weave(u, v, 9, 11.0, seed) - 0.5) + 0.25 * curl * (v * 60.0 + 9.0 * weave(u, v, 5, 5.0, seed + 1)).sin();
        let w = (u + bend).rem_euclid(1.0);
        let strand = 0.6 * weave(w, v, 170, 16.0, seed + 2) + 0.4 * weave(w, v, 71, 9.0, seed + 3);
        let clump = weave(w, v, 23, 9.0, seed + 4);
        // Ragged edges where one colour meets another.
        let fray = 0.05 * (strand - 0.5) + 0.05 * (clump - 0.5);
        let (rgb, long) = pattern((u + fray).rem_euclid(1.0), v + fray, (u * TAU).sin());
        let tip = weave(w, v, 240, 95.0, seed + 5) * 1.35 - 0.1;
        Texel { rgb: rgb * (0.5 + 0.75 * strand) * (0.8 + 0.4 * clump), height: strand + 0.6 * clump, hair: tip.clamp(0.0, 1.0) * long }
    })
}

fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

/// Four sorts of dog. Returns the coat and the tint for ears, legs and tail.
pub fn dog(images: &mut Assets<Image>, breed: usize) -> (Coat, [Color; 3]) {
    let collar = |v: f32, c: (Vec3, f32), paint: Vec3| if (0.625..0.655).contains(&v) { (paint * 1.1, 0.0) } else { c };
    let muzzle = |v: f32, long: f32| long * (1.0 - 0.75 * step(0.8, 0.9, v));
    match breed % 4 {
        // Golden retriever.
        0 => (
            fur(images, 0.035, 10, |_, v, up| {
                let c = rgb(0.74, 0.50, 0.25).lerp(rgb(0.93, 0.78, 0.55), step(0.1, -0.8, up).max(0.5 * step(0.75, 0.95, v)));
                collar(v, (c, muzzle(v, 1.0)), rgb(0.65, 0.08, 0.07))
            }),
            [Color::srgb(0.85, 0.55, 0.28), Color::srgb(1.0, 0.76, 0.46), Color::srgb(1.0, 0.76, 0.46)],
        ),
        // Border collie: white ruff, blaze, belly and socks.
        1 => (
            fur(images, 0.03, 20, |u, v, up| {
                let ruff = step(0.50, 0.55, v) * step(0.70, 0.65, v);
                let blaze = step(0.76, 0.8, v) * step(0.10, 0.05, (u - 0.25).abs()) + step(0.90, 0.94, v);
                let belly = step(-0.45, -0.75, up);
                let c = rgb(0.055, 0.05, 0.055).lerp(rgb(0.93, 0.91, 0.87), ruff.max(blaze).max(belly).min(1.0));
                collar(v, (c, muzzle(v, 1.0)), rgb(0.08, 0.25, 0.6))
            }),
            [Color::srgb(0.07, 0.065, 0.07), Color::srgb(1.0, 0.98, 0.94), Color::srgb(0.09, 0.08, 0.09)],
        ),
        // Chocolate labrador.
        2 => (
            fur(images, 0.008, 30, |_, v, up| {
                let c = rgb(0.27, 0.175, 0.12).lerp(rgb(0.37, 0.26, 0.18), step(0.0, -0.9, up).max(step(0.85, 0.95, v)));
                collar(v, (c, muzzle(v, 0.72)), rgb(0.12, 0.42, 0.16))
            }),
            [Color::srgb(0.28, 0.18, 0.125), Color::srgb(0.36, 0.24, 0.17), Color::srgb(0.32, 0.21, 0.15)],
        ),
        // Beagle: black saddle, tan head, white below.
        _ => (
            fur(images, 0.008, 40, |u, v, up| {
                let saddle = step(-0.05, 0.25, up + 0.25 * (weave(u, v, 5, 5.0, 77) - 0.5)) * step(0.62, 0.52, v);
                let white = step(-0.25, -0.5, up).max(step(0.9, 0.93, v)).max(step(0.77, 0.8, v) * step(0.07, 0.04, (u - 0.25).abs()));
                let c = rgb(0.60, 0.31, 0.12).lerp(rgb(0.06, 0.05, 0.05), saddle).lerp(rgb(0.94, 0.91, 0.86), white);
                collar(v, (c, muzzle(v, 0.65)), rgb(0.75, 0.5, 0.05))
            }),
            [Color::srgb(0.62, 0.31, 0.13), Color::srgb(1.0, 0.96, 0.9), Color::srgb(0.9, 0.86, 0.8)],
        ),
    }
}

/// Coarse wet guard hairs, darker along the back.
pub fn beaver(images: &mut Assets<Image>) -> Coat {
    fur(images, 0.03, 50, |_, v, up| {
        let c = rgb(0.27, 0.185, 0.125).lerp(rgb(0.50, 0.37, 0.25), step(0.3, -0.8, up).max(0.6 * step(0.78, 0.9, v)));
        (c, 1.0 - 0.7 * step(0.85, 0.95, v))
    })
}

/// Sleek, with a pale throat.
pub fn otter(images: &mut Assets<Image>) -> Coat {
    fur(images, 0.015, 60, |_, v, up| {
        let throat = step(0.05, -0.35, up) * step(0.5, 0.75, v);
        (rgb(0.29, 0.21, 0.15).lerp(rgb(0.78, 0.68, 0.54), throat.max(0.4 * step(0.0, -0.8, up))), 0.75 * (1.0 - step(0.85, 0.95, v)))
    })
}

/// Plain fur for legs, ears and tails, tinted by the material.
pub fn plain(images: &mut Assets<Image>) -> Coat {
    fur(images, 0.02, 70, |_, _, _| (Vec3::splat(0.82), 0.8))
}

/// Overlapping rows of rounded tiles. Returns distance to the tile's lower edge and a number for each tile.
fn tiles(u: f32, v: f32, across: i32, rows: f32) -> (f32, f32) {
    let row = (v * rows).floor();
    let x = u * across as f32 + if row as i32 % 2 == 0 { 0.5 } else { 0.0 };
    let (fx, fy) = (x.fract() - 0.5, (v * rows).fract());
    // Each tile bulges tailwards over the one behind it.
    let edge = fy - 1.2 * fx * fx;
    if edge > 0.0 { (edge.min(1.0), hash((x.floor() as i32).rem_euclid(across), row as i32)) } else { ((edge + 1.0).min(1.0), hash((x.floor() as i32).rem_euclid(across), row as i32 - 1)) }
}

fn plumage(images: &mut Assets<Image>, across: i32, rows: f32, pattern: impl Fn(f32, f32, f32) -> (Vec3, f32)) -> Coat {
    paint(images, 1.2, |u, v| {
        let (edge, id) = tiles(u, v, across, rows);
        let barb = weave(u, v, 220, 60.0, 3);
        let (c, feathered) = pattern(u, v, (u * TAU).sin());
        let shade = 1.0 + feathered * ((0.55 + 0.6 * step(0.0, 0.35, edge)) * (0.8 + 0.25 * barb) * (0.88 + 0.24 * id) - 1.0);
        Texel { rgb: c * shade, height: feathered * (1.0 - edge * 0.8 + 0.15 * barb), hair: 1.0 }
    })
}

/// Black with a blue and violet gloss, and a horn-coloured bill.
pub fn crow(images: &mut Assets<Image>) -> Coat {
    plumage(images, 22, 30.0, |u, v, up| {
        let gloss = rgb(0.035, 0.045, 0.10).lerp(rgb(0.09, 0.05, 0.12), weave(u, v, 6, 7.0, 5));
        let c = rgb(0.03, 0.03, 0.035).lerp(gloss, step(-0.3, 0.6, up));
        let bill = step(0.83, 0.86, v);
        (c.lerp(rgb(0.10, 0.10, 0.11), bill), 1.0 - bill)
    })
}

/// Olive back, orange face and breast, grey edge, white belly.
pub fn robin(images: &mut Assets<Image>) -> Coat {
    plumage(images, 18, 24.0, |_, v, up| {
        let front = step(0.52, 0.60, v + 0.1 * -up);
        let low = step(0.35, 0.05, up - 0.9 * step(0.82, 0.9, v));
        let c = rgb(0.34, 0.27, 0.16).lerp(rgb(0.88, 0.85, 0.78), step(0.0, -0.4, up) * (1.0 - front));
        let c = c.lerp(rgb(0.5, 0.52, 0.52), step(0.47, 0.53, v) * low).lerp(rgb(0.92, 0.33, 0.06), front * low);
        let bill = step(0.925, 0.94, v);
        (c.lerp(rgb(0.10, 0.08, 0.06), bill), 1.0 - bill)
    })
}

/// Brown trout: dark spots above, red ones ringed with cream along the side.
pub fn trout(images: &mut Assets<Image>) -> Coat {
    let spot = |u: f32, v: f32, across: i32, rows: f32, seed: i32| {
        let (x, y) = (u * across as f32, v * rows);
        let (ix, iy) = (x.floor(), y.floor());
        let i = ((ix as i32).rem_euclid(across), iy as i32);
        let at = Vec2::new(0.3 + 0.4 * hash(i.0 + seed, i.1), 0.3 + 0.4 * hash(i.0, i.1 + seed));
        (Vec2::new(x - ix, y - iy) - at).length() + if hash(i.0 + 2 * seed, i.1) < 0.35 { 9.0 } else { 0.0 }
    };
    paint(images, 0.5, |u, v| {
        let up = (u * TAU).sin();
        let (edge, id) = tiles(u, v, 60, 90.0);
        let mut c = rgb(0.72, 0.62, 0.38).lerp(rgb(0.22, 0.21, 0.09), step(-0.1, 0.8, up)).lerp(rgb(0.9, 0.84, 0.66), step(-0.3, -0.8, up));
        c *= 0.85 + 0.2 * step(0.0, 0.5, edge) + 0.08 * id;
        let dark = spot(u, v, 14, 20.0, 31);
        if up > -0.15 {
            c = c.lerp(rgb(0.05, 0.04, 0.02), step(0.27, 0.19, dark));
        }
        let red = spot(u, v, 12, 13.0, 57);
        if up.abs() < 0.45 {
            c = c.lerp(rgb(0.92, 0.85, 0.62), step(0.32, 0.26, red)).lerp(rgb(0.72, 0.10, 0.03), step(0.19, 0.14, red));
        }
        Texel { rgb: c, height: edge, hair: 1.0 }
    })
}

/// A beaver's tail, or an acorn cup.
pub fn scales(images: &mut Assets<Image>) -> Coat {
    paint(images, 1.6, |u, v| {
        let (edge, id) = tiles(u, v, 26, 22.0);
        let s = (0.45 + 0.6 * step(0.0, 0.4, edge)) * (0.8 + 0.3 * id);
        Texel { rgb: Vec3::splat(s), height: 1.0 - edge, hair: 1.0 }
    })
}

/// A spread wing: `u` runs from shoulder to tip, `v` from leading to trailing edge. Cut out by alpha.
pub fn wing(images: &mut Assets<Image>, dark: Vec3, pale: Vec3) -> Handle<Image> {
    let mut c = Canvas::new(N, [dark.x, dark.y, dark.z]);
    for y in 0..N {
        for x in 0..N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            // Flight feathers fan out towards the tip.
            let lean = u + 0.28 * (v - 0.3) * (1.0 - u);
            let k = lean * 17.0;
            let (id, f) = (k.floor(), k.fract());
            let quill = step(0.06, 0.0, (f - 0.38).abs());
            let barb = weave(u + v * 0.5, v, 200, 40.0, 4);
            // Fingers separate towards the wing tip and trailing edge.
            let reach = 0.9 + 0.08 * hash(id as i32, 5) - 0.45 * step(0.6, 1.05, u);
            let round = reach - 0.10 * (2.0 * f - 1.0).powi(2);
            let slot = step(0.45, 0.9, v) * step(0.45, 0.95, u) * 0.22;
            let on = v < round && (f > slot || v < 0.45);
            let covert = step(0.42, 0.36, v);
            let (edge, tid) = tiles(u, v, 14, 12.0);
            let flight = 0.6 + 0.35 * f + 0.35 * quill + 0.15 * barb;
            let small = (0.55 + 0.55 * step(0.0, 0.4, edge)) * (0.85 + 0.3 * tid);
            let s = dark.lerp(pale, 0.35 * f + 0.4 * covert * tid) * (flight * (1.0 - covert) + small * covert);
            c.px[y * N + x] = [s.x, s.y, s.z, if on { 1.0 } else { 0.0 }];
        }
    }
    images.add(c.image(true, false))
}
