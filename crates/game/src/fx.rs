//! Weather, spray, falling leaves and the wet lens.
use crate::{Sim, art::Build, director::Storm, world::{DETAIL, Foliage, Water, WorldArt}};
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    core_pipeline::fullscreen_material::FullscreenMaterial,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    prelude::*,
    render::{extract_component::ExtractComponent, render_resource::{AsBindGroup, ShaderType}},
    shader::ShaderRef,
};
use sticks_sim::{Event, rng::Rng};

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
pub struct Lens {
    pub wet: f32,
    pub under: f32,
    pub time: f32,
    pub fade: f32,
    /// A sheet of water sliding down the glass, and which one.
    pub splash: f32,
    pub seed: f32,
    pub pad0: f32,
    pub pad1: f32,
}
impl Lens {
    /// Throw water at the glass.
    pub fn hit(&mut self, power: f32) {
        if power > self.splash + 0.08 {
            if power > 0.25 {
                self.seed = (self.seed * 5.3 + 1.7).rem_euclid(31.0);
            }
            self.splash = power;
        }
        self.wet = self.wet.max((power * 1.3).min(1.0));
    }
}
impl FullscreenMaterial for Lens {
    fn fragment_shader() -> ShaderRef {
        "shaders/lens.wgsl".into()
    }
}

#[derive(Clone, Copy, ShaderType, Debug, Default)]
pub struct RainUniform {
    amount: f32,
    slant: f32,
    pad0: f32,
    pad1: f32,
}
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct RainMat {
    #[uniform(0)]
    rain: RainUniform,
}
impl Material for RainMat {
    fn vertex_shader() -> ShaderRef {
        "shaders/rain.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/rain.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _: &bevy::pbr::MaterialPipeline, d: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef, _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Bit {
    p: Vec3,
    v: Vec3,
    life: f32,
    age: f32,
    size: f32,
    leaf: bool,
    tint: [f32; 3],
}

#[derive(Resource)]
pub struct Particles {
    bits: Vec<Bit>,
    rng: Rng,
    spray: Handle<Mesh>,
    leaves: Handle<Mesh>,
    rain: Handle<RainMat>,
}

impl Particles {
    pub fn splash(&mut self, at: Vec3, power: f32, drift: Vec3) {
        for _ in 0..(18.0 + 70.0 * power) as i32 {
            let a = self.rng.range(0.0, 6.3);
            let r = self.rng.range(0.2, 1.6) * (0.5 + power);
            let v = Vec3::new(a.cos() * r, self.rng.range(0.8, 3.4) * (0.4 + power), a.sin() * r) + drift * 0.6;
            let life = self.rng.range(0.4, 0.95);
            let size = self.rng.range(0.008, 0.04) * (0.7 + power);
            self.bits.push(Bit { p: at, v, life, age: 0.0, size, leaf: false, tint: [1.0; 3] });
        }
    }
    /// Golden leaves for a prize.
    pub fn confetti(&mut self, at: Vec3, n: i32, drift: Vec3) {
        for _ in 0..n {
            let a = self.rng.range(0.0, 6.3);
            let v = Vec3::new(a.cos() * 1.6, self.rng.range(1.5, 4.0), a.sin() * 1.6) + drift;
            let (life, warm) = (self.rng.range(1.5, 3.0), self.rng.range(0.7, 1.3));
            self.bits.push(Bit { p: at, v, life, age: 0.0, size: 0.05, leaf: true, tint: [7.0 * warm, 3.0, 0.5] });
        }
    }
    pub fn leaves(&mut self, at: Vec3, n: i32, spread: f32, wind: f32) {
        for _ in 0..n {
            let j = Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(-0.5, 1.0), self.rng.range(-1.0, 1.0));
            let life = self.rng.range(2.0, 5.0);
            self.bits.push(Bit { p: at + j * spread, v: j * 0.8 + Vec3::new(wind, 0.6, wind * 0.4), life, age: 0.0, size: 0.05, leaf: true, tint: [1.0; 3] });
        }
    }
}

fn empty() -> Mesh {
    let mut b = Build::default();
    b.vert(Vec3::ZERO, Vec3::Y, Vec2::ZERO, [0.0; 4]);
    b.idx = vec![0, 0, 0];
    b.mesh()
}

pub fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, rains: &mut Assets<RainMat>, images: &mut Assets<Image>, art: &WorldArt) {
    let mut rng = Rng::new(31);
    let mut b = Build::default();
    for _ in 0..5000 {
        let p = Vec3::new(rng.f() * 16.0, rng.f() * 10.0, rng.f() * 16.0);
        let n = Vec3::new(rng.f(), 0.0, 0.0);
        let i: Vec<u32> = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]].iter().map(|&uv| b.vert(p, n, uv.into(), [1.0; 4])).collect();
        b.quad(i[0], i[1], i[2], i[3]);
    }
    let rain = rains.add(RainMat::default());
    commands.spawn((Mesh3d(meshes.add(b.mesh())), MeshMaterial3d(rain.clone()), NoFrustumCulling, NotShadowCaster, DETAIL));

    // Soft round droplet.
    let mut c = crate::art::Canvas::new(32, [1.0; 3]);
    for y in 0..32 {
        for x in 0..32 {
            let d = Vec2::new(x as f32 - 15.5, y as f32 - 15.5).length() / 15.5;
            c.px[y * 32 + x][3] = (1.0 - d).clamp(0.0, 1.0).powf(0.8);
        }
    }
    let drop = images.add(c.image(true, false));
    let (spray, leaves) = (meshes.add(empty()), meshes.add(empty()));
    commands.spawn((
        Mesh3d(spray.clone()), NoFrustumCulling, NotShadowCaster, DETAIL,
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::srgba(0.85, 0.9, 0.92, 0.75), base_color_texture: Some(drop), alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.4, cull_mode: None, ..default()
        })),
    ));
    commands.spawn((
        Mesh3d(leaves.clone()), NoFrustumCulling, NotShadowCaster, DETAIL,
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color_texture: Some(art.leaf_tex.clone()), alpha_mode: AlphaMode::Mask(0.4), cull_mode: None, ..default()
        })),
    ));
    commands.insert_resource(Particles { bits: vec![], rng: Rng::new(8), spray, leaves, rain });
}

/// Turn what happened in the simulation into spray and leaves.
pub fn react(events: Res<crate::Happenings>, sim: Res<Sim>, mut fx: ResMut<Particles>, cam: Query<&Transform, With<Lens>>, mut frame: Local<u32>) {
    let Ok(cam) = cam.single() else { return };
    for (who, e) in &events.0 {
        let g = &sim.0.sticks[*who];
        if g.pos.distance_squared(cam.translation) > 900.0 {
            continue;
        }
        match *e {
            Event::Splash(p) => fx.splash(g.pos, p, g.vel),
            Event::Knock(p) => fx.splash(g.pos, p * 0.3, Vec3::ZERO),
            Event::Stroke(side) => {
                let r = sticks_sim::river::right_of(g.yaw) * side * 0.4;
                fx.splash(g.pos + Vec3::new(r.x, 0.02, r.y), 0.02, g.vel);
            }
            Event::Leap(p) => fx.splash(p.with_y(sim.0.river.surface(g.loc.s)), 0.35, Vec3::ZERO),
            Event::Slapped => fx.splash(g.pos + Vec3::Y * 0.05, 0.6, Vec3::ZERO),
            Event::LeafLost(p) => fx.leaves(p, 3, 0.1, 0.3),
            Event::TwigLost(p) => fx.leaves(p, 9, 0.2, 0.3),
            Event::Grabbed | Event::Escaped => fx.splash(g.pos, 0.5, Vec3::ZERO),
            Event::Ramp(_) if *who == 0 => fx.confetti(g.pos, 34, g.vel),
            _ => {}
        }
    }
    *frame += 1;
    for (i, g) in sim.0.sticks.iter().enumerate() {
        let foam = sim.0.river.sample(g.loc.s).foam;
        if sim.0.afloat(i) && foam > 0.5 && !g.airborne && (*frame + i as u32).is_multiple_of(3) && g.mode == sticks_sim::Mode::Float
            && g.pos.distance_squared(cam.translation) < 200.0
        {
            fx.splash(g.pos, 0.01, g.vel);
        }
    }
    // White water flung up around the camera itself, straight past the lens.
    let g = &sim.0;
    let foam = g.river.sample(g.loc.s).foam;
    if foam > 0.5 && g.mode == sticks_sim::Mode::Float && frame.is_multiple_of(4) {
        let side = if frame.is_multiple_of(8) { 0.7 } else { -0.7 };
        let l = g.river.locate(cam.translation.xz(), g.loc.s);
        let p = (cam.translation + cam.forward() * 1.1 + cam.right() * side).with_y(g.river.surface(l.s));
        fx.splash(p, 0.12 * foam, g.vel * 0.8);
    }
}

pub fn update(
    time: Res<Time>, storm: Res<Storm>, sim: Res<Sim>, art: Res<WorldArt>, mut fx: ResMut<Particles>, mut meshes: ResMut<Assets<Mesh>>,
    mut rains: ResMut<Assets<RainMat>>, mut foliage: ResMut<Assets<Foliage>>, mut water: ResMut<Assets<Water>>,
    cam: Query<&Transform, With<Lens>>, mut applied: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok(cam) = cam.single() else { return };
    let fx = &mut *fx;
    // Gale-blown leaves around the camera.
    let blow = storm.wind * dt * 5.0;
    if fx.rng.f() < blow {
        let ahead = cam.translation + cam.forward() * 5.0 + Vec3::new(-3.0, 2.0, 0.0);
        fx.leaves(ahead, 1, 3.0, 1.0 + 3.5 * storm.wind);
    }
    let river = &sim.0.river;
    fx.bits.retain_mut(|b| {
        b.age += dt;
        if b.leaf {
            let flutter = Vec3::new((b.age * 5.0 + b.life * 9.0).sin(), 0.0, (b.age * 4.0 + b.life * 5.0).cos()) * 1.5;
            b.v += (Vec3::new(storm.wind * 4.0, -0.9, storm.wind * 1.6) + flutter - b.v) * 1.6 * dt;
        } else {
            b.v.y -= 9.8 * dt;
        }
        b.p += b.v * dt;
        b.age < b.life && (b.leaf || b.p.y > river.surface(sim.0.loc.s) - 1.5)
    });
    if fx.bits.len() > 900 {
        let n = fx.bits.len() - 900;
        fx.bits.drain(..n);
    }
    for leaf in [false, true] {
        let mut m = Build::default();
        for b in fx.bits.iter().filter(|b| b.leaf == leaf) {
            let (r, u) = if leaf {
                let q = Quat::from_euler(EulerRot::XYZ, b.age * 3.0 + b.life, b.age * 2.2, b.life * 7.0);
                (q * Vec3::X * 0.09, q * Vec3::Y * 0.09)
            } else {
                // Stretch drops along their motion.
                let v = b.v * 0.018;
                let u = v + v.normalize_or(Vec3::Y) * b.size;
                (u.cross(*cam.forward()).normalize_or(Vec3::X) * b.size * 0.7, u)
            };
            let k = if leaf { 1.0 } else { 1.0 - b.age / b.life };
            let n = if leaf { Vec3::Y } else { -*cam.forward() };
            let i: Vec<u32> = [(-1., -1., 0.36, 0.5), (1., -1., 0.64, 0.5), (1., 1., 0.64, 0.16), (-1., 1., 0.36, 0.16)]
                .iter()
                .map(|&(a, c, x, y)| {
                    let uv = if leaf { Vec2::new(x, y) } else { Vec2::new(a * 0.5 + 0.5, c * 0.5 + 0.5) };
                    m.vert(b.p + r * a + u * c, n, uv, [b.tint[0], b.tint[1], b.tint[2], k])
                })
                .collect();
            m.quad(i[0], i[1], i[2], i[3]);
        }
        if m.idx.is_empty() {
            m.vert(Vec3::ZERO, Vec3::Y, Vec2::ZERO, [0.0; 4]);
            m.idx = vec![0, 0, 0];
        }
        if let Some(mut mesh) = meshes.get_mut(if leaf { &fx.leaves } else { &fx.spray }) {
            *mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, m.pos)
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, m.nor)
                .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, m.uv)
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, m.col)
                .with_inserted_indices(Indices::U32(m.idx));
        }
    }
    // Materials are only touched when the weather has visibly changed.
    if (storm.wind - *applied).abs() > 0.015 {
        *applied = storm.wind;
        for h in &art.foliage {
            if let Some(mut m) = foliage.get_mut(h) {
                m.extension.wind.strength = 0.18 + storm.wind * 1.1;
            }
        }
        if let Some(mut r) = rains.get_mut(&fx.rain) {
            r.rain = RainUniform { amount: storm.rain, slant: 1.0 + 4.0 * storm.wind, ..default() };
        }
    }
    if let Some(mut w) = water.get_mut(&art.water) {
        w.extension.water.rain = storm.rain;
        w.extension.water.flash = storm.flash;
        w.extension.water.mirror_height = storm.mirror_height;
    }
}
