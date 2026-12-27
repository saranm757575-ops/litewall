struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    preset: u32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct ParticleIn {
    @location(0) pos: vec2<f32>,
    @location(1) radius_alpha: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) color_alpha: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) v_idx: u32, inst: ParticleIn) -> VsOut {
    // Quad corners using triangle strip (4 vertices per instance)
    var corner = vec2<f32>(-1.0, -1.0);
    if v_idx == 1u {
        corner = vec2<f32>(1.0, -1.0);
    } else if v_idx == 2u {
        corner = vec2<f32>(-1.0, 1.0);
    } else if v_idx == 3u {
        corner = vec2<f32>(1.0, 1.0);
    }

    let radius_px = inst.radius_alpha.x * 2.2;
    let center_px = inst.pos * u.resolution;
    let px = center_px + corner * radius_px;
    let ndc = vec2<f32>(
        (px.x / u.resolution.x) * 2.0 - 1.0,
        1.0 - (px.y / u.resolution.y) * 2.0
    );

    var out: VsOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.local = corner;
    out.color_alpha = vec4<f32>(inst.color.rgb, inst.radius_alpha.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let d = length(in.local);
    if d > 1.0 {
        discard;
    }
    let core = smoothstep(0.45, 0.0, d);
    let halo = pow(1.0 - d, 2.4) * 0.55;
    let alpha = clamp((core * 0.75 + halo) * in.color_alpha.a, 0.0, 1.0);
    return vec4<f32>(in.color_alpha.rgb, alpha);
}
