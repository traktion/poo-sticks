//! Tollymore, or something like it: terrain, river, rocks, trees, bridges and undergrowth.
use crate::{Assets3, art::{self, Build}, bridges, hermitage};
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers, VisibilityRange},
    light::NotShadowCaster,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use sticks_sim::{Kind, River, SECTIONS, SolidKind, river::{Loc, Side, right_of}, rng::{Rng, noise}};

/// Seen by the main camera only.
pub const DETAIL: RenderLayers = RenderLayers::layer(1);
/// Seen by the main camera and by the water's mirror camera.
pub fn mirrored() -> RenderLayers {
    RenderLayers::from_layers(&[0, 1])
}

#[derive(Clone, Copy, ShaderType, Reflect, Debug, Default)]
pub struct WindUniform {
    pub strength: f32,
    pub tint_amount: f32,
    pub pad0: f32,
    pub pad1: f32,
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Default)]
pub struct WindExt {
    #[uniform(100)]
    pub wind: WindUniform,
}
impl MaterialExtension for WindExt {
    fn vertex_shader() -> ShaderRef {
        "shaders/foliage.wgsl".into()
    }
}
pub type Foliage = ExtendedMaterial<StandardMaterial, WindExt>;

#[derive(Asset, AsBindGroup, Reflect, Clone)]
pub struct TerrainExt {
    #[texture(101)]
    #[sampler(100)]
    pub moss_d: Handle<Image>,
    #[texture(102)]
    pub moss_n: Handle<Image>,
    #[texture(103)]
    pub peb_d: Handle<Image>,
    #[texture(104)]
    pub peb_n: Handle<Image>,
    #[texture(105)]
    pub leaf_d: Handle<Image>,
    #[texture(106)]
    pub leaf_n: Handle<Image>,
    #[texture(107)]
    pub rock_d: Handle<Image>,
    #[texture(108)]
    pub rock_n: Handle<Image>,
}
impl MaterialExtension for TerrainExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wgsl".into()
    }
}
pub type Terrain = ExtendedMaterial<StandardMaterial, TerrainExt>;

#[derive(Clone, Copy, ShaderType, Reflect, Debug, Default)]
pub struct WaterUniform {
    pub mirror_height: f32,
    pub rain: f32,
    pub flash: f32,
    pub mirror_on: f32,
}

#[derive(Asset, AsBindGroup, Reflect, Clone)]
pub struct WaterExt {
    #[uniform(100)]
    pub water: WaterUniform,
    #[texture(101)]
    #[sampler(102)]
    pub ripple: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    pub mirror: Handle<Image>,
}
impl MaterialExtension for WaterExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wgsl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}
pub type Water = ExtendedMaterial<StandardMaterial, WaterExt>;

/// Things other modules want to animate or reuse.
#[derive(Resource, Clone)]
pub struct WorldArt {
    pub foliage: Vec<Handle<Foliage>>,
    pub water: Handle<Water>,
    pub bark: Handle<StandardMaterial>,
    pub leaf_tex: Handle<Image>,
    pub spray: Handle<Foliage>,
    pub scales: Handle<Image>,
    /// Where the intro branch and the final nest are.
    pub start_nest: Vec3,
    pub home_tree: Vec3,
    pub home_nest: Vec3,
}

pub fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

pub fn yaw_quat(yaw: f32) -> Quat {
    Quat::from_rotation_y(-yaw)
}

fn terrain_weights(river: &River, p: Vec2, l: Loc, steep: f32) -> [f32; 4] {
    let over = l.d.abs() - river.width(l.s);
    let n = noise(p.x * 0.5, p.y * 0.5);
    // Shingle lines the slack water. Where the river runs hard, moss and rock come down to the edge.
    let strip = if matches!(SECTIONS[river.sample(l.s).section].kind, Kind::Gorge | Kind::Cascade | Kind::Rapids) { 0.55 } else { 1.1 };
    let pebble = (1.0 - (over - 0.3 * strip + n) / strip).clamp(0.0, 1.0);
    let rock = ((steep - 0.55) * 2.2).clamp(0.0, 1.0) * (1.0 - pebble);
    // Fallen leaves gather in drifts, thickest on the banks just above the water.
    let bank = 0.12 * (1.0 - (over - 4.0).abs() / 5.0).clamp(0.0, 1.0);
    let litter = ((noise(p.x * 0.16 + 40.0, p.y * 0.16) - 0.42 + bank) * 3.2).clamp(0.0, 1.0) * (1.0 - pebble) * (1.0 - rock);
    let wet = (1.0 - over / 0.7).clamp(0.0, 1.0);
    [pebble, litter, rock, wet]
}

fn terrain_vert(river: &River, b: &mut Build, p: Vec2, l: Loc, sink: f32) -> u32 {
    let h = |q: Vec2| river.ground(q, river.locate(q, l.s));
    let y = h(p);
    let e = 0.35;
    let (dx, dz) = ((h(p + Vec2::X * e) - y) / e, (h(p + Vec2::Y * e) - y) / e);
    let n = Vec3::new(-dx, 1.0, -dz).normalize();
    let w = terrain_weights(river, p, l, dx.hypot(dz));
    b.vert(v3(p, y - sink), n, p, w)
}

fn terrain_meshes(river: &River) -> Vec<Mesh> {
    let mut out = vec![];
    // The channel itself, following the river at fine resolution.
    let step = 0.5;
    let rows = (river.length / step) as usize;
    for start in (0..rows).step_by(80) {
        let mut b = Build::default();
        const ACROSS: usize = 29;
        for i in start..=(start + 80).min(rows) {
            let s = i as f32 * step;
            let edge = river.width(s) + 4.2;
            for j in 0..ACROSS {
                let t = j as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                let d = t * edge;
                let p = river.at(s, d);
                terrain_vert(river, &mut b, p, Loc { s, d }, 0.0);
            }
        }
        let n = b.pos.len() as u32 / ACROSS as u32;
        for i in 0..n - 1 {
            for j in 0..ACROSS as u32 - 1 {
                let a = i * ACROSS as u32 + j;
                b.quad(a, a + 1, a + ACROSS as u32 + 1, a + ACROSS as u32);
            }
        }
        out.push(b.mesh());
    }
    // The hillsides, on a coarser world grid.
    const CELL: f32 = 1.5;
    const N: i32 = 18;
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for s in &river.samples {
        lo = lo.min(s.pos);
        hi = hi.max(s.pos);
    }
    let size = CELL * N as f32;
    let (lo, hi) = (((lo - 50.0) / size).floor().as_ivec2(), ((hi + 50.0) / size).ceil().as_ivec2());
    for cy in lo.y..hi.y {
        for cx in lo.x..hi.x {
            let origin = Vec2::new(cx as f32, cy as f32) * size;
            let mid = river.locate_global(origin + size / 2.0);
            if river.at(mid.s, 0.0).distance(origin + size / 2.0) > 48.0 + size * 0.7 {
                continue;
            }
            let mut b = Build::default();
            let mut inside = vec![];
            for y in 0..=N {
                for x in 0..=N {
                    let p = origin + Vec2::new(x as f32, y as f32) * CELL;
                    let l = river.locate_global(p);
                    let over = l.d.abs() - river.width(l.s);
                    inside.push(over < 1.2);
                    terrain_vert(river, &mut b, p, l, if over < 3.4 { 0.5 } else { 0.0 });
                }
            }
            let w = N + 1;
            for y in 0..N {
                for x in 0..N {
                    let a = (y * w + x) as u32;
                    let q = [a, a + w as u32, a + w as u32 + 1, a + 1];
                    if q.iter().all(|&i| inside[i as usize]) {
                        continue;
                    }
                    b.quad(q[0], q[1], q[2], q[3]);
                }
            }
            if !b.idx.is_empty() {
                out.push(b.mesh());
            }
        }
    }
    out
}

fn water_meshes(river: &River) -> Vec<Mesh> {
    let step = 0.25;
    let rows = (river.length / step) as usize;
    const ACROSS: usize = 25;
    let mut out = vec![];
    for start in (0..rows).step_by(160) {
        let mut b = Build::default();
        for i in start..=(start + 160).min(rows) {
            let s = i as f32 * step;
            let q = *river.sample(s);
            let edge = river.width(s) + 0.5;
            let near = river.solids_near(s, 3.5);
            for j in 0..ACROSS {
                let d = (j as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0) * edge;
                let p = river.at(s, d);
                let l = Loc { s, d };
                let v = river.flow(p, l);
                let mut foam = q.foam * 0.75;
                let mut y = river.surface(s);
                for o in near {
                    let r = p - o.pos;
                    let t = Vec2::from_angle(q.heading);
                    let (along, side) = (r.dot(t), r.dot(t.perp()).abs());
                    // White water piles up in front of a rock and trails away behind it.
                    let ring = (1.0 - (r.length() - o.r) / 0.35).clamp(0.0, 1.0);
                    let tail = if along > 0.0 {
                        (1.0 - along / (o.r * 5.0)).max(0.0) * (1.0 - side / (o.r * 1.4)).max(0.0)
                    } else { 0.0 };
                    foam += (ring * 0.7 + tail) * (q.speed / 2.4).min(1.0);
                    if along < 0.0 {
                        y += 0.05 * q.speed * (1.0 - r.length() / (o.r * 2.2)).max(0.0);
                    }
                }
                for w in &river.whirls {
                    let k = (1.0 - p.distance(w.pos) / w.r).max(0.0);
                    y -= 0.22 * k * k;
                    foam += 0.35 * k;
                }
                y += 0.05 * q.foam * ((s * 2.1).sin() + (d * 2.7 + s).sin());
                let depth = (y - river.ground(p, l)).max(0.0);
                b.vert(v3(p, y), Vec3::Y, Vec2::new(s, d),
                    [foam.min(1.0), (v.length() / 4.0).min(1.0), (depth / 2.0).min(1.0), 1.0]);
            }
        }
        let n = b.pos.len() as u32 / ACROSS as u32;
        for i in 0..n - 1 {
            for j in 0..ACROSS as u32 - 1 {
                let a = i * ACROSS as u32 + j;
                b.quad(a, a + 1, a + ACROSS as u32 + 1, a + ACROSS as u32);
            }
        }
        b.smooth_normals();
        out.push(b.mesh());
    }
    out
}

/// The lower reach of the Spinkwee, tumbling in from the side.
fn side_water(river: &River) -> Mesh {
    const ACROSS: u32 = 9;
    let mut b = Build::default();
    let path = &river.side.path;
    let mut rows = 0;
    let mut run = 0.0;
    for w in path.windows(2) {
        let e = w[1] - w[0];
        let n = (e.length() / 0.5) as i32;
        for k in 0..n {
            let t = k as f32 / n as f32;
            let c = w[0] + e * t;
            let up = run + e.length() * t;
            let l = river.locate(c, river.side.s);
            if l.d < river.width(l.s) - 1.0 {
                continue;
            }
            for j in 0..ACROSS {
                let v = j as f32 / (ACROSS - 1) as f32 * 2.0 - 1.0;
                let p = c + e.normalize().perp() * v * (Side::HALF_WIDTH + 0.7);
                let steep = ((river.side.surface(up + 1.0) - river.side.surface(up)) / 0.24).clamp(0.0, 1.0);
                let step = (0.03 + 0.06 * steep) * (up * 2.3).sin();
                let foam = 0.15 + 0.45 * steep + 0.4 * noise(up * 0.9, v * 2.0);
                b.vert(v3(p, river.side.surface(up) + step), Vec3::Y, Vec2::new(-up, -v * 2.0), [foam, 0.5, 0.15, 1.0]);
            }
            rows += 1;
        }
        run += e.length();
    }
    for i in 0..rows - 1 {
        for j in 0..ACROSS - 1 {
            let a = i * ACROSS + j;
            b.quad(a, a + 1, a + ACROSS + 1, a + ACROSS);
        }
    }
    b.smooth_normals();
    b.mesh()
}

fn slab_mesh(len: f32, half: f32, rise: f32) -> Mesh {
    let mut b = Build::default();
    let mut rng = Rng::new(5);
    const N: u32 = 10;
    for i in 0..=N {
        for j in 0..=N {
            let (u, v) = (i as f32 / N as f32, j as f32 / N as f32 * 2.0 - 1.0);
            let edge = 1.0 - 0.12 * noise(i as f32 * 0.7, v.signum() * 5.0);
            let y = -0.12 + (rise + 0.12) * u + rng.range(-0.015, 0.015) - 0.1 * v.abs().powi(6);
            b.vert(Vec3::new(u * len, y, v * half * edge * 1.06), Vec3::Y, Vec2::new(u * len, v * half) * 0.5, [1.0; 4]);
        }
    }
    for i in 0..N {
        for j in 0..N {
            let a = i * (N + 1) + j;
            b.quad(a, a + 1, a + N + 2, a + N + 1);
        }
    }
    b.smooth_normals();
    // Skirts.
    let mut skirt = |a: u32, c: u32| {
        let (p, q) = (Vec3::from(b.pos[a as usize]), Vec3::from(b.pos[c as usize]));
        let down = Vec3::new(0.0, -1.4 - rise, 0.0);
        b.face([p + down, q + down, q, p], 0.5);
    };
    for k in 0..N {
        skirt(k * (N + 1) + N + 1, k * (N + 1));
        skirt(k * (N + 1) + N, (k + 1) * (N + 1) + N);
        skirt(N * (N + 1) + k + 1, N * (N + 1) + k);
    }
    b.solid_mesh()
}

/// A rhododendron or laurel: a mound of glossy leaves about a metre across, down to the ground.
fn shrub_mesh(seed: u64) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Build::default();
    let lobes: Vec<(Vec3, f32)> = (0..5)
        .map(|i| {
            let a = i as f32 * 2.4 + rng.range(-0.4, 0.4);
            let r = if i == 0 { 0.0 } else { rng.range(0.35, 0.6) };
            (Vec3::new(a.cos() * r, rng.range(0.25, 0.75), a.sin() * r), rng.range(0.42, 0.62))
        })
        .collect();
    for i in 0..130 {
        let (c, size) = lobes[i % lobes.len()];
        let (a, h) = (rng.range(0.0, 6.3f32), rng.range(-0.6, 1.0f32));
        let ring = (1.0 - h * h).max(0.0).sqrt();
        let n = Vec3::new(a.cos() * ring, h, a.sin() * ring);
        let along = (n + Vec3::new(rng.range(-0.5, 0.5), rng.range(-0.7, 0.2), rng.range(-0.5, 0.5))).normalize_or(Vec3::Y) * rng.range(0.34, 0.5);
        let across = along.cross(Vec3::new(rng.range(-0.5, 0.5), 1.0, rng.range(-0.5, 0.5))).normalize_or(Vec3::X) * 0.4;
        b.card(c + n * size * rng.range(0.5, 0.9), along, across, Vec3::Y * 0.1, 0.02, rng.f());
    }
    b.mesh()
}

/// A patch of loose cobbles about two metres long, x along the stream.
fn cobble_mesh(seed: u64) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Build::default();
    for _ in 0..55 {
        let (a, out) = (rng.range(0.0, 6.3f32), rng.f().sqrt());
        let r = rng.range(0.05, 0.15) * (1.15 - 0.5 * out);
        let first = b.pos.len();
        let turn = Quat::from_euler(EulerRot::XYZ, rng.range(-0.3, 0.3), rng.range(0.0, 6.3), rng.range(-0.3, 0.3));
        b.ellipsoid(Vec3::new(a.cos() * out * 1.3, r * 0.35, a.sin() * out * 0.75), Vec3::new(r * rng.range(1.0, 1.5), r * 0.7, r), turn, 5);
        let (k, warm) = (rng.range(0.55, 1.5), rng.range(-0.05, 0.12));
        let shift = rng.f() * 4.0;
        for i in first..b.pos.len() {
            b.col[i] = [k * (1.0 + warm), k, k * (1.0 - warm), 1.0];
            b.uv[i] = [b.uv[i][0] * 0.09 + shift, b.uv[i][1] * 0.09 + shift];
        }
    }
    let mut m = b.mesh();
    let _ = m.generate_tangents();
    m
}

fn log_mesh(len: f32, r: f32, seed: u64) -> Mesh {
    let mut rng = Rng::new(seed);
    let mut b = Build::default();
    let path: Vec<(Vec3, f32)> = (0..=8)
        .map(|i| {
            let t = i as f32 / 8.0;
            (Vec3::new((t - 0.5) * len, rng.range(-0.04, 0.04) * len.min(2.0), rng.range(-0.04, 0.04) * len.min(2.0)),
             if i == 0 || i == 8 { r * 0.25 } else { r * rng.range(0.85, 1.05) })
        })
        .collect();
    b.tube(&path, 9, Vec2::new(1.0, 0.8), |_| [1.0; 4]);
    b.solid_mesh()
}

/// Scanned rocks, measured so that they can be fitted to the simulation's cylinders.
pub struct Rock {
    pub near: Handle<Mesh>,
    pub far: Handle<Mesh>,
    pub mat: Handle<StandardMaterial>,
    pub radius: f32,
    pub top: f32,
    pub bottom: f32,
}

pub fn rock_paths() -> Vec<(String, usize)> {
    [("rock_moss_set_01", 6usize), ("rock_moss_set_02", 7)]
        .iter()
        .flat_map(|&(n, c)| (0..c).map(move |i| (format!("polyhaven/{n}/{n}.gltf"), i)))
        .collect()
}

pub struct Kit<'a> {
    pub meshes: &'a mut Assets<Mesh>,
    pub mats: &'a mut Assets<StandardMaterial>,
    pub images: &'a mut Assets<Image>,
    pub foliage: &'a mut Assets<Foliage>,
    pub terrain: &'a mut Assets<Terrain>,
    pub water: &'a mut Assets<Water>,
}

#[derive(Component)]
pub struct Reed;

pub fn build(commands: &mut Commands, kit: Kit, a: &Assets3, mirror: Handle<Image>, river: &River) -> WorldArt {
    let mut rng = Rng::new(77);
    let wind = |strength, tint_amount| WindExt { wind: WindUniform { strength, tint_amount, ..default() } };

    // --- ground and water
    let terrain = kit.terrain.add(Terrain {
        base: StandardMaterial { reflectance: 0.3, ..default() },
        extension: TerrainExt {
            moss_d: a.tex("forrest_ground_01", 0), moss_n: a.tex("forrest_ground_01", 1),
            peb_d: a.tex("ganges_river_pebbles", 0), peb_n: a.tex("ganges_river_pebbles", 1),
            leaf_d: a.tex("forest_leaves_03", 0), leaf_n: a.tex("forest_leaves_03", 1),
            rock_d: a.tex("mossy_rock", 0), rock_n: a.tex("mossy_rock", 1),
        },
    });
    for m in terrain_meshes(river) {
        commands.spawn((Mesh3d(kit.meshes.add(m)), MeshMaterial3d(terrain.clone()), mirrored(), NotShadowCaster));
    }
    let water = kit.water.add(Water {
        base: StandardMaterial { alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() },
        extension: WaterExt {
            water: WaterUniform { mirror_on: 1.0, ..default() },
            ripple: kit.images.add(art::ripples()),
            mirror,
        },
    });
    for m in water_meshes(river).into_iter().chain([side_water(river)]) {
        commands.spawn((Mesh3d(kit.meshes.add(m)), MeshMaterial3d(water.clone()), DETAIL, NotShadowCaster));
    }

    // --- shared materials
    let mut pbr = |name: &str, tint: Color, uv: f32| {
        kit.mats.add(StandardMaterial {
            base_color: tint,
            base_color_texture: Some(a.tex(name, 0)),
            normal_map_texture: Some(a.tex(name, 1)),
            metallic_roughness_texture: Some(a.tex(name, 2)),
            occlusion_texture: Some(a.tex(name, 2)),
            perceptual_roughness: 1.0,
            uv_transform: art::uv_scale(uv, uv),
            ..default()
        })
    };
    let bark = pbr("bark_brown_02", Color::srgb(0.8, 0.78, 0.72), 1.0);
    let slab = pbr("mossy_rock", Color::srgb(0.75, 0.8, 0.7), 1.0);
    let wet_wood = pbr("pine_bark", Color::srgb(0.6, 0.55, 0.5), 1.0);

    let leaf_tex = kit.images.add(art::leaf_spray(3, 0.0));
    let oak_tex = kit.images.add(art::leaf_spray(8, 0.16));
    let fir_tex = kit.images.add(art::fir_frond(4));
    let laurel_tex = kit.images.add(art::laurel_spray(5));
    let ivy_tex = kit.images.add(art::ivy(12));
    let mut leafy = |tex: &Handle<Image>, tint: Color, strength: f32| {
        kit.foliage.add(Foliage {
            base: StandardMaterial {
                base_color: tint,
                base_color_texture: Some(tex.clone()),
                alpha_mode: AlphaMode::AlphaToCoverage,
                cull_mode: None,
                perceptual_roughness: 0.65,
                reflectance: 0.25,
                ..default()
            },
            extension: wind(strength, 1.0),
        })
    };
    let beech = leafy(&leaf_tex, Color::srgb(1.0, 1.0, 0.95), 1.0);
    let oak = leafy(&oak_tex, Color::srgb(0.95, 0.95, 0.9), 1.0);
    let fir = leafy(&fir_tex, Color::srgb(1.0, 1.05, 1.0), 1.0);
    let laurel = leafy(&laurel_tex, Color::srgb(0.95, 1.0, 0.95), 0.5);
    let ivy = leafy(&ivy_tex, Color::srgb(0.95, 1.0, 0.95), 0.4);
    let mut woody = |name: &str, tint: Color| {
        kit.foliage.add(Foliage {
            base: StandardMaterial {
                base_color: tint,
                base_color_texture: Some(a.tex(name, 0)),
                normal_map_texture: Some(a.tex(name, 1)),
                metallic_roughness_texture: Some(a.tex(name, 2)),
                perceptual_roughness: 1.0,
                ..default()
            },
            extension: wind(1.0, 0.25),
        })
    };
    let oak_bark = woody("bark_brown_02", Color::srgb(0.72, 0.74, 0.62));
    let fir_bark = woody("pine_bark", Color::srgb(0.7, 0.62, 0.55));

    // --- rocks
    let rocks: Vec<Rock> = a
        .rocks
        .iter()
        .map(|(h, mat)| {
            let m = kit.meshes.get(h).expect("rocks are loaded before the world is built");
            let bb = m.compute_aabb_from_positions();
            let near = art::simplify(m, 2600);
            let far = art::simplify(m, 500);
            Rock {
                near: near.map(|m| kit.meshes.add(m)).unwrap_or(h.clone()),
                far: far.map(|m| kit.meshes.add(m)).unwrap_or(h.clone()),
                mat: mat.clone(),
                radius: (bb.1.x - bb.0.x + bb.1.z - bb.0.z) / 4.0,
                top: bb.1.y,
                bottom: bb.0.y,
            }
        })
        .collect();
    // Sets a rock so that it stands `top` above `base`, measured along `up`, and reaches at least `root` below.
    let set_rock = |commands: &mut Commands, rock: &Rock, base: Vec3, up: Vec3, size: Vec2, top: f32, root: f32, yaw: f32| {
        let k = size * 1.08 / rock.radius;
        let ky = (top / rock.top).max(k.y * 0.55).min(k.y * 1.5).max((top + root) / (rock.top - rock.bottom));
        let t = Transform::from_translation(base + up * (top - rock.top * ky))
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(yaw))
            .with_scale(Vec3::new(k.x, ky, k.y));
        commands.spawn((Mesh3d(rock.near.clone()), MeshMaterial3d(rock.mat.clone()), t, mirrored(), VisibilityRange::abrupt(0.0, 22.0)));
        commands.spawn((Mesh3d(rock.far.clone()), MeshMaterial3d(rock.mat.clone()), t, mirrored(), NotShadowCaster, VisibilityRange::abrupt(22.0, 120.0)));
    };
    let place_rock = |commands: &mut Commands, rock: &Rock, p: Vec2, surface: f32, r: f32, top: f32, yaw: f32| {
        set_rock(commands, rock, v3(p, surface), Vec3::Y, Vec2::splat(r), top, 0.3 * r, yaw);
    };
    // Which way the ground faces over the breadth of a rock.
    let lie = |p: Vec2, s: f32, r: f32| {
        let h = |o: Vec2| river.ground(p + o, river.locate(p + o, s));
        Vec3::new(h(Vec2::NEG_X * r) - h(Vec2::X * r), 2.0 * r, h(Vec2::NEG_Y * r) - h(Vec2::Y * r)).normalize()
    };
    let sticks: Vec<Handle<Mesh>> = (0..5).map(|i| kit.meshes.add(log_mesh(2.0, 0.06, 20 + i))).collect();
    let mut log_spans: HashMap<usize, (Vec2, Vec2, f32)> = HashMap::default();
    for o in &river.solids {
        let surface = river.surface(o.s);
        match o.kind {
            SolidKind::Rock => {
                let rock = &rocks[(o.seed * rocks.len() as f32) as usize % rocks.len()];
                // Under the water it stands on a broader footing that goes down into the bed.
                let bed = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter()
                    .map(|e| { let p = o.pos + *e * o.r; river.ground(p, river.locate(p, o.s)) })
                    .fold(f32::MAX, f32::min);
                let crest = surface - 0.06;
                // The two overlap deeply, so that they read as one stone.
                let root = 0.25 + 0.6 * (crest - bed).max(0.0);
                set_rock(commands, rock, v3(o.pos, surface), Vec3::Y, Vec2::splat(o.r), o.top, root, o.seed * 40.0);
                if crest - bed > 0.12 {
                    let foot = &rocks[(o.seed * 53.0) as usize % rocks.len()];
                    set_rock(commands, foot, v3(o.pos, crest), Vec3::Y, Vec2::splat(o.r * 1.3), 0.0, crest - bed + 0.15, o.seed * 40.0 + 1.0);
                }
            }
            // Built with the bridges, below.
            SolidKind::SteppingStone | SolidKind::Pier => {}
            SolidKind::Dam => {
                for k in 0..6 {
                    let yaw = river.sample(o.s).heading + std::f32::consts::FRAC_PI_2 + rng.range(-0.7, 0.7);
                    let t = Transform::from_translation(v3(o.pos, surface - 0.35 + k as f32 * 0.15))
                        .with_rotation(yaw_quat(yaw) * Quat::from_rotation_z(rng.range(-0.35, 0.35)))
                        .with_scale(Vec3::new(rng.range(0.6, 1.0), 1.0, 1.0));
                    commands.spawn((Mesh3d(sticks[k % 5].clone()), MeshMaterial3d(wet_wood.clone()), t, mirrored()));
                }
            }
            SolidKind::Log => {
                let e = log_spans.entry(river.sample(o.s).section).or_insert((o.pos, o.pos, surface));
                e.1 = o.pos;
            }
        }
    }
    for (p, q, y) in log_spans.values() {
        let d = *q - *p;
        let m = kit.meshes.add(log_mesh(d.length() + 1.4, 0.34, 3));
        commands.spawn((
            Mesh3d(m), MeshMaterial3d(bark.clone()), mirrored(),
            Transform::from_translation(v3((*p + *q) / 2.0, y - 0.05)).with_rotation(yaw_quat(d.y.atan2(d.x))),
        ));
    }
    for r in &river.ramps {
        commands.spawn((
            Mesh3d(kit.meshes.add(slab_mesh(r.len, r.half_width, r.rise))), MeshMaterial3d(slab.clone()), mirrored(),
            Transform::from_translation(v3(r.pos, r.base)).with_rotation(yaw_quat(r.heading)),
        ));
    }
    // Boulders along the banks.
    let mut s = 1.0;
    while s < river.length - 1.0 {
        for side in [-1.0f32, 1.0] {
            let kind = SECTIONS[river.sample(s).section].kind;
            let rocky = match kind { Kind::Meadow | Kind::Finish => 0.25, Kind::Gorge | Kind::Cascade => 1.0, _ => 0.7 };
            // The Hermitage has a cliff there instead.
            let cliff = side == river.hermitage.d.signum() && (s - river.hermitage.s).abs() < 8.0;
            if rng.chance(rocky) {
                let d = side * (river.width(s) + if cliff { rng.range(-0.1, 0.4) } else { rng.range(-0.1, 1.7) });
                let p = river.at(s, d);
                let l = Loc { s, d };
                let r = rng.range(0.25, 1.0) * if rocky >= 1.0 { 1.25 } else { 1.0 };
                let g = river.ground(p, l);
                // Bedded into the slope, not sticking out of it.
                let (rock, top) = (&rocks[rng.index(rocks.len())], r * rng.range(0.3, 0.7));
                set_rock(commands, rock, v3(p, g), lie(p, s, r * 0.8), Vec2::splat(r), top, 0.45 * r, rng.range(0.0, 6.3));
            }
        }
        s += rng.range(0.9, 2.2);
    }

    // --- the Hermitage
    let cell = hermitage::build(river);
    let rubble = kit.mats.add(StandardMaterial {
        base_color_texture: Some(a.tex("mossy_rock", 0)),
        normal_map_texture: Some(a.tex("mossy_rock", 1)),
        metallic_roughness_texture: Some(a.tex("mossy_rock", 2)),
        perceptual_roughness: 1.0,
        reflectance: 0.3,
        ..default()
    });
    let planks = kit.mats.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.93, 0.74),
        base_color_texture: Some(a.tex("bark_brown_02", 0)),
        normal_map_texture: Some(a.tex("bark_brown_02", 1)),
        perceptual_roughness: 0.95,
        reflectance: 0.2,
        ..default()
    });
    let iron = kit.mats.add(StandardMaterial { base_color: Color::srgb(0.07, 0.065, 0.06), perceptual_roughness: 0.7, ..default() });
    // --- bridges
    let dark_timber = kit.mats.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.52, 0.47),
        ..kit.mats.get(&planks).expect("just made").clone()
    });
    let span = |commands: &mut Commands, meshes: &mut Assets<Mesh>, s: f32, parts: Vec<(Mesh, &Handle<StandardMaterial>)>| {
        let t = Transform::from_translation(v3(river.at(s, 0.0), river.surface(s))).with_rotation(yaw_quat(river.sample(s).heading));
        for (mesh, mat) in parts {
            commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), mirrored(), t));
        }
        t
    };
    for br in &river.bridges {
        let (masonry, leaves) = bridges::stone_bridge(river.width(br.s), br);
        let t = span(commands, kit.meshes, br.s, vec![(masonry, &rubble)]);
        if let Some(m) = leaves {
            commands.spawn((Mesh3d(kit.meshes.add(m)), MeshMaterial3d(ivy.clone()), mirrored(), t));
        }
    }
    let (pier, timber) = bridges::footbridge(river);
    span(commands, kit.meshes, river.footbridge_s, vec![(pier, &rubble), (timber, &dark_timber)]);
    let blocks = bridges::stepping_stones(river);
    commands.spawn((Mesh3d(kit.meshes.add(blocks)), MeshMaterial3d(rubble.clone()), mirrored(), Transform::default()));

    let here = Transform::from_translation(cell.origin);
    for (mesh, mat) in [(cell.stone, &rubble), (cell.cliff, &rubble), (cell.timber, &planks), (cell.iron, &iron)] {
        commands.spawn((Mesh3d(kit.meshes.add(mesh)), MeshMaterial3d(mat.clone()), mirrored(), here));
    }
    for (mesh, mat) in [(cell.ivy, &ivy), (cell.bushes, &beech)] {
        commands.spawn((Mesh3d(kit.meshes.add(mesh)), MeshMaterial3d(mat.clone()), mirrored(), here));
    }
    for (p, y, r, top, yaw) in cell.boulders {
        place_rock(commands, &rocks[(yaw * 97.0) as usize % rocks.len()], p, y, r, top, yaw);
    }
    let built_on = |p: Vec2, l: Loc| {
        (river.footbridge_s - l.s).abs() < 2.5 && l.d.abs() < 14.0
            || river.bridges.iter().any(|b| (b.s - l.s).abs() < 5.0 && l.d.abs() < 14.0)
            || (l.s - river.hermitage.s).abs() < 11.0 && l.d * river.hermitage.d > 0.0 && l.d.abs() < river.width(l.s) + 8.0
            || p.distance(river.side.path[0]) < 70.0 && river.side.locate(p).0 < 3.2
    };

    // --- trees
    let start_s = 8.0;
    let (start, _) = river.start();
    let start_d = river.width(start_s) + 1.6;
    let start_tree = river.at(start_s, start_d);
    let home_s = river.finish_s + 7.0;
    let home = river.at(home_s, river.width(home_s) + 3.2);
    struct Kinded { near: art::Tree, far: art::Tree, leaf: Handle<Foliage>, bark: Handle<Foliage> }
    let kinds: Vec<Kinded> = (0..8)
        .map(|i| {
            // The last is the storybook oak at each end of the river, with a clear trunk to climb.
            let h = [15.0, 18.0, 13.0, 9.0, 21.0, 24.0, 17.0, 21.0][i];
            let conifer = (4..7).contains(&i);
            let make = |far| if conifer { art::conifer(100 + i as u64, h, far) } else { art::broadleaf(100 + i as u64, h, if i == 7 { 0.5 } else { 0.32 }, far) };
            Kinded {
                near: make(false), far: make(true),
                leaf: if conifer { fir.clone() } else if i % 2 == 0 || i == 7 { oak.clone() } else { beech.clone() },
                bark: if conifer { fir_bark.clone() } else { oak_bark.clone() },
            }
        })
        .collect();
    type TreeKit = (Handle<Mesh>, Handle<Mesh>, Handle<Mesh>, Handle<Mesh>, Handle<Foliage>, Handle<Foliage>);
    let kinds: Vec<TreeKit> = kinds
        .into_iter()
        .map(|k| (kit.meshes.add(k.near.wood), kit.meshes.add(k.near.leaves), kit.meshes.add(k.far.wood), kit.meshes.add(k.far.leaves), k.bark, k.leaf))
        .collect();
    let plant = |commands: &mut Commands, k: usize, p: Vec3, yaw: f32, scale: f32| {
        let (w, l, fw, fl, bark, leaf) = &kinds[k];
        let t = Transform::from_translation(p).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::splat(scale));
        let near = VisibilityRange { start_margin: 0.0..0.0, end_margin: 30.0..36.0, use_aabb: false };
        let far = VisibilityRange { start_margin: 30.0..36.0, end_margin: 105.0..115.0, use_aabb: false };
        commands.spawn((Mesh3d(w.clone()), MeshMaterial3d(bark.clone()), t, mirrored(), near.clone()));
        commands.spawn((Mesh3d(l.clone()), MeshMaterial3d(leaf.clone()), t, mirrored(), near));
        commands.spawn((Mesh3d(fw.clone()), MeshMaterial3d(bark.clone()), t, mirrored(), far.clone(), NotShadowCaster));
        commands.spawn((Mesh3d(fl.clone()), MeshMaterial3d(leaf.clone()), t, mirrored(), far, NotShadowCaster));
    };
    let mut planted: Vec<Vec2> = vec![start_tree, home, cell.tree];
    let ground3 = |p: Vec2| v3(p, river.ground(p, river.locate_global(p)));
    plant(commands, 7, ground3(start_tree), 1.0, 1.0);
    plant(commands, 7, ground3(home), 2.0, 1.0);
    plant(commands, 1, ground3(cell.tree) - Vec3::Y * 0.1, 0.6, 0.95);
    let scale = river.length / 1170.0;
    for _ in 0..(5200.0 * scale) as u32 {
        let s = rng.range(0.0, river.length);
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let off = 1.4 + 34.0 * rng.f().powf(1.35);
        let kind = SECTIONS[river.sample(s).section].kind;
        if kind == Kind::Meadow && off < 11.0 && !rng.chance(0.06) {
            continue;
        }
        let p = river.at(s, side * (river.width(s) + off));
        let l = river.locate_global(p);
        if l.d.abs() < river.width(l.s) + 1.2 || built_on(p, l) || p.distance(home) < 8.0 || p.distance(start_tree) < 6.0 {
            continue;
        }
        let gap = if off < 6.0 { 4.2 } else { 3.4 };
        if planted.iter().rev().take(5000).any(|q| q.distance_squared(p) < gap * gap) {
            continue;
        }
        planted.push(p);
        // Broadleaves by the water and conifers up the slopes, in drifts. Seen from the air, the mountain
        // side of the river (the right bank) is nearly all conifers and the other mostly broadleaves.
        let mountain = if l.d > 0.0 { 0.13 } else { -0.13 };
        let coniferous = noise(p.x * 0.03 + 7.0, p.y * 0.03) + off * 0.012 + mountain > 0.62;
        let k = if coniferous { 4 + rng.index(3) } else { rng.index(4) };
        plant(commands, k, ground3(p) - Vec3::Y * 0.1, rng.range(0.0, 6.3), rng.range(0.75, 1.15));
    }

    // Shrubs crowd the banks and lean out over the edge of the water.
    let shrubs: Vec<Handle<Mesh>> = (0..4).map(|i| kit.meshes.add(shrub_mesh(60 + i))).collect();
    let mut dice = Rng::new(1842);
    let mut s = 4.0;
    while s < river.length - 4.0 {
        for side in [-1.0f32, 1.0] {
            let (size, off, k, yaw) = (dice.range(0.8, 1.9), dice.range(0.0, 1.8), dice.index(4), dice.range(0.0, 6.3));
            let thick = noise(s * 0.05 + side * 30.0, 2.0) * 1.3 - if SECTIONS[river.sample(s).section].kind == Kind::Meadow { 0.45 } else { 0.05 };
            let p = river.at(s, side * (river.width(s) + 0.5 + size * 0.75 + off));
            if !dice.chance(thick.clamp(0.0, 1.0)) || built_on(p, river.locate_global(p)) || p.distance(home) < 5.0 || p.distance(start_tree) < 4.0 {
                continue;
            }
            commands.spawn((
                Mesh3d(shrubs[k].clone()), MeshMaterial3d(laurel.clone()), mirrored(),
                Transform::from_translation(ground3(p) - Vec3::Y * 0.15).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::new(size, size * 0.85, size)),
                VisibilityRange { start_margin: 0.0..0.0, end_margin: 55.0..65.0, use_aabb: false },
            ));
        }
        s += dice.range(1.4, 2.8);
    }

    // Shelves of mossy bedrock slope into the fast water, and cobbles collect along the edges.
    let cobbles: Vec<Handle<Mesh>> = (0..4).map(|i| kit.meshes.add(cobble_mesh(80 + i))).collect();
    let mut s = 3.0;
    while s < river.length - 3.0 {
        let q = river.sample(s);
        let (shelf, bar) = match SECTIONS[q.section].kind {
            Kind::Gorge | Kind::Cascade => (0.55, 0.3),
            Kind::Rapids => (0.4, 0.45),
            Kind::Shallows => (0.1, 0.9),
            _ => (0.12, 0.3),
        };
        for side in [-1.0f32, 1.0] {
            let (r, k, tilt, back) = (dice.range(0.9, 1.7), dice.index(rocks.len()), dice.range(0.08, 0.24), dice.range(0.0, 0.5));
            let p = river.at(s, side * (q.w + r * 0.8 + back));
            if dice.chance(shelf) && !built_on(p, river.locate_global(p)) {
                let rock = &rocks[k];
                let long = dice.range(1.5, 2.3);
                // Long ways on to the stream, whatever the tilt of the bank.
                let up = lie(p, s, r).lerp(Vec3::Y, tilt).normalize();
                let along = Quat::from_rotation_arc(Vec3::Y, up).inverse() * v3(Vec2::from_angle(q.heading), 0.0);
                let base = v3(p, river.ground(p, river.locate(p, s)));
                set_rock(commands, rock, base, up, Vec2::new(r * long, r), dice.range(0.15, 0.35), 0.45 * r, (-along.z).atan2(along.x));
            }
            let (k, over, size) = (dice.index(4), dice.range(-0.5, 0.9), dice.range(0.8, 1.4));
            let (at, d) = (s + dice.range(-0.8, 0.8), side * (q.w + over));
            let p = river.at(at, d);
            if dice.chance(bar) {
                let y = river.ground(p, Loc { s: at, d });
                commands.spawn((
                    Mesh3d(cobbles[k].clone()), MeshMaterial3d(rubble.clone()), DETAIL, NotShadowCaster,
                    Transform::from_translation(v3(p, y)).with_rotation(yaw_quat(q.heading)
                        * Quat::from_rotation_x(if over > 0.3 { side * -0.25 } else { side * -0.1 })).with_scale(Vec3::splat(size)),
                    VisibilityRange::abrupt(0.0, 28.0),
                ));
            }
        }
        s += dice.range(1.6, 2.8);
    }

    // --- undergrowth
    let mut fern_mat = |tint: Color| {
        kit.foliage.add(Foliage {
            base: StandardMaterial {
                base_color: tint, base_color_texture: Some(a.fern_tex.clone()),
                cull_mode: None, perceptual_roughness: 0.8, reflectance: 0.2, ..default()
            },
            extension: wind(0.5, 0.8),
        })
    };
    let fern = fern_mat(Color::srgb(0.85, 0.95, 0.75));
    let ferns: Vec<Handle<Mesh>> = a
        .ferns
        .iter()
        .map(|h| {
            // Give the scanned plant wind weights: stiff at the crown, loose at the tips.
            let mut m = kit.meshes.get(h).expect("ferns are loaded").clone();
            let pos: Vec<[f32; 3]> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec();
            let col: Vec<[f32; 4]> = pos.iter().map(|p| {
                let r = p[0].hypot(p[2]);
                [r * 0.9, r * 0.12, noise(p[0] * 9.0, p[2] * 9.0), 1.0]
            }).collect();
            m.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
            kit.meshes.add(m)
        })
        .collect();
    for _ in 0..(5200.0 * scale) as u32 {
        let s = rng.range(0.0, river.length);
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let off = 0.7 + 9.0 * rng.f().powf(1.7);
        let p = river.at(s, side * (river.width(s) + off));
        if noise(p.x * 0.4, p.y * 0.4) < 0.42 || built_on(p, river.locate_global(p)) {
            continue;
        }
        let k = rng.index(ferns.len());
        commands.spawn((
            Mesh3d(ferns[k].clone()), MeshMaterial3d(fern.clone()), DETAIL, NotShadowCaster,
            Transform::from_translation(ground3(p)).with_rotation(Quat::from_rotation_y(rng.range(0.0, 6.3)))
                .with_scale(Vec3::splat(rng.range(1.0, 2.1))),
            VisibilityRange { start_margin: 0.0..0.0, end_margin: 24.0..30.0, use_aabb: false },
        ));
    }
    for (i, t) in cell.ferns.into_iter().enumerate() {
        commands.spawn((Mesh3d(ferns[i % ferns.len()].clone()), MeshMaterial3d(fern.clone()), DETAIL, NotShadowCaster, t));
    }
    // Trailing water plants.
    let mut reed = Build::default();
    for i in 0..26 {
        let a = i as f32 * 2.4;
        let r = 0.85 * (i as f32 / 26.0).sqrt();
        let at = Vec3::new(a.cos() * r - 0.3, 0.02 + 0.002 * i as f32, a.sin() * r);
        reed.card(at, Vec3::new(rng.range(0.7, 1.1), 0.03, rng.range(-0.15, 0.15)), Vec3::Z * 0.32, Vec3::new(0.0, -4.0, 0.0), 0.02, rng.f());
    }
    let reed = kit.meshes.add(reed.mesh());
    for w in &river.weeds {
        let q = river.sample(w.s);
        commands.spawn((
            Mesh3d(reed.clone()), MeshMaterial3d(fir.clone()), DETAIL, NotShadowCaster, Reed,
            Transform::from_translation(v3(w.pos, q.h)).with_rotation(yaw_quat(q.heading)).with_scale(Vec3::new(w.r, 1.0, w.r)),
        ));
    }
    // The beaver's lodge.
    if let Some(b) = sticks_sim::creatures::populate(river).iter().find(|c| c.kind == sticks_sim::CreatureKind::Beaver) {
        for i in 0..70 {
            let a = i as f32 * 2.4;
            let h = i as f32 / 70.0;
            let r = 1.7 * (1.0 - h).sqrt();
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            commands.spawn((
                Mesh3d(sticks[i % 5].clone()), MeshMaterial3d(wet_wood.clone()), mirrored(),
                Transform::from_translation(b.home + out * r + Vec3::Y * (h * 1.3 - 0.1))
                    .with_rotation(Quat::from_rotation_arc(Vec3::X, (out.cross(Vec3::Y) + Vec3::Y * rng.range(-0.1, 0.5) - out * 0.4).normalize())),
            ));
        }
    }

    for (i, k) in kinds.iter().enumerate() {
        let n = |h: &Handle<Mesh>| kit.meshes.get(h).and_then(|m| m.indices()).map_or(0, |i| i.len() / 3);
        debug!("tree {i}: near {} + {}, far {} + {} triangles", n(&k.0), n(&k.1), n(&k.2), n(&k.3));
    }
    debug!("{} trees", planted.len());

    // --- the two branches the story hangs on
    let nest_limb = |commands: &mut Commands, meshes: &mut Assets<Mesh>, tree: Vec3, tip: Vec3, seed: u64| {
        let from = Vec3::new(tree.x, tip.y - 1.0, tree.z);
        let mut b = Build::default();
        let mut leaves = Build::default();
        let mut rng = Rng::new(seed);
        let path: Vec<(Vec3, f32)> = (0..=8)
            .map(|i| {
                let t = i as f32 / 8.0;
                let mut p = from.lerp(tip, t);
                p.y += 0.35 * (t * std::f32::consts::PI).sin();
                (p - tree, 0.15 * (1.0 - 0.72 * t))
            })
            .collect();
        b.tube(&path, 9, Vec2::new(1.0, 0.7), |_| [0.0, 0.02, 0.5, 1.0]);
        for _ in 0..34 {
            let q = path[2 + rng.index(7)].0;
            let c = rng.range(0.0, 6.3);
            let along = Vec3::new(c.cos(), rng.range(-0.5, 0.4), c.sin()) * rng.range(0.6, 0.95);
            // Keep the space above the tip clear for the actor.
            if q.distance(tip - tree) < 1.2 { continue; }
            leaves.card(q, along, along.cross(Vec3::Y).normalize() * 0.8, path[4].0 - Vec3::Y * 2.0, 0.03, rng.f());
        }
        let mut wood = b.mesh();
        let _ = wood.generate_tangents();
        commands.spawn((Mesh3d(meshes.add(wood)), MeshMaterial3d(oak_bark.clone()), mirrored(), Transform::from_translation(tree)));
        commands.spawn((Mesh3d(meshes.add(leaves.mesh())), MeshMaterial3d(oak.clone()), mirrored(), Transform::from_translation(tree)));
    };
    let start_nest = v3(start, river.surface(start_s) + 4.6);
    nest_limb(commands, kit.meshes, ground3(start_tree), start_nest, 1);
    let to_water = -right_of(river.sample(home_s).heading);
    let home_tree = ground3(home);
    let home_nest = home_tree + v3(to_water * 2.6, 4.4);
    nest_limb(commands, kit.meshes, home_tree, home_nest, 2);

    // Rain and other fullscreen meshes must not be culled; they are added by `fx`.
    let _ = NoFrustumCulling;
    WorldArt {
        foliage: vec![beech, oak.clone(), laurel, fir, oak_bark, fir_bark, fern],
        water, bark, leaf_tex, spray: oak, scales: crate::coats::scales(kit.images).colour, start_nest, home_tree, home_nest,
    }
}

trait Aabb3 {
    fn compute_aabb_from_positions(&self) -> (Vec3, Vec3);
}
impl Aabb3 for Mesh {
    fn compute_aabb_from_positions(&self) -> (Vec3, Vec3) {
        let pos = self.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap_or(&[]);
        pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(Vec3::from(*p)), b.max(Vec3::from(*p))))
    }
}
