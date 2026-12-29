// River surface. uv = (metres downstream, metres right). Colour: r foam, g speed/4, b depth/2, a edge.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{view, globals},
}

struct Water { mirror_height: f32, rain: f32, flash: f32, mirror_on: f32 }
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> water: Water;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var ripple: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var mirror: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var mirror_samp: sampler;

// Two half-overlapped phases, so differing speeds never stretch the pattern without limit.
fn flowing(uv: vec2<f32>, speed: f32, scale: vec2<f32>) -> vec4<f32> {
    let t = globals.time * 0.45;
    let a = fract(t);
    let b = fract(t + 0.5);
    let shift = vec2<f32>(speed / 0.45, 0.0);
    let ta = textureSample(ripple, samp, (uv - shift * (a - 0.5)) * scale);
    let tb = textureSample(ripple, samp, (uv - shift * (b - 0.5)) * scale + vec2<f32>(0.37, 0.61));
    return mix(ta, tb, abs(a * 2.0 - 1.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    let foam_w = clamp(in.color.r, 0.0, 1.0);
    let speed = in.color.g * 4.0;
    let depth = in.color.b * 2.0;
    let n0 = normalize(in.world_normal);

    let big = flowing(in.uv, speed, vec2<f32>(0.16, 0.28));
    let small = flowing(in.uv + 3.1, speed * 1.1, vec2<f32>(0.55, 0.85));
    var slope = (big.xy * 2.0 - 1.0) * (0.16 + 0.30 * foam_w) + (small.xy * 2.0 - 1.0) * (0.10 + 0.22 * foam_w);
    // Rain pocks.
    let r1 = textureSample(ripple, samp, in.world_position.xz * 2.3 + globals.time * vec2<f32>(1.7, -2.1)).xy;
    slope += (r1 * 2.0 - 1.0) * 0.25 * water.rain;
    let n = normalize(n0 + vec3<f32>(slope.x, 0.0, slope.y));

    let v = normalize(view.world_position.xyz - in.world_position.xyz);
    let facing = clamp(dot(n, v), 0.0, 1.0);
    let fresnel = 0.03 + 0.97 * pow(1.0 - facing, 5.0);

    // Foam: fine lace broken up by larger patches, solid only where the water is really churning.
    let lace = flowing(in.uv, speed, vec2<f32>(0.75, 2.1)).b * 0.6 + small.b * 0.4;
    let patches = flowing(in.uv + 7.7, speed, vec2<f32>(0.10, 0.31)).b;
    let cover = foam_w * (0.45 + 0.75 * patches);
    var foam = smoothstep(1.0 - cover * 0.85, 1.35 - cover * 0.7, lace + cover * 0.25) * 0.85;

    // Where it drops over a ledge the water draws out into long silky threads.
    let veil = 1.0 - smoothstep(0.68, 0.92, n0.y);
    let threads = flowing(in.uv, speed, vec2<f32>(0.06, 2.9)).b * 0.75 + small.b * 0.25;
    foam = mix(foam, 0.18 + 0.72 * smoothstep(0.35, 0.8, threads), veil);

    if !front {
        // From below: bright straight up, where daylight comes through, and dark mirror further off.
        let window = smoothstep(0.25, 0.85, abs(dot(n, v)) + (small.b - 0.5) * 0.25);
        let glow = mix(vec3<f32>(0.035, 0.075, 0.055), vec3<f32>(0.30, 0.40, 0.33), window) + 0.35 * foam;
        var below: FragmentOutput;
        pbr.material.base_color.a = 1.0;
        below.color = main_pass_post_lighting_processing(pbr, vec4<f32>(glow, mix(0.94, 0.45, window * (1.0 - foam))));
        return below;
    }

    // Peat-stained mountain water: amber where shallow, bottle green to near black where deep.
    let shallow = vec3<f32>(0.115, 0.085, 0.035);
    let deep = vec3<f32>(0.010, 0.022, 0.016);
    let body = mix(shallow, deep, smoothstep(0.05, 1.0, depth));
    pbr.material.base_color = vec4<f32>(mix(body, vec3<f32>(0.72, 0.76, 0.74), foam), 1.0);
    pbr.material.perceptual_roughness = mix(0.16, 0.8, foam);
    pbr.material.reflectance = vec3<f32>(0.25);
    pbr.N = n;
    var col = apply_pbr_lighting(pbr).rgb;

    // Planar reflection of the trees, wobbled by the surface.
    var suv = in.position.xy / view.viewport.zw;
    let dist = length(view.world_position.xyz - in.world_position.xyz);
    suv += vec2<f32>(slope.x, slope.y) * 0.22 / (1.0 + dist * 0.05);
    let refl = textureSampleLevel(mirror, mirror_samp, clamp(suv, vec2<f32>(0.002), vec2<f32>(0.998)), 0.0).rgb;
    // The mirror plane is flat, so fade it out where the river has fallen away from it.
    let off = abs(in.world_position.y - water.mirror_height);
    let trust = water.mirror_on * (1.0 - smoothstep(0.8, 3.0, off) * 0.5) * smoothstep(0.3, 0.8, n0.y);
    col = mix(col, refl, clamp(fresnel * 1.15 + 0.05, 0.0, 0.95) * trust * (1.0 - foam));
    col += vec3<f32>(0.4, 0.45, 0.5) * water.flash * fresnel;

    var alpha = mix(0.35, 0.97, smoothstep(0.0, 0.75, depth));
    alpha = max(alpha, max(foam, fresnel));
    alpha *= smoothstep(0.0, 0.05, depth + foam * 0.03);
    var out: FragmentOutput;
    pbr.material.base_color.a = alpha;
    out.color = main_pass_post_lighting_processing(pbr, vec4<f32>(col, alpha));
    return out;
}
