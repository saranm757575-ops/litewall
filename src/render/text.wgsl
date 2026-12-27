struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    preset: u32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

@group(1) @binding(0)
var atlas_tex: texture_2d<f32>;

@group(1) @binding(1)
var atlas_sampler: sampler;

struct TextVertex {
    @location(0) pos: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(v: TextVertex) -> VsOut {
    let ndc = vec2<f32>(
        (v.pos.x / u.resolution.x) * 2.0 - 1.0,
        1.0 - (v.pos.y / u.resolution.y) * 2.0
    );
    var out: VsOut;
    out.clip_pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = v.uv;
    out.color = v.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let coverage = textureSample(atlas_tex, atlas_sampler, in.uv).r;
    let alpha = coverage * in.color.a;
    if alpha < 0.004 {
        discard;
    }
    return vec4<f32>(in.color.rgb, alpha);
}
