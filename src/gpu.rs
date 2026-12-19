use std::sync::Arc;

use glam::Mat4;
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::enemies::{
    MAX_ENEMY_LINE_VERTICES, MAX_TOXIC_FILL_VERTICES, MAX_TOXIC_LINE_VERTICES,
};
use crate::geometry::{
    build_cube, build_cylinder, build_dome_mesh, build_dot_sphere, build_enemy_cube,
    build_enemy_frustum, build_ground_grid, build_ground_plane, build_octahedron,
    build_star_quad, build_terrain_textures_128,
    CameraUniform, CylinderInstance, DeepSkyInstance, GroundVertex, LineVertex, MeshVertex,
    SphereInstance, StarInstance, StarVertex,
};
use crate::characters::MAX_CHARACTER_INSTANCES;
use crate::mesh_asset::{
    load_caccia_alieno_asset, load_caccia_alieno_mh_asset, load_cannone_asset,
    load_cannone_mh_asset, load_cannone_rinculo_asset, load_cannone_rinculo_mh_asset,
    load_asteroide1_asset, load_asteroide2_asset, load_corazzato_alieno_asset,
    load_corazzato_alieno_mh_asset, load_daryl_split_assets, load_galatto_split_assets,
    load_pachul_asset,
    load_sonda_aliena_asset,
    load_sonda_aliena_mh_asset, load_torretta_asset, load_torretta_mh_asset, GpuTexturedMesh,
    TexturedMeshVertex,
};
use crate::state::{
    BARRIER_RADIUS, DOME_HEIGHT_Y, DOME_RADIUS_XZ, MAX_AIM_GUIDE_VERTICES, MAX_ARROW_VERTICES,
    MAX_CYLINDER_INSTANCES, MAX_DOT_INSTANCES, MAX_ENEMY_INSTANCES, MAX_HEX_FILL_VERTICES,
    MAX_OUTLINE_VERTICES, MAX_UNIVERSE_DEEPSKY, MAX_UNIVERSE_STARS, MSAA_SAMPLE_COUNT,
};

pub struct GpuState {
    pub game_window: Arc<Window>,
    pub game_surface: wgpu::Surface<'static>,
    pub game_config: wgpu::SurfaceConfiguration,
    pub hud_window: Arc<Window>,
    pub hud_surface: wgpu::Surface<'static>,
    pub hud_config: wgpu::SurfaceConfiguration,

    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub msaa_view: wgpu::TextureView,
    pub depth_view: wgpu::TextureView,

    pub camera_buffer: wgpu::Buffer,
    pub camera_bind_group: wgpu::BindGroup,
    pub universe_camera_buffer: wgpu::Buffer,
    pub universe_camera_bind_group: wgpu::BindGroup,
    pub scope_camera_buffer: wgpu::Buffer,
    pub scope_camera_bind_group: wgpu::BindGroup,
    pub scope_universe_camera_buffer: wgpu::Buffer,
    pub scope_universe_camera_bind_group: wgpu::BindGroup,

    pub line_pipeline: wgpu::RenderPipeline,
    pub grid_pipeline: wgpu::RenderPipeline,
    pub bg_line_pipeline: wgpu::RenderPipeline,
    pub hex_fill_pipeline: wgpu::RenderPipeline,
    pub ground_pipeline: wgpu::RenderPipeline,
    pub ground_glass_pipeline: wgpu::RenderPipeline,
    pub ground_vertex_buffer: wgpu::Buffer,
    pub ground_bind_groups: [wgpu::BindGroup; 4],
    pub grid_vertex_buffer: wgpu::Buffer,
    pub grid_vertex_count: u32,
    pub aim_guide_vertex_buffer: wgpu::Buffer,
    pub enemy_line_vertex_buffer: wgpu::Buffer,
    pub toxic_fill_vertex_buffer: wgpu::Buffer,
    pub toxic_line_vertex_buffer: wgpu::Buffer,
    pub arrow_vertex_buffer: wgpu::Buffer,
    pub outline_vertex_buffer: wgpu::Buffer,
    pub hex_fill_vertex_buffer: wgpu::Buffer,

    pub sphere_pipeline: wgpu::RenderPipeline,
    pub asteroid_atlas_bind_group: wgpu::BindGroup,
    pub textured_mesh_pipeline: wgpu::RenderPipeline,
    pub sphere_vertex_buffer: wgpu::Buffer,
    pub sphere_index_buffer: wgpu::Buffer,
    pub sphere_index_count: u32,
    pub sphere_instance_buffer: wgpu::Buffer,

    pub cylinder_pipeline: wgpu::RenderPipeline,
    pub cylinder_vertex_buffer: wgpu::Buffer,
    pub cylinder_index_buffer: wgpu::Buffer,
    pub cylinder_index_count: u32,
    pub cylinder_open_index_count: u32,
    pub cylinder_instance_buffer: wgpu::Buffer,

    pub dome_pipeline: wgpu::RenderPipeline,
    pub barrier_dome_pipeline: wgpu::RenderPipeline,
    pub universe_sphere_pipeline: wgpu::RenderPipeline,
    pub universe_deepsky_pipeline: wgpu::RenderPipeline,
    pub universe_star_pipeline: wgpu::RenderPipeline,
    pub scope_mask_pipeline: wgpu::RenderPipeline,
    pub universe_sphere_vertex_buffer: wgpu::Buffer,
    pub universe_sphere_index_buffer: wgpu::Buffer,
    pub universe_sphere_index_count: u32,
    pub universe_sphere_instance_buffer: wgpu::Buffer,
    pub universe_deepsky_instance_buffer: wgpu::Buffer,
    pub universe_star_vertex_buffer: wgpu::Buffer,
    pub universe_star_index_buffer: wgpu::Buffer,
    pub universe_star_instance_buffer: wgpu::Buffer,
    pub dome_vertex_buffer: wgpu::Buffer,
    pub dome_index_buffer: wgpu::Buffer,
    pub dome_index_count: u32,
    pub dome_instance_buffer: wgpu::Buffer,
    pub dome_wire_vertex_buffer: wgpu::Buffer,
    pub dome_wire_all: Vec<LineVertex>,

    pub barrier_vertex_buffer: wgpu::Buffer,
    pub barrier_index_buffer: wgpu::Buffer,
    pub barrier_index_count: u32,
    pub barrier_instance_buffer: wgpu::Buffer,
    pub barrier_wire_vertex_buffer: wgpu::Buffer,
    pub barrier_wire_all: Vec<LineVertex>,

    pub dot_vertex_buffer: wgpu::Buffer,
    pub dot_index_buffer: wgpu::Buffer,
    pub dot_index_count: u32,
    pub dot_instance_buffer: wgpu::Buffer,

    pub enemy_frustum_vertex_buffer: wgpu::Buffer,
    pub enemy_frustum_index_buffer: wgpu::Buffer,
    pub enemy_frustum_index_count: u32,
    pub enemy_frustum_instance_buffer: wgpu::Buffer,
    pub scout_mesh: GpuTexturedMesh,
    pub scout_mesh_mh: GpuTexturedMesh,
    pub asteroide1_mesh: GpuTexturedMesh,
    pub asteroide2_mesh: GpuTexturedMesh,
    pub striker_mesh: GpuTexturedMesh,
    pub striker_mesh_mh: GpuTexturedMesh,
    pub heavy_mesh: GpuTexturedMesh,
    pub heavy_mesh_mh: GpuTexturedMesh,
    pub turret_mesh: GpuTexturedMesh,
    pub turret_mesh_mh: GpuTexturedMesh,
    pub cannon_mesh: GpuTexturedMesh,
    pub cannon_mesh_mh: GpuTexturedMesh,
    pub cannon_recoil_mesh: GpuTexturedMesh,
    pub cannon_recoil_mesh_mh: GpuTexturedMesh,
    pub pachul_mesh: GpuTexturedMesh,
    pub daryl_mesh: GpuTexturedMesh,
    pub daryl_left_leg_mesh: GpuTexturedMesh,
    pub daryl_right_leg_mesh: GpuTexturedMesh,
    pub galatto_mesh: GpuTexturedMesh,
    pub galatto_left_arm_mesh: GpuTexturedMesh,
    pub enemy_octa_vertex_buffer: wgpu::Buffer,
    pub enemy_octa_index_buffer: wgpu::Buffer,
    pub enemy_octa_index_count: u32,
    pub enemy_octa_instance_buffer: wgpu::Buffer,

    pub enemy_cube_vertex_buffer: wgpu::Buffer,
    pub enemy_cube_index_buffer: wgpu::Buffer,
    pub enemy_cube_index_count: u32,
    pub enemy_cube_instance_buffer: wgpu::Buffer,

    pub egui_ctx: egui::Context,
    pub egui_state: egui_winit::State,
    pub egui_renderer: egui_wgpu::Renderer,
    pub game_egui_ctx: egui::Context,
    pub game_egui_state: egui_winit::State,
    pub game_egui_renderer: egui_wgpu::Renderer,
}

impl GpuState {
    pub fn new(game_window: Arc<Window>, hud_window: Arc<Window>) -> Self {
        let game_size = game_window.inner_size();
        let hud_size = hud_window.inner_size();
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let game_surface = instance
            .create_surface(game_window.clone())
            .expect("Impossibile creare la surface 3D wgpu");
        let hud_surface = instance
            .create_surface(hud_window.clone())
            .expect("Impossibile creare la surface HUD wgpu");

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&game_surface),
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

        let game_caps = game_surface.get_capabilities(&adapter);
        let format = game_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(game_caps.formats[0]);

        let game_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: game_size.width.max(1),
            height: game_size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: game_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        game_surface.configure(&device, &game_config);

        let hud_caps = hud_surface.get_capabilities(&adapter);
        let hud_format = hud_caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(hud_caps.formats[0]);
        let hud_alpha_mode = hud_caps
            .alpha_modes
            .iter()
            .copied()
            .find(|m| {
                matches!(
                    m,
                    wgpu::CompositeAlphaMode::PostMultiplied
                        | wgpu::CompositeAlphaMode::PreMultiplied
                )
            })
            .unwrap_or(hud_caps.alpha_modes[0]);
        let hud_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: hud_format,
            width: hud_size.width.max(1),
            height: hud_size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: hud_alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        hud_surface.configure(&device, &hud_config);

        let config = &game_config;
        let msaa_view = Self::create_msaa_view(&device, config.format, config.width, config.height);
        let depth_view = Self::create_depth_view(&device, config.width, config.height);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let camera_uniform = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            camera_pos: [0.0, 2.0, 5.0, 1.0],
            sky_params: [0.0, 1.0, 0.0, 0.0],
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
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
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

        let universe_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("universe_camera_buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let universe_camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("universe_camera_bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: universe_camera_buffer.as_entire_binding(),
            }],
        });

        let scope_camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("scope_camera_buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let scope_camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scope_camera_bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: scope_camera_buffer.as_entire_binding(),
            }],
        });

        let scope_universe_camera_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("scope_universe_camera_buffer"),
                contents: bytemuck::cast_slice(&[camera_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });
        let scope_universe_camera_bind_group =
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("scope_universe_camera_bg"),
                layout: &camera_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: scope_universe_camera_buffer.as_entire_binding(),
                }],
            });

        let asteroid_atlas_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("asteroid_atlas_bgl"),
                entries: &[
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
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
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
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let bg_line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bg_line_pipeline"),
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
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let grid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_grid"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_grid"),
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
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let hex_fill_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hex_fill_pipeline"),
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
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let asteroid_pngs: [&[u8]; 4] = [
            include_bytes!("../assets/textures/asteroid_0.png"),
            include_bytes!("../assets/textures/asteroid_1.png"),
            include_bytes!("../assets/textures/asteroid_2.png"),
            include_bytes!("../assets/textures/asteroid_3.png"),
        ];
        const QUAD_SIZE: u32 = 256;
        const ATLAS_SIZE: u32 = QUAD_SIZE * 2;
        let mut atlas_rgba = vec![128u8; (ATLAS_SIZE * ATLAS_SIZE * 4) as usize];
        for (idx, bytes) in asteroid_pngs.iter().enumerate() {
            if let Ok(img) = image::load_from_memory(bytes) {
                let rgba = img
                    .resize_exact(QUAD_SIZE, QUAD_SIZE, image::imageops::FilterType::Triangle)
                    .to_rgba8();
                let qx = (idx as u32 % 2) * QUAD_SIZE;
                let qy = (idx as u32 / 2) * QUAD_SIZE;
                for y in 0..QUAD_SIZE {
                    for x in 0..QUAD_SIZE {
                        let src = rgba.get_pixel(x, y).0;
                        let dst_idx = (((qy + y) * ATLAS_SIZE + (qx + x)) * 4) as usize;
                        atlas_rgba[dst_idx..dst_idx + 4].copy_from_slice(&src);
                    }
                }
            }
        }
        let asteroid_atlas_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("asteroid_atlas_tex"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &asteroid_atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &atlas_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(ATLAS_SIZE * 4),
                rows_per_image: Some(ATLAS_SIZE),
            },
            wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
        );
        let asteroid_atlas_view =
            asteroid_atlas_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let asteroid_atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("asteroid_atlas_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let asteroid_atlas_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("asteroid_atlas_bg"),
            layout: &asteroid_atlas_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&asteroid_atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&asteroid_atlas_sampler),
                },
            ],
        });
        let sphere_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sphere_pipeline_layout"),
                bind_group_layouts: &[
                    &camera_bind_group_layout,
                    &asteroid_atlas_bind_group_layout,
                ],
                push_constant_ranges: &[],
            });

        let sphere_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sphere_pipeline"),
            layout: Some(&sphere_pipeline_layout),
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
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sphere"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let cylinder_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cylinder_pipeline"),
            layout: Some(&sphere_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_cylinder"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<CylinderInstance>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_sphere"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let dome_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dome_pipeline"),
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
                        attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_dome"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let barrier_dome_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("barrier_dome_pipeline"),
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
                            array_stride: std::mem::size_of::<SphereInstance>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                        },
                    ],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_dome"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let universe_sphere_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("universe_sphere_pipeline"),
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
                            array_stride: std::mem::size_of::<SphereInstance>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                        },
                    ],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_unlit_sky"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::REPLACE),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let scope_mask_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scope_mask_layout"),
            bind_group_layouts: &[],
            push_constant_ranges: &[],
        });
        let scope_mask_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scope_mask_pipeline"),
                layout: Some(&scope_mask_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_scope_mask"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_scope_mask"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::empty(),
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: true,
                    depth_compare: wgpu::CompareFunction::Always,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let universe_deepsky_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("universe_deepsky_pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_deepsky"),
                    buffers: &[
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<StarVertex>() as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                        },
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<DeepSkyInstance>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![
                                1 => Float32x4,
                                2 => Float32x4,
                                3 => Float32x4,
                                4 => Float32x4
                            ],
                        },
                    ],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_deepsky"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let universe_star_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("universe_star_pipeline"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_star"),
                    buffers: &[
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<StarVertex>() as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                        },
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<StarInstance>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![
                                1 => Float32x4,
                                2 => Float32x4,
                                3 => Float32x4
                            ],
                        },
                    ],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_star"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let ground_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ground_bgl"),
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

        let ground_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ground_pipeline_layout"),
                bind_group_layouts: &[&camera_bind_group_layout, &ground_bind_group_layout],
                push_constant_ranges: &[],
            });

        let ground_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ground_pipeline"),
            layout: Some(&ground_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_ground"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GroundVertex>() as wgpu::BufferAddress,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_ground"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
                depth_stencil: depth_stencil.clone(),
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });

        let ground_glass_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("ground_glass_pipeline"),
                layout: Some(&ground_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_ground"),
                    buffers: &[wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<GroundVertex>() as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2],
                    }],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_ground"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: false,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        let textured_mesh_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("textured_mesh_pipeline"),
                layout: Some(&ground_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_textured_mesh"),
                    buffers: &[
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<TexturedMeshVertex>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &wgpu::vertex_attr_array![
                                0 => Float32x3,
                                1 => Float32x3,
                                2 => Float32x2
                            ],
                        },
                        wgpu::VertexBufferLayout {
                            array_stride: std::mem::size_of::<SphereInstance>()
                                as wgpu::BufferAddress,
                            step_mode: wgpu::VertexStepMode::Instance,
                            attributes: &wgpu::vertex_attr_array![
                                3 => Float32x4,
                                4 => Float32x4,
                                5 => Float32x4
                            ],
                        },
                    ],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs_textured_mesh"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: config.format,
                        blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: Some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: depth_stencil.clone(),
                multisample: wgpu::MultisampleState {
                    count: MSAA_SAMPLE_COUNT,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview: None,
                cache: None,
            });

        // Esteso a ±62 m (UV scalate in proporzione) per contenere tutto il profilo tondo-irregolare sfumato
        let ground_verts = build_ground_plane(62.0, 24.8);
        let ground_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ground_vb"),
            contents: bytemuck::cast_slice(&ground_verts),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let ground_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ground_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let terrain_tex_data = build_terrain_textures_128();
        let terrain_labels = [
            "terrain_grass_128",
            "terrain_sand_128",
            "terrain_soil_128",
            "terrain_glass_128",
        ];
        let mut ground_bgs_vec = Vec::with_capacity(4);
        for (rgba, tex_label) in terrain_tex_data.iter().zip(terrain_labels.iter()) {
            let tex_size = wgpu::Extent3d {
                width: 128,
                height: 128,
                depth_or_array_layers: 1,
            };
            let tex = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(tex_label),
                size: tex_size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(128 * 4),
                    rows_per_image: Some(128),
                },
                tex_size,
            );
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(tex_label),
                layout: &ground_bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&ground_sampler),
                    },
                ],
            });
            ground_bgs_vec.push(bg);
        }
        let ground_bind_groups: [wgpu::BindGroup; 4] = ground_bgs_vec
            .try_into()
            .expect("Attese esattamente 4 texture terreno");

        let grid_vertices = build_ground_grid(21, 3.0);
        let grid_vertex_count = grid_vertices.len() as u32;
        let grid_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grid_vb"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        let aim_guide_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aim_guide_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_AIM_GUIDE_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let enemy_line_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("enemy_line_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_ENEMY_LINE_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let toxic_fill_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("toxic_fill_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_TOXIC_FILL_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let toxic_line_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("toxic_line_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_TOXIC_LINE_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let arrow_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("arrow_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_ARROW_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let outline_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_OUTLINE_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let hex_fill_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hex_fill_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_HEX_FILL_VERTICES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (sphere_verts, sphere_indices) = build_cube();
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

        let (cyl_verts, cyl_indices, cylinder_open_index_count) = build_cylinder(4);
        let cylinder_index_count = cyl_indices.len() as u32;
        let cylinder_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cylinder_vb"),
            contents: bytemuck::cast_slice(&cyl_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let cylinder_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cylinder_ib"),
            contents: bytemuck::cast_slice(&cyl_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let cylinder_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cylinder_instances"),
            size: (std::mem::size_of::<CylinderInstance>() * MAX_CYLINDER_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (dome_verts, dome_indices, dome_wire_verts) = build_dome_mesh(
            DOME_RADIUS_XZ,
            DOME_HEIGHT_Y,
            14,
            40,
            [48.0 / 255.0, 48.0 / 255.0, 48.0 / 255.0, 56.0 / 255.0],
        );
        let dome_index_count = dome_indices.len() as u32;
        let dome_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dome_vb"),
            contents: bytemuck::cast_slice(&dome_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let dome_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dome_ib"),
            contents: bytemuck::cast_slice(&dome_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        // Colore vetri mezza cupola: #0040401C (un pelino più trasparente)
        let dome_instance = SphereInstance {
            pos_and_radius: [0.0, 0.0, 0.0, 1.0],
            color: [0.0, 64.0 / 255.0, 64.0 / 255.0, 14.0 / 255.0],
            yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
        };
        let dome_instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dome_instance"),
            contents: bytemuck::cast_slice(&[dome_instance]),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let dome_wire_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("dome_wire_vb"),
                contents: bytemuck::cast_slice(&dome_wire_verts),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let dome_wire_all = dome_wire_verts;

        // Cupola di protezione interna (semisfera r = BARRIER_RADIUS, rosa molto chiaro e più trasparente)
        let (barrier_verts, barrier_indices, barrier_wire_verts) = build_dome_mesh(
            BARRIER_RADIUS,
            BARRIER_RADIUS,
            8,
            20,
            [1.0, 0.78, 0.88, 30.0 / 255.0],
        );
        let barrier_index_count = barrier_indices.len() as u32;
        let barrier_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("barrier_vb"),
            contents: bytemuck::cast_slice(&barrier_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let barrier_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("barrier_ib"),
            contents: bytemuck::cast_slice(&barrier_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let barrier_instance = SphereInstance {
            pos_and_radius: [0.0, 0.0, 0.0, 1.0],
            color: [1.0, 0.75, 0.87, 16.0 / 255.0],
            yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
        };
        let barrier_instance_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("barrier_instance"),
                contents: bytemuck::cast_slice(&[barrier_instance]),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let barrier_wire_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("barrier_wire_vb"),
                contents: bytemuck::cast_slice(&barrier_wire_verts),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let barrier_wire_all = barrier_wire_verts;

        let (dot_verts, dot_indices) = build_dot_sphere(10, 16);
        let dot_index_count = dot_indices.len() as u32;
        let dot_vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dot_vb"),
            contents: bytemuck::cast_slice(&dot_verts),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let dot_index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dot_ib"),
            contents: bytemuck::cast_slice(&dot_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let dot_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dot_instances"),
            size: (std::mem::size_of::<SphereInstance>() * MAX_DOT_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Sfera universo esterna (nera, vista dall'interno) + quad billboard per le stelle
        let (uni_verts, uni_indices) = build_dot_sphere(20, 32);
        let universe_sphere_index_count = uni_indices.len() as u32;
        let universe_sphere_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("universe_sphere_vb"),
                contents: bytemuck::cast_slice(&uni_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let universe_sphere_index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("universe_sphere_ib"),
                contents: bytemuck::cast_slice(&uni_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let universe_sphere_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("universe_sphere_instance"),
            size: std::mem::size_of::<SphereInstance>() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (star_verts, star_indices) = build_star_quad();
        let universe_star_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("universe_star_vb"),
                contents: bytemuck::cast_slice(&star_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let universe_star_index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("universe_star_ib"),
                contents: bytemuck::cast_slice(&star_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let universe_deepsky_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("universe_deepsky_instances"),
            size: (std::mem::size_of::<DeepSkyInstance>() * MAX_UNIVERSE_DEEPSKY) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let universe_star_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("universe_star_instances"),
            size: (std::mem::size_of::<StarInstance>() * MAX_UNIVERSE_STARS) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (efrustum_verts, efrustum_indices) = build_enemy_frustum();
        let enemy_frustum_index_count = efrustum_indices.len() as u32;
        let enemy_frustum_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_frustum_vb"),
                contents: bytemuck::cast_slice(&efrustum_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let enemy_frustum_index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_frustum_ib"),
                contents: bytemuck::cast_slice(&efrustum_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let enemy_frustum_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("enemy_frustum_instances"),
            size: (std::mem::size_of::<SphereInstance>() * MAX_ENEMY_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let scout_asset = load_sonda_aliena_asset();
        let scout_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "sonda_aliena",
            &scout_asset,
            MAX_ENEMY_INSTANCES,
        );
        let asteroide1_asset = load_asteroide1_asset();
        let asteroide1_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "asteroide1",
            &asteroide1_asset,
            MAX_ENEMY_INSTANCES,
        );
        let asteroide2_asset = load_asteroide2_asset();
        let asteroide2_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "asteroide2",
            &asteroide2_asset,
            MAX_ENEMY_INSTANCES,
        );
        let scout_mh_asset = load_sonda_aliena_mh_asset();
        let scout_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "sonda_aliena_MH",
            &scout_mh_asset,
            MAX_ENEMY_INSTANCES,
        );

        let striker_asset = load_caccia_alieno_asset();
        let striker_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "caccia_alieno",
            &striker_asset,
            MAX_ENEMY_INSTANCES,
        );
        let striker_mh_asset = load_caccia_alieno_mh_asset();
        let striker_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "caccia_alieno_MH",
            &striker_mh_asset,
            MAX_ENEMY_INSTANCES,
        );

        let heavy_asset = load_corazzato_alieno_asset();
        let heavy_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "corazzato_alieno",
            &heavy_asset,
            MAX_ENEMY_INSTANCES,
        );
        let heavy_mh_asset = load_corazzato_alieno_mh_asset();
        let heavy_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "corazzato_alieno_MH",
            &heavy_mh_asset,
            MAX_ENEMY_INSTANCES,
        );

        let turret_asset = load_torretta_asset();
        let turret_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "torretta",
            &turret_asset,
            2,
        );
        let turret_mh_asset = load_torretta_mh_asset();
        let turret_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "torretta_MH",
            &turret_mh_asset,
            2,
        );

        let cannon_asset = load_cannone_asset();
        let cannon_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "cannone",
            &cannon_asset,
            4,
        );
        let cannon_mh_asset = load_cannone_mh_asset();
        let cannon_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "cannone_MH",
            &cannon_mh_asset,
            4,
        );

        let cannon_recoil_asset = load_cannone_rinculo_asset();
        let cannon_recoil_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "cannone_rinculo",
            &cannon_recoil_asset,
            4,
        );
        let cannon_recoil_mh_asset = load_cannone_rinculo_mh_asset();
        let cannon_recoil_mesh_mh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "cannone_rinculo_MH",
            &cannon_recoil_mh_asset,
            4,
        );

        let pachul_asset = load_pachul_asset();
        let pachul_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "pachul",
            &pachul_asset,
            MAX_CHARACTER_INSTANCES,
        );

        let (daryl_body_asset, daryl_left_leg_asset, daryl_right_leg_asset) =
            load_daryl_split_assets();
        let daryl_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "daryl",
            &daryl_body_asset,
            MAX_CHARACTER_INSTANCES,
        );
        let daryl_left_leg_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "daryl_left_leg",
            &daryl_left_leg_asset,
            MAX_CHARACTER_INSTANCES,
        );
        let daryl_right_leg_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "daryl_right_leg",
            &daryl_right_leg_asset,
            MAX_CHARACTER_INSTANCES,
        );

        let (galatto_body_asset, galatto_left_arm_asset) = load_galatto_split_assets();
        let galatto_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "galatto",
            &galatto_body_asset,
            MAX_CHARACTER_INSTANCES,
        );
        let galatto_left_arm_mesh = GpuTexturedMesh::from_asset(
            &device,
            &queue,
            &ground_bind_group_layout,
            "galatto_left_arm",
            &galatto_left_arm_asset,
            MAX_CHARACTER_INSTANCES,
        );

        let (octa_verts, octa_indices) = build_octahedron();
        let enemy_octa_index_count = octa_indices.len() as u32;
        let enemy_octa_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_octa_vb"),
                contents: bytemuck::cast_slice(&octa_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let enemy_octa_index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_octa_ib"),
                contents: bytemuck::cast_slice(&octa_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let enemy_octa_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("enemy_octa_instances"),
            size: (std::mem::size_of::<SphereInstance>() * MAX_ENEMY_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let (ecube_verts, ecube_indices) = build_enemy_cube();
        let enemy_cube_index_count = ecube_indices.len() as u32;
        let enemy_cube_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_cube_vb"),
                contents: bytemuck::cast_slice(&ecube_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let enemy_cube_index_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("enemy_cube_ib"),
                contents: bytemuck::cast_slice(&ecube_indices),
                usage: wgpu::BufferUsages::INDEX,
            });
        let enemy_cube_instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("enemy_cube_instances"),
            size: (std::mem::size_of::<SphereInstance>() * MAX_ENEMY_INSTANCES) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let egui_ctx = egui::Context::default();
        let egui_viewport_id = egui_ctx.viewport_id();
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            egui_viewport_id,
            &hud_window,
            Some(hud_window.scale_factor() as f32),
            None,
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(&device, hud_config.format, None, 1, false);
        let game_egui_ctx = egui::Context::default();
        let game_egui_viewport_id = game_egui_ctx.viewport_id();
        let game_egui_state = egui_winit::State::new(
            game_egui_ctx.clone(),
            game_egui_viewport_id,
            &game_window,
            Some(game_window.scale_factor() as f32),
            None,
            None,
        );
        let game_egui_renderer =
            egui_wgpu::Renderer::new(&device, game_config.format, None, 1, false);

        Self {
            game_window,
            game_surface,
            game_config,
            hud_window,
            hud_surface,
            hud_config,
            device,
            queue,
            msaa_view,
            depth_view,
            camera_buffer,
            camera_bind_group,
            universe_camera_buffer,
            universe_camera_bind_group,
            scope_camera_buffer,
            scope_camera_bind_group,
            scope_universe_camera_buffer,
            scope_universe_camera_bind_group,
            line_pipeline,
            grid_pipeline,
            bg_line_pipeline,
            hex_fill_pipeline,
            ground_pipeline,
            ground_glass_pipeline,
            ground_vertex_buffer,
            ground_bind_groups,
            grid_vertex_buffer,
            grid_vertex_count,
            aim_guide_vertex_buffer,
            enemy_line_vertex_buffer,
            toxic_fill_vertex_buffer,
            toxic_line_vertex_buffer,
            arrow_vertex_buffer,
            outline_vertex_buffer,
            hex_fill_vertex_buffer,
            sphere_pipeline,
            asteroid_atlas_bind_group,
            textured_mesh_pipeline,
            sphere_vertex_buffer,
            sphere_index_buffer,
            sphere_index_count,
            sphere_instance_buffer,
            cylinder_pipeline,
            cylinder_vertex_buffer,
            cylinder_index_buffer,
            cylinder_index_count,
            cylinder_open_index_count,
            cylinder_instance_buffer,
            dome_pipeline,
            barrier_dome_pipeline,
            universe_sphere_pipeline,
            universe_deepsky_pipeline,
            universe_star_pipeline,
            scope_mask_pipeline,
            universe_sphere_vertex_buffer,
            universe_sphere_index_buffer,
            universe_sphere_index_count,
            universe_sphere_instance_buffer,
            universe_deepsky_instance_buffer,
            universe_star_vertex_buffer,
            universe_star_index_buffer,
            universe_star_instance_buffer,
            dome_vertex_buffer,
            dome_index_buffer,
            dome_index_count,
            dome_instance_buffer,
            dome_wire_vertex_buffer,
            dome_wire_all,
            barrier_vertex_buffer,
            barrier_index_buffer,
            barrier_index_count,
            barrier_instance_buffer,
            barrier_wire_vertex_buffer,
            barrier_wire_all,
            dot_vertex_buffer,
            dot_index_buffer,
            dot_index_count,
            dot_instance_buffer,
            enemy_frustum_vertex_buffer,
            enemy_frustum_index_buffer,
            enemy_frustum_index_count,
            enemy_frustum_instance_buffer,
            scout_mesh,
            scout_mesh_mh,
            asteroide1_mesh,
            asteroide2_mesh,
            striker_mesh,
            striker_mesh_mh,
            heavy_mesh,
            heavy_mesh_mh,
            turret_mesh,
            turret_mesh_mh,
            cannon_mesh,
            cannon_mesh_mh,
            cannon_recoil_mesh,
            cannon_recoil_mesh_mh,
            pachul_mesh,
            daryl_mesh,
            daryl_left_leg_mesh,
            daryl_right_leg_mesh,
            galatto_mesh,
            galatto_left_arm_mesh,
            enemy_octa_vertex_buffer,
            enemy_octa_index_buffer,
            enemy_octa_index_count,
            enemy_octa_instance_buffer,
            enemy_cube_vertex_buffer,
            enemy_cube_index_buffer,
            enemy_cube_index_count,
            enemy_cube_instance_buffer,
            egui_ctx,
            egui_state,
            egui_renderer,
            game_egui_ctx,
            game_egui_state,
            game_egui_renderer,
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
    pub fn create_msaa_view(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> wgpu::TextureView {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("msaa_tex"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLE_COUNT,
            dimension: wgpu::TextureDimension::D2,
            format,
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
    pub fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth_tex"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: MSAA_SAMPLE_COUNT,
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
    pub fn resize_game(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.game_config.width = width;
        self.game_config.height = height;
        self.game_surface.configure(&self.device, &self.game_config);
        self.msaa_view =
            Self::create_msaa_view(&self.device, self.game_config.format, width, height);
        self.depth_view = Self::create_depth_view(&self.device, width, height);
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
    pub fn resize_hud(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.hud_config.width = width;
        self.hud_config.height = height;
        self.hud_surface.configure(&self.device, &self.hud_config);
    }

    pub fn active_scout_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.scout_mesh_mh } else { &self.scout_mesh }
    }

    pub fn active_striker_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.striker_mesh_mh } else { &self.striker_mesh }
    }

    pub fn active_heavy_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.heavy_mesh_mh } else { &self.heavy_mesh }
    }

    pub fn active_turret_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.turret_mesh_mh } else { &self.turret_mesh }
    }

    pub fn active_cannon_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.cannon_mesh_mh } else { &self.cannon_mesh }
    }

    pub fn active_cannon_recoil_mesh(&self, use_mh: bool) -> &GpuTexturedMesh {
        if use_mh { &self.cannon_recoil_mesh_mh } else { &self.cannon_recoil_mesh }
    }
}
