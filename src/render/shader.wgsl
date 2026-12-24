struct Uniforms {
    screen_size: vec2<f32>,
    time: f32,
    effect_intensity: f32,
    rect: vec4<f32>,          // x, y, w, h in pixels
    fill_color: vec4<f32>,    // rgba
    border_color: vec4<f32>,  // rgba
    params: vec4<f32>,        // x: radius, y: border_width, z: has_texture (0 or 1), w: alpha
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(1) @binding(0) var card_tex: texture_2d<f32>;
@group(1) @binding(1) var card_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    // 2 triangles forming a quad [0..1]
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    let uv = corners[vid];
    let px = u.rect.xy + uv * u.rect.zw;
    let ndc = vec2<f32>(
        (px.x / u.screen_size.x) * 2.0 - 1.0,
        1.0 - (px.y / u.screen_size.y) * 2.0,
    );
    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = uv;
    return out;
}

fn rounded_box_sdf(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q = abs(p) - half_size + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let size = u.rect.zw;
    let local_pos = (in.uv - vec2<f32>(0.5)) * size;
    let half_size = size * 0.5;
    let radius = min(u.params.x, min(half_size.x, half_size.y));
    let border_w = u.params.y;

    let d = rounded_box_sdf(local_pos, half_size, radius);
    let aa = 1.25;
    let outer_alpha = 1.0 - smoothstep(-aa, aa, d);
    if (outer_alpha <= 0.001) {
        discard;
    }

    var base_col = u.fill_color;
    if (u.params.z > 0.5) {
        let tex_col = textureSample(card_tex, card_sampler, in.uv);
        let t = tex_col.a * u.params.w;
        base_col = vec4<f32>(mix(u.fill_color.rgb, tex_col.rgb, t), max(u.fill_color.a, t));
    }

    // Crisp anti-aliased rounded border + subtle glow
    let inner_mask = 1.0 - smoothstep(-border_w - aa, -border_w + aa, d);
    let border_mask = clamp(outer_alpha - inner_mask, 0.0, 1.0);
    let final_rgb = mix(base_col.rgb, u.border_color.rgb, border_mask * u.border_color.a);
    let final_a = outer_alpha * max(base_col.a, border_mask * u.border_color.a);

    return vec4<f32>(final_rgb, final_a);
}
