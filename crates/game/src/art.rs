//! Mesh and texture building: tubes, trees, foliage cards, mip maps and the sky cube.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use sticks_sim::rng::Rng;

#[derive(Default, Clone)]
pub struct Build {
    pub pos: Vec<[f32; 3]>,
    pub nor: Vec<[f32; 3]>,
    pub uv: Vec<[f32; 2]>,
    pub col: Vec<[f32; 4]>,
    pub idx: Vec<u32>,
}

impl Build {
    pub fn vert(&mut self, p: Vec3, n: Vec3, uv: Vec2, c: [f32; 4]) -> u32 {
        self.pos.push(p.into());
        self.nor.push(n.into());
        self.uv.push(uv.into());
        self.col.push(c);
        self.pos.len() as u32 - 1
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.idx.extend([a, b, c, a, c, d]);
    }

    /// Flat-shaded quad, corners anticlockwise from the front, uv in metres.
    pub fn face(&mut self, p: [Vec3; 4], scale: f32) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let (u, v) = ((p[1] - p[0]).length(), (p[3] - p[0]).length());
        let uvs = [[0., v], [u, v], [u, 0.], [0., 0.]];
        let i: Vec<u32> = (0..4).map(|k| self.vert(p[k], n, Vec2::from(uvs[k]) * scale, [1.0; 4])).collect();
        self.quad(i[0], i[1], i[2], i[3]);
    }

    /// Tapered tube through `path` of (centre, radius), with wind weights from `col`.
    pub fn tube(&mut self, path: &[(Vec3, f32)], sides: u32, uv_scale: Vec2, col: impl Fn(usize) -> [f32; 4]) {
        let mut along = 0.0;
        let mut reference = Vec3::Y;
        let base = self.pos.len() as u32;
        for i in 0..path.len() {
            let a = path[i.saturating_sub(1)].0;
            let b = path[(i + 1).min(path.len() - 1)].0;
            let dir = (b - a).normalize_or(Vec3::Y);
            if i == 0 {
                reference = if dir.y.abs() > 0.8 { Vec3::X } else { Vec3::Y };
            } else {
                along += path[i].0.distance(path[i - 1].0);
            }
            let x = dir.cross(reference).normalize_or(Vec3::X);
            let z = x.cross(dir);
            for k in 0..=sides {
                let t = k as f32 / sides as f32;
                let (s, c) = (t * std::f32::consts::TAU).sin_cos();
                let n = x * c + z * s;
                self.vert(path[i].0 + n * path[i].1, n, Vec2::new(t, along) * uv_scale, col(i));
            }
        }
        let ring = sides + 1;
        for i in 0..path.len() as u32 - 1 {
            for k in 0..sides {
                let a = base + i * ring + k;
                self.quad(a, a + ring, a + ring + 1, a + 1);
            }
        }
    }

    pub fn ellipsoid(&mut self, at: Vec3, r: Vec3, rot: Quat, rings: u32) {
        let base = self.pos.len() as u32;
        let seg = rings * 2;
        for i in 0..=rings {
            let (sp, cp) = (std::f32::consts::PI * i as f32 / rings as f32).sin_cos();
            for k in 0..=seg {
                let (s, c) = (std::f32::consts::TAU * k as f32 / seg as f32).sin_cos();
                let n = Vec3::new(sp * c, cp, sp * s);
                let uv = Vec2::new(k as f32 / seg as f32 * 3.0, i as f32 / rings as f32 * 2.0);
                self.vert(at + rot * (n * r), (rot * (n / r)).normalize(), uv, [1.0; 4]);
            }
        }
        for i in 0..rings {
            for k in 0..seg {
                let a = base + i * (seg + 1) + k;
                self.quad(a, a + 1, a + seg + 2, a + seg + 1);
            }
        }
    }

    /// A foliage card. Normals point away from `centre` so a crown lights as one soft mass.
    pub fn card(&mut self, at: Vec3, along: Vec3, across: Vec3, centre: Vec3, sway: f32, phase: f32) {
        let mut id = [0; 4];
        for (k, (u, v)) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)].into_iter().enumerate() {
            let p = at + across * (u - 0.5) + along * (1.0 - v);
            let n = ((p - centre).normalize_or(Vec3::Y) + Vec3::Y * 0.5).normalize();
            id[k] = self.vert(p, n, Vec2::new(u, v), [0.35 + 0.65 * (1.0 - v), sway, phase, 1.0]);
        }
        self.quad(id[0], id[1], id[2], id[3]);
    }

    pub fn smooth_normals(&mut self) {
        let mut n = vec![Vec3::ZERO; self.pos.len()];
        for t in self.idx.chunks(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            let (pa, pb, pc) = (Vec3::from(self.pos[a]), Vec3::from(self.pos[b]), Vec3::from(self.pos[c]));
            let f = (pb - pa).cross(pc - pa);
            for i in [a, b, c] {
                n[i] += f;
            }
        }
        self.nor = n.into_iter().map(|v| v.normalize_or(Vec3::Y).into()).collect();
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }

    /// For standard materials: no vertex colours, tangents for normal maps.
    pub fn solid_mesh(self) -> Mesh {
        let mut m = self.mesh();
        m.remove_attribute(Mesh::ATTRIBUTE_COLOR);
        let _ = m.generate_tangents();
        m
    }
}

/// Reduce a scanned mesh to about `target` triangles, keeping its UVs.
pub fn simplify(mesh: &Mesh, target: usize) -> Option<Mesh> {
    let VertexAttributeValues::Float32x3(pos) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)? else { return None };
    let idx: Vec<u32> = mesh.indices()?.iter().map(|i| i as u32).collect();
    let bytes: Vec<u8> = pos.iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
    let adapter = meshopt::VertexDataAdapter::new(&bytes, 12, 0).ok()?;
    let out = meshopt::simplify(&idx, &adapter, target * 3, 0.08, meshopt::SimplifyOptions::None, None);
    debug!("simplified {} triangles to {} (wanted {target})", idx.len() / 3, out.len() / 3);
    // Drop the vertices nothing refers to any more.
    let mut remap = vec![u32::MAX; pos.len()];
    let mut keep = vec![];
    let new: Vec<u32> = out
        .iter()
        .map(|&i| {
            if remap[i as usize] == u32::MAX {
                remap[i as usize] = keep.len() as u32;
                keep.push(i as usize);
            }
            remap[i as usize]
        })
        .collect();
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, keep.iter().map(|&i| pos[i]).collect::<Vec<_>>());
    if let Some(VertexAttributeValues::Float32x3(a)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, keep.iter().map(|&i| a[i]).collect::<Vec<_>>());
    }
    if let Some(VertexAttributeValues::Float32x2(a)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, keep.iter().map(|&i| a[i]).collect::<Vec<_>>());
    }
    m.insert_indices(Indices::U32(new));
    let _ = m.generate_tangents();
    Some(m)
}

// ---------------------------------------------------------------- trees

fn sway_at(y: f32) -> f32 {
    (y / 16.0).max(0.0).powf(1.6)
}

pub struct Tree {
    pub wood: Mesh,
    pub leaves: Mesh,
}

fn limb(b: &mut Build, rng: &mut Rng, from: Vec3, dir: Vec3, len: f32, r: f32, lift: f32, sides: u32) -> Vec<Vec3> {
    let n = 5;
    let mut p = from;
    let mut d = dir.normalize();
    let mut path = vec![];
    for i in 0..=n {
        let t = i as f32 / n as f32;
        path.push((p, r * (1.0 - 0.8 * t)));
        d = (d + Vec3::new(rng.range(-0.22, 0.22), rng.range(-0.12, 0.16) + lift, rng.range(-0.22, 0.22))).normalize();
        p += d * len / n as f32;
    }
    let sways: Vec<f32> = path.iter().map(|q| sway_at(q.0.y)).collect();
    b.tube(&path, sides, Vec2::new((r * 6.0).max(0.3).ceil(), 0.6), |i| [0.0, sways[i], 0.5, 1.0]);
    path.into_iter().map(|q| q.0).collect()
}

/// Oak or beech: heavy trunk, spreading limbs, a crown of leaf sprays.
/// `first` is how far up the trunk the lowest limb starts, 0 to 1.
pub fn broadleaf(seed: u64, height: f32, first: f32, far: bool) -> Tree {
    let mut rng = Rng::new(seed);
    let (mut wood, mut leaves) = (Build::default(), Build::default());
    let sides = if far { 5 } else { 10 };
    let r = height * 0.021;
    let mut trunk = vec![(Vec3::new(0., -0.6, 0.), r * 1.9), (Vec3::new(0., 0.15, 0.), r * 1.35)];
    let mut p = Vec3::new(0., 0.8, 0.);
    for i in 0..7 {
        trunk.push((p, r * (1.1 - 0.12 * i as f32)));
        p += Vec3::new(rng.range(-0.25, 0.25), height * 0.12, rng.range(-0.25, 0.25));
    }
    wood.tube(&trunk, sides, Vec2::new(2.0, 0.45), |i| [0.0, sway_at(trunk[i].0.y), 0.5, 1.0]);
    let centre = Vec3::new(0.0, height * 0.55, 0.0);
    let limbs = 9;
    for i in 0..limbs {
        let t = first + (0.98 - first) * i as f32 / limbs as f32;
        let x = t * (trunk.len() - 1) as f32;
        let from = trunk[x as usize].0.lerp(trunk[(x as usize + 1).min(trunk.len() - 1)].0, x.fract());
        let a = i as f32 * 2.4 + rng.range(-0.4, 0.4);
        let dir = Vec3::new(a.cos(), 0.25 + t * 0.7, a.sin());
        let len = height * (0.42 - 0.22 * t) * rng.range(0.85, 1.2);
        let path = limb(&mut wood, &mut rng, from, dir, len, r * (0.62 - 0.3 * t), 0.04, sides / 2 + 1);
        for j in 0..5 {
            let q = path[(j + 1).min(path.len() - 1)];
            let b = a + if j % 2 == 0 { 0.9 } else { -0.9 } + rng.range(-0.4, 0.4);
            let d2 = Vec3::new(b.cos(), rng.range(-0.1, 0.5), b.sin());
            let l2 = len * rng.range(0.32, 0.5);
            let tips = if far {
                vec![q, q + d2 * l2 * 0.5, q + d2 * l2]
            } else {
                limb(&mut wood, &mut rng, q, d2, l2, r * 0.16, 0.0, 3)
            };
            let cards = if far { 3 } else { 9 };
            for _ in 0..cards {
                let at = tips[1 + rng.index(tips.len() - 1)]
                    + Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.4, 0.4), rng.range(-0.5, 0.5));
                let size = if far { rng.range(1.9, 2.6) } else { rng.range(1.0, 1.6) };
                let c = b + rng.range(-1.6, 1.6);
                let along = Vec3::new(c.cos(), rng.range(-0.55, 0.35), c.sin()).normalize() * size;
                let across = along.cross(Vec3::new(rng.range(-0.6, 0.6), 1.0, rng.range(-0.6, 0.6))).normalize() * size;
                leaves.card(at - along * 0.3, along, across, centre, sway_at(at.y), rng.f());
            }
        }
    }
    let mut wood = wood.mesh();
    let _ = wood.generate_tangents();
    Tree { wood, leaves: leaves.mesh() }
}

/// Fir or spruce: straight mast with drooping whorls.
pub fn conifer(seed: u64, height: f32, far: bool) -> Tree {
    let mut rng = Rng::new(seed);
    let (mut wood, mut leaves) = (Build::default(), Build::default());
    let r = height * 0.014;
    let trunk: Vec<(Vec3, f32)> = (0..8)
        .map(|i| {
            let t = i as f32 / 7.0;
            (Vec3::new(rng.range(-0.06, 0.06), -0.5 + t * height, rng.range(-0.06, 0.06)), r * (1.25 - 1.2 * t))
        })
        .collect();
    wood.tube(&trunk, if far { 5 } else { 9 }, Vec2::new(2.0, 0.45), |i| [0.0, sway_at(trunk[i].0.y), 0.5, 1.0]);
    let whorls = if far { 13 } else { 26 };
    for i in 0..whorls {
        let t = i as f32 / whorls as f32;
        let y = height * (0.2 + 0.79 * t);
        let len = height * 0.2 * (1.0 - t).powf(0.75) + 0.5;
        let n = if far { 4 } else { 6 };
        for k in 0..n {
            let a = i as f32 * 1.3 + k as f32 * std::f32::consts::TAU / n as f32 + rng.range(-0.3, 0.3);
            let dir = Vec3::new(a.cos(), -0.32 + 0.45 * t + rng.range(-0.1, 0.1), a.sin()).normalize() * len * rng.range(0.8, 1.15);
            let side = dir.cross(Vec3::Y).normalize();
            let roll = rng.range(-0.5, 0.5);
            let across = (side * roll.cos() + Vec3::Y * roll.sin()) * len * if far { 0.95 } else { 0.62 };
            let centre = Vec3::new(0.0, y - len * 0.6, 0.0);
            leaves.card(Vec3::new(0.0, y, 0.0), dir, across, centre, sway_at(y), rng.f());
        }
    }
    let mut wood = wood.mesh();
    let _ = wood.generate_tangents();
    Tree { wood, leaves: leaves.mesh() }
}

// ---------------------------------------------------------------- painted textures

pub struct Canvas {
    pub n: usize,
    pub px: Vec<[f32; 4]>,
}

impl Canvas {
    pub fn new(n: usize, bg: [f32; 3]) -> Self {
        Self { n, px: vec![[bg[0], bg[1], bg[2], 0.0]; n * n] }
    }

    /// Paint a leaf from `base` along `dir` (unit square, y down).
    fn leaf(&mut self, base: Vec2, dir: Vec2, wide: f32, lobes: f32, rgb: Vec3) {
        let n = self.n as f32;
        let len = dir.length();
        let (d, side) = (dir / len, dir.perp() / len);
        let mid = base + dir * 0.5;
        let r = len * 0.75;
        let clampi = |v: f32| (v * n).clamp(0.0, n - 1.0) as usize;
        for y in clampi(mid.y - r)..=clampi(mid.y + r) {
            for x in clampi(mid.x - r)..=clampi(mid.x + r) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / n - base;
                let (u, v) = (p.dot(d) / len, p.dot(side) / len);
                if !(0.0..=1.0).contains(&u) {
                    continue;
                }
                let half = wide * (std::f32::consts::PI * u.powf(0.8)).sin().max(0.0) * (1.0 + lobes * (u * 26.0).sin());
                let edge = (half - v.abs()) * len * n;
                if edge <= 0.0 {
                    continue;
                }
                let vein = (1.0 - (v.abs() * 40.0).min(1.0)) * 0.22;
                let rib = (((u * 9.0 - v.abs() * 7.0).fract() - 0.5).abs() * 2.0).powi(6) * 0.12;
                let shade = 0.82 + 0.3 * (v / wide.max(0.01)).clamp(-1.0, 1.0) * 0.5 + vein + rib;
                let c = rgb * shade;
                let q = &mut self.px[y * self.n + x];
                let a = edge.min(1.0);
                *q = [q[0] + (c.x - q[0]) * a, q[1] + (c.y - q[1]) * a, q[2] + (c.z - q[2]) * a, q[3].max(a)];
            }
        }
    }

    pub fn image(self, srgb: bool, repeat: bool) -> Image {
        let data = self.px.iter().flatten().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8).collect();
        let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
        let mut i = Image::new(
            Extent3d { width: self.n as u32, height: self.n as u32, depth_or_array_layers: 1 },
            TextureDimension::D2, data, format, RenderAssetUsages::default(),
        );
        i.sampler = sampler(repeat);
        add_mips(&mut i);
        i
    }
}

pub fn sampler(repeat: bool) -> ImageSampler {
    let mode = if repeat { ImageAddressMode::Repeat } else { ImageAddressMode::ClampToEdge };
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: mode, address_mode_v: mode, address_mode_w: mode,
        mag_filter: ImageFilterMode::Linear, min_filter: ImageFilterMode::Linear, mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    })
}

/// A spray of small leaves on a forked twig, growing up the image.
pub fn leaf_spray(seed: u64, lobes: f32) -> Image {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(512, [0.16, 0.25, 0.07]);
    let twig = Vec3::new(0.2, 0.14, 0.08);
    c.leaf(Vec2::new(0.5, 1.0), Vec2::new(0.0, -0.9), 0.008, 0.0, twig);
    let mut stems = vec![(Vec2::new(0.5, 0.95), Vec2::new(0.0, -0.8))];
    for i in 0..6 {
        let y = 0.86 - i as f32 * 0.12;
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let d = Vec2::new(s * rng.range(0.26, 0.4), -rng.range(0.12, 0.26)) * (1.0 - i as f32 * 0.08);
        c.leaf(Vec2::new(0.5, y), d, 0.014, 0.0, twig);
        stems.push((Vec2::new(0.5, y), d));
    }
    for (base, d) in stems {
        for k in 0..9 {
            let t = 0.2 + 0.8 * k as f32 / 8.0;
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            let dir = (d.normalize() + d.normalize().perp() * s * rng.range(0.5, 1.2)).normalize() * rng.range(0.10, 0.155);
            let g = rng.range(0.75, 1.25);
            let rgb = Vec3::new(rng.range(0.20, 0.33), rng.range(0.34, 0.44), rng.range(0.06, 0.12)) * g;
            c.leaf(base + d * t, dir, rng.range(0.2, 0.27), lobes, rgb);
        }
    }
    c.image(true, false)
}

/// Rosettes of long glossy leaves, as laurel and rhododendron have.
pub fn laurel_spray(seed: u64) -> Image {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(512, [0.10, 0.17, 0.06]);
    c.leaf(Vec2::new(0.5, 1.0), Vec2::new(0.0, -0.7), 0.012, 0.0, Vec3::new(0.2, 0.17, 0.09));
    for (at, size) in [(Vec2::new(0.27, 0.66), 0.27), (Vec2::new(0.73, 0.62), 0.27), (Vec2::new(0.5, 0.42), 0.36)] {
        c.leaf(Vec2::new(0.5, 0.9), at - Vec2::new(0.5, 0.9), 0.012, 0.0, Vec3::new(0.2, 0.17, 0.09));
        for k in 0..9 {
            // Outer leaves first, the young upright ones last and palest.
            let t = k as f32 / 8.0;
            let a = (1.0 - t) * 2.1 * if k % 2 == 0 { 1.0 } else { -1.0 } + rng.range(-0.15, 0.15);
            let dir = Vec2::new(a.sin(), -a.cos()) * size * rng.range(0.8, 1.08);
            let rgb = Vec3::new(0.15 + 0.10 * t, 0.27 + 0.13 * t, 0.09 + 0.03 * t) * rng.range(0.85, 1.2);
            c.leaf(at, dir, 0.15, 0.0, rgb);
        }
    }
    c.image(true, false)
}

/// A mat of ivy, its three-pointed leaves hanging down the image.
pub fn ivy(seed: u64) -> Image {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(512, [0.07, 0.13, 0.05]);
    for i in 0..46 {
        // Lower leaves first, so that the ones above lap over them.
        let y = 0.80 - 0.74 * i as f32 / 46.0;
        let x = 0.5 + rng.range(-0.38, 0.38) * (1.0 - (y - 0.45).abs() * 0.8);
        let turn = rng.range(-0.6, 0.6f32);
        let size = rng.range(0.13, 0.2);
        let rgb = Vec3::new(rng.range(0.19, 0.34), rng.range(0.29, 0.40), rng.range(0.13, 0.19)) * rng.range(0.7, 1.25);
        for (a, l) in [(-0.95, 0.7), (0.95, 0.7), (0.0, 1.0)] {
            c.leaf(Vec2::new(x, y), Vec2::from_angle(std::f32::consts::FRAC_PI_2 + turn + a) * size * l, 0.27, 0.0, rgb);
        }
    }
    c.image(true, false)
}

/// A flat fir frond.
pub fn fir_frond(seed: u64) -> Image {
    let mut rng = Rng::new(seed);
    let mut c = Canvas::new(512, [0.08, 0.15, 0.07]);
    let mut stems = vec![(Vec2::new(0.5, 1.0), Vec2::new(0.0, -0.96))];
    for i in 0..22 {
        let t = i as f32 / 22.0;
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let l = 0.44 * (1.0 - t).powf(0.7) * rng.range(0.8, 1.1);
        stems.push((Vec2::new(0.5, 0.96 - t * 0.86), Vec2::new(s * l, -l * 0.55)));
    }
    for (base, d) in stems {
        c.leaf(base, d, 0.012, 0.0, Vec3::new(0.2, 0.13, 0.07));
        let n = (d.length() * 130.0) as i32;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let s = if k % 2 == 0 { 1.0 } else { -1.0 };
            let dir = (d.normalize() * 0.8 + d.normalize().perp() * s).normalize() * rng.range(0.035, 0.055);
            let tip = 0.8 + 0.5 * t;
            let rgb = Vec3::new(rng.range(0.08, 0.15), rng.range(0.20, 0.30), rng.range(0.08, 0.13)) * tip;
            c.leaf(base + d * t, dir, 0.075, 0.0, rgb);
        }
    }
    c.image(true, false)
}

/// Tiling ripple slopes in rg and height in b.
pub fn ripples() -> Image {
    const N: usize = 512;
    let mut rng = Rng::new(9);
    let waves: Vec<(f32, f32, f32, f32)> = (0..46)
        .map(|_| {
            let (kx, ky) = (rng.range(-11.0, 11.0).round(), rng.range(-11.0, 11.0).round());
            (kx, ky, rng.range(0.0, 6.28), 1.0 / (1.5 + kx.hypot(ky)))
        })
        .filter(|w| w.0 != 0.0 || w.1 != 0.0)
        .collect();
    let mut h = vec![0.0f32; N * N];
    for y in 0..N {
        for x in 0..N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            // Bend the domain so the sum does not read as plane waves.
            let u = u + 0.03 * (v * 12.566).sin();
            let v = v + 0.03 * (u * 18.85).sin();
            let s: f32 = waves.iter().map(|w| ((w.0 * u + w.1 * v) * 6.2832 + w.2).sin() * w.3).sum();
            h[y * N + x] = 1.0 - (s * 0.8).abs().min(1.0);
        }
    }
    let mut c = Canvas::new(N, [0.0; 3]);
    let at = |x: usize, y: usize| h[(y % N) * N + x % N];
    for y in 0..N {
        for x in 0..N {
            let dx = at(x + 1, y) - at(x + N - 1, y);
            let dy = at(x, y + 1) - at(x, y + N - 1);
            c.px[y * N + x] = [0.5 - dx * 3.2, 0.5 - dy * 3.2, at(x, y), 1.0];
        }
    }
    c.image(false, true)
}

/// Append box-filtered mips to an 8-bit 2D image. Alpha is lifted so distant foliage keeps its cover.
pub fn add_mips(img: &mut Image) {
    let (mut w, mut h) = (img.width() as usize, img.height() as usize);
    if img.texture_descriptor.mip_level_count != 1
        || !matches!(img.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb | TextureFormat::Rgba8Unorm)
    {
        return;
    }
    let Some(data) = img.data.as_mut() else { return };
    if data.len() != w * h * 4 {
        return;
    }
    let mut prev = data.clone();
    let mut levels = 1;
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut next = vec![0u8; nw * nh * 4];
        for y in 0..nh {
            for x in 0..nw {
                for ch in 0..4 {
                    let g = |a: usize, b: usize| prev[((y * 2 + b) * w + x * 2 + a) * 4 + ch] as u32;
                    let mut v = (g(0, 0) + g(1, 0) + g(0, 1) + g(1, 1)) / 4;
                    if ch == 3 {
                        v = (v * 115 / 100).min(255);
                    }
                    next[(y * nw + x) * 4 + ch] = v as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        prev = next;
        (w, h) = (nw, nh);
        levels += 1;
    }
    img.texture_descriptor.mip_level_count = levels;
}

/// Resample an equirectangular HDR into a cube map for the sky and ambient light.
pub fn sky_cube(src: &Image) -> Option<Image> {
    const N: usize = 128;
    let (w, h) = (src.width() as usize, src.height() as usize);
    let data = src.data.as_ref()?;
    if src.texture_descriptor.format != TextureFormat::Rgba32Float {
        return None;
    }
    let texel = |x: usize, y: usize, c: usize| {
        let o = ((y.min(h - 1) * w + x % w) * 4 + c) * 4;
        f32::from_le_bytes(data[o..o + 4].try_into().unwrap())
    };
    let mut out = Vec::with_capacity(N * N * 6 * 8);
    for face in 0..6 {
        for y in 0..N {
            for x in 0..N {
                let a = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let b = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
                let d = match face {
                    0 => Vec3::new(1., -b, -a),
                    1 => Vec3::new(-1., -b, a),
                    2 => Vec3::new(a, 1., b),
                    3 => Vec3::new(a, -1., -b),
                    4 => Vec3::new(a, -b, 1.),
                    _ => Vec3::new(-a, -b, -1.),
                }
                .normalize();
                let u = (d.z.atan2(d.x) / std::f32::consts::TAU + 0.5) * w as f32;
                let v = d.y.clamp(-1.0, 1.0).acos() / std::f32::consts::PI * h as f32;
                let (ux, vy) = (u as usize, v as usize);
                let (fu, fv) = (u.fract(), v.fract());
                for c in 0..4 {
                    let s = texel(ux, vy, c) * (1. - fu) * (1. - fv) + texel(ux + 1, vy, c) * fu * (1. - fv)
                        + texel(ux, vy + 1, c) * (1. - fu) * fv + texel(ux + 1, vy + 1, c) * fu * fv;
                    out.extend(half::f16::from_f32(s.min(40.0)).to_le_bytes());
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 6 },
        TextureDimension::D2, out, TextureFormat::Rgba16Float, RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    Some(img)
}

pub fn uv_scale(u: f32, v: f32) -> Affine2 {
    Affine2::from_scale(Vec2::new(u, v))
}
