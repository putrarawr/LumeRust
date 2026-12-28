use bytemuck::{Pod, Zeroable};
use iced::mouse;
use iced::widget::shader::{self, Primitive, Program, Storage, Viewport, wgpu};
use iced::{Element, Length, Rectangle};

#[derive(Debug, Clone, Copy)]
pub struct LiquidGlassBackdrop {
    pub time: f32,
    pub active: bool,
    pub pulse: f32,
}

pub fn liquid_glass_backdrop<'a, Message: 'a>(
    time: f32,
    active: bool,
    pulse: f32,
) -> Element<'a, Message> {
    shader::Shader::new(LiquidGlassBackdrop {
        time,
        active,
        pulse,
    })
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct GlassUniforms {
    resolution: [f32; 2],
    cursor: [f32; 2],
    time: f32,
    intensity: f32,
    pulse: f32,
    _pad: f32,
}

#[derive(Debug)]
pub struct GlassPrimitive {
    cursor_uv: [f32; 2],
    time: f32,
    intensity: f32,
    pulse: f32,
}

struct GlassPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl<Message> Program<Message> for LiquidGlassBackdrop {
    type State = ();
    type Primitive = GlassPrimitive;

    fn draw(
        &self,
        _state: &Self::State,
        cursor: mouse::Cursor,
        bounds: Rectangle,
    ) -> Self::Primitive {
        let cursor_uv = if let Some(pos) = cursor.position_in(bounds) {
            [
                (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0),
                (pos.y / bounds.height.max(1.0)).clamp(0.0, 1.0),
            ]
        } else {
            [0.68, 0.28]
        };

        GlassPrimitive {
            cursor_uv,
            time: self.time,
            intensity: if self.active { 1.0 } else { 0.55 },
            pulse: self.pulse,
        }
    }
}

impl Primitive for GlassPrimitive {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        storage: &mut Storage,
        bounds: &Rectangle,
        viewport: &Viewport,
    ) {
        if !storage.has::<GlassPipeline>() {
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("lumerust_liquid_glass_wgsl"),
                source: wgpu::ShaderSource::Wgsl(LIQUID_GLASS_WGSL.into()),
            });

            let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lumerust_glass_uniforms"),
                size: std::mem::size_of::<GlassUniforms>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });

            let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lumerust_glass_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lumerust_glass_bg"),
                layout: &bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                }],
            });

            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("lumerust_glass_layout"),
                bind_group_layouts: &[&bgl],
                push_constant_ranges: &[],
            });

            let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("lumerust_glass_pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vs_main",
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: "fs_main",
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
            });

            storage.store(GlassPipeline {
                pipeline,
                uniform_buf,
                bind_group,
            });
        }

        let scale = viewport.scale_factor() as f32;
        let uniforms = GlassUniforms {
            resolution: [
                (bounds.width * scale).max(1.0),
                (bounds.height * scale).max(1.0),
            ],
            cursor: self.cursor_uv,
            time: self.time,
            intensity: self.intensity,
            pulse: self.pulse,
            _pad: 0.0,
        };

        if let Some(gp) = storage.get::<GlassPipeline>() {
            queue.write_buffer(&gp.uniform_buf, 0, bytemuck::bytes_of(&uniforms));
        }
    }

    fn render(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        storage: &Storage,
        target: &wgpu::TextureView,
        clip_bounds: &Rectangle<u32>,
    ) {
        let Some(gp) = storage.get::<GlassPipeline>() else {
            return;
        };
        if clip_bounds.width == 0 || clip_bounds.height == 0 {
            return;
        }

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lumerust_liquid_glass_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        pass.set_viewport(
            clip_bounds.x as f32,
            clip_bounds.y as f32,
            (clip_bounds.width as f32).max(1.0),
            (clip_bounds.height as f32).max(1.0),
            0.0,
            1.0,
        );
        pass.set_scissor_rect(
            clip_bounds.x,
            clip_bounds.y,
            clip_bounds.width,
            clip_bounds.height,
        );
        pass.set_pipeline(&gp.pipeline);
        pass.set_bind_group(0, &gp.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

const LIQUID_GLASS_WGSL: &str = r#"
struct Uniforms {
    resolution: vec2<f32>,
    cursor: vec2<f32>,
    time: f32,
    intensity: f32,
    pulse: f32,
    _pad: f32,
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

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

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn soft_fold(uv: vec2<f32>, center: vec2<f32>, scale: vec2<f32>) -> f32 {
    let d = length((uv - center) * scale);
    return exp(-d * d * 2.6);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u.time;
    let aspect = vec2<f32>(u.resolution.x / max(u.resolution.y, 1.0), 1.0);

    // Rich deep graphite-obsidian studio base
    var base = mix(vec3<f32>(0.032, 0.033, 0.042), vec3<f32>(0.056, 0.058, 0.072), 1.0 - uv.y * 0.85);

    // Broad, seamless frosted optical diffusion volumes (zero circular ring halos)
    let p1 = vec2<f32>(0.18 + sin(t * 0.14) * 0.04, 0.20 + cos(t * 0.11) * 0.03);
    let p2 = vec2<f32>(0.84 + cos(t * 0.12) * 0.04, 0.74 + sin(t * 0.15) * 0.03);
    let p3 = vec2<f32>(0.50 + sin(t * 0.09) * 0.05, 0.12 + cos(t * 0.12) * 0.03);

    let g1 = soft_fold(uv, p1, vec2<f32>(1.45, 1.75));
    let g2 = soft_fold(uv, p2, vec2<f32>(1.25, 1.55));
    let g3 = soft_fold(uv, p3, vec2<f32>(1.80, 2.20));

    // Curved frosted glass light wave
    let wave = sin(uv.x * 3.2 + uv.y * 1.4 + t * 0.20 + cos(uv.y * 2.4 - t * 0.15));
    let ribbon = pow(0.5 + 0.5 * wave, 3.5);

    // Architectural diagonal glass reflection sweep (reacts gently on tab transition)
    let sweep_pos = 0.74 + sin(t * 0.12) * 0.03 - u.pulse * 0.15;
    let diag = exp(-abs((uv.x * 0.70 + uv.y * 0.46) - sweep_pos) * 5.8);

    // Cursor-reactive optical lens sheen
    let d_cursor = length((uv - u.cursor) * aspect);
    let lens = exp(-d_cursor * 2.4) * 0.085;

    let lum = (g1 * 0.11 + g2 * 0.10 + g3 * 0.075 + ribbon * 0.045 + diag * (0.060 + u.pulse * 0.055) + lens) * u.intensity;
    var col = base + vec3<f32>(lum);

    // Subtle studio vignette
    let vig = smoothstep(1.25, 0.25, length((uv - vec2<f32>(0.5, 0.48)) * aspect));
    col = col * mix(0.78, 1.0, vig);

    // Micro-frost dithering (eliminates 8-bit gradient banding)
    let grain = (hash12(in.pos.xy) - 0.5) * 0.008;
    col = clamp(col + vec3<f32>(grain), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(col, 1.0);
}
"#;
