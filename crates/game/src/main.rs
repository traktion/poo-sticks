//! Poo Sticks: a stick man's race down the Shimna in Tollymore Forest Park.
mod art;
mod audio;
mod beasts;
mod coats;
mod bridges;
mod chase;
mod craft;
mod director;
mod fx;
mod hermitage;
mod hero;
mod hud;
mod speech;
mod world;

use bevy::{
    app::ScheduleRunnerPlugin,
    asset::{AssetEvent, LoadState},
    camera::{Hdr, RenderTarget, visibility::RenderLayers},
    core_pipeline::{fullscreen_material::FullscreenMaterialPlugin, tonemapping::Tonemapping},
    gltf::GltfAssetLabel,
    image::{ImageLoaderSettings, ImageSampler},
    light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap},
    post_process::bloom::Bloom,
    prelude::*,
    anti_alias::fxaa::Fxaa,
    render::{Render, RenderApp, RenderSystems, sync_world::SyncToRenderWorld, view::{ColorGrading, ColorGradingGlobal, ColorGradingSection}, render_resource::{PipelineCache, TextureFormat, TextureUsages}, view::screenshot::{Screenshot, save_to_disk}},
    time::TimeUpdateStrategy,
    window::{ExitCondition, PresentMode, WindowResolution},
    winit::WinitPlugin,
};
use std::{collections::HashMap, time::Duration};
use sticks_sim::{Event, Game, Input, Mode, bot::Bot};

#[derive(States, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Phase {
    #[default]
    Loading,
    Intro,
    Play,
    Outro,
    Results,
}

#[derive(Resource)]
pub struct Sim(pub Game);

/// Simulation events that happened this frame, and to which stick, for effects, sound and the HUD.
#[derive(Resource, Default)]
pub struct Happenings(pub Vec<(usize, Event)>);

#[derive(Resource, Clone)]
pub struct Config {
    pub headless: bool,
    pub skip_intro: bool,
    pub autoplay: bool,
    pub reflections: bool,
    pub start_s: Option<f32>,
    pub shots: Vec<f32>,
    pub out: String,
    pub size: UVec2,
    pub fps: bool,
    pub quality: Quality,
    /// Eye then target, each as metres downstream, right of the centreline and above the water.
    pub camera: Option<[f32; 6]>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Quality {
    Low,
    Medium,
    High,
}

const HELP: &str = "poo-sticks [options]
  --skip-intro        go straight to the river
  --autoplay          let the computer paddle
  --start METRES      begin part way down the river
  --size WxH          window size (default 1280x720)
  --quality LEVEL     low, medium (default) or high
  --no-reflections    faster on modest graphics hardware
  --camera S,D,H,S,D,H  fix the camera: eye then target, as metres downstream, right and up
  --fps               print the frame rate every few seconds
  --shots T,T,...     render without a window, save a picture at each time in seconds, then exit
  --out DIR           where --shots puts them (default captures)

Low has no shadows. High adds multisampling and longer shadows, and wants a dedicated graphics card.";

fn parse() -> Config {
    let mut c = Config {
        headless: false, skip_intro: false, autoplay: false, reflections: true, start_s: None, shots: vec![], out: "captures".into(),
        size: UVec2::new(1280, 720), fps: false, quality: Quality::Medium, camera: None,
    };
    let mut args = std::env::args().skip(1);
    let bad = |m: String| -> ! {
        eprintln!("{m}\n\n{HELP}");
        std::process::exit(2)
    };
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_else(|| bad(format!("{a} needs a value")));
        match a.as_str() {
            "--skip-intro" => c.skip_intro = true,
            "--autoplay" => c.autoplay = true,
            "--no-reflections" => c.reflections = false,
            "--camera" => {
                let v: Vec<f32> = value().split(',').filter_map(|n| n.parse().ok()).collect();
                c.camera = Some(v.try_into().unwrap_or_else(|_| bad("--camera wants six numbers".into())));
            }
            "--fps" => c.fps = true,
            "--quality" => {
                c.quality = match value().as_str() {
                    "low" => Quality::Low,
                    "medium" => Quality::Medium,
                    "high" => Quality::High,
                    _ => bad("--quality wants low, medium or high".into()),
                }
            }
            "--start" => c.start_s = Some(value().parse().unwrap_or_else(|_| bad("--start wants a number".into()))),
            "--out" => c.out = value(),
            "--shots" => {
                c.headless = true;
                c.shots = value().split(',').map(|t| t.parse().unwrap_or_else(|_| bad("--shots wants numbers".into()))).collect();
            }
            "--size" => {
                let v = value();
                let p = v.split_once('x').and_then(|(w, h)| Some(UVec2::new(w.parse().ok()?, h.parse().ok()?)));
                c.size = p.unwrap_or_else(|| bad("--size wants WxH".into()));
            }
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0)
            }
            _ => bad(format!("unknown option {a}")),
        }
    }
    c
}

/// Handles that must be ready before the world is built.
#[derive(Resource)]
pub struct Assets3 {
    textures: HashMap<(String, usize), Handle<Image>>,
    pub rocks: Vec<(Handle<Mesh>, Handle<StandardMaterial>)>,
    pub ferns: Vec<Handle<Mesh>>,
    pub fern_tex: Handle<Image>,
    hdr: Handle<Image>,
    all: Vec<UntypedHandle>,
}
impl Assets3 {
    pub fn tex(&self, name: &str, k: usize) -> Handle<Image> {
        self.textures[&(name.to_string(), k)].clone()
    }
}

fn asset_root() -> String {
    // Works from the repository and from a copied binary with `assets` beside it.
    let beside = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("assets"))).filter(|p| p.is_dir());
    beside.map(|p| p.display().to_string()).unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into())
}

fn main() {
    let config = parse();
    let window = Window {
        title: "Poo Sticks".into(),
        resolution: WindowResolution::new(config.size.x, config.size.y).with_scale_factor_override(1.0),
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    let mut plugins = DefaultPlugins
        .set(AssetPlugin { file_path: asset_root(), ..default() })
        .set(WindowPlugin {
            primary_window: (!config.headless).then_some(window),
            exit_condition: if config.headless { ExitCondition::DontExit } else { ExitCondition::OnPrimaryClosed },
            ..default()
        });
    if config.headless {
        plugins = plugins.disable::<WinitPlugin>();
    }
    let mut game = Game::new();
    if let Some(s) = config.start_s {
        place(&mut game, s);
    }
    let mut app = App::new();
    app.add_plugins(plugins);
    let compiling = Compiling::default();
    app.insert_resource(compiling.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(compiling).add_systems(Render, count_compiling.in_set(RenderSystems::Cleanup));
    }
    if config.headless {
        app.add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
        // Fixed steps make captures repeatable however slowly they render.
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 30.0)));
    }
    app.add_plugins((
        MaterialPlugin::<world::Foliage>::default(),
        MaterialPlugin::<world::Terrain>::default(),
        MaterialPlugin::<world::Water>::default(),
        MaterialPlugin::<fx::RainMat>::default(),
        FullscreenMaterialPlugin::<fx::Lens>::default(),
    ))
    .insert_resource(ClearColor(Color::BLACK))
    .insert_resource(DirectionalLightShadowMap { size: 2048 })
    .insert_resource(config)
    .insert_resource(Sim(game))
    .init_state::<Phase>()
    .init_resource::<Happenings>()
    .init_resource::<speech::Speech>()
    .init_resource::<director::Storm>()
    .init_resource::<director::Clock>()
    .init_resource::<hero::Pose>()
    .add_systems(Startup, (load, cameras, hud::spawn, audio::setup))
    .add_systems(OnExit(Phase::Loading), director::settle)
    .add_systems(OnEnter(Phase::Intro), director::restart_clock)
    .add_systems(OnEnter(Phase::Outro), director::restart_clock)
    .add_systems(Update, (
        mips, share_sky, build_world.run_if(in_state(Phase::Loading)),
        open_curtain.run_if(in_state(Phase::Loading).and_then(resource_exists::<world::WorldArt>)), report,
    ))
    .add_systems(
        Update,
        (
            clear_happenings,
            (
                director::intro.run_if(in_state(Phase::Intro)),
                play.run_if(in_state(Phase::Play)),
                director::outro.run_if(in_state(Phase::Outro)),
                results.run_if(in_state(Phase::Results)),
            ),
            speech::compose,
            fx::react,
            director::chase.run_if(in_state(Phase::Play)),
            director::weather,
            director::mirror,
            (hero::animate, beasts::animate, fx::update, audio::mix, audio::play),
            (hud::update, hud::prizes, hud::bubbles),
            capture,
        )
            .chain()
            .run_if(not(in_state(Phase::Loading))),
    )
    .add_systems(Update, hud::update.run_if(in_state(Phase::Loading)))
    .run();
}

fn load(mut commands: Commands, server: Res<AssetServer>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let mut all = vec![];
    let mut image = |path: String, srgb: bool| {
        let h: Handle<Image> = server
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = art::sampler(true);
            })
            .load(path);
        all.push(h.clone().untyped());
        h
    };
    let mut textures = HashMap::new();
    for name in ["pine_bark", "bark_brown_02", "forrest_ground_01", "forest_leaves_03", "ganges_river_pebbles", "mossy_rock"] {
        for (k, part) in ["diff", "nor", "arm"].iter().enumerate() {
            textures.insert((name.to_string(), k), image(format!("polyhaven/textures/{name}_{part}.jpg"), k == 0));
        }
    }
    let rock_mats: Vec<Handle<StandardMaterial>> = ["rock_moss_set_01", "rock_moss_set_02"]
        .iter()
        .map(|n| {
            let p = |k: &str| format!("polyhaven/{n}/textures/{n}_{k}_1k.jpg");
            mats.add(StandardMaterial {
                base_color: Color::srgb(0.74, 0.86, 0.62),
                base_color_texture: Some(image(p("diff"), true)),
                normal_map_texture: Some(image(p("nor_gl"), false)),
                metallic_roughness_texture: Some(image(p("rough"), false)),
                perceptual_roughness: 0.8,
                metallic: 0.0,
                ..default()
            })
        })
        .collect();
    let fern_tex = image("polyhaven/fern_02/textures/fern_02_diff_1k.jpg".into(), true);
    let mut mesh = |path: String, i: usize| {
        let h: Handle<Mesh> = server.load(GltfAssetLabel::Primitive { mesh: i, primitive: 0 }.from_asset(path));
        all.push(h.clone().untyped());
        h
    };
    let rocks = world::rock_paths()
        .into_iter()
        .map(|(p, i)| {
            let m = rock_mats[p.contains("set_02") as usize].clone();
            (mesh(p, i), m)
        })
        .collect();
    let ferns = (0..4).map(|i| mesh("polyhaven/fern_02/fern_02.gltf".into(), i)).collect();
    let hdr: Handle<Image> = server.load("polyhaven/hdri/niederwihl_forest.hdr");
    all.push(hdr.clone().untyped());
    commands.insert_resource(Assets3 { textures, rocks, ferns, fern_tex, hdr, all });
}

/// The asset loader does not build mip maps, and without them the forest shimmers.
fn mips(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    for e in events.read() {
        if let AssetEvent::Added { id } = e
            && images.get(*id).is_some_and(|i| i.texture_descriptor.mip_level_count == 1 && i.width() >= 512 && i.width() == i.height())
            && let Some(mut i) = images.get_mut(*id)
        {
            art::add_mips(&mut i);
        }
    }
}

#[derive(Resource)]
struct Targets {
    mirror: Handle<Image>,
    screen: Option<Handle<Image>>,
}

fn target_image(size: UVec2, format: TextureFormat) -> Image {
    let mut i = Image::new_target_texture(size.x, size.y, format, None);
    i.texture_descriptor.usage |= TextureUsages::COPY_SRC | TextureUsages::TEXTURE_BINDING;
    i.sampler = ImageSampler::linear();
    i
}

fn cameras(mut commands: Commands, mut images: ResMut<Assets<Image>>, config: Res<Config>) {
    let mirror = images.add(target_image(config.size / if config.quality == Quality::High { 2 } else { 3 }, TextureFormat::Rgba16Float));
    let screen = config.headless.then(|| images.add(target_image(config.size, TextureFormat::Rgba8UnormSrgb)));
    let projection = Projection::Perspective(PerspectiveProjection { fov: chase::FOV, near: 0.05, far: 260.0, ..default() });
    let fog = DistanceFog { directional_light_exponent: 12.0, ..default() };
    let mut main = commands.spawn((
        director::MainCam, Camera3d::default(), Hdr, projection.clone(),
        if config.quality == Quality::High { Msaa::Sample4 } else { Msaa::Off }, Tonemapping::TonyMcMapface, Bloom::NATURAL, fog.clone(),
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 1.02, ..default() },
            midtones: ColorGradingSection { contrast: 1.12, ..default() },
            ..default()
        },
        fx::Lens { fade: 1.0, ..default() }, RenderLayers::layer(1), IsDefaultUiCamera, Transform::from_xyz(0.0, 3.0, 0.0),
    ));
    if config.quality != Quality::High {
        main.insert(Fxaa::default());
    }
    if let Some(s) = &screen {
        main.insert(RenderTarget::Image(s.clone().into()));
    }
    commands.spawn((
        director::MirrorCam, Camera3d::default(), Hdr, projection, Msaa::Off, Tonemapping::None, fog, RenderLayers::layer(0),
        Camera { order: -1, invert_culling: true, ..default() }, RenderTarget::Image(mirror.clone().into()), Transform::default(),
    ));
    // The mirror gets its own shadowless copy of the sun, which saves a second set of shadow maps.
    let aim = Transform::default().looking_to(Vec3::new(0.55, -0.72, 0.42), Vec3::Y);
    commands.spawn((
        director::Sun, aim, RenderLayers::layer(1),
        DirectionalLight { shadow_maps_enabled: config.quality != Quality::Low, ..default() },
        if config.quality == Quality::High {
            CascadeShadowConfigBuilder { num_cascades: 2, first_cascade_far_bound: 9.0, maximum_distance: 42.0, ..default() }.build()
        } else {
            CascadeShadowConfigBuilder { num_cascades: 1, maximum_distance: 24.0, ..default() }.build()
        },
    ));
    commands.spawn((director::Sun, aim, RenderLayers::layer(0), DirectionalLight::default()));
    commands.insert_resource(Targets { mirror, screen });
}

#[allow(clippy::too_many_arguments)]
fn build_world(
    mut commands: Commands, a: Res<Assets3>, server: Res<AssetServer>, targets: Res<Targets>, sim: Res<Sim>,
    mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>,
    mut foliage: ResMut<Assets<world::Foliage>>, mut terrain: ResMut<Assets<world::Terrain>>, mut water: ResMut<Assets<world::Water>>,
    mut rains: ResMut<Assets<fx::RainMat>>, built: Option<Res<world::WorldArt>>,
) {
    if built.is_some() {
        return;
    }
    for h in &a.all {
        if let Some(LoadState::Failed(e)) = server.get_load_state(h.id()) {
            panic!("could not load {:?}: {e}. Run tools/fetch_assets.py to download the art.", h.path());
        }
    }
    if !a.all.iter().all(|h| server.is_loaded(h.id())) {
        return;
    }
    let cube = images.get(&a.hdr).and_then(art::sky_cube).expect("the sky is a 32-bit float image");
    let cube = images.add(cube);
    commands.spawn((
        SkyFilter(0),
        SyncToRenderWorld,
        GeneratedEnvironmentMapLight { environment_map: cube, intensity: 1.0, ..default() },
    ));
    let art = world::build(
        &mut commands,
        world::Kit { meshes: &mut meshes, mats: &mut mats, images: &mut images, foliage: &mut foliage, terrain: &mut terrain, water: &mut water },
        &a, targets.mirror.clone(), &sim.0.river,
    );
    hero::spawn(&mut commands, &mut meshes, &mut mats, &mut foliage, &art, &sim);
    beasts::spawn(&mut commands, &mut meshes, &mut mats, &mut images, &sim);
    fx::spawn(&mut commands, &mut meshes, &mut mats, &mut rains, &mut images, &art);
    commands.insert_resource(art);
}

/// Pipelines the renderer is still compiling, reported from the render world.
#[derive(Resource, Clone, Default)]
struct Compiling(std::sync::Arc<std::sync::atomic::AtomicUsize>);

fn count_compiling(cache: Res<PipelineCache>, n: Res<Compiling>) {
    n.0.store(cache.waiting_pipelines().count(), std::sync::atomic::Ordering::Relaxed);
}

/// Raise the curtain only once everything on stage can actually be drawn.
fn open_curtain(n: Res<Compiling>, config: Res<Config>, mut quiet: Local<u32>, mut next: ResMut<NextState<Phase>>) {
    *quiet = if n.0.load(std::sync::atomic::Ordering::Relaxed) == 0 { *quiet + 1 } else { 0 };
    if *quiet > 12 {
        next.set(if config.skip_intro || config.start_s.is_some() { Phase::Play } else { Phase::Intro });
    }
}

/// Bevy re-filters a generated environment map every frame, which costs more than the whole forest.
/// Ours never changes, so let it run briefly, share the result, and remove the generator.
#[derive(Component)]
struct SkyFilter(u32);

fn share_sky(
    mut commands: Commands, compiling: Res<Compiling>, phase: Res<State<Phase>>, mut sky: Query<(Entity, &mut SkyFilter, &EnvironmentMapLight)>, cams: Query<Entity, With<Camera3d>>,
) {
    for (e, mut age, env) in &mut sky {
        if age.0 == 0 {
            for c in &cams {
                commands.entity(c).insert(env.clone());
            }
        }
        // Only frames that could really have done the filtering count towards it.
        let busy = compiling.0.load(std::sync::atomic::Ordering::Relaxed) > 0 || *phase.get() == Phase::Loading;
        age.0 += if busy && age.0 > 0 { 0 } else { 1 };
        if age.0 > 90 {
            commands.entity(e).despawn();
        }
    }
}

fn clear_happenings(mut h: ResMut<Happenings>) {
    h.0.clear();
}

/// Put the stick part way down the course, for testing.
fn place(g: &mut Game, s: f32) {
    let s = s.clamp(8.0, g.river.finish_s - 2.0);
    let Game { river, sticks, .. } = g;
    sticks[0].place(river, s, 0.0);
}

fn play(
    time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, pads: Query<&Gamepad>, config: Res<Config>, mut sim: ResMut<Sim>, mut bot: Local<Bot>,
    mut happen: ResMut<Happenings>, mut next: ResMut<NextState<Phase>>,
) {
    let dt = time.delta_secs();
    let input = if config.autoplay {
        bot.drive(&sim.0.river, &sim.0, dt)
    } else {
        let mut i = Input {
            left: keys.any_pressed([KeyCode::ArrowLeft, KeyCode::KeyA]),
            right: keys.any_pressed([KeyCode::ArrowRight, KeyCode::KeyD]),
            up: keys.any_pressed([KeyCode::ArrowUp, KeyCode::KeyW]),
            down: keys.any_pressed([KeyCode::ArrowDown, KeyCode::KeyS]),
            jump: keys.pressed(KeyCode::Space),
        };
        for p in &pads {
            i.left |= p.any_pressed([GamepadButton::LeftTrigger, GamepadButton::LeftTrigger2, GamepadButton::DPadLeft]);
            i.right |= p.any_pressed([GamepadButton::RightTrigger, GamepadButton::RightTrigger2, GamepadButton::DPadRight]);
            i.up |= p.pressed(GamepadButton::DPadUp) || p.left_stick().y > 0.4;
            i.down |= p.pressed(GamepadButton::DPadDown) || p.left_stick().y < -0.4;
            i.jump |= p.pressed(GamepadButton::South);
        }
        i
    };
    sim.0.advance(dt, input);
    let events = std::mem::take(&mut sim.0.events);
    happen.0.extend(events);
    if sim.0.mode == Mode::Finished {
        next.set(Phase::Outro);
    }
}

fn results(keys: Res<ButtonInput<KeyCode>>, mut sim: ResMut<Sim>, mut pose: ResMut<hero::Pose>, mut next: ResMut<NextState<Phase>>) {
    if keys.just_pressed(KeyCode::Enter) {
        sim.0 = Game::new();
        pose.act = None;
        next.set(Phase::Intro);
    }
}

/// Save pictures at the requested times, then quit once they are written.
fn capture(
    mut commands: Commands, time: Res<Time>, config: Res<Config>, targets: Res<Targets>, sim: Res<Sim>, phase: Res<State<Phase>>,
    mut t: Local<f32>, mut done: Local<usize>, mut linger: Local<u32>, mut exit: MessageWriter<AppExit>,
) {
    let Some(screen) = targets.screen.as_ref().filter(|_| config.headless) else { return };
    *t += time.delta_secs();
    if let Some(at) = config.shots.get(*done) {
        if *t >= *at {
            let _ = std::fs::create_dir_all(&config.out);
            let path = format!("{}/{:03}_{:05.1}s.png", config.out, *done, at);
            println!("{path}: {:?} s={:.0} {:?}", phase.get(), sim.0.loc.s, sim.0.mode);
            commands.spawn(Screenshot::image(screen.clone())).observe(save_to_disk(path));
            *done += 1;
        }
    } else {
        *linger += 1;
        if *linger > 40 {
            exit.write(AppExit::Success);
        }
    }
}

/// Uses the wall clock, because captures run on a fixed time step.
fn report(config: Res<Config>, sim: Res<Sim>, phase: Res<State<Phase>>, mut n: Local<(u32, f32, f32)>, mut last: Local<Option<std::time::Instant>>) {
    if !config.fps || *phase.get() == Phase::Loading {
        return;
    }
    let now = std::time::Instant::now();
    let Some(before) = last.replace(now) else { return };
    let dt = (now - before).as_secs_f32();
    n.0 += 1;
    n.1 += dt;
    n.2 = n.2.max(dt);
    if n.1 >= 4.0 {
        println!("{:.1} fps, worst frame {:.0} ms, s={:.0}", n.0 as f32 / n.1, n.2 * 1000.0, sim.0.loc.s);
        *n = (0, 0.0, 0.0);
    }
}
