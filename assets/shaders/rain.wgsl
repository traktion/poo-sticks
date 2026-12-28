// Rain streaks in a box that wraps around the camera, animated entirely on the GPU.
#import bevy_pbr::{
    forward_io::Vertex,
    mesh_view_bindings::{view, globals},
    view_transformations::position_world_to_clip,
}
struct Rain { amount: f32, slant: f32, pad0: f32, pad1: f32 }
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> rain: Rain;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) fade: f32,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let size = vec3<f32>(16.0, 10.0, 16.0);
    let cam = view.world_position.xyz;
    let fall = vec3<f32>(rain.slant, -11.0, rain.slant * 0.4);
    let base = v.position + fall * globals.time;
    // normal.x is the drop's random number, uv the corner of the streak.
    let c = (fract((base - cam) / size) - 0.5) * size + cam;
    let axis = normalize(fall);
    let right = normalize(cross(axis, c - cam));
    let p = c + axis * (v.uv.y - 0.5) * 0.42 + right * (v.uv.x - 0.5) * 0.007;
    var o: Out;
    o.clip = position_world_to_clip(p);
    o.uv = v.uv;
    let d = length(c - cam);
    o.fade = select(0.0, 1.0, v.normal.x < rain.amount) * smoothstep(0.6, 1.8, d) * (1.0 - smoothstep(5.0, 8.0, d));
    return o;
}

@fragment
fn fragment(i: Out) -> @location(0) vec4<f32> {
    let a = i.fade * sin(i.uv.y * 3.14159) * 0.22;
    if a < 0.004 { discard; }
    return vec4<f32>(0.55, 0.6, 0.64, a);
}
