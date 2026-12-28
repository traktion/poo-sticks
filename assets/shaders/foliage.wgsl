// Wind for trees, ferns and weed. Vertex colour holds weights, not colour:
//   r = leaf flutter, g = how far this vertex swings with the wind, b = random phase.
#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::globals,
}

struct Wind { strength: f32, tint_amount: f32, pad0: f32, pad1: f32 }
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> wind: Wind;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let m = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0));
    let origin = m[3].xyz;
    let t = globals.time;
    let id = fract(sin(dot(origin.xz, vec2<f32>(12.9898, 78.233))) * 43758.547);
#ifdef VERTEX_COLORS
    let w = v.color;
    // Gusts roll through the wood as a travelling wave.
    let gust = 0.55 + 0.45 * sin(t * 0.7 - origin.x * 0.05 + origin.z * 0.03);
    let sway = sin(t * (1.1 + id * 0.5) + id * 6.28) * 0.5 + 0.6 * gust;
    let push = wind.strength * sway * w.g;
    p.x += push;
    p.z += push * 0.45 * sin(t * 0.9 + id * 9.0);
    p.y -= abs(push) * 0.18;
    let fl = wind.strength * w.r * (0.5 + gust);
    let ph = w.b * 40.0 + t * (5.0 + 4.0 * w.b);
    p.x += fl * sin(ph) * 0.10;
    p.y += fl * sin(ph * 1.31 + 1.7) * 0.10;
    p.z += fl * cos(ph * 0.87) * 0.08;
    // Per-tree and per-spray colour variation.
    let warm = mix(vec3<f32>(0.80, 0.95, 0.72), vec3<f32>(1.18, 1.06, 0.72), id);
    let shade = 0.72 + 0.5 * w.b;
    out.color = vec4<f32>(mix(vec3<f32>(1.0), warm * shade, wind.tint_amount), 1.0);
#endif
    out.world_position = p;
    out.position = position_world_to_clip(p.xyz);
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
#endif
#ifdef VERTEX_UVS_A
    out.uv = v.uv;
#endif
#ifdef VERTEX_TANGENTS
    out.world_tangent = mesh_functions::mesh_tangent_local_to_world(m, v.tangent, v.instance_index);
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
#ifdef VISIBILITY_RANGE_DITHER
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(v.instance_index, m[3]);
#endif
    return out;
}
