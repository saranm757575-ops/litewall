struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    preset: u32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    // Fullscreen triangle (3 vertices, no vertex buffer needed)
    let x = f32((idx << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(idx & 2u) * 2.0 - 1.0;
    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// 4-octave smooth fBM kept intentionally light for integrated GPUs.
fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.5;
    let rot = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    for (var i = 0; i < 4; i++) {
        v += amp * noise(p);
        p = rot * p * 2.03;
        amp *= 0.5;
    }
    return v;
}

fn preset_aurora(uv: vec2<f32>, p: vec2<f32>, t: f32) -> vec3<f32> {
    // Deep midnight slate base
    let top = vec3<f32>(0.018, 0.028, 0.055);
    let mid = vec3<f32>(0.024, 0.042, 0.072);
    let bot = vec3<f32>(0.010, 0.018, 0.036);
    var col = mix(top, mid, smoothstep(0.0, 0.65, uv.y));
    col = mix(col, bot, smoothstep(0.55, 1.0, uv.y));

    // Flowing aurora ribbons biased gracefully across upper-center/right
    // so the left-side floating stats text breathes over darker calm space.
    let warp1 = fbm(vec2<f32>(p.x * 1.15 + t * 0.045, p.y * 0.7 - t * 0.02));
    let ribbon1_y = 0.36 + 0.14 * sin(p.x * 1.45 + t * 0.16 + warp1 * 3.1);
    let band1 = exp(-pow((uv.y - ribbon1_y) * 5.2, 2.0));
    let curtain1 = smoothstep(0.18, 0.82, fbm(vec2<f32>(p.x * 2.6 - t * 0.05, uv.y * 1.1 + warp1)));

    let warp2 = fbm(vec2<f32>(p.x * 0.9 - t * 0.035, p.y * 0.9 + t * 0.03));
    let ribbon2_y = 0.48 + 0.12 * cos(p.x * 1.1 - t * 0.12 + warp2 * 2.7);
    let band2 = exp(-pow((uv.y - ribbon2_y) * 4.2, 2.0));
    let curtain2 = smoothstep(0.25, 0.88, fbm(vec2<f32>(p.x * 2.0 + t * 0.04, uv.y * 0.9 - warp2)));

    let right_lift = 0.38 + 0.62 * smoothstep(0.02, 0.85, uv.x);
    let teal = vec3<f32>(0.08, 0.62, 0.56);
    let cyan = vec3<f32>(0.10, 0.48, 0.78);
    let violet = vec3<f32>(0.34, 0.18, 0.62);

    col += teal * band1 * curtain1 * 0.42 * right_lift;
    col += cyan * band1 * (1.0 - curtain1) * 0.18 * right_lift;
    col += violet * band2 * curtain2 * 0.36 * right_lift;

    // Gentle horizon glow
    let horizon = exp(-pow((uv.y - 0.82) * 3.2, 2.0));
    col += vec3<f32>(0.03, 0.09, 0.14) * horizon * 0.55;

    return col;
}

fn preset_nebula(uv: vec2<f32>, p: vec2<f32>, t: f32) -> vec3<f32> {
    var col = mix(vec3<f32>(0.015, 0.013, 0.032), vec3<f32>(0.028, 0.018, 0.052), uv.y);
    let q = vec2<f32>(
        fbm(p * 1.25 + vec2<f32>(t * 0.02, -t * 0.015)),
        fbm(p * 1.25 + vec2<f32>(4.2 - t * 0.018, 1.7 + t * 0.012))
    );
    let density = fbm(p * 1.65 + q * 1.8 + vec2<f32>(t * 0.012, 0.0));
    let right_lift = 0.42 + 0.58 * smoothstep(0.0, 0.82, uv.x);

    let indigo = vec3<f32>(0.16, 0.18, 0.52);
    let magenta = vec3<f32>(0.48, 0.16, 0.44);
    let ice = vec3<f32>(0.18, 0.52, 0.72);

    col += indigo * smoothstep(0.28, 0.80, density) * 0.52 * right_lift;
    col += magenta * smoothstep(0.45, 0.88, q.x) * 0.34 * right_lift;
    col += ice * smoothstep(0.50, 0.92, q.y) * 0.28 * right_lift;
    return col;
}

fn preset_dusk(uv: vec2<f32>, p: vec2<f32>, t: f32) -> vec3<f32> {
    let sky_top = vec3<f32>(0.020, 0.024, 0.048);
    let sky_mid = vec3<f32>(0.068, 0.054, 0.105);
    let sky_low = vec3<f32>(0.24, 0.11, 0.14);
    var col = mix(sky_top, sky_mid, smoothstep(0.0, 0.55, uv.y));
    col = mix(col, sky_low, smoothstep(0.45, 0.78, uv.y));

    // Soften horizon/sun edge slightly for cleaner anti-aliasing.
    let sun_pos = vec2<f32>(0.70, 0.62);
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let d_sun = length(vec2<f32>((uv.x - sun_pos.x) * aspect, uv.y - sun_pos.y));
    let glow = exp(-d_sun * 2.5);
    col += vec3<f32>(0.62, 0.24, 0.16) * glow * 0.48;
    col += vec3<f32>(0.98, 0.62, 0.36) * smoothstep(0.108, 0.101, d_sun) * 0.70;

    // Subtle slow cloud strata
    let drift = fbm(vec2<f32>(p.x * 1.6 + t * 0.022, p.y * 2.8));
    let clouds = smoothstep(0.42, 0.80, drift) * smoothstep(0.75, 0.20, uv.y);
    col += vec3<f32>(0.26, 0.14, 0.22) * clouds * 0.24;

    // Calm layered silhouette hills near the bottom
    let hill1 = 0.73 + 0.032 * sin(uv.x * 4.2 + 0.8) + 0.014 * sin(uv.x * 11.5);
    let hill2 = 0.81 + 0.026 * cos(uv.x * 5.6 + 2.1) + 0.010 * sin(uv.x * 14.0);
    let hill1_mask = smoothstep(hill1 - 0.004, hill1 + 0.004, uv.y);
    let hill2_mask = smoothstep(hill2 - 0.004, hill2 + 0.004, uv.y);
    col = mix(col, vec3<f32>(0.022, 0.018, 0.038), hill1_mask);
    col = mix(col, vec3<f32>(0.008, 0.008, 0.018), hill2_mask);
    return col;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((in.uv.x - 0.5) * aspect, in.uv.y - 0.5);

    var col: vec3<f32>;
    if u.preset == 1u {
        col = preset_nebula(in.uv, p, u.time);
    } else if u.preset == 2u {
        col = preset_dusk(in.uv, p, u.time);
    } else {
        col = preset_aurora(in.uv, p, u.time);
    }

    // Subtle soft vignette to frame the desktop and deepen edges behind stats text.
    let vign = 1.0 - smoothstep(0.45, 1.25, length((in.uv - 0.5) * vec2<f32>(1.2, 1.0)));
    col *= mix(0.64, 1.0, vign);

    // Subtle feathered left-side calm scrim (no box/card edge) so floating white text stays effortless to read.
    let left_calm = exp(-pow(in.uv.x * 3.8, 2.0));
    col *= mix(1.0, 0.72, left_calm);

    // Balanced gamma curve for rich dark contrast without crushing subtle aurora/nebula wisps.
    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.55));

    // Tiny dither to eliminate 8-bit gradient banding.
    let dither = (hash21(in.pos.xy + fract(u.time)) - 0.5) / 255.0;
    col = clamp(col + dither, vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(col, 1.0);
}
