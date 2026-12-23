use crate::wallpaper::BuiltinShader;

#[derive(Debug, Clone, Copy)]
pub struct BuiltinShaderInfo {
    pub shader: BuiltinShader,
    pub name: &'static str,
    pub description: &'static str,
}

pub fn builtin_shaders() -> &'static [BuiltinShaderInfo] {
    &[
        BuiltinShaderInfo {
            shader: BuiltinShader::AuroraFlow,
            name: "Aurora Flow",
            description: "Smooth northern-lights ribbons drifting across a dark alpine night sky",
        },
        BuiltinShaderInfo {
            shader: BuiltinShader::DeepNebula,
            name: "Deep Nebula",
            description: "Slowly swirling cosmic clouds with subtle starlight parallax",
        },
        BuiltinShaderInfo {
            shader: BuiltinShader::CyberGrid,
            name: "Cyber Grid",
            description: "Retro-futuristic perspective horizon grid with gentle neon pulse",
        },
    ]
}

/// Shared WGSL vertex shader + uniform layout + real-time GPU visual grading helper.
pub const PROCEDURAL_VERTEX_WGSL: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    time: f32,
    fade: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    vignette: f32,
    dim: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn apply_grading(color_in: vec3<f32>, uv: vec2<f32>, fade: f32, brightness: f32, contrast: f32, saturation: f32, vignette: f32, dim: f32) -> vec3<f32> {
    var col = color_in * brightness;
    col = (col - vec3<f32>(0.5)) * contrast + vec3<f32>(0.5);
    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = mix(vec3<f32>(luma), col, saturation);
    let d = distance(uv, vec2<f32>(0.5, 0.5));
    col = col * (1.0 - smoothstep(0.35, 0.92, d) * vignette * 0.75);
    col = col * (1.0 - dim);
    return clamp(col * fade, vec3<f32>(0.0), vec3<f32>(1.0));
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}
"#;

pub fn builtin_wgsl_source(shader: BuiltinShader) -> String {
    let fragment = match shader {
        BuiltinShader::AuroraFlow => AURORA_FLOW_FRAG,
        BuiltinShader::DeepNebula => DEEP_NEBULA_FRAG,
        BuiltinShader::CyberGrid => CYBER_GRID_FRAG,
    };
    format!("{PROCEDURAL_VERTEX_WGSL}\n{fragment}")
}

const AURORA_FLOW_FRAG: &str = r#"
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u.time * 0.35;

    let sky_top = vec3<f32>(0.02, 0.04, 0.09);
    let sky_bot = vec3<f32>(0.05, 0.08, 0.14);
    var col = mix(sky_top, sky_bot, uv.y);

    let w1 = sin(uv.x * 4.2 + t * 1.1) * 0.12 + sin(uv.x * 9.0 - t * 0.7) * 0.04;
    let b1 = exp(-abs(uv.y - (0.38 + w1)) * 9.5);
    let c1 = vec3<f32>(0.08, 0.85, 0.62) * b1 * 0.65;

    let w2 = cos(uv.x * 3.1 - t * 0.85) * 0.14 + sin(uv.x * 6.5 + t * 0.5) * 0.05;
    let b2 = exp(-abs(uv.y - (0.48 + w2)) * 8.0);
    let c2 = vec3<f32>(0.22, 0.52, 0.96) * b2 * 0.55;

    let w3 = sin(uv.x * 5.4 + t * 0.65) * 0.09;
    let b3 = exp(-abs(uv.y - (0.30 + w3)) * 12.0);
    let c3 = vec3<f32>(0.58, 0.28, 0.90) * b3 * 0.42;

    let shimmer = 0.85 + 0.15 * sin(uv.x * 32.0 + t * 2.5);
    col = col + (c1 + c2 + c3) * shimmer;

    let d = distance(uv, vec2<f32>(0.5, 0.5));
    col = col * (1.0 - smoothstep(0.45, 0.95, d) * 0.35);

    return vec4<f32>(apply_grading(col, uv, u.fade, u.brightness, u.contrast, u.saturation, u.vignette, u.dim), 1.0);
}
"#;

const DEEP_NEBULA_FRAG: &str = r#"
fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q = q + dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u2 = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u2.x), mix(c, d, u2.x), u2.y);
}

fn fbm(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var val = 0.0;
    var amp = 0.5;
    for (var i = 0; i < 4; i = i + 1) {
        val = val + amp * value_noise(p);
        p = p * 2.03 + vec2<f32>(1.7, 9.2);
        amp = amp * 0.5;
    }
    return val;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((in.uv.x - 0.5) * aspect, in.uv.y - 0.5);
    let t = u.time * 0.08;

    let n1 = fbm(p * 2.6 + vec2<f32>(t, -t * 0.6));
    let n2 = fbm(p * 4.2 + vec2<f32>(n1 * 1.4 - t * 0.5, n1 * 0.9 + t * 0.4));

    let base = vec3<f32>(0.03, 0.02, 0.07);
    let indigo = vec3<f32>(0.18, 0.14, 0.48);
    let teal = vec3<f32>(0.06, 0.55, 0.66);
    let rose = vec3<f32>(0.72, 0.20, 0.46);

    var col = mix(base, indigo, smoothstep(0.25, 0.78, n1));
    col = mix(col, teal, smoothstep(0.45, 0.85, n2) * 0.65);
    col = col + rose * pow(max(n1 * n2, 0.0), 2.4) * 0.8;

    let star_cell = floor((in.uv + vec2<f32>(t * 0.02, 0.0)) * 90.0);
    let star_rnd = hash21(star_cell);
    if (star_rnd > 0.992) {
        let twinkle = 0.5 + 0.5 * sin(u.time * 2.5 + star_rnd * 100.0);
        col = col + vec3<f32>(0.9, 0.95, 1.0) * twinkle * 0.75;
    }

    return vec4<f32>(apply_grading(col, in.uv, u.fade, u.brightness, u.contrast, u.saturation, u.vignette, u.dim), 1.0);
}
"#;

const CYBER_GRID_FRAG: &str = r#"
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u.time;
    let horizon = 0.44;

    let sky_top = vec3<f32>(0.04, 0.02, 0.10);
    let sky_hor = vec3<f32>(0.24, 0.06, 0.28);
    var col = mix(sky_top, sky_hor, clamp(uv.y / horizon, 0.0, 1.0));

    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let sun_p = vec2<f32>((uv.x - 0.5) * aspect, uv.y - (horizon - 0.11));
    let sun_d = length(sun_p);
    let sun = smoothstep(0.19, 0.175, sun_d);
    let stripe = step(0.25, fract(uv.y * 42.0 - t * 0.25));
    let sun_col = mix(vec3<f32>(1.0, 0.25, 0.55), vec3<f32>(1.0, 0.78, 0.22), clamp((horizon - uv.y) * 4.0, 0.0, 1.0));
    if (uv.y < horizon) {
        col = mix(col, sun_col, sun * mix(1.0, stripe, smoothstep(horizon - 0.12, horizon, uv.y)));
        col = col + vec3<f32>(0.95, 0.25, 0.6) * exp(-sun_d * 6.5) * 0.35;
    }

    if (uv.y >= horizon) {
        let depth = max(uv.y - horizon, 0.002);
        let gx = (uv.x - 0.5) / depth * 1.4;
        let gz = 0.45 / depth + t * 0.9;

        let line_x = abs(fract(gx - 0.5) - 0.5) / max(fwidth(gx), 0.001);
        let line_z = abs(fract(gz - 0.5) - 0.5) / max(fwidth(gz), 0.001);
        let grid = 1.0 - min(min(line_x, line_z), 1.0);

        let ground_bg = vec3<f32>(0.03, 0.02, 0.08);
        let neon = vec3<f32>(0.10, 0.88, 0.95);
        let dist_fade = smoothstep(0.0, 0.18, depth);
        col = mix(ground_bg, neon, grid * dist_fade * 0.85);
        col = col + vec3<f32>(0.55, 0.12, 0.65) * exp(-depth * 14.0) * 0.6;
    }

    return vec4<f32>(apply_grading(col, uv, u.fade, u.brightness, u.contrast, u.saturation, u.vignette, u.dim), 1.0);
}
"#;

/// Unified texture blit shader supporting Fill, Fit, Stretch, Center scaling, fade, and real-time GPU visual grading.
pub const TEXTURE_BLIT_WGSL: &str = r#"
struct BlitUniforms {
    surface_size: vec2<f32>,
    texture_size: vec2<f32>,
    scale_mode: u32,
    fade: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    vignette: f32,
    dim: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> bu: BlitUniforms;

@group(0) @binding(1)
var tex_sampler: sampler;

@group(0) @binding(2)
var tex_data: texture_2d<f32>;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -3.0),
        vec2<f32>(3.0, 1.0),
        vec2<f32>(-1.0, 1.0),
    );
    let p = positions[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let surf = max(bu.surface_size, vec2<f32>(1.0, 1.0));
    let tex = max(bu.texture_size, vec2<f32>(1.0, 1.0));
    let surf_aspect = surf.x / surf.y;
    let tex_aspect = tex.x / tex.y;

    var uv = in.uv;

    if (bu.scale_mode == 0u) {
        // Fill (cover)
        if (surf_aspect > tex_aspect) {
            let scale = tex_aspect / surf_aspect;
            uv.y = (uv.y - 0.5) * scale + 0.5;
        } else {
            let scale = surf_aspect / tex_aspect;
            uv.x = (uv.x - 0.5) * scale + 0.5;
        }
    } else if (bu.scale_mode == 1u) {
        // Fit (contain)
        if (surf_aspect > tex_aspect) {
            let scale = surf_aspect / tex_aspect;
            uv.x = (uv.x - 0.5) * scale + 0.5;
        } else {
            let scale = tex_aspect / surf_aspect;
            uv.y = (uv.y - 0.5) * scale + 0.5;
        }
    } else if (bu.scale_mode == 3u) {
        // Center (1:1 pixel ratio)
        let ratio = surf / tex;
        uv = (uv - 0.5) * ratio + 0.5;
    }

    var col = textureSample(tex_data, tex_sampler, uv).rgb;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    col = col * bu.brightness;
    col = (col - vec3<f32>(0.5)) * bu.contrast + vec3<f32>(0.5);
    let luma = dot(col, vec3<f32>(0.2126, 0.7152, 0.0722));
    col = mix(vec3<f32>(luma), col, bu.saturation);
    let d = distance(in.uv, vec2<f32>(0.5, 0.5));
    col = col * (1.0 - smoothstep(0.35, 0.92, d) * bu.vignette * 0.75);
    col = col * (1.0 - bu.dim);

    return vec4<f32>(clamp(col * bu.fade, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
"#;
