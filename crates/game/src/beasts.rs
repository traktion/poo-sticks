//! Crows, trout, dogs, beavers, the otter and the robin. Sculpted forms with painted coats, animated in code.
use crate::{Phase, Sim, art::Build, coats::{self, Coat}, world::{mirrored, yaw_quat}};
use bevy::prelude::*;
use sticks_sim::{CreatureKind, CreatureState, Mode, rng::Rng};

#[derive(Component)]
pub struct Beast(usize);
#[derive(Component)]
pub struct Robin;
/// The robin on its way home after setting somebody down.
pub struct Parting {
    from: Vec3,
    yaw: f32,
    age: f32,
}
#[derive(Component, Clone, Copy)]
pub enum Part {
    Wing(f32),
    Leg(f32),
    Tail,
}

fn ball(b: &mut Build, at: [f32; 3], r: [f32; 3], tilt: f32) {
    b.ellipsoid(Vec3::from(at), Vec3::from(r), Quat::from_rotation_z(tilt), 14);
}

/// A body lofted through (x, y, half height) rings, facing +x, with one coat map wrapped round it.
fn loft(b: &mut Build, rings: &[(f32, f32, f32)]) {
    let path: Vec<(Vec3, f32)> = rings.iter().map(|r| (Vec3::new(r.0, r.1, 0.0), r.2)).collect();
    // Catmull-Rom between rings gives a smooth silhouette.
    let mut fine = vec![];
    for i in 0..path.len() - 1 {
        let g = |k: i32| path[(i as i32 + k).clamp(0, path.len() as i32 - 1) as usize];
        for j in 0..5 {
            let t = j as f32 / 5.0;
            let cr = |a: f32, b: f32, c: f32, d: f32| 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
            let (a, b0, c, d) = (g(-1), g(0), g(1), g(2));
            fine.push((
                Vec3::new(cr(a.0.x, b0.0.x, c.0.x, d.0.x), cr(a.0.y, b0.0.y, c.0.y, d.0.y), 0.0),
                cr(a.1, b0.1, c.1, d.1).max(0.004),
            ));
        }
    }
    fine.push(*path.last().unwrap());
    let first = b.pos.len();
    b.tube(&fine, 20, Vec2::ONE, |_| [1.0; 4]);
    let (x0, x1) = (rings[0].0, rings[rings.len() - 1].0);
    for i in first..b.pos.len() {
        let p = b.pos[i];
        b.uv[i][1] = fine[(i - first) / 21].0.x;
        b.uv[i][1] = (b.uv[i][1] - x0) / (x1 - x0);
        // A little irregularity stops it looking turned on a lathe.
        let k = 0.004 * ((p[0] * 31.0).sin() + (p[1] * 43.0 + p[2] * 37.0).sin());
        for a in 0..3 {
            b.pos[i][a] += b.nor[i][a] * k;
        }
    }
}

/// Hair: copies of the skin, each a little further out, with fewer strands reaching each one.
fn hair(skin: &Build, length: f32) -> Mesh {
    const LAYERS: u32 = 7;
    let mut o = Build::default();
    let mut rng = Rng::new(5);
    let comb: Vec<f32> = skin.pos.iter().map(|_| rng.range(0.85, 1.15)).collect();
    for l in 1..=LAYERS {
        let k = l as f32 / LAYERS as f32;
        // The material keeps what is above one half, so this is the share of strands this long.
        let alpha = 0.5 / (0.30 + 0.62 * k);
        let base = o.pos.len() as u32;
        for i in 0..skin.pos.len() {
            let n = Vec3::from(skin.nor[i]);
            // Swept back towards the tail, and hanging a little.
            let lie = n + Vec3::new(-0.75, -0.25, 0.0) * k;
            let shade = 0.62 + 0.5 * k;
            o.vert(Vec3::from(skin.pos[i]) + lie * length * k * comb[i], n, skin.uv[i].into(), [shade, shade, shade, alpha]);
        }
        o.idx.extend(skin.idx.iter().map(|i| i + base));
    }
    let mut m = o.mesh();
    let _ = m.generate_tangents();
    m
}

/// A gently cambered blade carrying a painted wing.
fn wing(span: f32, chord: f32, z: f32) -> Mesh {
    let mut b = Build::default();
    const N: u32 = 8;
    for i in 0..=N {
        let x = i as f32 / N as f32;
        for k in 0..=4 {
            let v = k as f32 / 4.0;
            let camber = 0.05 * (1.0 - (2.0 * v - 0.8).powi(2)) * (1.0 - 0.6 * x) - 0.06 * x * x;
            let sweep = -0.35 * x * x * chord;
            b.vert(Vec3::new(chord * (0.45 - 1.25 * v) + sweep, camber * chord * 2.0, x * span * z), Vec3::Y, Vec2::new(x, v), [1.0; 4]);
        }
    }
    for i in 0..N {
        for k in 0..4 {
            let a = i * 5 + k;
            b.quad(a, a + 1, a + 6, a + 5);
        }
    }
    b.smooth_normals();
    if z > 0.0 {
        b.nor.iter_mut().for_each(|n| *n = [-n[0], -n[1], -n[2]]);
    }
    for n in &mut b.nor {
        if n[1] < 0.0 {
            *n = [-n[0], -n[1], -n[2]];
        }
    }
    b.solid_mesh()
}

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, images: &mut Assets<Image>, sim: &Sim) {
    let mut skin = |c: &Coat, tint: Color, rough: f32, gloss: f32| {
        mats.add(StandardMaterial {
            base_color: tint, base_color_texture: Some(c.colour.clone()), normal_map_texture: Some(c.relief.clone()), perceptual_roughness: rough,
            reflectance: gloss, ..default()
        })
    };
    let w = Color::WHITE;
    let plain = coats::plain(images);
    let scaly = coats::scales(images);
    let (crow_c, trout_c, beaver_c, otter_c, robin_c) =
        (coats::crow(images), coats::trout(images), coats::beaver(images), coats::otter(images), coats::robin(images));
    let kennel: Vec<(Coat, [Color; 3])> = (0..4).map(|k| coats::dog(images, k)).collect();
    let black = skin(&crow_c, w, 0.38, 0.65);
    let trout = skin(&trout_c, w, 0.22, 0.6);
    let brown = skin(&beaver_c, w, 0.6, 0.4);
    let otter = skin(&otter_c, w, 0.5, 0.45);
    let olive = skin(&robin_c, w, 0.8, 0.3);
    let brown_trim = skin(&plain, Color::srgb(0.34, 0.235, 0.16), 0.6, 0.4);
    let otter_trim = skin(&plain, Color::srgb(0.34, 0.25, 0.18), 0.5, 0.4);
    let tail_skin = skin(&scaly, Color::srgb(0.16, 0.13, 0.12), 0.45, 0.5);
    let fin = skin(&plain, Color::srgb(0.62, 0.45, 0.18), 0.3, 0.5);
    let dogs: Vec<[Handle<StandardMaterial>; 4]> = kennel
        .iter()
        .map(|(c, t)| [skin(c, w, 0.75, 0.3), skin(&plain, t[0], 0.8, 0.3), skin(&plain, t[1], 0.8, 0.3), skin(&plain, t[2], 0.8, 0.3)])
        .collect();
    let mut furry = |c: &Coat, tint: Color| {
        mats.add(StandardMaterial {
            base_color: tint, base_color_texture: Some(c.colour.clone()), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: 0.85,
            reflectance: 0.25, cull_mode: None, ..default()
        })
    };
    let dog_hair: Vec<[Handle<StandardMaterial>; 2]> = kennel.iter().map(|(c, t)| [furry(c, w), furry(&plain, t[2])]).collect();
    let (beaver_hair, otter_hair) = (furry(&beaver_c, w), furry(&otter_c, w));
    let mut feathers = |dark: Vec3, pale: Vec3, rough: f32| {
        let t = coats::wing(images, dark, pale);
        mats.add(StandardMaterial {
            base_color_texture: Some(t), alpha_mode: AlphaMode::Mask(0.5), perceptual_roughness: rough, cull_mode: None, double_sided: true, ..default()
        })
    };
    let crow_feather = feathers(Vec3::new(0.028, 0.03, 0.05), Vec3::new(0.09, 0.08, 0.16), 0.4);
    let robin_feather = feathers(Vec3::new(0.26, 0.20, 0.12), Vec3::new(0.48, 0.38, 0.24), 0.8);
    let mut coat = |r: f32, g: f32, b: f32, rough: f32| mats.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, ..default() });
    let dark = coat(0.03, 0.03, 0.03, 0.12);
    let tongue = coat(0.80, 0.30, 0.32, 0.35);
    let teeth = coat(0.85, 0.50, 0.15, 0.4);

    // Hair is grown from the same skin it covers.
    let mut both = |length: f32, f: &dyn Fn(&mut Build)| {
        let mut b = Build::default();
        f(&mut b);
        let h = hair(&b, length);
        (meshes.add(b.solid_mesh()), meshes.add(h))
    };
    let swimmer = |b: &mut Build, k: f32, blunt: f32| {
        loft(b, &[(-0.5 * k, -0.02, 0.05 * k), (-0.3 * k, 0.0, 0.15 * k * blunt), (0.0, 0.0, 0.17 * k * blunt), (0.24 * k, 0.03 * k, 0.12 * k),
            (0.4 * k, 0.08 * k, 0.11 * k), (0.52 * k, 0.07 * k, 0.075 * k), (0.6 * k, 0.05 * k, 0.03 * k)]);
    };
    let (beaver, beaver_fur) = both(0.045, &|b| swimmer(b, 0.95, 1.25));
    let (otter_m, otter_fur) = both(0.02, &|b| swimmer(b, 0.85, 0.75));
    let (dog, dog_fur) = both(0.05, &|b| {
        loft(b, &[(-0.42, 0.5, 0.06), (-0.34, 0.5, 0.14), (-0.1, 0.48, 0.145), (0.14, 0.48, 0.175), (0.28, 0.56, 0.13), (0.38, 0.68, 0.10),
            (0.46, 0.74, 0.112), (0.53, 0.745, 0.088), (0.58, 0.715, 0.062), (0.66, 0.70, 0.054), (0.72, 0.69, 0.035), (0.735, 0.69, 0.012)]);
    });
    let (dog_tail, dog_tail_fur) = both(0.07, &|b| loft(b, &[(-0.4, 0.22, 0.008), (-0.3, 0.14, 0.03), (-0.12, 0.05, 0.035), (0.04, 0.0, 0.035)]));

    let mut mesh = |f: &dyn Fn(&mut Build)| {
        let mut b = Build::default();
        f(&mut b);
        meshes.add(b.solid_mesh())
    };
    let crow = mesh(&|b| {
        loft(b, &[(-0.34, 0.0, 0.012), (-0.2, 0.0, 0.04), (0.0, 0.0, 0.085), (0.13, 0.02, 0.07), (0.2, 0.05, 0.055), (0.26, 0.05, 0.035), (0.31, 0.035, 0.014), (0.37, 0.02, 0.003)]);
    });
    let crow_trim = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            ball(b, [0.245, 0.07, 0.038 * z], [0.008, 0.008, 0.006], 0.0);
            let hip = Vec3::new(0.02, -0.06, 0.03 * z);
            b.tube(&[(hip, 0.012), (hip + Vec3::new(0.01, -0.09, 0.0), 0.006)], 6, Vec2::ONE, |_| [1.0; 4]);
            for t in [-0.03f32, 0.0, 0.03] {
                b.tube(&[(hip + Vec3::new(0.01, -0.09, 0.0), 0.005), (hip + Vec3::new(0.055, -0.10, t), 0.003)], 5, Vec2::ONE, |_| [1.0; 4]);
            }
        }
    });
    let crow_tail = mesh(&|b| b.face([Vec3::new(-0.14, 0.0, 0.045), Vec3::new(-0.14, 0.0, -0.045), Vec3::new(-0.42, -0.01, -0.10), Vec3::new(-0.42, -0.01, 0.10)], 3.0));
    let fish = mesh(&|b| {
        loft(b, &[(-0.24, 0.0, 0.015), (-0.12, 0.0, 0.035), (0.04, 0.0, 0.06), (0.16, 0.0, 0.045), (0.24, 0.0, 0.01)]);
    });
    let fins = mesh(&|b| {
        for s in [1.0f32, -1.0] {
            b.face([Vec3::new(-0.24, 0.0, 0.0), Vec3::new(-0.36, 0.09 * s, 0.0), Vec3::new(-0.33, 0.02 * s, 0.0), Vec3::new(-0.24, 0.0, 0.0)], 1.0);
        }
        b.face([Vec3::new(-0.05, 0.05, 0.0), Vec3::new(-0.1, 0.12, 0.0), Vec3::new(0.0, 0.11, 0.0), Vec3::new(0.05, 0.055, 0.0)], 1.0);
    });
    let small_ears = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            ball(b, [0.34, 0.165, 0.068 * z], [0.028, 0.034, 0.018], 0.0);
        }
    });
    let beaver_tail = mesh(&|b| ball(b, [-0.2, 0.0, 0.0], [0.2, 0.018, 0.1], 0.0));
    let buck_teeth = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            ball(b, [0.553, 0.005, 0.009 * z], [0.006, 0.022, 0.008], 0.0);
        }
    });
    let otter_tail = mesh(&|b| loft(b, &[(-0.45, 0.0, 0.01), (-0.2, 0.0, 0.035), (0.05, 0.0, 0.05)]));
    let dog_ears = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            b.ellipsoid(Vec3::new(0.43, 0.73, 0.118 * z), Vec3::new(0.06, 0.105, 0.02), Quat::from_rotation_x(-0.25 * z) * Quat::from_rotation_z(0.2), 12);
        }
    });
    let lolling = mesh(&|b| ball(b, [0.665, 0.625, 0.012], [0.045, 0.012, 0.024], -0.55));
    let nose = mesh(&|b| {
        ball(b, [0.735, 0.705, 0.0], [0.024, 0.02, 0.026], 0.0);
        for z in [-1.0f32, 1.0] {
            ball(b, [0.553, 0.785, 0.055 * z], [0.017, 0.017, 0.013], 0.0);
        }
    });
    let small_eyes = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            ball(b, [0.46, 0.14, 0.075 * z], [0.014, 0.014, 0.014], 0.0);
        }
        ball(b, [0.575, 0.055, 0.0], [0.02, 0.018, 0.025], 0.0);
    });
    let leg = mesh(&|b| b.tube(&[(Vec3::ZERO, 0.065), (Vec3::new(-0.02, -0.2, 0.0), 0.045), (Vec3::new(0.0, -0.44, 0.0), 0.032), (Vec3::new(0.05, -0.48, 0.0), 0.03)], 8, Vec2::ONE, |_| [1.0; 4]));
    let robin_m = mesh(&|b| {
        loft(b, &[(-0.15, 0.0, 0.006), (-0.07, 0.0, 0.022), (0.0, 0.0, 0.046), (0.05, 0.03, 0.038), (0.085, 0.045, 0.028), (0.105, 0.043, 0.008), (0.125, 0.04, 0.002)]);
        b.tube(&[(Vec3::new(0.0, -0.03, 0.01), 0.004), (Vec3::new(0.0, -0.09, 0.01), 0.003)], 5, Vec2::ONE, |_| [1.0; 4]);
        b.tube(&[(Vec3::new(0.0, -0.03, -0.01), 0.004), (Vec3::new(0.0, -0.09, -0.01), 0.003)], 5, Vec2::ONE, |_| [1.0; 4]);
    });
    let robin_eyes = mesh(&|b| {
        for z in [-1.0f32, 1.0] {
            ball(b, [0.083, 0.055, 0.025 * z], [0.005, 0.005, 0.005], 0.0);
        }
    });
    let crow_wing = [meshes.add(wing(0.5, 0.2, -1.0)), meshes.add(wing(0.5, 0.2, 1.0))];
    let robin_wing = [meshes.add(wing(0.15, 0.07, -1.0)), meshes.add(wing(0.15, 0.07, 1.0))];

    let layers = mirrored();
    for (i, c) in sim.0.creatures.iter().enumerate() {
        commands.spawn((Beast(i), Transform::from_translation(c.home), Visibility::default())).with_children(|p| {
            let mut add = |m: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform, part: Option<Part>| {
                let mut e = p.spawn((Mesh3d(m.clone()), MeshMaterial3d(mat.clone()), t, layers.clone()));
                if let Some(part) = part {
                    e.insert(part);
                }
            };
            let id = Transform::IDENTITY;
            match c.kind {
                CreatureKind::Crow => {
                    add(&crow, &black, id, None);
                    add(&crow_trim, &dark, id, None);
                    add(&crow_tail, &crow_feather, id, None);
                    for (k, z) in [-1.0f32, 1.0].iter().enumerate() {
                        add(&crow_wing[k], &crow_feather, Transform::from_xyz(0.06, 0.04, 0.05 * z), Some(Part::Wing(*z)));
                    }
                }
                CreatureKind::Trout => {
                    add(&fish, &trout, id, None);
                    add(&fins, &fin, id, None);
                }
                CreatureKind::Beaver => {
                    add(&beaver, &brown, id, None);
                    add(&beaver_fur, &beaver_hair, id, None);
                    add(&small_ears, &brown_trim, id, None);
                    add(&small_eyes, &dark, id, None);
                    add(&buck_teeth, &teeth, id, None);
                    add(&beaver_tail, &tail_skin, Transform::from_xyz(-0.45, 0.0, 0.0), Some(Part::Tail));
                }
                CreatureKind::Otter => {
                    add(&otter_m, &otter, id, None);
                    add(&otter_fur, &otter_hair, id, None);
                    add(&small_ears, &otter_trim, Transform::from_scale(Vec3::splat(0.9)), None);
                    add(&small_eyes, &dark, Transform::from_scale(Vec3::splat(0.9)), None);
                    add(&otter_tail, &otter_trim, Transform::from_xyz(-0.38, 0.0, 0.0), Some(Part::Tail));
                }
                CreatureKind::Dog => {
                    let ([body, ear, sock, brush], [coat, tail_hair]) = (&dogs[c.breed % 4], &dog_hair[c.breed % 4]);
                    add(&dog, body, id, None);
                    add(&dog_fur, coat, id, None);
                    add(&dog_ears, ear, id, None);
                    add(&nose, &dark, id, None);
                    add(&lolling, &tongue, id, None);
                    add(&dog_tail, brush, Transform::from_xyz(-0.42, 0.55, 0.0), Some(Part::Tail));
                    add(&dog_tail_fur, tail_hair, Transform::from_xyz(-0.42, 0.55, 0.0), Some(Part::Tail));
                    for (k, (x, z)) in [(0.2, 0.1), (0.2, -0.1), (-0.32, 0.1), (-0.32, -0.1)].iter().enumerate() {
                        add(&leg, sock, Transform::from_xyz(*x, 0.46, *z), Some(Part::Leg(if k == 0 || k == 3 { 0.0 } else { 3.1 })));
                    }
                }
            }
        });
    }
    commands.spawn((Robin, Transform::default(), Visibility::Hidden)).with_children(|p| {
        p.spawn((Mesh3d(robin_m), MeshMaterial3d(olive), layers.clone()));
        p.spawn((Mesh3d(robin_eyes), MeshMaterial3d(dark), layers.clone()));
        for (k, z) in [-1.0f32, 1.0].iter().enumerate() {
            p.spawn((Mesh3d(robin_wing[k].clone()), MeshMaterial3d(robin_feather.clone()), Transform::from_xyz(0.02, 0.03, 0.03 * z), Part::Wing(*z), layers.clone()));
        }
    });
}

pub fn animate(
    sim: Res<Sim>, time: Res<Time>, phase: Res<State<Phase>>,
    mut beasts: Query<(&Beast, &mut Transform, &mut Visibility, &Children), Without<Part>>,
    mut parts: Query<(&Part, &mut Transform), Without<Robin>>,
    mut robin: Query<(&mut Transform, &mut Visibility, &Children), (With<Robin>, Without<Beast>, Without<Part>)>, mut parting: Local<Option<Parting>>,
) {
    let g = &sim.0;
    let t = time.elapsed_secs();
    for (b, mut tr, mut vis, kids) in &mut beasts {
        let c = &g.creatures[b.0];
        let near = (c.trigger_s - g.loc.s).abs() < 70.0 && c.state != CreatureState::Done;
        // Fish and swimmers stay out of sight until they come for you.
        let lurking = c.state == CreatureState::Waiting && matches!(c.kind, CreatureKind::Trout | CreatureKind::Otter);
        *vis = if near && !lurking { Visibility::Inherited } else { Visibility::Hidden };
        if !near {
            continue;
        }
        let l = g.river.locate(Vec2::new(c.pos.x, c.pos.z), c.trigger_s);
        let swimming = g.river.depth(l) > 0.3 && l.d.abs() < g.river.width(l.s);
        let mut p = c.pos;
        let mut tilt = 0.0;
        let mut roll = 0.0;
        match c.kind {
            CreatureKind::Dog if swimming => { p.y -= 0.36; tilt = 0.12; }
            CreatureKind::Dog if c.state == CreatureState::Leaving && c.t < 3.0 && c.t > 0.8 => roll = 0.35 * (t * 38.0).sin(),
            CreatureKind::Trout => {
                roll = 0.1 * (t * 9.0).sin();
                if c.leap > 0.0 {
                    // Nose up on the way out of the water, down on the way back in.
                    tilt = 1.0 * (1.0 - 2.0 * c.leap);
                    roll = 0.5 * (c.leap * 9.0).sin();
                }
            }
            CreatureKind::Beaver | CreatureKind::Otter => { p.y += 0.02 * (t * 3.0).sin(); tilt = 0.06; }
            CreatureKind::Crow => tilt = if c.state == CreatureState::Active { -0.5 } else if c.state == CreatureState::Leaving { 0.35 } else { 0.0 },
            _ => {}
        }
        if c.dazed > 0.0 {
            roll += 0.3 * (t * 34.0).sin();
        }
        let wag = if c.kind == CreatureKind::Trout { 0.25 * (t * if c.leap > 0.0 { 30.0 } else { 12.0 }).sin() } else { 0.0 };
        tr.scale = Vec3::splat(if c.kind == CreatureKind::Trout { 1.45 } else { 1.0 });
        tr.translation = p;
        tr.rotation = yaw_quat(c.yaw + wag) * Quat::from_rotation_z(tilt) * Quat::from_rotation_x(roll);
        for k in kids {
            let Ok((part, mut q)) = parts.get_mut(*k) else { continue };
            q.rotation = match part {
                Part::Wing(z) => {
                    let flap = match c.state {
                        CreatureState::Waiting => -0.1,
                        CreatureState::Active if c.t > 1.1 => -0.7,
                        _ => 0.75 * (t * 15.0).sin(),
                    };
                    let fold = if c.state == CreatureState::Waiting { 1.25 } else { 0.0 };
                    Quat::from_rotation_y(-z * fold) * Quat::from_rotation_x(z * flap)
                }
                Part::Leg(ph) => {
                    let moving = !(c.state == CreatureState::Waiting || c.state == CreatureState::Leaving && c.t < 3.0);
                    Quat::from_rotation_z(if moving { 0.6 * (t * 11.0 + ph).sin() } else { 0.0 })
                }
                Part::Tail => Quat::from_rotation_y(0.45 * (t * if c.kind == CreatureKind::Dog { 13.0 } else { 4.0 }).sin()),
            };
        }
    }

    for (mut tr, mut vis, kids) in &mut robin {
        let up = Vec3::new(0.0, 0.17, 0.0);
        // Whoever needs a lift. Only one is ever carried at a time.
        let who = g.sticks.iter().position(|s| s.mode == Mode::Robin);
        let playing = matches!(phase.get(), Phase::Play | Phase::Outro);
        if let Some(who) = who {
            let g = &g.sticks[who];
            let k = (g.robin_t / 0.25).min(1.0);
            let k = k * k * (3.0 - 2.0 * k);
            tr.translation = (g.pos + Vec3::new(4.0, 5.0, -3.0)).lerp(g.pos + up, k);
            tr.rotation = yaw_quat(g.yaw);
            *parting = Some(Parting { from: tr.translation, yaw: g.yaw, age: 0.0 });
        } else if let Some(p) = parting.as_mut() {
            // Its job done, it hovers a moment, then flies off ahead and up into the trees.
            p.age += time.delta_secs();
            let go = (p.age - 0.5).max(0.0);
            let turn = 0.55 * (go / 1.5).min(1.0);
            let ahead = Vec2::from_angle(p.yaw + turn * 0.6) * (0.9 * go * go).min(5.0 * go);
            tr.translation = p.from + Vec3::new(ahead.x, 0.25 * p.age.min(0.5) + 0.2 * go * go, ahead.y);
            tr.rotation = yaw_quat(p.yaw + turn) * Quat::from_rotation_z(0.5 * (go * 1.5).min(1.0)) * Quat::from_rotation_x(turn * 0.8);
            if p.age > 6.0 {
                *parting = None;
            }
        }
        *vis = if playing && parting.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        tr.scale = Vec3::splat(1.7);
        for c in kids {
            if let Ok((Part::Wing(z), mut q)) = parts.get_mut(*c) {
                q.rotation = Quat::from_rotation_x(z * 0.95 * (t * 42.0).sin());
            }
        }
    }
}
