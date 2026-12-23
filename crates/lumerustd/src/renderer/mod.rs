pub mod image;
pub mod video;

use self::image::ImagePlayer;
use self::video::VideoPlayer;
use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use lumerust_core::shaders::{TEXTURE_BLIT_WGSL, builtin_wgsl_source};
use lumerust_core::{
    AudioConfig, BuiltinShader, PerformanceConfig, ScaleMode, VisualGradingConfig, WallpaperSource,
};
use std::sync::Arc;
use std::time::Instant;
use tracing::{info, warn};
use wgpu::util::DeviceExt;
use winit::window::Window;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ShaderUniforms {
    resolution: [f32; 2],
    time: f32,
    fade: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    vignette: f32,
    dim: f32,
    _pad: [f32; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct BlitUniforms {
    surface_size: [f32; 2],
    texture_size: [f32; 2],
    scale_mode: u32,
    fade: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    vignette: f32,
    dim: f32,
    _pad: f32,
}

enum ActiveMedia {
    Shader {
        pipeline: wgpu::RenderPipeline,
    },
    Image {
        player: ImagePlayer,
        is_static: bool,
        presented_once: bool,
    },
    Video {
        player: VideoPlayer,
    },
}

pub struct LumeRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    shader_bind_group_layout: wgpu::BindGroupLayout,
    shader_uniform_buf: wgpu::Buffer,
    shader_bind_group: wgpu::BindGroup,
    blit_pipeline: wgpu::RenderPipeline,
    blit_bind_group_layout: wgpu::BindGroupLayout,
    blit_uniform_buf: wgpu::Buffer,
    blit_sampler: wgpu::Sampler,
    blit_texture: wgpu::Texture,
    blit_bind_group: wgpu::BindGroup,
    texture_size: (u32, u32),
    active: ActiveMedia,
    shader_time: f32,
    last_tick: Instant,
    transition_start: Instant,
    fade_duration_ms: u32,
    scale_mode: ScaleMode,
    render_scale: f32,
    playback_speed: f32,
    grading: VisualGradingConfig,
}

impl LumeRenderer {
    pub fn new(
        window: Arc<Window>,
        initial_source: &WallpaperSource,
        perf: &PerformanceConfig,
        grading: &VisualGradingConfig,
        audio: &AudioConfig,
    ) -> Result<Self> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN | wgpu::Backends::GL,
            ..Default::default()
        });
        let surface = instance
            .create_surface(window)
            .context("Failed to create wgpu surface")?;

        let adapter = pollster_block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .context("No compatible GPU adapter found")?;

        info!("LumeRust GPU adapter: {}", adapter.get_info().name);

        let (device, queue) = pollster_block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("lumerust-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .context("Failed to request wgpu device")?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        let shader_uniforms = ShaderUniforms {
            resolution: [width as f32, height as f32],
            time: 0.0,
            fade: 1.0,
            brightness: grading.brightness,
            contrast: grading.contrast,
            saturation: grading.saturation,
            vignette: grading.vignette,
            dim: grading.dim,
            _pad: [0.0; 3],
        };
        let shader_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("shader-uniforms"),
            contents: bytemuck::bytes_of(&shader_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let shader_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("shader-bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });
        let shader_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shader-bg"),
            layout: &shader_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: shader_uniform_buf.as_entire_binding(),
            }],
        });

        let blit_uniforms = BlitUniforms {
            surface_size: [width as f32, height as f32],
            texture_size: [1.0, 1.0],
            scale_mode: perf.scale_mode.as_u32(),
            fade: 1.0,
            brightness: grading.brightness,
            contrast: grading.contrast,
            saturation: grading.saturation,
            vignette: grading.vignette,
            dim: grading.dim,
            _pad: 0.0,
        };
        let blit_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blit-uniforms"),
            contents: bytemuck::bytes_of(&blit_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let blit_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("blit-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blit_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("blit-bgl"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });

        let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("texture-blit-wgsl"),
            source: wgpu::ShaderSource::Wgsl(TEXTURE_BLIT_WGSL.into()),
        });
        let blit_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("blit-pl"),
                bind_group_layouts: &[&blit_bind_group_layout],
                push_constant_ranges: &[],
            });
        let blit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit-pipeline"),
            layout: Some(&blit_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &blit_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &blit_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let (blit_texture, blit_bind_group) = create_rgba_texture(
            &device,
            &blit_bind_group_layout,
            &blit_uniform_buf,
            &blit_sampler,
            1,
            1,
        );

        let fallback_pipeline = build_shader_pipeline(
            &device,
            &shader_bind_group_layout,
            format,
            &builtin_wgsl_source(BuiltinShader::AuroraFlow),
        );

        let mut renderer = Self {
            surface,
            device,
            queue,
            config: surface_config,
            shader_bind_group_layout,
            shader_uniform_buf,
            shader_bind_group,
            blit_pipeline,
            blit_bind_group_layout,
            blit_uniform_buf,
            blit_sampler,
            blit_texture,
            blit_bind_group,
            texture_size: (1, 1),
            active: ActiveMedia::Shader {
                pipeline: fallback_pipeline,
            },
            shader_time: 0.0,
            last_tick: Instant::now(),
            transition_start: Instant::now(),
            fade_duration_ms: perf.fade_duration_ms,
            scale_mode: perf.scale_mode,
            render_scale: perf.render_scale,
            playback_speed: perf.playback_speed,
            grading: *grading,
        };

        if let Err(err) = renderer.set_source(initial_source, perf, audio) {
            warn!("Failed to load initial wallpaper ({err:#}), falling back to Aurora Flow shader");
        }

        Ok(renderer)
    }

    /// True when displaying a static image whose fade-in has completed — enables Zero-FPS idle sleep!
    pub fn is_static_idle(&self) -> bool {
        if let ActiveMedia::Image {
            is_static: true,
            presented_once: true,
            ..
        } = self.active
        {
            let elapsed_ms = self.transition_start.elapsed().as_secs_f32() * 1000.0;
            return elapsed_ms >= self.fade_duration_ms as f32;
        }
        false
    }

    pub fn mark_needs_redraw(&mut self) {
        if let ActiveMedia::Image { presented_once, .. } = &mut self.active {
            *presented_once = false;
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.mark_needs_redraw();
    }

    pub fn set_scale_mode(&mut self, scale_mode: ScaleMode) {
        self.scale_mode = scale_mode;
        self.mark_needs_redraw();
    }

    pub fn set_grading(&mut self, grading: VisualGradingConfig) {
        self.grading = grading;
        self.mark_needs_redraw();
    }

    pub fn set_playback_params(&mut self, perf: &PerformanceConfig) {
        self.scale_mode = perf.scale_mode;
        self.fade_duration_ms = perf.fade_duration_ms;
        self.render_scale = perf.render_scale.clamp(0.5, 1.0);
        self.playback_speed = perf.playback_speed.clamp(0.25, 2.0);
        let scaled_w = ((self.config.width as f32) * self.render_scale).round() as u32;
        let scaled_h = ((self.config.height as f32) * self.render_scale).round() as u32;
        if let ActiveMedia::Video { player } = &mut self.active
            && let Err(err) =
                player.reconfigure_playback(scaled_w, scaled_h, perf.fps_cap, self.playback_speed)
        {
            warn!("Failed to reconfigure video playback params: {err:#}");
        }
        self.mark_needs_redraw();
    }

    pub fn set_paused(&self, paused: bool) {
        if let ActiveMedia::Video { player } = &self.active {
            player.set_paused(paused);
        }
    }

    pub fn set_audio(&mut self, muted: bool, volume: f32) {
        if let ActiveMedia::Video { player } = &mut self.active
            && let Err(err) = player.reconfigure_audio(muted, volume)
        {
            warn!("Failed to update video audio state: {err:#}");
        }
    }

    pub fn set_source(
        &mut self,
        source: &WallpaperSource,
        perf: &PerformanceConfig,
        audio: &AudioConfig,
    ) -> Result<()> {
        self.fade_duration_ms = perf.fade_duration_ms;
        self.scale_mode = perf.scale_mode;
        self.render_scale = perf.render_scale.clamp(0.5, 1.0);
        self.playback_speed = perf.playback_speed.clamp(0.25, 2.0);
        self.transition_start = Instant::now();
        self.last_tick = Instant::now();

        match source {
            WallpaperSource::BuiltinShader { shader } => {
                let wgsl = builtin_wgsl_source(*shader);
                let pipeline = build_shader_pipeline(
                    &self.device,
                    &self.shader_bind_group_layout,
                    self.config.format,
                    &wgsl,
                );
                self.active = ActiveMedia::Shader { pipeline };
            }
            WallpaperSource::CustomShader { path } => {
                let wgsl = std::fs::read_to_string(path)
                    .with_context(|| format!("Failed to read shader {}", path.display()))?;
                let pipeline = build_shader_pipeline(
                    &self.device,
                    &self.shader_bind_group_layout,
                    self.config.format,
                    &wgsl,
                );
                self.active = ActiveMedia::Shader { pipeline };
            }
            WallpaperSource::Image { path } => {
                let player = ImagePlayer::load_static(path)?;
                self.active = ActiveMedia::Image {
                    player,
                    is_static: true,
                    presented_once: false,
                };
            }
            WallpaperSource::Gif { path } => {
                let player = ImagePlayer::load_gif(path)?;
                self.active = ActiveMedia::Image {
                    player,
                    is_static: false,
                    presented_once: false,
                };
            }
            WallpaperSource::Video { path } => {
                let scaled_w = ((self.config.width as f32) * self.render_scale).round() as u32;
                let scaled_h = ((self.config.height as f32) * self.render_scale).round() as u32;
                let player = VideoPlayer::start(
                    path,
                    scaled_w,
                    scaled_h,
                    perf.fps_cap,
                    self.playback_speed,
                    perf.hardware_decode,
                    audio.muted,
                    audio.volume,
                )?;
                self.active = ActiveMedia::Video { player };
            }
        }
        Ok(())
    }

    pub fn render(&mut self) -> Result<()> {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.25);
        self.last_tick = now;
        self.shader_time += dt * self.playback_speed;

        let pending_frame = match &mut self.active {
            ActiveMedia::Image { player, .. } => player
                .next_frame_if_ready()
                .map(|f| (f.width, f.height, f.rgba.clone())),
            ActiveMedia::Video { player } => player
                .take_latest_frame()
                .map(|f| (f.width, f.height, f.rgba)),
            ActiveMedia::Shader { .. } => None,
        };

        if let Some((w, h, rgba)) = pending_frame {
            self.upload_rgba_frame(w, h, &rgba);
        }

        let fade = if self.fade_duration_ms == 0 {
            1.0
        } else {
            let elapsed_ms = self.transition_start.elapsed().as_secs_f32() * 1000.0;
            (elapsed_ms / self.fade_duration_ms as f32).clamp(0.0, 1.0)
        };

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("lumerust-render-encoder"),
            });

        match &mut self.active {
            ActiveMedia::Shader { pipeline } => {
                let u = ShaderUniforms {
                    resolution: [self.config.width as f32, self.config.height as f32],
                    time: self.shader_time,
                    fade,
                    brightness: self.grading.brightness,
                    contrast: self.grading.contrast,
                    saturation: self.grading.saturation,
                    vignette: self.grading.vignette,
                    dim: self.grading.dim,
                    _pad: [0.0; 3],
                };
                self.queue
                    .write_buffer(&self.shader_uniform_buf, 0, bytemuck::bytes_of(&u));

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("shader-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &self.shader_bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
            ActiveMedia::Image { presented_once, .. } => {
                let bu = BlitUniforms {
                    surface_size: [self.config.width as f32, self.config.height as f32],
                    texture_size: [self.texture_size.0 as f32, self.texture_size.1 as f32],
                    scale_mode: self.scale_mode.as_u32(),
                    fade,
                    brightness: self.grading.brightness,
                    contrast: self.grading.contrast,
                    saturation: self.grading.saturation,
                    vignette: self.grading.vignette,
                    dim: self.grading.dim,
                    _pad: 0.0,
                };
                self.queue
                    .write_buffer(&self.blit_uniform_buf, 0, bytemuck::bytes_of(&bu));

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blit-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.blit_pipeline);
                pass.set_bind_group(0, &self.blit_bind_group, &[]);
                pass.draw(0..3, 0..1);
                if fade >= 0.999 {
                    *presented_once = true;
                }
            }
            ActiveMedia::Video { .. } => {
                let bu = BlitUniforms {
                    surface_size: [self.config.width as f32, self.config.height as f32],
                    texture_size: [self.texture_size.0 as f32, self.texture_size.1 as f32],
                    scale_mode: self.scale_mode.as_u32(),
                    fade,
                    brightness: self.grading.brightness,
                    contrast: self.grading.contrast,
                    saturation: self.grading.saturation,
                    vignette: self.grading.vignette,
                    dim: self.grading.dim,
                    _pad: 0.0,
                };
                self.queue
                    .write_buffer(&self.blit_uniform_buf, 0, bytemuck::bytes_of(&bu));

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("blit-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.blit_pipeline);
                pass.set_bind_group(0, &self.blit_bind_group, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
        Ok(())
    }

    fn upload_rgba_frame(&mut self, width: u32, height: u32, rgba: &[u8]) {
        if width == 0 || height == 0 {
            return;
        }
        if self.texture_size != (width, height) {
            let (tex, bg) = create_rgba_texture(
                &self.device,
                &self.blit_bind_group_layout,
                &self.blit_uniform_buf,
                &self.blit_sampler,
                width,
                height,
            );
            self.blit_texture = tex;
            self.blit_bind_group = bg;
            self.texture_size = (width, height);
        }

        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.blit_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn create_rgba_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
) -> (wgpu::Texture, wgpu::BindGroup) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("media-rgba-texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blit-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&view),
            },
        ],
    });
    (texture, bind_group)
}

fn build_shader_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    wgsl_source: &str,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("procedural-wgsl"),
        source: wgpu::ShaderSource::Wgsl(wgsl_source.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("shader-pl"),
        bind_group_layouts: &[layout],
        push_constant_ranges: &[],
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shader-pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

fn pollster_block_on<F: std::future::Future>(fut: F) -> F::Output {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio current_thread runtime");
    rt.block_on(fut)
}
