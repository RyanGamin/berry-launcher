// Screen-space optical model of a convex front surface and flat rear surface.
// The color attachment is copied immediately before the lens batch. Its sRGB
// texture view decodes even the bilinear interpolation to linear light.
struct GlassGlobals {
    resolution: vec2<f32>,
    pixels_per_point: f32,
    is_srgb_surface: f32,
    refraction_mul: f32,
    diffusion: f32,
    tint: f32,
    profile_blur: f32,
    accent_primary: vec4<f32>,
    glass_tint: vec4<f32>,
}

struct GlassParams {
    rect_px: vec4<f32>,
    style: vec4<f32>,
    opts: vec4<f32>,
    optics: vec4<f32>, // bevel width, thickness, IOR, red-to-green IOR difference
    companion_px: vec4<f32>,
}

@group(0) @binding(0) var<uniform> g: GlassGlobals;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var backdrop: texture_2d<f32>;
@group(0) @binding(3) var<storage, read> instances: array<GlassParams>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) @interpolate(flat) idx: u32,
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> VsOut {
    var vertices = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    return VsOut(vec4<f32>(vertices[vid], 0.0, 1.0), iid);
}

struct Field {
    distance: f32,
    gradient: vec2<f32>,
}

fn rounded_box(point: vec2<f32>, rect: vec4<f32>, radius: f32) -> Field {
    let local = point - (rect.xy + rect.zw) * 0.5;
    let half_size = (rect.zw - rect.xy) * 0.5;
    let r = clamp(radius, 0.0, min(half_size.x, half_size.y));
    let q = abs(local) - half_size + r;
    let outer = max(q, vec2<f32>(0.0));
    let length_out = length(outer);
    var gradient = select(vec2<f32>(0.0, sign(local.y)), vec2<f32>(sign(local.x), 0.0), q.x > q.y);
    if (length_out > 0.0001) {
        gradient = outer * sign(local) / length_out;
    }
    return Field(length_out + min(max(q.x, q.y), 0.0) - r, gradient);
}

fn smooth_union(a: Field, b: Field, k: f32) -> Field {
    let h = clamp(0.5 + 0.5 * (b.distance - a.distance) / k, 0.0, 1.0);
    // This gradient is the analytic derivative of the polynomial smooth minimum.
    return Field(mix(b.distance, a.distance, h) - k * h * (1.0 - h), mix(b.gradient, a.gradient, h));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(c / 12.92, pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c > vec3<f32>(0.04045));
}

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(12.92 * c, 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c > vec3<f32>(0.0031308));
}

const VIEW = vec3<f32>(0.0, 0.0, 1.0);
const LUMINANCE = vec3<f32>(0.2126, 0.7152, 0.0722);

fn ray_offset(normal: vec3<f32>, ior: f32, thickness: f32, air_gap: f32) -> vec2<f32> {
    // Reverse trace a camera ray through air → glass → air. z<0 travels toward
    // the backdrop. Intersect each transmitted ray with its next screen plane.
    let inside = refract(-VIEW, normal, 1.0 / ior);
    let outside = refract(inside, VIEW, ior);
    return thickness * inside.xy / max(-inside.z, 0.12)
        + air_gap * outside.xy / max(-outside.z, 0.12);
}

fn trace(point: vec2<f32>, normal: vec3<f32>, ior: f32, thickness: f32, air_gap: f32) -> vec2<f32> {
    let limit = 24.0 * g.pixels_per_point;
    let shift = ray_offset(normal, ior, thickness, air_gap) * g.refraction_mul;
    return point + clamp(shift, vec2<f32>(-limit), vec2<f32>(limit));
}

fn read_backdrop(p: vec2<f32>) -> vec3<f32> {
    let safe = clamp(p, vec2<f32>(0.5), g.resolution - 0.5);
    return textureSampleLevel(backdrop, samp, safe / g.resolution, 0.0).rgb;
}

// Rotate the weighted disc by a subpixel-stable pattern so high-contrast
// glyphs do not form aligned copies when the taps are far apart.
fn readability_blur(point: vec2<f32>, pixel: vec2<f32>, radius: f32, center: vec3<f32>) -> vec3<f32> {
    let noise = fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))));
    let angle = noise * 0.78539816;
    let x = vec2<f32>(cos(angle), sin(angle)) * radius;
    let y = vec2<f32>(-x.y, x.x);
    let outer_a = (x + y) * 0.7071;
    let outer_b = (x - y) * 0.7071;
    let inner_a = (x + y) * 0.24;
    let inner_b = (x - y) * 0.24;
    let outer = read_backdrop(point + x) + read_backdrop(point - x)
        + read_backdrop(point + y) + read_backdrop(point - y)
        + read_backdrop(point + outer_a) + read_backdrop(point - outer_a)
        + read_backdrop(point + outer_b) + read_backdrop(point - outer_b);
    let inner = read_backdrop(point + inner_a) + read_backdrop(point - inner_a)
        + read_backdrop(point + inner_b) + read_backdrop(point - inner_b);
    let mid_x = x * 0.60;
    let mid_y = y * 0.60;
    let middle = read_backdrop(point + mid_x) + read_backdrop(point - mid_x)
        + read_backdrop(point + mid_y) + read_backdrop(point - mid_y);
    return center * 0.10 + inner * 0.09 + middle * 0.065 + outer * 0.035;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let m = instances[in.idx];
    let kind = i32(m.style.y + 0.5);
    let clear_action = kind == 6;
    let point = in.pos.xy;
    var field = rounded_box(point, m.rect_px, m.style.x);
    if (m.opts.w > 0.0) {
        let companion = rounded_box(point, m.companion_px, m.style.x);
        field = smooth_union(field, companion, m.opts.w);
    }
    let d = field.distance;
    let aa = max(0.5, 0.5 * fwidth(d));
    let coverage = 1.0 - smoothstep(-aa, aa, d);
    if (coverage <= 0.0) {
        discard;
    }

    // Lift a softened elliptical bevel inward from the SDF's zero contour.
    // h(t) = sqrt(1-u²), u = 0.92(1-t). The derivative falls to zero at the join.
    let t = clamp(-d / max(m.optics.x, 1.0), 0.0, 1.0);
    let u = 0.92 * (1.0 - t);
    let height = sqrt(1.0 - u * u);
    let slope = 0.92 * 0.76 * u / height;
    let local = (2.0 * point - m.rect_px.xy - m.rect_px.zw) / max(m.rect_px.zw - m.rect_px.xy, vec2<f32>(1.0));
    let dome = clamp(local, vec2<f32>(-1.0), vec2<f32>(1.0)) * 0.13 * t;
    let normal = normalize(vec3<f32>(field.gradient * slope + dome, 1.0));
    let thickness = m.optics.y * (0.48 + 0.52 * height) * (1.0 + 0.10 * m.style.z);
    let gap = m.optics.x * 0.50;
    let green_p = trace(point, normal, m.optics.z, thickness, gap);
    let center = read_backdrop(green_p);
    var transmitted = center;

    // Dispersion is proportional to curvature and vanishes across the center.
    let dispersion = m.optics.w * (1.0 - t) * (1.0 - t);
    if (dispersion > 0.00025 && g.refraction_mul > 0.0) {
        let red = read_backdrop(trace(point, normal, m.optics.z - dispersion, thickness, gap)).r;
        let blue = read_backdrop(trace(point, normal, m.optics.z + dispersion, thickness, gap)).b;
        transmitted = vec3<f32>(red, center.g, blue);
    }
    let softness = g.diffusion * m.opts.z * t;
    if (g.profile_blur > 0.0) {
        // Keep the outer bevel clear and fit the blur and ray shift into the
        // same captured backdrop footprint.
        let interior = smoothstep(0.06, 0.84, t);
        let shift = abs(green_p - point);
        let available = max(24.0 * g.pixels_per_point - max(shift.x, shift.y), 0.0);
        let radius = min(available, g.profile_blur * g.pixels_per_point * (0.74 + 0.26 * m.opts.z) * interior * select(1.0, 0.60, clear_action));
        if (radius > 0.85 * g.pixels_per_point) {
            let strength = min(0.79 + 0.013 * g.profile_blur, 1.0) * interior * select(1.0, 0.70, clear_action);
            transmitted = mix(transmitted, readability_blur(green_p, point, radius, center), strength);
        }
    } else if (softness > 0.025) {
        // The original optical diffusion used by True liquid glass.
        let tap = vec2<f32>(1.0, 0.8) * (0.65 + 1.7 * softness) * g.pixels_per_point;
        let diffuse = (read_backdrop(green_p - tap) + read_backdrop(green_p + tap)) * 0.5;
        transmitted = mix(transmitted, diffuse, 0.38 * softness);
    }

    let lum = dot(transmitted, LUMINANCE);
    let colored = max(mix(vec3<f32>(lum), transmitted, 1.10), vec3<f32>(0.0));
    let accent = to_linear(g.accent_primary.rgb);
    let tint = to_linear(g.glass_tint.rgb);
    let accent_enabled = g.glass_tint.a;
    let material_tint = mix(vec3<f32>(dot(tint, LUMINANCE)), tint, accent_enabled);
    let action = kind == 1 || kind == 2;
    var material = mix(colored, material_tint, 0.045 + 0.20 * g.tint + 0.15 * m.opts.y);
    if (action) {
        // Preserve a readable field for dark button text by raising only deep
        // shadows. Bright image detail keeps its own contrast and color.
        let floor_light = mix(vec3<f32>(0.30), accent, (0.23 + 0.30 * g.tint) * accent_enabled);
        material = floor_light + (vec3<f32>(1.0) - floor_light) * min(colored, vec3<f32>(1.0));
        if (accent_enabled == 0.0 && dot(g.accent_primary.rgb, LUMINANCE) <= 0.42) {
            // Dark accents already have white action labels.
            material = vec3<f32>(0.018) + 0.16 * colored;
        }
    } else if (clear_action) {
        let tint_mix = (0.06 + 0.18 * g.tint) * accent_enabled;
        let readable = 1.0 - smoothstep(0.17, 0.94, lum) * 0.45;
        material = mix(colored, material_tint, tint_mix) * readable;
    } else {
        let bright = smoothstep(0.24, 0.88, lum);
        let text_shade = select(0.24, 0.43, kind == 4);
        material *= 1.0 - text_shade * bright;
        if (kind == 3) {
            // Neutral-density adaptation under dialog labels. Preserve the
            // stronger optical image at the bevel, outside the reading area.
            let interior = smoothstep(0.12, 0.90, t);
            let exposure = mix(0.63, 0.25, smoothstep(0.15, 0.78, lum));
            let readability_exposure = 1.0 - 0.30 * smoothstep(7.0, 24.0, g.profile_blur);
            material *= mix(0.84, exposure * readability_exposure, interior);
        }
        material = mix(material, accent, m.style.w * 0.05 * accent_enabled);
    }

    // Schlick Fresnel plus two broad environment lights. Both follow the
    // surface normal. The reflected scene gives the rim its local luminance.
    let cos_nv = max(dot(normal, VIEW), 0.0);
    let ratio = (m.optics.z - 1.0) / (m.optics.z + 1.0);
    let f0 = ratio * ratio;
    let fresnel = f0 + (1.0 - f0) * pow(1.0 - cos_nv, 3.0);
    let reflected = reflect(-VIEW, normal);
    let reflection_px = point + reflected.xy * min(m.optics.x * 0.58, 19.0 * g.pixels_per_point);
    let environment = read_backdrop(reflection_px);
    let edge = 1.0 - t;
    let sky = normalize(vec3<f32>(-0.45, -0.75, 0.70));
    let bounce = normalize(vec3<f32>(0.66, 0.75, 0.30));
    let sky_glint = pow(max(dot(reflected, sky), 0.0), 11.0);
    let ground_glint = pow(max(dot(reflected, bounce), 0.0), 9.0);
    let environment_light = 0.25 + 0.75 * sqrt(max(dot(environment, LUMINANCE), 0.0));
    var light = mix(material, environment, fresnel * (0.32 + 0.68 * edge));
    light += edge * environment_light * (0.43 * sky_glint + 0.16 * ground_glint) * select(1.0, 1.62, clear_action);
    light = clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
    let color = select(to_srgb(light), light, g.is_srgb_surface > 0.5);
    let alpha = coverage * m.opts.x;
    return vec4<f32>(color * alpha, alpha);
}
