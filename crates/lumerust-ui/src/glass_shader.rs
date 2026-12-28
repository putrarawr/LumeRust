use bytemuck::{Pod, Zeroable};
use iced::mouse;
use iced::widget::shader::{self, Primitive, Program, Storage, Viewport, wgpu};
use iced::{Element, Length, Rectangle};

#[derive(Debug, Clone, Copy)]
pub struct LiquidGlassBackdrop {
    pub time: f32,
    pub active: bool,
}

pub fn liquid_glass_backdrop<'a, Message: 'a>(
    time: f32,
    active: bool,
) -> Element<'a, Message> {
    shader::Shader::new(LiquidGlassBackdrop { time, active })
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
    _pad: [f32; 2],
}

#[derive(Debug)]
pub struct GlassPrimitive {
    cursor_uv: [f32; 2],
    time: f32,
    intensity: f32,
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
            [0.72, 0.24]
        };

        GlassPrimitive {
            cursor_uv,
            time: self.time,
            intensity: if self.active { 1.0 } else { 0.45 },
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
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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
            _pad: [0.0; 2],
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
    _pad: vec2<f32>,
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

fn liquid_field(uv: vec2<f32>, t: f32) -> f32 {
    let p = uv * vec2<f32>(2.1, 1.5);
    let w1 = sin(p.x * 1.8 + t * 0.28 + cos(p.y * 2.0 - t * 0.21));
    let w2 = cos(p.y * 2.2 - t * 0.24 + sin(p.x * 1.5 + t * 0.17));
    let caustic = sin((p.x * 0.9 + p.y * 1.1) * 2.6 + w1 * 1.2 + w2 * 0.95);
    return 0.5 + 0.5 * caustic;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let t = u.time;

    // Deep velvet obsidian base (rich contrast, zero muddy grey)
    var base = mix(vec3<f32>(0.018, 0.018, 0.024), vec3<f32>(0.036, 0.036, 0.046), 1.0 - uv.y * 0.8);

    // Sculpted liquid glass prism ribbons
    let f1 = liquid_field(uv, t);
    let f2 = liquid_field(uv + vec2<f32>(0.22, -0.14), t * 0.78 + 1.9);
    let ribbon = pow(clamp(f1 * 0.58 + f2 * 0.42, 0.0, 1.0), 4.2);

    // Crisp architectural diagonal glass reflection
    let diag1 = exp(-abs((uv.x * 0.74 + uv.y * 0.46) - (0.82 + sin(t * 0.15) * 0.04)) * 9.5);
    let diag2 = exp(-abs((uv.x * 0.68 + uv.y * 0.52) - (0.34 + cos(t * 0.12) * 0.03)) * 12.0);

    // Cursor-reactive optical lens highlight
    let aspect = vec2<f32>(u.resolution.x / max(u.resolution.y, 1.0), 1.0);
    let d_cursor = length((uv - u.cursor) * aspect);
    let lens = exp(-d_cursor * 2.6) * 0.085;

    // Top-left soft studio rim light
    let rim_glow = exp(-length(uv - vec2<f32>(0.18, 0.08)) * 2.2) * 0.055;

    let spec = (ribbon * 0.095 + diag1 * 0.070 + diag2 * 0.038 + lens + rim_glow) * u.intensity;
    var col = base + vec3<f32>(spec);

    // Fine micro-frost dithering (zero 8-bit banding)
    let grain = (hash12(in.pos.xy) - 0.5) * 0.009;
    col = clamp(col + vec3<f32>(grain), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(col, 0.90);
}
"#;
