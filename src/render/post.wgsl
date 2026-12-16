struct PostUniforms {
    resolution: vec2<f32>,
    time: f32,
    glitch: f32,
    blur: f32,
    pixel_size: f32,
    shake: f32,
    collapse: f32,
    vignette: f32,
    grain: f32,
    bg_alpha: f32,
    _pad: f32,
};

@group(0) @binding(0) var<uniform> p: PostUniforms;
@group(1) @binding(0) var scene_tex: texture_2d<f32>;
@group(1) @binding(1) var scene_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var pos = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    var out: VsOut;
    let xy = pos[vid];
    out.pos = vec4<f32>(xy, 0.0, 1.0);
    out.uv = vec2<f32>(xy.x * 0.5 + 0.5, 0.5 - xy.y * 0.5);
    return out;
}

fn rand2(st: vec2<f32>) -> f32 {
    return fract(sin(dot(st, vec2<f32>(12.9898, 78.233))) * 43758.5453123);
}

fn barrel(uv: vec2<f32>, strength: f32) -> vec2<f32> {
    let q = uv * 2.0 - vec2<f32>(1.0);
    let r2 = dot(q, q);
    return (q * (1.0 + strength * r2)) * 0.5 + vec2<f32>(0.5);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var uv = in.uv;

    if (p.shake > 0.001) {
        let sx = (rand2(vec2<f32>(p.time * 12.0, 1.0)) - 0.5) * p.shake * 0.06;
        let sy = (rand2(vec2<f32>(p.time * 12.0, 2.0)) - 0.5) * p.shake * 0.06;
        uv += vec2<f32>(sx, sy);
    }

    if (p.pixel_size > 1.0) {
        uv = floor(uv * p.pixel_size) / p.pixel_size;
    }

    if (p.collapse > 0.001) {
        uv = barrel(uv, p.collapse * 2.0);
        if (length(uv * 2.0 - vec2<f32>(1.0)) > 1.0 - p.collapse) {
            return vec4<f32>(0.0, 0.0, 0.0, 0.0);
        }
    }

    var col = textureSample(scene_tex, scene_sampler, uv);

    // Radial zoom blur (matches original setwall.c startup blur)
    if (p.blur > 0.001) {
        let center = vec2<f32>(0.5, 0.5);
        let dir = uv - center;
        let len = max(length(dir), 0.0001);
        let ndir = dir / len;
        var acc = col;
        for (var i: i32 = 1; i < 8; i = i + 1) {
            let off = ndir * p.blur * f32(i) * 0.012;
            acc += textureSample(scene_tex, scene_sampler, clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)));
            acc += textureSample(scene_tex, scene_sampler, clamp(uv - off, vec2<f32>(0.0), vec2<f32>(1.0)));
        }
        col = acc / 15.0;
    }

    // Chromatic glitch (matches original setwall.c exit/keypress glitch)
    if (p.glitch > 0.001) {
        let jitter = (rand2(vec2<f32>(floor(uv.y * 24.0), p.time)) - 0.5) * 0.04 * p.glitch;
        let block = select(0.0, 0.08 * p.glitch, rand2(vec2<f32>(floor(uv.y * 10.0), p.time * 2.0)) > 0.92);
        let r = textureSample(scene_tex, scene_sampler, clamp(uv + vec2<f32>(jitter + block, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
        let b = textureSample(scene_tex, scene_sampler, clamp(uv - vec2<f32>(jitter, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
        col = vec4<f32>(r, col.g, b, col.a);
    }

    // Subtle vignette + film grain
    let dist = length(in.uv * 2.0 - vec2<f32>(1.0));
    let vig = 1.0 - p.vignette * dist * dist * 0.5;
    let g = (rand2(in.uv + vec2<f32>(p.time)) - 0.5) * p.grain;
    let rgb = clamp(col.rgb * vig + vec3<f32>(g), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(rgb, clamp(col.a, p.bg_alpha, 1.0));
}
