//! The stick man and his fellow travellers: bent bark bodies, two paddling arms, legs for dry land and
//! twigs to lose.
use crate::{Sim, art::Build, world::{Foliage, WorldArt, mirrored, yaw_quat}};
use bevy::prelude::*;
use sticks_sim::{Mode, River, Stick, rng::Rng};

/// A moving part, and which stick it belongs to.
#[derive(Component)]
pub struct Part {
    who: usize,
    joint: Joint,
}
#[derive(Clone, Copy)]
enum Joint {
    Root,
    Body,
    Head,
    Arm(usize),
    Leg(f32),
}
#[derive(Component)]
pub struct TwigPart {
    who: usize,
    index: usize,
    /// Leaf count this mesh shows; the bare twig is 0 and always shown.
    leaf: u8,
}

/// Where cinematics want the stick, overriding the simulation.
#[derive(Resource, Default)]
pub struct Pose {
    pub act: Option<Act>,
}
#[derive(Clone, Copy)]
pub struct Act {
    pub pos: Vec3,
    pub yaw: f32,
    /// 0 lying flat, 1 upright.
    pub upright: f32,
    pub climb: f32,
    pub shiver: f32,
}

#[derive(Default, Clone)]
pub struct Smooth {
    pub upright: f32,
    pitch: f32,
    roll: f32,
    arm: [Vec2; 2],
    stride: f32,
}

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, foliage: &mut Assets<Foliage>, art: &WorldArt, sim: &Sim) {
    let mut b = Build::default();
    let mut rng = Rng::new(12);
    let bend = |x: f32| Vec3::new(x, 0.035 * (x * 5.0).sin() - 0.03 * x * x, 0.02 * (x * 7.0).cos());
    let body: Vec<(Vec3, f32)> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            let x = -0.45 + 0.9 * t;
            let knot = if i % 5 == 3 { 0.008 } else { 0.0 };
            let r = if i == 0 || i == 14 { 0.012 } else { 0.028 + 0.016 * t + knot + rng.range(-0.002, 0.002) };
            (bend(x), r)
        })
        .collect();
    b.tube(&body, 12, Vec2::new(1.0, 1.6), |_| [1.0; 4]);
    // A snapped side branch for a nose.
    b.tube(&[(Vec3::new(0.38, 0.0, 0.0), 0.012), (Vec3::new(0.42, -0.05, 0.01), 0.009), (Vec3::new(0.43, -0.085, 0.012), 0.004)], 6, Vec2::ONE, |_| [1.0; 4]);
    let body = meshes.add(b.solid_mesh());

    let limb = |pts: &[(Vec3, f32)]| {
        let mut b = Build::default();
        b.tube(pts, 7, Vec2::new(1.0, 2.0), |_| [1.0; 4]);
        b
    };
    let eye = meshes.add(Sphere::new(0.021).mesh().uv(16, 12));
    let pupil = meshes.add(Sphere::new(0.012).mesh().uv(12, 8));
    let white = mats.add(StandardMaterial { base_color: Color::srgb(0.92, 0.9, 0.82), perceptual_roughness: 0.15, ..default() });
    let black = mats.add(StandardMaterial { base_color: Color::srgb(0.02, 0.015, 0.01), perceptual_roughness: 0.05, ..default() });
    let bare = {
        let mut b = Build::default();
        b.tube(&[(Vec3::ZERO, 0.007), (Vec3::new(0.02, 0.5, 0.0), 0.005), (Vec3::new(-0.02, 1.0, 0.02), 0.002)], 5, Vec2::ONE, |_| [1.0; 4]);
        meshes.add(b.solid_mesh())
    };
    let leaves: Vec<Handle<Mesh>> = (0..3)
        .map(|k| {
            let mut b = Build::default();
            for j in 0..2 {
                let a = k as f32 * 2.1 + j as f32 * 1.4;
                let at = Vec3::new(0.0, 0.4 + 0.27 * k as f32, 0.0);
                let along = Vec3::new(a.cos() * 0.5, 0.42, a.sin() * 0.5);
                b.card(at, along, along.cross(Vec3::new(-a.sin(), 0.3, a.cos())).normalize() * 0.5, Vec3::NEG_Y * 0.4, 0.0, 0.7 + 0.1 * k as f32);
            }
            meshes.add(b.mesh())
        })
        .collect();

    // Bark and leaves for the others, so that no two neighbours look alike.
    let mut tinted = |r: f32, g: f32, b: f32| {
        let mut m = mats.get(&art.bark).cloned().unwrap_or_default();
        m.base_color = Color::srgb(r, g, b);
        mats.add(m)
    };
    let barks = [tinted(1.7, 1.65, 1.5), tinted(1.25, 0.72, 0.5), tinted(0.62, 0.72, 0.5), tinted(0.95, 0.9, 0.95), tinted(0.55, 0.45, 0.42)];
    let mut leafy = |r: f32, g: f32, b: f32| {
        let mut m = foliage.get(&art.spray).cloned().expect("the oak leaves are already grown");
        m.base.base_color = Color::srgb(r, g, b);
        foliage.add(m)
    };
    let sprays = [leafy(1.9, 0.85, 0.3), leafy(1.25, 1.25, 0.6), leafy(2.0, 1.35, 0.35), leafy(0.7, 0.95, 0.9)];
    let acorn = {
        let mut b = Build::default();
        b.ellipsoid(Vec3::new(0.055, 0.0, 0.0), Vec3::new(0.034, 0.052, 0.052), Quat::IDENTITY, 10);
        b.tube(&[(Vec3::new(0.08, 0.0, 0.0), 0.008), (Vec3::new(0.12, 0.012, 0.0), 0.005)], 6, Vec2::ONE, |_| [1.0; 4]);
        meshes.add(b.solid_mesh())
    };
    let petals = {
        let mut b = Build::default();
        for k in 0..9 {
            let a = k as f32 * 0.698;
            b.ellipsoid(Vec3::new(0.05, 0.05 + 0.03 * a.cos(), 0.03 * a.sin()), Vec3::new(0.004, 0.02, 0.009), Quat::from_rotation_x(a), 6);
        }
        meshes.add(b.solid_mesh())
    };
    let cup = mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.27, 0.13), base_color_texture: Some(art.scales.clone()), perceptual_roughness: 0.7, ..default() });
    let petal = mats.add(StandardMaterial { base_color: Color::srgb(0.95, 0.93, 0.88), perceptual_roughness: 0.6, ..default() });
    let pollen = mats.add(StandardMaterial { base_color: Color::srgb(0.95, 0.7, 0.1), perceptual_roughness: 0.8, ..default() });
    for (who, stick) in sim.0.sticks.iter().enumerate() {
    let part = |joint| Part { who, joint };
    let (bark, spray) = if who == 0 { (art.bark.clone(), art.spray.clone()) } else { (barks[who % 5].clone(), sprays[who % 4].clone()) };
    let size = if who == 0 { 1.0 } else { [0.86, 1.04, 0.94][who % 3] };
    commands.spawn((part(Joint::Root), Transform::from_scale(Vec3::splat(size)), Visibility::default(), mirrored())).with_children(|root| {
        root.spawn((part(Joint::Body), Mesh3d(body.clone()), MeshMaterial3d(bark.clone()), Transform::default(), mirrored())).with_children(|p| {
            p.spawn((part(Joint::Head), Transform::from_xyz(0.36, 0.0, 0.0), Visibility::default())).with_children(|h| {
                for z in [-1.0f32, 1.0] {
                    h.spawn((Mesh3d(eye.clone()), MeshMaterial3d(white.clone()), Transform::from_xyz(0.02, 0.045, 0.026 * z), mirrored()));
                    h.spawn((Mesh3d(pupil.clone()), MeshMaterial3d(black.clone()), Transform::from_xyz(0.031, 0.055, 0.028 * z), mirrored()));
                }
                if who > 0 && who % 3 != 1 {
                    if who.is_multiple_of(3) {
                        h.spawn((Mesh3d(acorn.clone()), MeshMaterial3d(cup.clone()), Transform::from_xyz(0.03, 0.0, 0.0), mirrored()));
                    } else {
                        h.spawn((Mesh3d(petals.clone()), MeshMaterial3d(petal.clone()), Transform::from_xyz(0.0, 0.0, 0.0), mirrored()));
                        h.spawn((Mesh3d(pupil.clone()), MeshMaterial3d(pollen.clone()), Transform::from_xyz(0.055, 0.05, 0.0), mirrored()));
                    }
                }
            });
            for side in 0..2 {
                let z = if side == 0 { -1.0 } else { 1.0 };
                let mut arm = limb(&[
                    (Vec3::ZERO, 0.014), (Vec3::new(0.02, 0.02, 0.14 * z), 0.012), (Vec3::new(-0.01, 0.0, 0.3 * z), 0.010),
                    (Vec3::new(0.0, -0.01, 0.42 * z), 0.006),
                ]);
                // Splayed twig fingers that double as a paddle blade.
                for k in 0..5 {
                    let a = (k as f32 - 2.0) * 0.32;
                    let tip = Vec3::new(a.sin() * 0.13, a.cos() * -0.02, (0.4 + a.cos() * 0.14) * z);
                    let f = limb(&[(Vec3::new(0.0, -0.01, 0.39 * z), 0.007), (tip, 0.003)]);
                    let o = arm.pos.len() as u32;
                    arm.pos.extend(f.pos);
                    arm.nor.extend(f.nor);
                    arm.uv.extend(f.uv);
                    arm.col.extend(f.col);
                    arm.idx.extend(f.idx.iter().map(|i| i + o));
                }
                p.spawn((part(Joint::Arm(side)), Mesh3d(meshes.add(arm.solid_mesh())), MeshMaterial3d(bark.clone()), Transform::from_xyz(0.2, 0.0, 0.03 * z), mirrored()));
                let blade = {
                    let mut b = Build::default();
                    b.card(Vec3::new(0.0, 0.0, 0.36 * z), Vec3::new(0.0, 0.0, 0.24 * z), Vec3::new(0.2, 0.0, 0.0), Vec3::NEG_Y, 0.0, 0.8);
                    meshes.add(b.mesh())
                };
                p.spawn((part(Joint::Arm(side)), Mesh3d(blade), MeshMaterial3d(spray.clone()), Transform::from_xyz(0.2, 0.0, 0.03 * z), mirrored()));
                let leg = limb(&[(Vec3::ZERO, 0.014), (Vec3::new(-0.13, -0.015, 0.01 * z), 0.012), (Vec3::new(-0.27, 0.01, 0.015 * z), 0.009), (Vec3::new(-0.28, -0.07, 0.015 * z), 0.007)]);
                p.spawn((part(Joint::Leg(z)), Mesh3d(meshes.add(leg.solid_mesh())), MeshMaterial3d(bark.clone()), Transform::from_xyz(-0.36, 0.0, 0.025 * z), mirrored()));
            }
            for (index, t) in stick.twigs.iter().enumerate() {
                let x = t.along * 0.42;
                let radial = Vec3::new(-0.45, t.angle.cos(), t.angle.sin()).normalize();
                let tr = Transform::from_translation(bend(x)).with_rotation(Quat::from_rotation_arc(Vec3::Y, radial)).with_scale(Vec3::splat(t.len * 1.25));
                p.spawn((TwigPart { who, index, leaf: 0 }, Mesh3d(bare.clone()), MeshMaterial3d(bark.clone()), tr, mirrored()));
                for k in 0..3u8 {
                    p.spawn((TwigPart { who, index, leaf: k + 1 }, Mesh3d(leaves[k as usize].clone()), MeshMaterial3d(spray.clone()), tr, mirrored()));
                }
            }
        });
    });
    }
}

/// Everything about one stick's posture this frame.
struct Frame {
    show: bool,
    pos: Vec3,
    root: Quat,
    body: (Quat, f32),
    head: Quat,
    arms: [Quat; 2],
    legs: [f32; 2],
}

fn posture(g: &Stick, river: &River, act: Option<Act>, m: &mut Smooth, t: f32, dt: f32) -> Frame {
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let on_foot = g.mode == Mode::Foot;
    let (pos, yaw, upright) = match act {
        Some(a) => (a.pos, a.yaw, a.upright),
        None => (g.pos, g.yaw, if on_foot { 1.0 } else { 0.0 }),
    };
    m.upright += (upright - m.upright) * ease(if on_foot { 4.0 } else { 9.0 });
    // Pitch along the water: compare its height under the head and the tail.
    let (mut pitch, mut roll) = (0.0, 0.0);
    if act.is_none() && g.mode == Mode::Float {
        let s = g.loc.s;
        let along = sticks_sim::river::wrap(g.yaw - river.sample(s).heading).cos();
        pitch = if g.airborne { (g.vel.y * 0.16).clamp(-0.7, 0.6) } else { ((river.surface(s + 0.45) - river.surface(s - 0.45)) / 0.9 * along).atan() };
        pitch += 0.05 * (t * 2.3).sin() * (0.4 + river.sample(s).foam);
        roll = 0.09 * (t * 1.7).sin() + g.spin * 0.12;
    } else if matches!(g.mode, Mode::Held(_)) {
        roll = 0.4 * (t * 14.0).sin() * g.struggle.max(0.15);
    }
    m.pitch += (pitch - m.pitch) * ease(12.0);
    m.roll += (roll - m.roll) * ease(8.0);
    let shiver = act.map_or(0.0, |a| a.shiver);
    let climb = act.map_or(0.0, |a| a.climb);

    // Terror shakes a stick just as cold does.
    let shudder = shiver.max(g.fear * 0.35);
    let root = yaw_quat(yaw) * Quat::from_rotation_z(shudder * 0.12 * (t * 37.0).sin()) * Quat::from_rotation_x(shudder * 0.1 * (t * 29.0).cos());
    m.stride += dt * if climb > 0.0 { 7.0 } else { g.speed() * 6.5 };
    let step = m.stride.sin();
    let wobble = m.upright * 0.12 * step;
    let body = (
        Quat::from_rotation_z(m.pitch + m.upright * 1.42) * Quat::from_rotation_x(m.roll + wobble),
        m.upright * 0.04 * (m.stride * 2.0).sin().abs(),
    );
    // Afloat he looks ahead over his brow; standing, the same eyes swing round to face forward.
    let head = Quat::from_rotation_x(m.upright * std::f32::consts::PI) * Quat::from_rotation_z(-0.5 * (1.0 - m.upright));
    let mut arms = [Quat::IDENTITY; 2];
    for side in 0..2 {
        let a = g.arms[side];
        let sgn = if side == 0 { -1.0 } else { 1.0 };
        // x: sweep fore and aft, y: dip into the water.
        let target = if act.is_some() || m.upright > 0.5 {
            Vec2::new(0.7 * step * sgn + climb * 0.8, 0.5 - climb * 0.9)
        } else if side == 1 && g.wave > 0.0 && a.stroke <= 0.0 && !a.planted {
            Vec2::new(0.25 + 0.55 * (t * 13.0).sin(), -1.25)
        } else if matches!(g.mode, Mode::Held(_)) {
            Vec2::new((t * 16.0 + sgn).sin(), (t * 13.0).cos() * 0.6)
        } else if g.airborne {
            Vec2::new(0.2, -0.9)
        } else if a.planted {
            Vec2::new(-0.1 + 0.08 * (t * 20.0).sin(), 0.62)
        } else if a.stroke > 0.0 {
            let u = if a.back { a.stroke } else { 1.0 - a.stroke };
            Vec2::new(0.95 - 1.9 * u, 0.5)
        } else {
            Vec2::new(0.55, -0.18 + 0.06 * (t * 2.0).sin())
        };
        m.arm[side] = m.arm[side].lerp(target, ease(26.0));
        let v = m.arm[side];
        arms[side] = Quat::from_rotation_y(sgn * v.x) * Quat::from_rotation_x(sgn * v.y);
    }
    let legs = [-1.0f32, 1.0].map(|z| {
        let run = 0.85 * (m.stride + if z > 0.0 { std::f32::consts::PI } else { 0.0 }).sin() * m.upright;
        let kick = (0.16 + 0.3 * g.fear) * (t * (5.0 + 9.0 * g.fear) + z).sin() * (1.0 - m.upright);
        run + kick - 0.05
    });
    Frame { show: true, pos: pos + Vec3::Y * m.upright * 0.66, root, body, head, arms, legs }
}

pub fn animate(
    sim: Res<Sim>, pose: Res<Pose>, time: Res<Time>, mut smooth: Local<Vec<Smooth>>,
    mut parts: Query<(&Part, &mut Transform, &mut Visibility), Without<TwigPart>>, mut twigs: Query<(&TwigPart, &mut Visibility), Without<Part>>,
) {
    let g = &sim.0;
    let (dt, t) = (time.delta_secs(), time.elapsed_secs());
    smooth.resize(g.sticks.len(), Smooth::default());
    let frames: Vec<Frame> = g
        .sticks
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut f = posture(s, &g.river, pose.act.filter(|_| i == 0), &mut smooth[i], t + i as f32 * 1.7, dt);
            f.show = g.afloat(i);
            f
        })
        .collect();
    for (p, mut tr, mut vis) in &mut parts {
        let f = &frames[p.who];
        if !f.show && !matches!(p.joint, Joint::Root) {
            continue;
        }
        match p.joint {
            Joint::Root => {
                vis.set_if_neq(if f.show { Visibility::Inherited } else { Visibility::Hidden });
                (tr.translation, tr.rotation) = (f.pos, f.root);
            }
            Joint::Body => (tr.rotation, tr.translation.y) = f.body,
            Joint::Head => tr.rotation = f.head,
            Joint::Arm(side) => tr.rotation = f.arms[side],
            Joint::Leg(z) => tr.rotation = Quat::from_rotation_z(f.legs[(z > 0.0) as usize]),
        }
    }
    for (p, mut v) in &mut twigs {
        let w = g.sticks[p.who].twigs[p.index];
        v.set_if_neq(if w.alive && w.leaves >= p.leaf { Visibility::Inherited } else { Visibility::Hidden });
    }
}
