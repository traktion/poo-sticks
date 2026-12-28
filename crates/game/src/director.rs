//! Everything the camera does: the storm overture, the wet chase, and the climb home. Also the
//! weather and the mirrored camera that puts the trees on the water.
use crate::{Config, Phase, Sim, chase::{Chase, FOV}, fx::Lens, hero::{Act, Pose}, world::{WorldArt, v3}};
use std::f32::consts::PI;
use bevy::{math::reflection_matrix, prelude::*};
use sticks_sim::{Event, Input, Kind, SECTIONS, river::heading_of};

#[derive(Resource)]
pub struct Storm {
    pub wind: f32,
    pub rain: f32,
    pub flash: f32,
    pub thunder: bool,
    pub mirror_height: f32,
    next_bolt: f32,
    seed: f32,
}
impl Default for Storm {
    fn default() -> Self {
        Self { wind: 1.0, rain: 1.0, flash: 0.0, thunder: false, mirror_height: 0.0, next_bolt: 3.0, seed: 0.37 }
    }
}

#[derive(Component)]
pub struct MainCam;
#[derive(Component)]
pub struct MirrorCam;
#[derive(Component)]
pub struct Sun;

#[derive(Resource, Default)]
pub struct Clock {
    pub t: f32,
}

const SHOTS: [f32; 8] = [13.0, 11.0, 4.5, 4.5, 4.5, 4.0, 6.0, 2.2];
pub const INTRO_LEN: f32 = 49.7;
pub const OUTRO_LEN: f32 = 13.5;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn restart_clock(mut clock: ResMut<Clock>) {
    clock.t = 0.0;
}

/// How stormy it is by the time the stick has come this far.
fn storm_at(s: f32) -> f32 {
    (1.0 - s / 170.0).clamp(0.0, 1.0)
}

/// Starting part way down should start in that part's weather.
pub fn settle(sim: Res<Sim>, config: Res<Config>, mut storm: ResMut<Storm>) {
    if config.start_s.is_some() {
        storm.wind = storm_at(sim.0.loc.s);
    }
}

pub fn weather(time: Res<Time>, phase: Res<State<Phase>>, mut storm: ResMut<Storm>, sim: Res<Sim>, mut sun: Query<&mut DirectionalLight, With<Sun>>,
    mut cams: Query<(&mut DistanceFog, &mut Camera, Option<&mut EnvironmentMapLight>)>) {
    let dt = time.delta_secs();
    let target = match phase.get() {
        Phase::Loading | Phase::Intro => 1.0,
        // The storm blows itself out over the first stretch of the river.
        _ => storm_at(sim.0.loc.s),
    };
    storm.wind += (target - storm.wind) * dt * 0.5;
    storm.rain = smooth(storm.wind * 1.3 - 0.15);
    storm.thunder = false;
    storm.flash = (storm.flash - dt * 3.2).max(0.0);
    storm.next_bolt -= dt;
    if storm.next_bolt < 0.0 && storm.wind > 0.45 {
        storm.seed = (storm.seed * 7.31 + 0.17).fract();
        storm.next_bolt = 5.0 + 6.0 * storm.seed;
        storm.flash = 1.0;
        storm.thunder = true;
    }
    let calm = 1.0 - storm.wind;
    // A flash flickers rather than simply fading.
    let flash = storm.flash * if (storm.flash * 14.0).sin() > -0.2 { 1.0 } else { 0.3 };
    for mut l in &mut sun {
        l.illuminance = 900.0 + 15000.0 * calm * calm + 14000.0 * flash;
        l.color = Color::srgb(1.0, 0.93 + 0.07 * flash - 0.03 * calm, 0.82 + 0.18 * flash - 0.04 * calm);
    }
    let grey = Vec3::new(0.20, 0.235, 0.25);
    let gold = Vec3::new(0.50, 0.60, 0.50);
    let c = grey.lerp(gold, calm) + Vec3::splat(0.35 * flash);
    for (mut fog, mut cam, env) in &mut cams {
        // The open sky is the far end of the mist, so distant trees melt into it.
        fog.color = Color::linear_rgb(c.x, c.y, c.z);
        cam.clear_color = ClearColorConfig::Custom(fog.color);
        fog.directional_light_color = Color::linear_rgba(1.0, 0.85, 0.55, 0.35 * calm);
        fog.falloff = FogFalloff::from_visibility_squared(70.0 + 90.0 * calm);
        if let Some(mut e) = env {
            e.intensity = 900.0 + 300.0 * calm + 900.0 * flash;
        }
    }
}

fn intro_shot(sim: &Sim, art: &WorldArt, t: f32) -> (usize, f32, Vec3, Vec3) {
    let r = &sim.0.river;
    let at = |s: f32, d: f32, h: f32| v3(r.at(s, d), r.surface(s) + h);
    let first = r.falls[0].0;
    let old = r.bridges.iter().find(|b| b.name == "Old Bridge").map_or(0.0, |b| b.s);
    let stones = r.stones_s;
    let (mut i, mut u) = (0, t);
    while i < SHOTS.len() - 1 && u > SHOTS[i] {
        u -= SHOTS[i];
        i += 1;
    }
    let k = u / SHOTS[i];
    let e = smooth(k);
    let (eye, look) = match i {
        // Low glide down the river under the trees.
        0 => {
            let s = 24.0 + 26.0 * k;
            (at(s, 1.4 * (k * 3.0).sin(), 2.3 - 0.9 * e), at(s + 9.0, -0.6, 1.6 + 1.4 * k))
        }
        // Rise from the white water into the thrashing canopy.
        1 => (at(first + 10.0 - 5.0 * e, -1.2, 0.8 + 7.5 * e), at(first + 24.0, 1.5 - 4.0 * e, 0.5 + 6.5 * e)),
        2 => (at(old - 14.0, 1.8, 1.3), at(old, -0.4, 2.1)),
        3 => (at(stones + 6.5, -3.0, 1.5 - 0.3 * k), at(stones, 0.6, -0.1)),
        // The Hermitage, up on its ledge over the ravine.
        4 => {
            let (s, side) = (r.hermitage.s, r.hermitage.d.signum());
            (at(s - 6.0 + 2.0 * k, -2.6 * side, 1.5), at(s, side * (r.width(s) + 3.0), 4.3))
        }
        5 => (at(14.0, -2.0, 1.0), at(9.0, 5.5, 8.5)),
        // The hero, holding on.
        6 => {
            let n = art.start_nest;
            let f = Vec2::from_angle(r.sample(8.0).heading);
            let off = v3(f * -1.9 - f.perp() * 0.8, 0.4) * (1.0 - 0.3 * e);
            (n + off, n + Vec3::Y * 0.1)
        }
        _ => {
            let p = fall(sim, art, k);
            let f = Vec2::from_angle(r.sample(8.0).heading);
            (art.start_nest.lerp(v3(sim.0.plan() - f * 2.8, sim.0.pos.y + 1.5), smooth(k)) + v3(f * -1.2 * (1.0 - k), 0.8 * (1.0 - k)), p)
        }
    };
    (i, k, eye, look)
}

fn fall(sim: &Sim, art: &WorldArt, k: f32) -> Vec3 {
    let mut p = art.start_nest.lerp(sim.0.pos, k);
    p.y = art.start_nest.y + (sim.0.pos.y - art.start_nest.y) * k * k;
    p
}

pub fn intro(
    time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, sim: Res<Sim>, art: Res<WorldArt>, mut clock: ResMut<Clock>, mut storm: ResMut<Storm>,
    mut pose: ResMut<Pose>, mut cam: Query<(&mut Transform, &mut Lens), With<MainCam>>, mut next: ResMut<NextState<Phase>>,
    mut happen: ResMut<crate::Happenings>, mut fx: ResMut<crate::fx::Particles>, mut snapped: Local<bool>,
) {
    let before = clock.t;
    clock.t += time.delta_secs();
    let done = clock.t >= INTRO_LEN;
    if done || keys.any_just_pressed([KeyCode::Enter, KeyCode::Escape]) {
        pose.act = None;
        *snapped = false;
        happen.0.push((0, Event::Splash(1.0)));
        next.set(Phase::Play);
        return;
    }
    let (i, k, eye, look) = intro_shot(&sim, &art, clock.t);
    let yaw = sim.0.yaw;
    pose.act = Some(match i {
        7 => Act { pos: fall(&sim, &art, k), yaw: yaw + PI * (1.0 - k), upright: 0.0, climb: 0.0, shiver: 3.0 * (1.0 - k) },
        // Facing upstream, towards the lens; he spins about as he falls.
        _ => Act { pos: art.start_nest, yaw: yaw + PI, upright: 0.0, climb: 0.0, shiver: if i == 6 { 0.3 + 1.2 * k } else { 0.3 } },
    });
    let snap = SHOTS[..7].iter().sum::<f32>();
    if before < snap && clock.t >= snap && !*snapped {
        *snapped = true;
        storm.flash = 1.0;
        storm.thunder = true;
        happen.0.push((0, Event::TwigLost(art.start_nest)));
        fx.leaves(art.start_nest, 26, 0.4, 2.0);
    }
    let Ok((mut tr, mut lens)) = cam.single_mut() else { return };
    let t = clock.t;
    let shake = Vec3::new((t * 7.1).sin(), (t * 9.3).cos(), (t * 6.2).sin()) * 0.012;
    *tr = Transform::from_translation(eye + shake).looking_at(look, Vec3::Y);
    // Dip to black between shots, but not between the snap and the fall.
    let into = k * SHOTS[i];
    let left = (1.0 - k) * SHOTS[i];
    let mut fade = if i == 7 { 0.0 } else { 1.0 - (into / 0.45).min(1.0) };
    if i < 6 {
        fade = fade.max(1.0 - (left / 0.45).min(1.0));
    }
    lens.fade = fade;
    lens.wet = lens.wet.max(0.25);
    lens.under = 0.0;
}

pub fn chase(
    time: Res<Time>, sim: Res<Sim>, config: Res<Config>, events: Res<crate::Happenings>, mut c: Local<Chase>,
    mut cam: Query<(&mut Transform, &mut Lens, &mut Projection), With<MainCam>>,
) {
    let g = &sim.0;
    let dt = time.delta_secs().min(0.05);
    let Ok((mut tr, mut lens, mut proj)) = cam.single_mut() else { return };
    let r = &g.river;
    if let Some([s, d, h, s2, d2, h2]) = config.camera {
        let at = |s: f32, d: f32, h: f32| v3(r.at(s, d), r.surface(s) + h);
        *tr = Transform::from_translation(at(s, d, h)).looking_at(at(s2, d2, h2), Vec3::Y);
        lens.fade = 0.0;
        return;
    }
    let v = c.follow(g, &events.0, time.elapsed_secs(), dt);
    *tr = v.at;
    lens.under = v.under;
    lens.hit(v.hit);
    if let Projection::Perspective(p) = &mut *proj {
        p.fov = v.fov;
    }
    lens.fade = (lens.fade - dt * 2.0).max(0.0);
}

pub fn outro(
    time: Res<Time>, mut sim: ResMut<Sim>, art: Res<WorldArt>, mut clock: ResMut<Clock>, mut pose: ResMut<Pose>,
    mut cam: Query<(&mut Transform, &mut Lens, &mut Projection), With<MainCam>>, mut next: ResMut<NextState<Phase>>,
) {
    clock.t += time.delta_secs();
    let t = clock.t;
    // Everybody else is still on the river.
    sim.0.advance(time.delta_secs(), Input::default());
    sim.0.events.clear();
    let g = &sim.0;
    let (base, nest) = (art.home_tree, art.home_nest);
    let out = (nest - base).with_y(0.0).normalize();
    let foot = base + out * 0.66;
    let fork = Vec3::new(base.x, nest.y - 0.75, base.z) + out * 0.56;
    let face = heading_of(-out.xz());
    let act = if t < 3.2 {
        let k = smooth(t / 3.2);
        let mut p = g.pos.lerp(foot, k);
        let l = g.river.locate(p.xz(), g.loc.s);
        p.y = g.river.ground(p.xz(), l).max(g.river.surface(l.s) - 0.25);
        Act { pos: p, yaw: heading_of((foot - g.pos).xz()), upright: 1.0, climb: 0.3, shiver: 0.0 }
    } else if t < 8.2 {
        // Shin up the trunk in little heaves.
        let k = (t - 3.2) / 5.0;
        let heave = k + 0.012 * (t * 8.0).sin();
        Act { pos: foot.lerp(fork, heave), yaw: face, upright: 1.0, climb: 1.0, shiver: 0.12 }
    } else if t < 10.6 {
        let k = smooth((t - 8.2) / 2.4);
        Act { pos: fork.lerp(nest, k) + Vec3::Y * 0.12, yaw: heading_of(out.xz()), upright: 1.0 - k, climb: 0.6 * (1.0 - k), shiver: 0.1 }
    } else {
        let k = smooth((t - 10.6) / 1.6);
        Act { pos: nest + Vec3::Y * (0.12 - 0.05 * k), yaw: heading_of(out.xz()) + 0.5 * k, upright: 0.0, climb: 0.0, shiver: 0.35 * (1.0 - k) }
    };
    pose.act = Some(act);
    let Ok((mut tr, mut lens, mut proj)) = cam.single_mut() else { return };
    if let Projection::Perspective(p) = &mut *proj {
        p.fov += (FOV - p.fov) * time.delta_secs().min(1.0);
    }
    let side = out.cross(Vec3::Y);
    let k = smooth(t / OUTRO_LEN);
    let mut eye = act.pos + out * (3.0 - 2.2 * k) + side * (1.8 + 0.7 * k) + Vec3::Y * (1.3 - 0.7 * k);
    eye.y = eye.y.max(g.river.surface(g.loc.s) + 0.5);
    let e = 1.0 - (-3.0 * time.delta_secs()).exp();
    let at = tr.translation.lerp(eye, e);
    *tr = Transform::from_translation(at).looking_at(act.pos + Vec3::Y * 0.4, Vec3::Y);
    lens.under = 0.0;
    lens.fade = (lens.fade - time.delta_secs()).max(0.0);
    if t > OUTRO_LEN {
        next.set(Phase::Results);
    }
}

/// Keeps the reflection camera under the water, looking up at the same view.
#[allow(clippy::type_complexity)]
pub fn mirror(
    time: Res<Time>, sim: Res<Sim>, config: Res<Config>, mut storm: ResMut<Storm>,
    mut main: Query<(&Transform, &Projection, &mut Lens), (With<MainCam>, Without<MirrorCam>)>,
    mut mirrors: Query<(&mut Transform, &mut Projection, &mut Camera), With<MirrorCam>>,
) {
    let Ok((cam, Projection::Perspective(proj), mut lens)) = main.single_mut() else { return };
    lens.time = time.elapsed_secs();
    lens.wet = (lens.wet - time.delta_secs() * 0.28).max(0.0);
    lens.splash = (lens.splash - time.delta_secs() * 0.95).max(0.0);
    let r = &sim.0.river;
    // Fit the plane to the water a few metres in front of the lens.
    let ahead = cam.translation + cam.forward() * 5.0;
    let l = if ahead.distance(sim.0.pos) < 25.0 { r.locate(ahead.xz(), sim.0.loc.s) } else { r.locate_global(ahead.xz()) };
    let h = r.surface(l.s);
    storm.mirror_height = h;
    let Ok((mut tr, mut mp, mut c)) = mirrors.single_mut() else { return };
    c.is_active = config.reflections && lens.under < 0.5 && cam.translation.y > h + 0.02;
    let reflect = Mat4::from_translation(Vec3::Y * 2.0 * h) * Mat4::from_mat3a(reflection_matrix(Vec3::Y));
    *tr = Transform::from_matrix(reflect * cam.to_matrix());
    let view = cam.compute_affine().matrix3.inverse();
    let n = (view * Vec3::NEG_Y).normalize();
    *mp = Projection::Perspective(PerspectiveProjection {
        // Clip a little below the surface so nothing pops at the waterline.
        near_clip_plane: n.extend(h - 0.12 - cam.translation.y),
        ..proj.clone()
    });
}

/// How intense things are right now, for the music.
pub fn intensity(sim: &Sim) -> f32 {
    let g = &sim.0;
    let s = g.loc.s;
    let base = (SECTIONS[g.river.sample(s).section].pace + SECTIONS[g.river.sample(s + 8.0).section].pace) / 2.0;
    let chased = g.creatures.iter().any(|c| {
        c.prey == 0 && matches!(c.state, sticks_sim::CreatureState::Active | sticks_sim::CreatureState::Carrying) && c.kind != sticks_sim::CreatureKind::Otter
    });
    let calm_place = matches!(SECTIONS[g.section].kind, Kind::Finish);
    if chased && !calm_place { base.max(0.75) } else { base }
}
