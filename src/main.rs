use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use dualsense_mac::DualSenseReader;
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const PLAYER_RADIUS: f32 = 0.25;
const EYE_HEIGHT: f32 = 1.65;
const GRAVITY: f32 = 18.0;
const JUMP_SPEED: f32 = 6.8;
const BASE_MOVE_SPEED: f32 = 5.5;
const SPRINT_MULT: f32 = 2.0;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct LineVertex {
    world_pos: [f32; 3],
    color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct MeshVertex {
    local_pos: [f32; 3],
    local_normal: [f32; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct SphereInstance {
    pos_and_radius: [f32; 4],
    color: [f32; 4],
}

#[derive(Default)]
struct InputState {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    sprint: bool,
    jump_pressed: bool,
    mouse_left_down: bool,
    last_mouse_pos: Option<(f64, f64)>,
}

struct PlayerState {
    pos: Vec3,
    vel_y: f32,
    on_ground: bool,
    facing_yaw: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            pos: Vec3::new(0.0, PLAYER_RADIUS, 0.0),
            vel_y: 0.0,
            on_ground: true,
            facing_yaw: 0.0,
        }
    }
}

struct CameraState {
    yaw: f32,
    pitch: f32,
    distance: f32,
    first_person: bool,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.42,
            distance: 7.5,
            first_person: false,
        }
    }
}

impl CameraState {
    fn eye_and_target(&self, player: &PlayerState) -> (Vec3, Vec3) {
        let forward = Vec3::new(
            self.yaw.sin() * self.pitch.cos(),
            -self.pitch.sin(),
            -self.yaw.cos() * self.pitch.cos(),
        )
        .normalize();

        if self.first_person {
            let eye = Vec3::new(
                player.pos.x,
                player.pos.y - PLAYER_RADIUS + EYE_HEIGHT,
                player.pos.z,
            );
            (eye, eye + forward)
        } else {
            let target = player.pos + Vec3::new(0.0, 0.35, 0.0);
            let eye = target - forward * self.distance;
            (eye, target)
        }
    }
}

fn build_uv_sphere(stacks: u32, slices: u32) -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let phi = v * std::f32::consts::PI;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();

        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let x = sin_phi * theta.cos();
            let y = cos_phi;
            let z = sin_phi * theta.sin();
            vertices.push(MeshVertex {
                local_pos: [x, y, z],
                local_normal: [x, y, z],
            });
        }
    }

    let stride = slices + 1;
    for i in 0..stacks {
        for j in 0..slices {
            let a = (i * stride + j) as u16;
            let b = ((i + 1) * stride + j) as u16;
            let c = ((i + 1) * stride + j + 1) as u16;
            let d = (i * stride + j + 1) as u16;
            indices.extend_from_slice(&[a, b, d, b, c, d]);
        }
    }

    (vertices, indices)
}

fn build_ground_grid(half_cells: i32, step: f32) -> Vec<LineVertex> {
    let mut lines = Vec::new();
    let extent = half_cells as f32 * step;

    let minor_col = [0.16, 0.19, 0.24, 1.0];
    let major_col = [0.28, 0.33, 0.42, 1.0];
    let axis_x_col = [0.85, 0.25, 0.25, 1.0];
    let axis_z_col = [0.25, 0.55, 0.95, 1.0];

    for i in -half_cells..=half_cells {
        let offset = i as f32 * step;
        let col_x = if i == 0 {
            axis_x_col
        } else if i % 5 == 0 {
            major_col
        } else {
            minor_col
        };
        let col_z = if i == 0 {
            axis_z_col
        } else if i % 5 == 0 {
            major_col
        } else {
            minor_col
        };

        // Linee parallele all'asse X (varia Z)
        lines.push(LineVertex {
            world_pos: [-extent, 0.0, offset],
            color: col_x,
        });
        lines.push(LineVertex {
            world_pos: [extent, 0.0, offset],
            color: col_x,
        });

        // Linee parallele all'asse Z (varia X)
        lines.push(LineVertex {
            world_pos: [offset, 0.0, -extent],
            color: col_z,
        });
        lines.push(LineVertex {
            world_pos: [offset, 0.0, extent],
            color: col_z,
        });
    }

    lines
}

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: wgpu::TextureView,

    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,

    line_pipeline: wgpu::RenderPipeline,
    grid_vertex_buffer: wgpu::Buffer,
    grid_vertex_count: u32,

    sphere_pipeline: wgpu::RenderPipeline,
    sphere_vertex_buffer: wgpu::Buffer,
    sphere_index_buffer: wgpu::Buffer,
    sphere_index_count: u32,
    sphere_instance_buffer: wgpu::Buffer,

    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
}

impl GpuState {
    fn new(window: Arc<Window>) -> Self {
        let size = window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let surface = instance
            .create_surface(window.clone())
            .expect("Impossibile creare la surface wgpu");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .expect("Nessun adapter GPU trovato");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::default(),
            },
            None,
        ))
        .expect("Impossibile creare device/queue wgpu");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let depth_view = Self::create_depth_view(&device, config.width, config.height);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let camera_uniform = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 2.0, 5.0, 1.0],
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera_buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pipeline_layout"),
            bind_group_layouts: &[&camera_bind_group_layout],
            push_constant_ranges: &[],
        });

        let depth_stencil = Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("line_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_line"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_line"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let sphere_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sphere_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_sphere"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SphereInstance>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sphere"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let grid_vertices = build_ground_grid(50, 1.0);
        let grid_vertex_count = grid_vertices.len() as u32;
        let grid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid_vb"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let (sphere_verts, sphere_indices) = build_uv_sphere(16, 24);
        let sphere_index_count = sphere_indices.len() as u32;
        let sphere_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_vb"),
            contents: bytemuck::cast_slice(&sphere_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let sphere_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sphere_ib"),
            contents: bytemuck::cast_slice(&sphere_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let sphere_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sphere_instances"),
            size: (std::mem::size_of::<SphereInstance>() * 16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let egui_ctx = egui::Context::default();
        let egui_viewport_id = egui_ctx.viewport_id();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui_viewport_id,
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, config.format, None, 1, false);

        Self {
            window,
            surface,
            device,
            queue,
            config,
            depth_view,
            camera_buffer,
            camera_bind_group,
            line_pipeline,
            grid_vertex_buffer,
            grid_vertex_count,
            sphere_pipeline,
            sphere_vertex_buffer,
            sphere_index_buffer,
            sphere_index_count,
            sphere_instance_buffer,
            egui_ctx,
            egui_state,
            egui_renderer,
        }
    }

    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth_tex"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }

    fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = Self::create_depth_view(&self.device, width, height);
    }
}

struct App {
    gpu: Option<GpuState>,
    pad: DualSenseReader,
    input: InputState,
    player: PlayerState,
    camera: CameraState,
    last_frame: Instant,
    frame_times_ms: VecDeque<f64>,
    fps: f64,
    prev_triangle: bool,
    prev_circle: bool,
    prev_cross: bool,
}

impl App {
    fn new() -> Self {
        Self {
            gpu: None,
            pad: DualSenseReader::spawn(),
            input: InputState::default(),
            player: PlayerState::default(),
            camera: CameraState::default(),
            last_frame: Instant::now(),
            frame_times_ms: VecDeque::with_capacity(30),
            fps: 0.0,
            prev_triangle: false,
            prev_circle: false,
            prev_cross: false,
        }
    }

    fn update(&mut self, dt: f32) -> (bool, (f32, f32), (f32, f32)) {
        let mut lx = 0.0f32;
        let mut ly = 0.0f32;
        let mut rx = 0.0f32;
        let mut ry = 0.0f32;
        let mut sprint = self.input.sprint;
        let mut jump = self.input.jump_pressed;
        self.input.jump_pressed = false;

        let pad_connected = self.pad.is_connected();
        if pad_connected {
            let st = self.pad.state();
            (lx, ly) = st.left_stick(0.10);
            (rx, ry) = st.right_stick(0.10);

            if st.l1 || st.r1 {
                sprint = true;
            }
            if st.cross && !self.prev_cross {
                jump = true;
            }
            if st.triangle && !self.prev_triangle {
                self.camera.first_person = !self.camera.first_person;
            }
            if st.circle && !self.prev_circle {
                self.player = PlayerState::default();
            }
            if !self.camera.first_person {
                self.camera.distance =
                    (self.camera.distance + (st.l2_analog - st.r2_analog) * 8.0 * dt)
                        .clamp(1.5, 35.0);
            }

            self.prev_cross = st.cross;
            self.prev_triangle = st.triangle;
            self.prev_circle = st.circle;
        }

        // Fallback tastiera per movimento
        let kb_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_y = (self.input.forward as i32 - self.input.backward as i32) as f32;
        let move_x = (lx + kb_x).clamp(-1.0, 1.0);
        let move_y = (ly + kb_y).clamp(-1.0, 1.0);

        // Rotazione camera da stick destro
        if rx.abs() > 0.0 || ry.abs() > 0.0 {
            self.camera.yaw += rx * 2.4 * dt;
            self.camera.pitch = (self.camera.pitch - ry * 1.8 * dt).clamp(-1.35, 1.35);
        }

        // Direzioni sul piano XZ rispetto alla camera
        let fwd_xz = Vec3::new(self.camera.yaw.sin(), 0.0, -self.camera.yaw.cos());
        let right_xz = Vec3::new(self.camera.yaw.cos(), 0.0, self.camera.yaw.sin());
        let mut wish_dir = fwd_xz * move_y + right_xz * move_x;
        let len = wish_dir.length();
        if len > 1e-4 {
            if len > 1.0 {
                wish_dir /= len;
            }
            let speed = BASE_MOVE_SPEED * if sprint { SPRINT_MULT } else { 1.0 };
            self.player.pos += wish_dir * speed * dt;
            self.player.facing_yaw = wish_dir.x.atan2(-wish_dir.z);
        }

        // Salto e gravità sul piano Y = 0
        if jump && self.player.on_ground {
            self.player.vel_y = JUMP_SPEED;
            self.player.on_ground = false;
        }
        if !self.player.on_ground {
            self.player.vel_y -= GRAVITY * dt;
            self.player.pos.y += self.player.vel_y * dt;
            if self.player.pos.y <= PLAYER_RADIUS {
                self.player.pos.y = PLAYER_RADIUS;
                self.player.vel_y = 0.0;
                self.player.on_ground = true;
            }
        }

        (pad_connected, (lx, ly), (rx, ry))
    }

    fn render(&mut self) {
        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;
        let dt = (raw_dt as f32).min(0.1);

        let frame_ms = raw_dt * 1000.0;
        if frame_ms > 0.0 {
            if self.frame_times_ms.len() == 30 {
                self.frame_times_ms.pop_front();
            }
            self.frame_times_ms.push_back(frame_ms);
            let avg = self.frame_times_ms.iter().sum::<f64>() / self.frame_times_ms.len() as f64;
            if avg > 0.01 {
                self.fps = 1000.0 / avg;
            }
        }

        let (pad_connected, (lx, ly), (rx, ry)) = self.update(dt);

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let aspect = gpu.config.width as f32 / gpu.config.height.max(1) as f32;
        let (eye, target) = self.camera.eye_and_target(&self.player);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 300.0);
        let view_proj = proj * view;

        let cam_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, 1.0],
        };
        gpu.queue
            .write_buffer(&gpu.camera_buffer, 0, bytemuck::cast_slice(&[cam_uniform]));

        // Istanze sfere: paletto origine + pallino giocatore (nascosto in 1a persona)
        let mut instances = vec![SphereInstance {
            pos_and_radius: [0.0, 0.06, 0.0, 0.06],
            color: [0.95, 0.78, 0.25, 1.0],
        }];
        if !self.camera.first_person {
            instances.push(SphereInstance {
                pos_and_radius: [
                    self.player.pos.x,
                    self.player.pos.y,
                    self.player.pos.z,
                    PLAYER_RADIUS,
                ],
                color: [0.15, 0.85, 0.95, 1.0],
            });
            // Piccolo naso direzionale davanti al pallino
            let nose_dir = Vec3::new(
                self.player.facing_yaw.sin(),
                0.0,
                -self.player.facing_yaw.cos(),
            );
            let nose_pos = self.player.pos + nose_dir * (PLAYER_RADIUS * 0.9);
            instances.push(SphereInstance {
                pos_and_radius: [nose_pos.x, nose_pos.y, nose_pos.z, 0.09],
                color: [1.0, 0.45, 0.15, 1.0],
            });
        }
        gpu.queue.write_buffer(
            &gpu.sphere_instance_buffer,
            0,
            bytemuck::cast_slice(&instances),
        );

        let frame = match gpu.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                let size = gpu.window.inner_size();
                gpu.resize(size.width, size.height);
                return;
            }
            Err(_) => return,
        };
        let color_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let raw_input = gpu.egui_state.take_egui_input(&gpu.window);
        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            egui::Area::new(egui::Id::new("fps_hud"))
                .fixed_pos(egui::pos2(12.0, 12.0))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(15, 18, 24, 215))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!("FPS: {:.1}", self.fps))
                                    .strong()
                                    .size(18.0)
                                    .color(egui::Color32::from_rgb(110, 235, 145)),
                            );
                            let pad_label = if pad_connected {
                                egui::RichText::new("DualSense: Connesso")
                                    .color(egui::Color32::from_rgb(110, 220, 255))
                            } else {
                                egui::RichText::new("DualSense: Non connesso")
                                    .color(egui::Color32::from_rgb(230, 160, 90))
                            };
                            ui.label(pad_label);
                            if pad_connected {
                                ui.label(format!(
                                    "L: ({:+.2}, {:+.2})  R: ({:+.2}, {:+.2})",
                                    lx, ly, rx, ry
                                ));
                            }
                            ui.label(format!(
                                "Pos: ({:.2}, {:.2}, {:.2})",
                                self.player.pos.x, self.player.pos.y, self.player.pos.z
                            ));
                            ui.label(if self.camera.first_person {
                                "Vista: 1ª Persona (FPS)"
                            } else {
                                "Vista: 3ª Persona"
                            });
                            ui.separator();
                            ui.small("Stick SX / WASD: Muovi | Stick DX / Mouse: Guarda");
                            ui.small("X / Spazio: Salta | △ / V: 1ª/3ª Persona | O / R: Reset");
                        });
                });
        });

        gpu.egui_state
            .handle_platform_output(&gpu.window, full_output.platform_output);
        let paint_jobs = gpu
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [gpu.config.width, gpu.config.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        let mut encoder = gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("render_encoder"),
            });

        for (id, delta) in &full_output.textures_delta.set {
            gpu.egui_renderer
                .update_texture(&gpu.device, &gpu.queue, *id, delta);
        }
        gpu.egui_renderer.update_buffers(
            &gpu.device,
            &gpu.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.03,
                            g: 0.035,
                            b: 0.048,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &gpu.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // 1. Griglia 3D
            pass.set_pipeline(&gpu.line_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.grid_vertex_buffer.slice(..));
            pass.draw(0..gpu.grid_vertex_count, 0..1);

            // 2. Pallino e marker origine
            pass.set_pipeline(&gpu.sphere_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.sphere_vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gpu.sphere_instance_buffer.slice(..));
            pass.set_index_buffer(gpu.sphere_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.sphere_index_count, 0, 0..instances.len() as u32);
        }

        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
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
            let mut pass = pass.forget_lifetime();
            gpu.egui_renderer
                .render(&mut pass, &paint_jobs, &screen_descriptor);
        }

        for id in &full_output.textures_delta.free {
            gpu.egui_renderer.free_texture(id);
        }

        gpu.queue.submit(std::iter::once(encoder.finish()));
        frame.present();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let attrs = Window::default_attributes()
                .with_title("RUST-JOYSTICK — Base 3D + DualSense")
                .with_inner_size(LogicalSize::new(1200.0, 780.0));
            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("Impossibile creare la finestra"),
            );
            self.gpu = Some(GpuState::new(window));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(gpu) = self.gpu.as_mut() {
            let _ = gpu.egui_state.on_window_event(&gpu.window, &event);
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    match code {
                        KeyCode::KeyW | KeyCode::ArrowUp => self.input.forward = pressed,
                        KeyCode::KeyS | KeyCode::ArrowDown => self.input.backward = pressed,
                        KeyCode::KeyA | KeyCode::ArrowLeft => self.input.left = pressed,
                        KeyCode::KeyD | KeyCode::ArrowRight => self.input.right = pressed,
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => self.input.sprint = pressed,
                        KeyCode::Space if pressed => self.input.jump_pressed = true,
                        KeyCode::KeyV if pressed && !event.repeat => {
                            self.camera.first_person = !self.camera.first_person;
                        }
                        KeyCode::KeyR if pressed && !event.repeat => {
                            self.player = PlayerState::default();
                        }
                        KeyCode::Escape if pressed => event_loop.exit(),
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if button == MouseButton::Left {
                    self.input.mouse_left_down = state == ElementState::Pressed;
                    if !self.input.mouse_left_down {
                        self.input.last_mouse_pos = None;
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if self.input.mouse_left_down {
                    if let Some((lx, ly)) = self.input.last_mouse_pos {
                        let dx = (position.x - lx) as f32;
                        let dy = (position.y - ly) as f32;
                        self.camera.yaw += dx * 0.005;
                        self.camera.pitch = (self.camera.pitch + dy * 0.005).clamp(-1.35, 1.35);
                    }
                    self.input.last_mouse_pos = Some((position.x, position.y));
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                };
                if !self.camera.first_person {
                    self.camera.distance = (self.camera.distance - scroll * 0.8).clamp(1.5, 35.0);
                }
            }
            WindowEvent::RedrawRequested => {
                self.render();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = self.gpu.as_ref() {
            gpu.window.request_redraw();
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().expect("Impossibile creare EventLoop");
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Errore nel loop app");
}
