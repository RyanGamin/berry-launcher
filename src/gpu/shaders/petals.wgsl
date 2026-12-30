// GPU-instanced falling cherry blossom petals with 3D tumble & depth parallax.

struct PetalUniforms {
    resolution: vec2<f32>,
    parallax_offset: vec2<f32>,
    petal_a: vec4<f32>,
    petal_b: vec4<f32>,
    time: f32,
    is_srgb_surface: f32,
    opacity_mul: f32,
    _pad: f32,
}

@group(0) @binding(0) var<uniform> u: PetalUniforms;

struct PetalInput {
    @location(0) pos_size: vec4<f32>,    // x, y (0..1 norm), size_px, depth
    @location(1) motion: vec4<f32>,      // angle, spin, hue_mix, alpha
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) hue_mix: f32,
    @location(2) alpha: f32,
    @location(3) spin: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, inst: PetalInput) -> VsOut {
    var quad = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let q = quad[vid];
    let angle = inst.motion.x;
    let c = cos(angle);
    let s = sin(angle);
    let depth = inst.pos_size.w;

    // 3D tumble squash gives authentic fluttering depth
    let tumble = 0.55 + 0.45 * abs(cos(u.time * (0.9 + inst.motion.y * 0.4) + inst.motion.z * 6.28));
    let sz = inst.pos_size.z * depth;
    let scaled = vec2<f32>(q.x * sz * 1.15, q.y * sz * 0.78 * tumble);
    let rot = vec2<f32>(scaled.x * c - scaled.y * s, scaled.x * s + scaled.y * c);

    // Apply 3D parallax offset proportional to petal depth
    let center_px = (inst.pos_size.xy - u.parallax_offset * 0.045 * depth) * u.resolution + rot;
    let ndc = vec2<f32>(
        center_px.x / max(u.resolution.x, 1.0) * 2.0 - 1.0,
        1.0 - center_px.y / max(u.resolution.y, 1.0) * 2.0
    );

    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.local = q;
    out.hue_mix = inst.motion.z;
    out.alpha = inst.motion.w * u.opacity_mul;
    out.spin = tumble;
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(lo, hi, c > vec3<f32>(0.04045));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Organic notched cherry blossom petal SDF
    let p = in.local * vec2<f32>(1.15, 0.95);
    let notch = smoothstep(0.0, 0.55, abs(p.y)) * smoothstep(0.2, 0.85, p.x) * 0.28;
    let d = length(vec2<f32>(p.x + notch * 0.35, p.y * (1.0 + p.x * 0.28))) - 0.72;
    let aa = fwidth(d) + 0.04;
    let cov = 1.0 - smoothstep(-aa, aa, d);
    if (cov <= 0.005) {
        discard;
    }

    var col = mix(u.petal_a.rgb, u.petal_b.rgb, in.hue_mix);
    // Warm pearlescent sheen across one half of the petal
    let sheen = smoothstep(-0.6, 0.7, -in.local.x - in.local.y * 0.5);
    col = mix(col, vec3<f32>(1.0, 0.98, 1.0), sheen * 0.38 * in.spin);

    let a = cov * in.alpha;
    if (u.is_srgb_surface > 0.5) {
        col = srgb_to_linear(col);
    }
    return vec4<f32>(col * a, a);
}
