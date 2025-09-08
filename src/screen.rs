use bytemuck::{Pod, Zeroable};
use std::sync::Arc;
use wgpu::util::DeviceExt;

use winit::window::Window;
const TEXTURE_DIMS: (u32, u32) = (64, 32);

const VERTICES: [Vertex; 4] = [
    Vertex::new([-1.0, 1.0, 0.0], [0.0, 0.0]),
    Vertex::new([-1.0, -1.0, 0.0], [0.0, 1.0]),
    Vertex::new([1.0, -1.0, 0.0], [1.0, 1.0]),
    Vertex::new([1.0, 1.0, 0.0], [1.0, 0.0]),
];
const INDICES: [u16; 6] = [0, 1, 2, 2, 3, 0];

const ASPECT_RATIO: f32 = 2.0;

pub struct ScreenState {
    screen: [[u8; TEXTURE_DIMS.0 as usize]; TEXTURE_DIMS.1 as usize],
    device: wgpu::Device,
    queue: wgpu::Queue,
    storage_texture: wgpu::Texture,
    storage_texture_view: wgpu::TextureView,
    compute_state: ComputeState,
    render_state: RenderState,
}

impl ScreenState {
    pub async fn new(window: Arc<Window>) -> ScreenState {
        let screen = [[0; TEXTURE_DIMS.0 as usize]; TEXTURE_DIMS.1 as usize];

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor::default());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .unwrap();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .unwrap();

        let storage_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: TEXTURE_DIMS.0,
                height: TEXTURE_DIMS.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        });

        let storage_texture_view =
            storage_texture.create_view(&wgpu::TextureViewDescriptor::default());

        let compute_state = ComputeState::new(&device, &storage_texture_view);

        let render_state =
            RenderState::new(window, &instance, &adapter, &device, &storage_texture_view);

        Self {
            screen,
            device,
            queue,
            storage_texture,
            storage_texture_view,
            compute_state,
            render_state,
        }
    }
    pub fn resize(&mut self, new_size: winit::dpi::PhysicalSize<u32>) {
        self.render_state
            .resize(new_size, &self.device, &self.queue);
    }
    pub fn render(&mut self) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let surface_texture = self.render_state.render(&mut encoder);
        self.queue.submit([encoder.finish()]);
        self.render_state.window.pre_present_notify();
        surface_texture.present();
    }
    pub fn get_window(&self) -> &Window {
        &self.render_state.window
    }
    pub fn draw_sprite(&mut self, uv: [u32; 2], sprite: &[u8]) -> u8 {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.compute_state
            .draw_sprite(&mut encoder, &self.queue, uv, sprite);
        let surface_texture = self.render_state.render(&mut encoder);
        self.queue.submit([encoder.finish()]);
        self.render_state.window.pre_present_notify();
        surface_texture.present();

        let mut res = 0;

        for i in 0..sprite.len() {
            let y = i + uv[0] as usize;
            if y >= self.screen.len() {
                break;
            }
            for j in 0..8 {
                let x = j + uv[1] as usize;
                if x >= self.screen[0].len() {
                    break;
                }
                let pixel = (sprite[i] >> (7 - j)) & 1;
                res |= self.screen[y][x] & pixel;
                self.screen[y][x] ^= self.screen[y][x] & pixel
            }
        }
        res
    }
    pub fn clear(&mut self) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.compute_state.clear_screen(&mut encoder);
        let surface_texture = self.render_state.render(&mut encoder);
        self.queue.submit([encoder.finish()]);
        self.render_state.window.pre_present_notify();
        surface_texture.present();

        self.screen = [[0; TEXTURE_DIMS.0 as usize]; TEXTURE_DIMS.1 as usize];
    }
}

struct ComputeState {
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    draw_pipeline: wgpu::ComputePipeline,
    clear_pipeline: wgpu::ComputePipeline,
    uv_buffer: wgpu::Buffer,
    sprite_buffer: wgpu::Buffer,
}

impl ComputeState {
    fn new(device: &wgpu::Device, storage_texture_view: &wgpu::TextureView) -> ComputeState {
        let uv: [u32; 2] = [5, 10];
        let uv_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&uv),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let sprite: [u32; 4] = [0; 4];
        let sprite_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&sprite),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Compute stage bind group layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::ReadWrite,
                        format: wgpu::TextureFormat::R32Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Compute stage bind group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&storage_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: uv_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: sprite_buffer.as_entire_binding(),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Compute Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("compute.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let draw_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("draw_sprite"),
            compilation_options: Default::default(),
            cache: None,
        });

        let clear_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("clear_screen"),
            compilation_options: Default::default(),
            cache: None,
        });

        Self {
            uv_buffer,
            sprite_buffer,
            bind_group_layout,
            bind_group,
            draw_pipeline,
            clear_pipeline,
        }
    }
    fn draw_sprite(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        uv: [u32; 2],
        sprite: &[u8],
    ) {
        queue.write_buffer(&self.uv_buffer, 0, bytemuck::cast_slice(&uv));
        queue.write_buffer(
            &self.sprite_buffer,
            0,
            bytemuck::cast_slice(&pack_sprite(sprite)),
        );
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: None,
        });
        compute_pass.set_bind_group(0, &self.bind_group, &[]);
        compute_pass.set_pipeline(&self.draw_pipeline);
        compute_pass.dispatch_workgroups(1, 2, 1);
    }
    fn clear_screen(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: None,
        });
        compute_pass.set_bind_group(0, &self.bind_group, &[]);
        compute_pass.set_pipeline(&self.clear_pipeline);
        compute_pass.dispatch_workgroups(8, 4, 1);
    }
}

struct RenderState {
    size: winit::dpi::PhysicalSize<u32>,
    surface: wgpu::Surface<'static>,
    surface_format: wgpu::TextureFormat,
    aspect_ratio: f32,
    aspect_ratio_uniform: AspectRatioUniform,
    aspect_ratio_buffer: wgpu::Buffer,
    _bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
    pipeline: wgpu::RenderPipeline,
    window: Arc<Window>,
}

impl RenderState {
    fn new(
        window: Arc<Window>,
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        storage_texture_view: &wgpu::TextureView,
    ) -> RenderState {
        let size = window.inner_size();

        let surface = instance.create_surface(window.clone()).unwrap();
        let cap = surface.get_capabilities(adapter);
        let surface_format = cap.formats[0];

        let aspect_ratio = ASPECT_RATIO;

        let mut aspect_ratio_uniform = AspectRatioUniform::new();
        aspect_ratio_uniform.update(aspect_ratio, size.width as f32, size.height as f32);

        let aspect_ratio_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Aspect Ratio Buffer"),
            contents: bytemuck::cast_slice(&[aspect_ratio_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Render stage bind group layout"),
            entries: &[
                // storage texture
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::ReadOnly,
                        format: wgpu::TextureFormat::R32Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                    count: None,
                },
                // aspect ratio uniform
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Render stage bind group"),
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(storage_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: aspect_ratio_buffer.as_entire_binding(),
                },
            ],
        });

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Vertex Buffer"),
            contents: bytemuck::cast_slice(&VERTICES),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Index Buffer"),
            contents: bytemuck::cast_slice(&INDICES),
            usage: wgpu::BufferUsages::INDEX,
        });

        let num_indices = INDICES.len() as u32;

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Render Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("render.wgsl").into()),
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Vertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(surface_format.into())],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let render_state = Self {
            size,
            surface,
            surface_format,
            aspect_ratio,
            aspect_ratio_uniform,
            aspect_ratio_buffer,
            _bind_group_layout: bind_group_layout,
            bind_group,
            vertex_buffer,
            index_buffer,
            num_indices,
            pipeline,
            window,
        };

        render_state.configure_surface(device);

        render_state
    }

    fn configure_surface(&self, device: &wgpu::Device) {
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: self.surface_format,
            // Request compatibility with the sRGB-format texture view we‘re going to create later.
            view_formats: vec![self.surface_format.add_srgb_suffix()],
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            width: self.size.width,
            height: self.size.height,
            desired_maximum_frame_latency: 2,
            present_mode: wgpu::PresentMode::AutoVsync,
        };
        self.surface.configure(device, &surface_config);
    }

    fn resize(
        &mut self,
        new_size: winit::dpi::PhysicalSize<u32>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.size = new_size;
        self.aspect_ratio_uniform.update(
            self.aspect_ratio,
            new_size.width as f32,
            new_size.height as f32,
        );
        queue.write_buffer(
            &self.aspect_ratio_buffer,
            0,
            bytemuck::cast_slice(&[self.aspect_ratio_uniform]),
        );

        // reconfigure the surface
        self.configure_surface(device);
    }

    fn render(&mut self, encoder: &mut wgpu::CommandEncoder) -> wgpu::SurfaceTexture {
        // Create texture view
        let surface_texture = self
            .surface
            .get_current_texture()
            .expect("failed to acquire next swapchain texture");
        let texture_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor {
                // Without add_srgb_suffix() the image we will be working with
                // might not be "gamma correct".
                format: Some(self.surface_format.add_srgb_suffix()),
                ..Default::default()
            });

        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &texture_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });

        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.bind_group, &[]);
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.draw_indexed(0..self.num_indices, 0, 0..1);

        surface_texture
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    tex_coord: [f32; 2],
}

impl Vertex {
    const fn new(pos: [f32; 3], tex_coord: [f32; 2]) -> Vertex {
        Vertex { pos, tex_coord }
    }
    fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x3,
                    offset: 0,
                    shader_location: 0,
                },
                wgpu::VertexAttribute {
                    format: wgpu::VertexFormat::Float32x2,
                    offset: size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct AspectRatioUniform {
    matrix: [[f32; 4]; 4],
}

impl AspectRatioUniform {
    const IDENTITY: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    fn new() -> Self {
        Self {
            matrix: Self::IDENTITY,
        }
    }
    fn update(&mut self, aspect_ratio: f32, width: f32, height: f32) {
        let actual_aspect_ratio = width / height;
        let mut res = Self::IDENTITY;
        if actual_aspect_ratio >= aspect_ratio {
            res[0][0] = aspect_ratio / actual_aspect_ratio;
            // res[1][1] = 1.0;
        } else {
            // res[0][0] = 1.0;
            res[1][1] = actual_aspect_ratio / aspect_ratio;
        }
        self.matrix = res;
    }
}

fn pack_sprite(sprite: &[u8]) -> [u32; 4] {
    let mut data: [u32; 4] = [0; 4];
    for (i, row) in sprite.iter().enumerate().rev() {
        data[i / 4] = data[i / 4] << 8;
        data[i / 4] |= *row as u32;
    }
    data
}
