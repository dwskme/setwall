pub mod font;

use crate::layout::Rect;
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CardUniforms {
    screen_size: [f32; 2],
    time: f32,
    effect_intensity: f32,
    rect: [f32; 4],
    fill_color: [f32; 4],
    border_color: [f32; 4],
    params: [f32; 4], // radius, border_w, has_texture, alpha
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct PostParams {
    pub resolution: [f32; 2],
    pub time: f32,
    pub glitch: f32,
    pub blur: f32,
    pub pixel_size: f32,
    pub shake: f32,
    pub collapse: f32,
    pub vignette: f32,
    pub grain: f32,
    pub bg_alpha: f32,
    pub _pad: f32,
}

pub struct DrawCard {
    pub rect: Rect,
    pub fill_color: [f32; 4],
    pub border_color: [f32; 4],
    pub radius: f32,
    pub border_width: f32,
    pub texture_id: Option<usize>,
    pub ui_texture_id: Option<usize>,
    pub use_full_preview: bool,
    pub alpha: f32,
}

struct CachedTexture {
    _texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    last_used_frame: u64,
}

struct SceneTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

pub struct GpuRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    card_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    uniform_bgl: wgpu::BindGroupLayout,
    tex_bgl: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    dummy_bind_group: wgpu::BindGroup,
    scene_target: SceneTarget,
    textures: HashMap<usize, CachedTexture>,
    ui_textures: HashMap<usize, CachedTexture>,
    full_preview_tex: Option<CachedTexture>,
    max_cached_textures: usize,
    frame_counter: u64,
}

impl GpuRenderer {
    pub fn new(window: Arc<Window>, max_cached_textures: usize) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::METAL | wgpu::Backends::VULKAN | wgpu::Backends::DX12,
            ..Default::default()
        });

        let surface = instance
            .create_surface(window)
            .expect("create wgpu surface");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("find Metal/Vulkan GPU adapter");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("setwall-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::Performance,
            },
            None,
        ))
        .expect("request wgpu device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        // Enable true window transparency on macOS (PostMultiplied) and Linux (PreMultiplied/PostMultiplied)
        let alpha_mode = if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PostMultiplied)
        {
            wgpu::CompositeAlphaMode::PostMultiplied
        } else if caps
            .alpha_modes
            .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
        {
            wgpu::CompositeAlphaMode::PreMultiplied
        } else {
            caps.alpha_modes[0]
        };

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let card_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("card-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post-shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post.wgsl").into()),
        });

        let uniform_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("uniform-bgl"),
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

        let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tex-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        multisampled: false,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shared-pipeline-layout"),
            bind_group_layouts: &[&uniform_bgl, &tex_bgl],
            push_constant_ranges: &[],
        });

        let card_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("card-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &card_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &card_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("card-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let (_, dummy_bind_group) =
            create_texture_and_bg(&device, &queue, &tex_bgl, &sampler, 1, 1, &[0, 0, 0, 0]);

        let scene_target = create_scene_target(
            &device,
            &tex_bgl,
            &sampler,
            config.format,
            config.width,
            config.height,
        );

        Self {
            surface,
            device,
            queue,
            config,
            card_pipeline,
            post_pipeline,
            uniform_bgl,
            tex_bgl,
            sampler,
            dummy_bind_group,
            scene_target,
            textures: HashMap::new(),
            ui_textures: HashMap::new(),
            full_preview_tex: None,
            max_cached_textures,
            frame_counter: 0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        if self.config.width == width && self.config.height == height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.scene_target = create_scene_target(
            &self.device,
            &self.tex_bgl,
            &self.sampler,
            self.config.format,
            width,
            height,
        );
    }

    pub fn size(&self) -> (f32, f32) {
        (self.config.width as f32, self.config.height as f32)
    }

    pub fn has_texture(&self, index: usize) -> bool {
        self.textures.contains_key(&index)
    }

    pub fn upload_thumb(&mut self, index: usize, width: u32, height: u32, rgba: &[u8]) {
        if self.textures.len() >= self.max_cached_textures
            && let Some((&oldest_key, _)) = self
                .textures
                .iter()
                .min_by_key(|(_, entry)| entry.last_used_frame)
        {
            self.textures.remove(&oldest_key);
        }
        let (texture, bind_group) = create_texture_and_bg(
            &self.device,
            &self.queue,
            &self.tex_bgl,
            &self.sampler,
            width,
            height,
            rgba,
        );
        self.textures.insert(
            index,
            CachedTexture {
                _texture: texture,
                bind_group,
                last_used_frame: self.frame_counter,
            },
        );
    }

    pub fn upload_full_preview(&mut self, width: u32, height: u32, rgba: &[u8]) {
        let (texture, bind_group) = create_texture_and_bg(
            &self.device,
            &self.queue,
            &self.tex_bgl,
            &self.sampler,
            width,
            height,
            rgba,
        );
        self.full_preview_tex = Some(CachedTexture {
            _texture: texture,
            bind_group,
            last_used_frame: self.frame_counter,
        });
    }

    pub fn clear_full_preview(&mut self) {
        self.full_preview_tex = None;
    }

    pub fn clear_thumb_cache(&mut self) {
        self.textures.clear();
    }

    pub fn upload_ui_label(
        &mut self,
        slot: usize,
        text: &str,
        width: u32,
        height: u32,
        bg: [u8; 4],
        fg: [u8; 4],
    ) {
        let (w, h, rgba) = font::rasterize_label(text, width, height, bg, fg);
        let (texture, bind_group) = create_texture_and_bg(
            &self.device,
            &self.queue,
            &self.tex_bgl,
            &self.sampler,
            w,
            h,
            &rgba,
        );
        self.ui_textures.insert(
            slot,
            CachedTexture {
                _texture: texture,
                bind_group,
                last_used_frame: self.frame_counter,
            },
        );
    }

    pub fn upload_ui_multiline(
        &mut self,
        slot: usize,
        lines: &[&str],
        width: u32,
        height: u32,
        bg: [u8; 4],
        fg: [u8; 4],
    ) {
        let (w, h, rgba) = font::rasterize_multiline(lines, width, height, bg, fg);
        let (texture, bind_group) = create_texture_and_bg(
            &self.device,
            &self.queue,
            &self.tex_bgl,
            &self.sampler,
            w,
            h,
            &rgba,
        );
        self.ui_textures.insert(
            slot,
            CachedTexture {
                _texture: texture,
                bind_group,
                last_used_frame: self.frame_counter,
            },
        );
    }

    pub fn has_full_preview(&self) -> bool {
        self.full_preview_tex.is_some()
    }

    pub fn render(&mut self, bg: [f32; 4], post: PostParams, cards: &[DrawCard]) {
        self.frame_counter += 1;

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(_) => return,
        };

        let surface_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let (sw, sh) = self.size();
        let mut uniform_bgs = Vec::with_capacity(cards.len());
        for card in cards {
            let has_tex = if card.use_full_preview && self.full_preview_tex.is_some() {
                1.0
            } else if let Some(ui_id) = card.ui_texture_id {
                if self.ui_textures.contains_key(&ui_id) {
                    1.0
                } else {
                    0.0
                }
            } else if let Some(id) = card.texture_id {
                if let Some(entry) = self.textures.get_mut(&id) {
                    entry.last_used_frame = self.frame_counter;
                    1.0
                } else {
                    0.0
                }
            } else {
                0.0
            };

            let u = CardUniforms {
                screen_size: [sw, sh],
                time: post.time,
                effect_intensity: 0.0,
                rect: [card.rect.x, card.rect.y, card.rect.w, card.rect.h],
                fill_color: card.fill_color,
                border_color: card.border_color,
                params: [card.radius, card.border_width, has_tex, card.alpha],
            };
            let buf = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: None,
                    contents: bytemuck::bytes_of(&u),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            let bg_u = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.uniform_bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                }],
            });
            uniform_bgs.push(bg_u);
        }

        let post_buf = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("post-uniforms"),
                contents: bytemuck::bytes_of(&post),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let post_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("post-bg"),
            layout: &self.uniform_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: post_buf.as_entire_binding(),
            }],
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("render-encoder"),
            });

        // Pass 1: Render cards + particles + glass dock into offscreen scene texture
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_target.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0] as f64,
                            g: bg[1] as f64,
                            b: bg[2] as f64,
                            a: post.bg_alpha as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.card_pipeline);
            for (idx, card) in cards.iter().enumerate() {
                pass.set_bind_group(0, &uniform_bgs[idx], &[]);
                let tex_bg = if card.use_full_preview {
                    self.full_preview_tex
                        .as_ref()
                        .map(|t| &t.bind_group)
                        .unwrap_or(&self.dummy_bind_group)
                } else if let Some(ui_id) = card.ui_texture_id {
                    self.ui_textures
                        .get(&ui_id)
                        .map(|t| &t.bind_group)
                        .unwrap_or(&self.dummy_bind_group)
                } else if let Some(id) = card.texture_id {
                    self.textures
                        .get(&id)
                        .map(|t| &t.bind_group)
                        .unwrap_or(&self.dummy_bind_group)
                } else {
                    &self.dummy_bind_group
                };
                pass.set_bind_group(1, tex_bg, &[]);
                pass.draw(0..6, 0..1);
            }
        }

        // Pass 2: Full-screen WGSL post-processing (blur, glitch, pixelate, shake, collapse, vignette, grain)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            pass.set_pipeline(&self.post_pipeline);
            pass.set_bind_group(0, &post_bg, &[]);
            pass.set_bind_group(1, &self.scene_target.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}

fn create_scene_target(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> SceneTarget {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scene-target"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("scene-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    SceneTarget {
        _texture: texture,
        view,
        bind_group,
    }
}

fn create_texture_and_bg(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> (wgpu::Texture, wgpu::BindGroup) {
    let size = wgpu::Extent3d {
        width: width.max(1),
        height: height.max(1),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width.max(1)),
            rows_per_image: Some(height.max(1)),
        },
        size,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    });
    (texture, bind_group)
}
