use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use dualsense_mac::DualSenseReader;
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const TARGET_FPS: u32 = 20;
const FRAME_DURATION: Duration = Duration::from_millis(1000 / TARGET_FPS as u64); // 50 ms
const ROLLING_WINDOW: usize = 25;

const PLAYER_RADIUS: f32 = 0.25;
const EYE_HEIGHT: f32 = 1.65;
const GRAVITY: f32 = 18.0;
const JUMP_SPEED: f32 = 6.8;
const BASE_MOVE_SPEED: f32 = 5.5;
const SPRINT_MULT: f32 = 2.0;

const MAX_ARROW_VERTICES: usize = 128;
const MIN_PITCH_RAD: f32 = 3.0 * std::f32::consts::PI / 180.0;
const MAX_PITCH_RAD: f32 = 98.0 * std::f32::consts::PI / 180.0;

fn state_json_path() -> PathBuf {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("rust_joystick_state.json")
}

#[derive(Serialize, Deserialize)]
struct SavedState {
    player_pos: [f32; 3],
    player_facing_yaw: f32,
    camera_yaw: f32,
    camera_pitch: f32,
    camera_distance: f32,
    first_person: bool,
    #[serde(default)]
    swap_sticks: bool,
}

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
    roll: f32,
    distance: f32,
    first_person: bool,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.42,
            roll: 0.0,
            distance: 7.5,
            first_person: false,
        }
    }
}

impl CameraState {
    fn clamp_pitch(&mut self) {
        if self.first_person {
            self.pitch = self
                .pitch
                .clamp(-80.0_f32.to_radians(), 80.0_f32.to_radians());
        } else {
            self.pitch = self.pitch.clamp(MIN_PITCH_RAD, MAX_PITCH_RAD);
        }
    }

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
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

//--------------------------------------
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//blk
//--------------------------------------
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

//--------------------------------------
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//blk
//--------------------------------------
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

        lines.push(LineVertex {
            world_pos: [-extent, 0.0, offset],
            color: col_x,
        });
        lines.push(LineVertex {
            world_pos: [extent, 0.0, offset],
            color: col_x,
        });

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

//--------------------------------------
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//blk
//--------------------------------------
fn build_direction_arrow(player: &PlayerState) -> Vec<LineVertex> {
    let fwd = Vec3::new(player.facing_yaw.sin(), 0.0, -player.facing_yaw.cos());
    let right = Vec3::new(player.facing_yaw.cos(), 0.0, player.facing_yaw.sin());

    let arrow_col = [1.0, 0.85, 0.15, 1.0];
    let ground_col = [1.0, 0.55, 0.15, 0.75];

    let mut verts = Vec::with_capacity(16);

    let push_arrow_at_y = |verts: &mut Vec<LineVertex>, y: f32, start_offset: f32, len: f32, col: [f32; 4]| {
        let base = Vec3::new(player.pos.x, y, player.pos.z) + fwd * start_offset;
        let tip = Vec3::new(player.pos.x, y, player.pos.z) + fwd * len;
        let head_len = 0.26;
        let head_w = 0.16;
        let left_wing = tip - fwd * head_len - right * head_w;
        let right_wing = tip - fwd * head_len + right * head_w;

        // Asta principale
        verts.push(LineVertex {
            world_pos: base.to_array(),
            color: col,
        });
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: col,
        });
        // Punta sinistra
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: col,
        });
        verts.push(LineVertex {
            world_pos: left_wing.to_array(),
            color: col,
        });
        // Punta destra
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: col,
        });
        verts.push(LineVertex {
            world_pos: right_wing.to_array(),
            color: col,
        });
    };

    // Freccia all'altezza del pallino + proiezione sul piano Y=0.02
    push_arrow_at_y(&mut verts, player.pos.y, PLAYER_RADIUS * 0.8, 1.05, arrow_col);
    push_arrow_at_y(&mut verts, 0.02, 0.0, 1.05, ground_col);

    // Bussolina stilizzata intorno al pallino sul piano Y=0.025 (N=-Z, E=+X, S=+Z, W=-X)
    append_mini_compass(&mut verts, player.pos);

    verts
}

//--------------------------------------
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//blk
//--------------------------------------
fn append_mini_compass(verts: &mut Vec<LineVertex>, center: Vec3) {
    let y = 0.025;
    let ring_r = 0.55;
    let ring_col = [0.45, 0.50, 0.60, 0.55];
    let segments = 16;

    for i in 0..segments {
        let a0 = (i as f32 / segments as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segments as f32) * std::f32::consts::TAU;
        verts.push(LineVertex {
            world_pos: [center.x + ring_r * a0.cos(), y, center.z + ring_r * a0.sin()],
            color: ring_col,
        });
        verts.push(LineVertex {
            world_pos: [center.x + ring_r * a1.cos(), y, center.z + ring_r * a1.sin()],
            color: ring_col,
        });
    }

    let inner = 0.48;
    let outer = 0.74;
    let north_col = [0.25, 0.65, 1.0, 0.95];
    let east_col = [0.90, 0.30, 0.30, 0.85];
    let other_col = [0.75, 0.78, 0.85, 0.70];

    // Nord (-Z) con piccola punta a V
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z - inner],
        color: north_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z - outer - 0.08],
        color: north_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z - outer - 0.08],
        color: north_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x - 0.08, y, center.z - outer + 0.04],
        color: north_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z - outer - 0.08],
        color: north_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x + 0.08, y, center.z - outer + 0.04],
        color: north_col,
    });

    // Sud (+Z)
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z + inner],
        color: other_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x, y, center.z + outer],
        color: other_col,
    });

    // Est (+X)
    verts.push(LineVertex {
        world_pos: [center.x + inner, y, center.z],
        color: east_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x + outer, y, center.z],
        color: east_col,
    });

    // Ovest (-X)
    verts.push(LineVertex {
        world_pos: [center.x - inner, y, center.z],
        color: other_col,
    });
    verts.push(LineVertex {
        world_pos: [center.x - outer, y, center.z],
        color: other_col,
    });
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
    arrow_vertex_buffer: wgpu::Buffer,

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

        let arrow_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("arrow_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_ARROW_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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
            arrow_vertex_buffer,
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

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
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

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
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
    next_frame_deadline: Instant,
    last_frame: Instant,
    frame_times_ms: VecDeque<f64>,
    calc_times_ms: VecDeque<f64>,
    fps: f64,
    avg_calc_ms: f64,
    prev_triangle: bool,
    prev_circle: bool,
    prev_cross: bool,
    swap_sticks: bool,
    last_save_status: String,
    show_exit_confirm: bool,
    should_exit: bool,
}

impl App {
    fn new() -> Self {
        let mut player = PlayerState::default();
        let mut camera = CameraState::default();
        let path = state_json_path();
        let mut last_save_status = String::from("Stato iniziale di default");
        let mut swap_sticks = false;

        if path.exists() {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(saved) = serde_json::from_str::<SavedState>(&raw) {
                    player.pos = Vec3::from_array(saved.player_pos);
                    player.facing_yaw = saved.player_facing_yaw;
                    camera.yaw = saved.camera_yaw;
                    camera.pitch = saved.camera_pitch;
                    camera.distance = saved.camera_distance.clamp(1.5, 35.0);
                    camera.first_person = saved.first_person;
                    camera.clamp_pitch();
                    swap_sticks = saved.swap_sticks;
                    last_save_status = format!("Caricato: {}", path.display());
                    println!("Stato caricato da {}", path.display());
                }
            }
        }

        let now = Instant::now();
        Self {
            gpu: None,
            pad: DualSenseReader::spawn(),
            input: InputState::default(),
            player,
            camera,
            next_frame_deadline: now,
            last_frame: now,
            frame_times_ms: VecDeque::with_capacity(ROLLING_WINDOW),
            calc_times_ms: VecDeque::with_capacity(ROLLING_WINDOW),
            fps: TARGET_FPS as f64,
            avg_calc_ms: 0.0,
            prev_triangle: false,
            prev_circle: false,
            prev_cross: false,
            swap_sticks,
            last_save_status,
            show_exit_confirm: false,
            should_exit: false,
        }
    }

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
    fn save_state(&mut self) {
        let path = state_json_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let saved = SavedState {
            player_pos: self.player.pos.to_array(),
            player_facing_yaw: self.player.facing_yaw,
            camera_yaw: self.camera.yaw,
            camera_pitch: self.camera.pitch,
            camera_distance: self.camera.distance,
            first_person: self.camera.first_person,
            swap_sticks: self.swap_sticks,
        };
        match serde_json::to_string_pretty(&saved) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&path, json) {
                    self.last_save_status = format!("Errore salvataggio: {err}");
                    eprintln!("Errore salvataggio stato JSON: {err}");
                } else {
                    self.last_save_status = format!("Salvato: {}", path.display());
                    println!("Stato salvato in {}", path.display());
                }
            }
            Err(err) => {
                self.last_save_status = format!("Errore serializzazione: {err}");
                eprintln!("Errore serializzazione JSON: {err}");
            }
        }
    }

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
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
            let (raw_lx, raw_ly) = st.left_stick(0.10);
            let (raw_rx, raw_ry) = st.right_stick(0.10);
            if self.swap_sticks {
                (lx, ly) = (raw_rx, raw_ry);
                (rx, ry) = (raw_lx, raw_ly);
            } else {
                (lx, ly) = (raw_lx, raw_ly);
                (rx, ry) = (raw_rx, raw_ry);
            }

            if st.l1 || st.r1 {
                sprint = true;
            }
            if st.cross && !self.prev_cross {
                jump = true;
            }
            if st.triangle && !self.prev_triangle {
                self.camera.first_person = !self.camera.first_person;
                self.camera.clamp_pitch();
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

        let kb_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_y = (self.input.forward as i32 - self.input.backward as i32) as f32;
        let move_x = (lx + kb_x).clamp(-1.0, 1.0);
        let move_y = (ly + kb_y).clamp(-1.0, 1.0);

        if rx.abs() > 0.0 || ry.abs() > 0.0 {
            self.camera.yaw += rx * 2.4 * dt;
            self.camera.pitch -= ry * 1.8 * dt;
            self.camera.clamp_pitch();
        }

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

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
    fn render(&mut self) {
        let now = Instant::now();
        let raw_dt = (now - self.last_frame).as_secs_f64();
        self.last_frame = now;
        let dt = (raw_dt as f32).min(0.1);

        let calc_start = Instant::now();

        let frame_ms = raw_dt * 1000.0;
        if frame_ms > 0.0 {
            if self.frame_times_ms.len() == ROLLING_WINDOW {
                self.frame_times_ms.pop_front();
            }
            self.frame_times_ms.push_back(frame_ms);
            let avg = self.frame_times_ms.iter().sum::<f64>() / self.frame_times_ms.len() as f64;
            if avg > 0.01 {
                self.fps = 1000.0 / avg;
            }
        }

        let (pad_connected, (lx, ly), (rx, ry)) = self.update(dt);

        let mut save_clicked = false;
        let mut reset_clicked = false;
        let mut exit_action: Option<bool> = None;
        let mut cancel_exit = false;

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let aspect = gpu.config.width as f32 / gpu.config.height.max(1) as f32;
        let (eye, target) = self.camera.eye_and_target(&self.player);
        let forward_dir = (target - eye).normalize();
        let up = if forward_dir.y.abs() > 0.99 {
            Vec3::new(self.camera.yaw.sin(), 0.0, -self.camera.yaw.cos())
        } else {
            Vec3::Y
        };
        let mut view = Mat4::look_at_rh(eye, target, up);
        if self.camera.roll.abs() > 1e-5 {
            view = Mat4::from_axis_angle(Vec3::Z, self.camera.roll) * view;
        }
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 300.0);
        let view_proj = proj * view;

        let cam_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, 1.0],
        };
        gpu.queue
            .write_buffer(&gpu.camera_buffer, 0, bytemuck::cast_slice(&[cam_uniform]));

        let mut instances = vec![SphereInstance {
            pos_and_radius: [0.0, 0.06, 0.0, 0.06],
            color: [0.95, 0.78, 0.25, 1.0],
        }];
        let mut arrow_verts = Vec::new();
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
            let nose_dir = Vec3::new(
                self.player.facing_yaw.sin(),
                0.0,
                -self.player.facing_yaw.cos(),
            );
            let nose_pos = self.player.pos + nose_dir * (PLAYER_RADIUS * 0.9);
            instances.push(SphereInstance {
                pos_and_radius: [nose_pos.x, nose_pos.y, nose_pos.z, 0.08],
                color: [1.0, 0.45, 0.15, 1.0],
            });
            arrow_verts = build_direction_arrow(&self.player);
            gpu.queue.write_buffer(
                &gpu.arrow_vertex_buffer,
                0,
                bytemuck::cast_slice(&arrow_verts),
            );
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
        let budget_ms = FRAME_DURATION.as_secs_f64() * 1000.0;
        let calc_pct = (self.avg_calc_ms / budget_ms * 100.0).min(999.0);

        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            egui::Area::new(egui::Id::new("fps_hud"))
                .fixed_pos(egui::pos2(12.0, 12.0))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style())
                        .fill(egui::Color32::from_rgba_unmultiplied(15, 18, 24, 220))
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "FPS: {:.1} / {} ({:.0} ms)",
                                    self.fps, TARGET_FPS, budget_ms
                                ))
                                .strong()
                                .size(17.0)
                                .color(egui::Color32::from_rgb(110, 235, 145)),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Calcolo frame: {:.2} ms / {:.0} ms ({:.1}%)",
                                    self.avg_calc_ms, budget_ms, calc_pct
                                ))
                                .color(egui::Color32::from_rgb(200, 220, 245)),
                            );
                            ui.separator();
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
                            ui.label(format!(
                                "Yaw: {:.1}° | Pitch: {:.1}° | Roll: {:.1}°",
                                self.camera.yaw.to_degrees(),
                                self.camera.pitch.to_degrees(),
                                self.camera.roll.to_degrees()
                            ));
                            ui.checkbox(&mut self.swap_sticks, "Inverti stick (SX <-> DX)");
                            ui.label(if self.camera.first_person {
                                "Vista: 1ª Persona (FPS)"
                            } else {
                                "Vista: 3ª Persona"
                            });
                            ui.horizontal(|ui| {
                                if ui.button("Salva JSON").clicked() {
                                    save_clicked = true;
                                }
                                if ui.button("Reset Pos").clicked() {
                                    reset_clicked = true;
                                }
                            });
                            ui.small(&self.last_save_status);
                            ui.separator();
                            ui.small("Stick SX / WASD: Muovi | Stick DX / Mouse: Guarda");
                            ui.small("X / Spazio: Salta | △ / V: 1ª/3ª Persona | O / R: Reset");
                        });
                });

            if self.show_exit_confirm {
                egui::Window::new("Conferma uscita")
                    .collapsible(false)
                    .resizable(false)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .show(ctx, |ui| {
                        ui.label("Vuoi salvare lo stato prima di uscire?");
                        ui.small("~/Downloads/rust_joystick_state.json");
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui.button("Sì (Salva ed esci)").clicked() {
                                exit_action = Some(true);
                            }
                            if ui.button("No (Esci senza salvare)").clicked() {
                                exit_action = Some(false);
                            }
                            if ui.button("Cancella").clicked() {
                                cancel_exit = true;
                            }
                        });
                    });
            }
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

            // 2. Freccia direzionale del pallino
            if !arrow_verts.is_empty() {
                pass.set_vertex_buffer(0, gpu.arrow_vertex_buffer.slice(..));
                pass.draw(0..arrow_verts.len() as u32, 0..1);
            }

            // 3. Pallino e marker origine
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

        let calc_ms = calc_start.elapsed().as_secs_f64() * 1000.0;
        if self.calc_times_ms.len() == ROLLING_WINDOW {
            self.calc_times_ms.pop_front();
        }
        self.calc_times_ms.push_back(calc_ms);
        self.avg_calc_ms =
            self.calc_times_ms.iter().sum::<f64>() / self.calc_times_ms.len() as f64;

        if save_clicked {
            self.save_state();
        }
        if reset_clicked {
            self.player = PlayerState::default();
        }
        if cancel_exit {
            self.show_exit_confirm = false;
        }
        if let Some(save_before_exit) = exit_action {
            if save_before_exit {
                self.save_state();
            }
            self.show_exit_confirm = false;
            self.should_exit = true;
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let attrs = Window::default_attributes()
                .with_title("RUST-JOYSTICK — Base 3D + DualSense (20 FPS)")
                .with_inner_size(LogicalSize::new(1200.0, 780.0));
            let window = Arc::new(
                event_loop
                    .create_window(attrs)
                    .expect("Impossibile creare la finestra"),
            );
            self.gpu = Some(GpuState::new(window));
        }
    }

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        if let Some(gpu) = self.gpu.as_mut() {
            let _ = gpu.egui_state.on_window_event(&gpu.window, &event);
        }

        match event {
            WindowEvent::CloseRequested => {
                // Mostra la conferma di uscita anche cliccando il pallino rosso macOS
                self.show_exit_confirm = true;
            }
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
                            self.camera.clamp_pitch();
                        }
                        KeyCode::KeyR if pressed && !event.repeat => {
                            self.player = PlayerState::default();
                        }
                        KeyCode::Escape if pressed && !event.repeat => {
                            self.show_exit_confirm = !self.show_exit_confirm;
                        }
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
                        self.camera.pitch += dy * 0.005;
                        self.camera.clamp_pitch();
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

    //--------------------------------------
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //
    //blk
    //--------------------------------------
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.should_exit {
            event_loop.exit();
            return;
        }
        let now = Instant::now();
        if now >= self.next_frame_deadline {
            if let Some(gpu) = self.gpu.as_ref() {
                gpu.window.request_redraw();
            }
            self.next_frame_deadline += FRAME_DURATION;
            if self.next_frame_deadline < now {
                self.next_frame_deadline = now + FRAME_DURATION;
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame_deadline));
    }
}

//--------------------------------------
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//
//blk
//--------------------------------------
fn main() {
    let event_loop = EventLoop::new().expect("Impossibile creare EventLoop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Errore nel loop app");
}
