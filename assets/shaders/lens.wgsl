// The camera as a wet physical object: droplets, being under water, grade and vignette.
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct Lens { wet: f32, under: f32, time: f32, fade: f32, splash: f32, seed: f32, pad0: f32, pad1: f32 }
@group(0) @binding(0) var tex: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> lens: Lens;

fn hash(p: vec2<f32>) -> vec3<f32> {
    var q = fract(vec3<f32>(p.xyx) * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i).x, hash(i + vec2<f32>(1.0, 0.0)).x, u.x), mix(hash(i + vec2<f32>(0.0, 1.0)).x, hash(i + vec2<f32>(1.0, 1.0)).x, u.x), u.y);
}

// Thickness of the sheet of water sliding down the glass. Tall streaks, tearing open as it drains.
fn sheet(a: vec2<f32>) -> f32 {
    let run = (1.0 - lens.splash) * 1.1;
    let p = vec2<f32>(a.x, a.y - run) + lens.seed;
    let wob = noise(p * vec2<f32>(3.0, 2.0)) * 0.35;
    let n = noise(p * vec2<f32>(4.2, 1.5) + wob) * 0.6 + noise(p * vec2<f32>(10.0, 3.2) + wob * 2.0) * 0.3 + noise(p * vec2<f32>(23.0, 11.0)) * 0.1;
    let gone = 1.0 - lens.splash * 1.05;
    return smoothstep(gone, gone + 0.32, n);
}

// Refraction offset from one layer of drops that run down the glass.
fn drops(uv: vec2<f32>, scale: f32, slide: f32) -> vec2<f32> {
    var g = uv * scale;
    let column = hash(vec2<f32>(floor(g.x), 7.0));
    g.y -= lens.time * slide * (0.4 + column.x);
    let id = floor(g);
    let h = hash(id);
    let centre = 0.5 + (h.xy - 0.5) * 0.4;
    let r = 0.05 + 0.17 * h.z * h.z;
    let d = (fract(g) - centre) * vec2<f32>(1.0, 0.8);
    let on = step(1.0 - lens.wet * 0.6, h.x);
    let m = smoothstep(r, r * 0.35, length(d)) * on;
    return d / r * m;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(tex));
    let aspect = vec2<f32>(size.x / size.y, 1.0);
    var uv = in.uv;
    var spec = 0.0;
    if lens.wet > 0.01 {
        let a = uv * aspect;
        let o = drops(a + 1.3, 3.6, 0.35) * 0.9 + drops(a, 7.0, 0.5) + drops(a + 3.7, 15.0, 0.12) * 0.7;
        uv -= o * 0.035 / aspect;
        spec = max(dot(o, vec2<f32>(-0.5, -0.8)) - 0.45, 0.0) * 0.12;
    }
    var froth = 0.0;
    if lens.splash > 0.02 {
        let a = in.uv * aspect;
        let e = 0.012;
        let h = sheet(a);
        let slope = vec2<f32>(sheet(a + vec2<f32>(e, 0.0)) - h, sheet(a + vec2<f32>(0.0, e)) - h) / e;
        uv += slope * 0.011 / aspect;
        spec += clamp(dot(slope, vec2<f32>(-0.4, -0.6)) - 1.0, 0.0, 3.0) * 0.035;
        // Bubbles in the first instant of a big one.
        let bubbles = noise(a * 38.0 + lens.seed) * noise(a * 11.0 - lens.seed);
        froth = h * smoothstep(0.55, 1.0, lens.splash) * smoothstep(0.18, 0.6, bubbles);
    }
    if lens.under > 0.01 {
        uv += lens.under * 0.012 * vec2<f32>(sin(uv.y * 14.0 + lens.time * 3.0), cos(uv.x * 11.0 + lens.time * 2.3));
    }
    var c = textureSampleLevel(tex, samp, clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999)), 0.0).rgb;
    if lens.under > 0.01 {
        let e = 5.0 / size;
        let blur = (textureSampleLevel(tex, samp, uv + e, 0.0).rgb + textureSampleLevel(tex, samp, uv - e, 0.0).rgb
            + textureSampleLevel(tex, samp, uv + vec2<f32>(e.x, -e.y), 0.0).rgb) / 3.0;
        let murk = mix(c, blur, 0.7) * vec3<f32>(0.55, 0.75, 0.42) + vec3<f32>(0.012, 0.022, 0.010);
        c = mix(c, murk, lens.under);
    }
    c = mix(c, vec3<f32>(0.62, 0.68, 0.66) * max(0.25, dot(c, vec3<f32>(0.5)) + 0.25), froth * 0.6);
    c += spec;
    let q = in.uv - 0.5;
    c *= 1.0 - dot(q, q) * 0.7;
    return vec4<f32>(c * (1.0 - lens.fade), 1.0);
}
