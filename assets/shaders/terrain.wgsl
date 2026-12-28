// Forest floor blended from scanned layers. Vertex colour: r pebbles, g leaf litter, b rock, a wetness.
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

@group(#{MATERIAL_BIND_GROUP}) @binding(100) var samp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var moss_d: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var moss_n: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var peb_d: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var peb_n: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var leaf_d: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var leaf_n: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(107) var rock_d: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(108) var rock_n: texture_2d<f32>;

fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.3, 0.6, 0.1)); }

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, front);
    // Multisampling can extrapolate slightly outside 0..1 at triangle edges.
    var w = clamp(in.color, vec4<f32>(0.0), vec4<f32>(1.0));
    let p = in.world_position.xyz;
    let n0 = normalize(in.world_normal);
    let uv = p.xz * 0.45;
    // Steep ground is bare rock, projected from the sides so that it does not smear.
    let steep = smoothstep(0.80, 0.62, n0.y);
    w = vec4<f32>(w.rg * (1.0 - steep), max(w.b, steep), w.a);
    let side_x = p.zy * 0.4;
    let side_z = p.xy * 0.4;
    let f = smoothstep(0.3, 0.7, n0.x * n0.x / max(n0.x * n0.x + n0.z * n0.z, 1e-4));

    let a = textureSample(moss_d, samp, uv).rgb * vec3<f32>(0.36, 0.47, 0.25);
    let b = textureSample(peb_d, samp, p.xz * 0.7).rgb;
    let c = textureSample(leaf_d, samp, uv * 1.1).rgb * vec3<f32>(0.85, 0.72, 0.6);
    let d = mix(textureSample(rock_d, samp, side_z).rgb, textureSample(rock_d, samp, side_x).rgb, f) * vec3<f32>(0.75, 0.82, 0.65);

    // Height-aware blending, using brightness as a stand-in for height.
    var k = vec4<f32>(max(1.0 - w.r - w.g - w.b, 0.0), w.r, w.g, w.b);
    k = k * (vec4<f32>(lum(a), lum(b), lum(c), lum(d)) + 0.12);
    k = pow(k, vec4<f32>(1.8));
    k = k / max(k.x + k.y + k.z + k.w, 1e-4);

    var col = a * k.x + b * k.y + c * k.z + d * k.w;
    let nm = textureSample(moss_n, samp, uv).xyz * k.x + textureSample(peb_n, samp, p.xz * 0.7).xyz * k.y
        + textureSample(leaf_n, samp, uv * 1.1).xyz * k.z + mix(textureSample(rock_n, samp, side_z).xyz, textureSample(rock_n, samp, side_x).xyz, f) * k.w;
    let t = nm * 2.0 - 1.0;
    let n = normalize(n0 + vec3<f32>(t.x, 0.0, -t.y) * 0.9);

    // Break up tiling with broad, slow variation.
    let v = sin(p.x * 0.31 + sin(p.z * 0.23) * 2.0) * sin(p.z * 0.27 + 1.0);
    col *= 0.85 + 0.18 * v;
    col *= mix(1.0, 0.45, w.a);

    pbr.material.base_color = vec4<f32>(col, 1.0);
    pbr.material.perceptual_roughness = mix(0.95, 0.35, w.a);
    pbr.N = n;
    pbr.world_normal = n0;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
