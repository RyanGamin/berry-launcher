// Multi-layer Cherry Grove backdrop shader:
// - Cover-fit aspect preserving UV mapping
// - Smooth cross-fade between theme landscapes
// - Optional 3D parallax (spatial depth mask + perspective tilt + tab camera pan)
// - Selective HSV blossom hue shift when Custom accent theme is active
// - Accent-harmonized atmospheric veil & soft page scrim

struct BackdropUniforms {
    resolution: vec2<f32>,
    parallax_offset: vec2<f32>,
    tab_pan: f32,
    parallax_enabled: f32,
    bg_blend: f32,
    tint_strength: f32,
    page_scrim: f32,
    hue_shift_rad: f32,
    sat_mul: f32,
    custom_mode: f32,
    bg_aspect: f32,
    time: f32,
    is_srgb_surface: f32,
    grove_sky: u32,
    accent_primary: vec4<f32>,
    scrim_tint: vec4<f32>,
}

@group(0) @binding(0) var<uniform> u: BackdropUniforms;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var tex_prev: texture_2d<f32>;
@group(0) @binding(3) var tex_curr: texture_2d<f32>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn fullscreen_triangle(vid: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let p = positions[vid];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    return fullscreen_triangle(vid);
}

@vertex
fn vs_mask_corner(@builtin(vertex_index) vid: u32, @builtin(instance_index) corner: u32) -> VsOut {
    var out = fullscreen_triangle(vid);
    // Mirror the same curve into each of the four corner viewports.
    out.uv.x = select(1.0 - out.uv.x, out.uv.x, (corner & 1u) != 0u);
    out.uv.y = select(1.0 - out.uv.y, out.uv.y, (corner & 2u) != 0u);
    return out;
}

@fragment
fn fs_mask_corner(in: VsOut) -> @location(0) vec4<f32> {
    // A fourth-order superellipse joins the straight edges with zero curvature.
    let squared = in.uv * in.uv;
    let curve = dot(squared, squared) - 1.0;
    let aa = max(fwidth(curve) * 0.5, 0.0001);
    let coverage = 1.0 - smoothstep(-aa, aa, curve);
    return vec4<f32>(0.0, 0.0, 0.0, coverage);
}

fn cover_uv(uv: vec2<f32>, screen_aspect: f32, img_aspect: f32) -> vec2<f32> {
    var s = uv - vec2<f32>(0.5, 0.5);
    if (screen_aspect > img_aspect) {
        s.y *= img_aspect / screen_aspect;
    } else {
        s.x *= screen_aspect / img_aspect;
    }
    return s + vec2<f32>(0.5, 0.5);
}

// Spatial depth approximation tailored to the Cherry Grove river valley:
// Horizon/sky center is far (~0.15), left hillside mid (~0.55),
// overhanging right canopy & foreground banks near (~1.0).
fn grove_depth(uv: vec2<f32>) -> f32 {
    let right_tree = smoothstep(0.45, 0.88, uv.x) * (1.0 - smoothstep(0.55, 0.90, uv.y) * 0.25);
    let left_hill = (1.0 - smoothstep(0.05, 0.52, uv.x)) * smoothstep(0.18, 0.62, uv.y);
    let foreground = smoothstep(0.62, 1.0, uv.y);
    let center_horizon = exp(-dot((uv - vec2<f32>(0.48, 0.48)) * vec2<f32>(1.8, 2.2), (uv - vec2<f32>(0.48, 0.48)) * vec2<f32>(1.8, 2.2)));
    let d = 0.20 + right_tree * 0.62 + left_hill * 0.34 + foreground * 0.40 - center_horizon * 0.16;
    return clamp(d, 0.10, 1.05);
}

fn rgb2hsv(c: vec3<f32>) -> vec3<f32> {
    let mx = max(max(c.r, c.g), c.b);
    let mn = min(min(c.r, c.g), c.b);
    let d = mx - mn;
    var h = 0.0;
    if (d > 1e-5) {
        if (mx == c.r) {
            h = ((c.g - c.b) / d) % 6.0;
            if (h < 0.0) { h += 6.0; }
        } else if (mx == c.g) {
            h = (c.b - c.r) / d + 2.0;
        } else {
            h = (c.r - c.g) / d + 4.0;
        }
        h = h / 6.0;
    }
    let s = select(0.0, d / mx, mx > 1e-5);
    return vec3<f32>(h, s, mx);
}

fn hsv2rgb(hsv: vec3<f32>) -> vec3<f32> {
    let h = fract(hsv.x) * 6.0;
    let s = hsv.y;
    let v = hsv.z;
    let c = v * s;
    let x = c * (1.0 - abs((h % 2.0) - 1.0));
    let m = v - c;
    var rgb = vec3<f32>(0.0);
    if (h < 1.0) { rgb = vec3<f32>(c, x, 0.0); }
    else if (h < 2.0) { rgb = vec3<f32>(x, c, 0.0); }
    else if (h < 3.0) { rgb = vec3<f32>(0.0, c, x); }
    else if (h < 4.0) { rgb = vec3<f32>(0.0, x, c); }
    else if (h < 5.0) { rgb = vec3<f32>(x, 0.0, c); }
    else { rgb = vec3<f32>(c, 0.0, x); }
    return rgb + vec3<f32>(m);
}

fn selective_blossom_shift(col: vec3<f32>, shift_rad: f32, sat_mul: f32) -> vec3<f32> {
    let hsv = rgb2hsv(col);
    let deg = hsv.x * 360.0;
    var dh = abs(((deg - 332.0 + 180.0) % 360.0) - 180.0);
    let hue_w = clamp(1.0 - (dh - 24.0) / 34.0, 0.0, 1.0);
    let pinkness = clamp(((col.r - col.g) * 2.4 + (col.b - col.g) * 1.3 - 0.03) / 0.16, 0.0, 1.0);
    let sat_w = clamp((hsv.y - 0.06) / 0.14, 0.0, 1.0);
    let val_w = clamp((hsv.z - 0.15) / 0.18, 0.0, 1.0);
    let not_sky = clamp(1.0 - ((col.b - col.r) - 0.09) / 0.18, 0.0, 1.0);
    let w = hue_w * pinkness * sat_w * val_w * not_sky;
    if (w < 0.002) {
        return col;
    }
    let shift_norm = shift_rad / 6.28318530718;
    let shifted = hsv2rgb(vec3<f32>(fract(hsv.x + shift_norm), clamp(hsv.y * sat_mul, 0.0, 0.94), hsv.z));
    return mix(col, shifted, w);
}

fn soft_light(base: vec3<f32>, blend: vec3<f32>) -> vec3<f32> {
    let lo = 2.0 * base * blend + base * base * (1.0 - 2.0 * blend);
    let hi = sqrt(max(base, vec3<f32>(0.0))) * (2.0 * blend - 1.0) + 2.0 * base * (1.0 - blend);
    return select(lo, hi, blend > vec3<f32>(0.5));
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(lo, hi, c > vec3<f32>(0.04045));
}

fn sky_lighting(col: vec3<f32>, uv: vec2<f32>, sky: f32) -> vec3<f32> {
    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (u.grove_sky == 2u) {
        let night_sky = mix(vec3<f32>(0.035, 0.055, 0.17), vec3<f32>(0.35, 0.35, 0.56), luma * luma);
        let moonlit_grove = col * vec3<f32>(0.32, 0.39, 0.59) + vec3<f32>(0.016, 0.023, 0.044);
        return mix(moonlit_grove, night_sky, sky);
    }

    let sunset = u.grove_sky == 1u;
    let sun = select(vec2<f32>(0.62, 0.115), vec2<f32>(0.486, 0.435), sunset);
    let from_sun = (uv - sun) * vec2<f32>(u.bg_aspect, 1.0);
    let distance = length(from_sun);
    var scene = col;
    if (sunset) {
        let horizon = uv.y + (uv.x - 0.45) * 0.21;
        let pink = mix(vec3<f32>(0.47, 0.025, 0.36), vec3<f32>(0.96, 0.065, 0.48), smoothstep(0.0, 0.23, horizon));
        let orange = mix(vec3<f32>(0.95, 0.10, 0.19), vec3<f32>(1.0, 0.52, 0.09), smoothstep(0.25, 0.51, horizon));
        let gradient = mix(pink, orange, smoothstep(0.15, 0.39, horizon));
        let clouds = smoothstep(0.60, 0.92, luma);
        let cloud_color = mix(gradient, vec3<f32>(1.0, 0.72, 0.45), clouds * 0.34);
        let pixel = u.bg_aspect / u.resolution.x;
        let square_edge = max(abs(from_sun.x), abs(from_sun.y));
        let sun_core = 1.0 - smoothstep(0.050 - pixel, 0.050 + 2.0 * pixel, square_edge);

        // A hot core bleeds into a wide, low band of atmospheric glow.
        let haze_uv = from_sun * vec2<f32>(3.9, 7.5);
        let haze = exp(-dot(haze_uv, haze_uv));
        let bloom = exp(-distance * distance * 105.0);
        let gold_sky = mix(cloud_color, vec3<f32>(1.0, 0.73, 0.25), haze * 0.76);
        let luminous_sky = mix(gold_sky, vec3<f32>(1.0, 0.96, 0.66), bloom * 0.78);
        let sun_visibility = sun_core * (1.0 - 0.18 * clouds);
        let sunset_sky = mix(luminous_sky, vec3<f32>(1.0, 0.994, 0.91), sun_visibility);
        let grove = col * vec3<f32>(0.75, 0.48, 0.48) + luma * vec3<f32>(0.18, 0.035, 0.065);
        // Treat mixed leaf/sky texels conservatively so the replacement sky
        // cannot color the foliage side of the silhouette.
        let coverage = smoothstep(0.16, 0.94, sky);
        let fringe = 4.0 * coverage * (1.0 - coverage);
        let warm_sky = mix(sunset_sky, vec3<f32>(sunset_sky.r, max(sunset_sky.g, sunset_sky.r * 0.35), sunset_sky.b * 0.70), fringe * 0.34);
        scene = mix(grove, warm_sky, coverage);
    }

    // Integrate projected light through the sky openings between leaf blocks.
    // The radial path uses grove UVs so the same gaps cast beams as the camera moves.
    let falloff = 1.0 - smoothstep(0.09, 0.63, distance);
    let light_height = select(
        smoothstep(0.0, 0.11, uv.y - sun.y),
        0.45 + 0.55 * smoothstep(0.0, 0.16, abs(uv.y - sun.y)),
        sunset
    );
    if (falloff > 0.0 && sky < 1.0 && light_height > 0.0) {
        var transmission = 0.0;
        for (var i = 0u; i < 14u; i++) {
            let t = (f32(i) + 0.5) / 14.0;
            let sample_uv = mix(sun, uv, 0.07 + t * 0.64);
            let opening = textureSampleLevel(tex_curr, samp, sample_uv, 0.0).a;
            transmission += opening * (1.0 - t * 0.68);
        }
        let scatter = smoothstep(0.05, 0.60, transmission / 14.0) * falloff * light_height * (1.0 - sky);
        let light = select(vec3<f32>(1.0, 0.88, 0.64) * 0.28, vec3<f32>(1.0, 0.65, 0.26) * 0.44, sunset);
        scene += light * scatter * (1.0 - scene * 0.66);
    }
    return scene;
}

// Pass 1: writes sRGB-encoded color into offscreen Rgba8Unorm scene_tex
@fragment
fn fs_scene(in: VsOut) -> @location(0) vec4<f32> {
    let screen_aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var uv = cover_uv(in.uv, screen_aspect, u.bg_aspect);

    // Subtle overscan when 3D parallax is enabled so edges never expose empty space
    if (u.parallax_enabled > 0.5) {
        let breath = sin(u.time * 0.28) * 0.0025;
        let zoom = 1.095 + breath;
        var puv = (uv - 0.5) / zoom + 0.5;
        // Projective gentle 3D tilt around center
        let tilt = u.parallax_offset * 0.055;
        let perspective = 1.0 + (puv.x - 0.5) * tilt.x * 0.22 + (puv.y - 0.5) * tilt.y * 0.18;
        puv = (puv - 0.5) * perspective + 0.5;

        // First sample estimates depth, then displace by smooth spatial depth
        let depth = grove_depth(clamp(puv, vec2<f32>(0.0), vec2<f32>(1.0)));
        let cam_pan = vec2<f32>(u.tab_pan * 0.022, 0.0);
        uv = puv - (u.parallax_offset * 0.032 + cam_pan) * depth;
    } else {
        // Minimal calm tab pan only
        let zoom = 1.03;
        uv = (uv - 0.5) / zoom + 0.5;
        uv.x -= u.tab_pan * 0.008;
    }
    uv = clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));

    let c_prev = textureSample(tex_prev, samp, uv).rgb;
    let c_curr = textureSample(tex_curr, samp, uv);
    var col = mix(c_prev, c_curr.rgb, clamp(u.bg_blend, 0.0, 1.0));

    if (u.custom_mode > 0.5) {
        col = selective_blossom_shift(col, u.hue_shift_rad, u.sat_mul);
    }

    col = sky_lighting(col, uv, c_curr.a);

    // Soft-light accent atmospheric wash (matches prototype tint slider)
    let grad_t = clamp(in.uv.x * 0.55 + in.uv.y * 0.45, 0.0, 1.0);
    let wash = mix(u.accent_primary.rgb * 1.04, mix(vec3<f32>(1.0, 0.90, 0.96), u.accent_primary.rgb, 0.45), grad_t);
    let sl = soft_light(col, clamp(wash, vec3<f32>(0.0), vec3<f32>(1.0)));
    col = mix(col, sl, clamp(u.tint_strength * 1.35, 0.0, 0.85));

    // Gentle accent-tinted veil so glass glow and hero typography pop
    let shade = u.scrim_tint.rgb;
    let edge_v = smoothstep(0.32, 1.15, length((in.uv - vec2<f32>(0.5, 0.46)) * vec2<f32>(1.15, 1.05)));
    let top_glow = (1.0 - smoothstep(0.0, 0.42, in.uv.y)) * 0.14;
    let bot_shade = smoothstep(0.55, 1.0, in.uv.y) * 0.24;
    let hero_left = (1.0 - smoothstep(0.0, 0.62, in.uv.x)) * smoothstep(0.10, 0.65, in.uv.y) * 0.16;
    let scrim = edge_v * 0.24 + bot_shade + hero_left + u.tint_strength * 0.34 + u.page_scrim * 0.42 - top_glow;
    // Round the transition into the minimum veil so it cannot leave a visible contour.
    let floor_blend = max(0.065 - abs(scrim - 0.04), 0.0) / 0.065;
    let scrim_amt = min(max(scrim, 0.04) + floor_blend * floor_blend * 0.01625, 0.74);
    col = mix(col, shade, scrim_amt);

    // Subtle warm sunlit blossom lift along upper-right corner
    let sun_d = length((in.uv - vec2<f32>(0.82, 0.12)) * vec2<f32>(1.0, 1.25));
    if (u.grove_sky == 0u) {
        col += u.accent_primary.rgb * exp(-sun_d * sun_d * 2.2) * (0.04 + u.tint_strength * 0.08);
    }

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// Blit scene_tex directly to swapchain surface (handles sRGB conversion cleanly)
@fragment
fn fs_blit(in: VsOut) -> @location(0) vec4<f32> {
    var col = textureSample(tex_curr, samp, in.uv).rgb;
    if (u.is_srgb_surface > 0.5) {
        col = srgb_to_linear(col);
    }
    return vec4<f32>(col, 1.0);
}
