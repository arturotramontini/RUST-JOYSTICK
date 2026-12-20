use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::Deserialize;
use wgpu::util::DeviceExt;

use crate::geometry::SphereInstance;

/// Cartella esterna in cui `RUST-TEXTURE` esporta gli oggetti 3D.
pub const RUST_TEXTURE_OBJECTS_DIR: &str = "/Volumes/PortableSSD/RUST/RUST-TEXTURE/objects";

/// Vertice 3D completo di posizione locale, normale e coordinate UV (convenzione wgpu: V=0 in alto).
#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct TexturedMeshVertex {
    pub local_pos: [f32; 3],
    pub local_normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Dati CPU di un oggetto 3D caricato (mesh + texture RGBA8 + metadati filtro/wrap).
pub struct TexturedMeshData {
    pub vertices: Vec<TexturedMeshVertex>,
    pub indices: Vec<u32>,
    pub tex_width: u32,
    pub tex_height: u32,
    pub tex_rgba: Vec<u8>,
    pub linear_filter: bool,
    pub repeat_wrap: bool,
}

/// Risorse GPU pronte per il rendering istanziato di un oggetto 3D texturizzato.
pub struct GpuTexturedMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
    pub texture_bind_group: wgpu::BindGroup,
    pub instance_buffer: wgpu::Buffer,
}

#[derive(Debug, Deserialize)]
struct ObjectManifestLite {
    #[serde(default = "default_mesh_file")]
    mesh_file: String,
    #[serde(default = "default_texture_file")]
    texture_file: String,
    #[serde(default)]
    filter_mode: Option<String>,
    #[serde(default)]
    wrap_mode: Option<String>,
    #[serde(default)]
    coordinate_system: Option<CoordinateSystemLite>,
}

#[derive(Debug, Deserialize)]
struct CoordinateSystemLite {
    #[serde(default = "default_forward_pos_z")]
    forward: String,
}

fn default_mesh_file() -> String {
    "mesh.obj".to_string()
}

fn default_texture_file() -> String {
    "texture.png".to_string()
}

fn default_forward_pos_z() -> String {
    "+Z".to_string()
}

impl GpuTexturedMesh {
    pub fn from_asset(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture_bind_group_layout: &wgpu::BindGroupLayout,
        label: &str,
        asset: &TexturedMeshData,
        max_instances: usize,
    ) -> Self {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_vb")),
            contents: bytemuck::cast_slice(&asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_ib")),
            contents: bytemuck::cast_slice(&asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(&format!("{label}_instances")),
            size: (std::mem::size_of::<SphereInstance>() * max_instances.max(1)) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let tex_size = wgpu::Extent3d {
            width: asset.tex_width.max(1),
            height: asset.tex_height.max(1),
            depth_or_array_layers: 1,
        };
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&format!("{label}_tex")),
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
            &asset.tex_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(asset.tex_width * 4),
                rows_per_image: Some(asset.tex_height),
            },
            tex_size,
        );
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());

        let filter = if asset.linear_filter {
            wgpu::FilterMode::Linear
        } else {
            wgpu::FilterMode::Nearest
        };
        let address = if asset.repeat_wrap {
            wgpu::AddressMode::Repeat
        } else {
            wgpu::AddressMode::ClampToEdge
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some(&format!("{label}_sampler")),
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: filter,
            min_filter: filter,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("{label}_tex_bg")),
            layout: texture_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        Self {
            vertex_buffer,
            index_buffer,
            index_count: asset.indices.len() as u32,
            texture_bind_group,
            instance_buffer,
        }
    }
}

/// Carica l'oggetto `sonda_aliena` cercando prima in `RUST-TEXTURE/objects/sonda_aliena`,
/// poi in `assets/objects/sonda_aliena` e infine usando la copia embedded nel binario.
pub fn load_sonda_aliena_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/sonda_aliena/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/sonda_aliena/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/sonda_aliena/object.json");

    load_object_with_fallback("sonda_aliena", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica l'oggetto `asteroide1` cercando prima in `RUST-TEXTURE/objects/asteroide1`,
/// poi in `assets/objects/asteroide1` e infine usando la copia embedded nel binario.
pub fn load_asteroide1_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/asteroide1/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/asteroide1/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/asteroide1/object.json");

    load_object_with_fallback("asteroide1", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica l'oggetto `asteroide2` cercando prima in `RUST-TEXTURE/objects/asteroide2`,
/// poi in `assets/objects/asteroide2` e infine usando la copia embedded nel binario.
pub fn load_asteroide2_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/asteroide2/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/asteroide2/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/asteroide2/object.json");

    load_object_with_fallback("asteroide2", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica il personaggio `pachul` cercando prima in `RUST-TEXTURE/objects/pachul`,
/// poi in `assets/objects/pachul` e infine usando la copia embedded nel binario.
pub fn load_pachul_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/pachul/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/pachul/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/pachul/object.json");

    load_object_with_fallback("pachul", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica il personaggio `daryl` cercando prima in `RUST-TEXTURE/objects/daryl`,
/// poi in `assets/objects/daryl` e infine usando la copia embedded nel binario.
pub fn load_daryl_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/daryl/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/daryl/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/daryl/object.json");

    load_object_with_fallback("daryl", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Scorpora le due gambe di Daryl (coscia, stinco, ginocchiera, fibbia e stivale) dal resto del
/// corpo tramite componenti connesse dei triangoli e ricentra ciascuna gamba sul proprio giunto anca
/// (`DARYL_LEFT_LEG_PIVOT` / `DARYL_RIGHT_LEG_PIVOT`) per oscillare avanti/indietro durante la marcia.
pub fn load_daryl_split_assets() -> (TexturedMeshData, TexturedMeshData, TexturedMeshData) {
    let full = load_daryl_asset();
    let left_pivot = crate::characters::DARYL_LEFT_LEG_PIVOT;
    let right_pivot = crate::characters::DARYL_RIGHT_LEG_PIVOT;
    let tri_count = full.indices.len() / 3;

    let mut pos_to_tris: std::collections::HashMap<(i32, i32, i32), Vec<usize>> =
        std::collections::HashMap::new();
    for ti in 0..tri_count {
        for k in 0..3 {
            let p = full.vertices[full.indices[ti * 3 + k] as usize].local_pos;
            let key = (
                (p[0] * 1000.0).round() as i32,
                (p[1] * 1000.0).round() as i32,
                (p[2] * 1000.0).round() as i32,
            );
            pos_to_tris.entry(key).or_default().push(ti);
        }
    }

    // 0 = corpo, 1 = gamba sinistra (-X post-rotazione), 2 = gamba destra (+X post-rotazione)
    let mut visited = vec![false; tri_count];
    let mut tri_part = vec![0u8; tri_count];
    let mut queue = std::collections::VecDeque::new();

    for start in 0..tri_count {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut comp = Vec::new();
        let mut all_left = true;
        let mut all_right = true;

        while let Some(ti) = queue.pop_front() {
            comp.push(ti);
            for k in 0..3 {
                let p = full.vertices[full.indices[ti * 3 + k] as usize].local_pos;
                let in_y_z = p[1] < 0.49 && p[2] > -0.19 && p[2] < 0.13;
                if !(in_y_z && p[0] < -0.025 && p[0] > -0.23) {
                    all_left = false;
                }
                if !(in_y_z && p[0] > 0.025 && p[0] < 0.23) {
                    all_right = false;
                }
                let key = (
                    (p[0] * 1000.0).round() as i32,
                    (p[1] * 1000.0).round() as i32,
                    (p[2] * 1000.0).round() as i32,
                );
                if let Some(neighbors) = pos_to_tris.get(&key) {
                    for &nt in neighbors {
                        if !visited[nt] {
                            visited[nt] = true;
                            queue.push_back(nt);
                        }
                    }
                }
            }
        }

        let part = if all_left {
            1
        } else if all_right {
            2
        } else {
            0
        };
        if part != 0 {
            for ti in comp {
                tri_part[ti] = part;
            }
        }
    }

    let mut verts: [Vec<TexturedMeshVertex>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut indices: [Vec<u32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut maps: [std::collections::HashMap<u32, u32>; 3] = [
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
        std::collections::HashMap::new(),
    ];
    let pivots = [glam::Vec3::ZERO, left_pivot, right_pivot];

    for ti in 0..tri_count {
        let p_idx = tri_part[ti] as usize;
        let piv = pivots[p_idx];
        for k in 0..3 {
            let old_idx = full.indices[ti * 3 + k];
            let new_idx = *maps[p_idx].entry(old_idx).or_insert_with(|| {
                let mut v = full.vertices[old_idx as usize];
                v.local_pos[0] -= piv.x;
                v.local_pos[1] -= piv.y;
                v.local_pos[2] -= piv.z;
                let id = verts[p_idx].len() as u32;
                verts[p_idx].push(v);
                id
            });
            indices[p_idx].push(new_idx);
        }
    }

    let [body_v, left_v, right_v] = verts;
    let [body_i, left_i, right_i] = indices;
    let body = TexturedMeshData {
        vertices: body_v,
        indices: body_i,
        tex_rgba: full.tex_rgba.clone(),
        tex_width: full.tex_width,
        tex_height: full.tex_height,
        linear_filter: full.linear_filter,
        repeat_wrap: full.repeat_wrap,
    };
    let left_leg = TexturedMeshData {
        vertices: left_v,
        indices: left_i,
        tex_rgba: full.tex_rgba.clone(),
        tex_width: full.tex_width,
        tex_height: full.tex_height,
        linear_filter: full.linear_filter,
        repeat_wrap: full.repeat_wrap,
    };
    let right_leg = TexturedMeshData {
        vertices: right_v,
        indices: right_i,
        tex_rgba: full.tex_rgba,
        tex_width: full.tex_width,
        tex_height: full.tex_height,
        linear_filter: full.linear_filter,
        repeat_wrap: full.repeat_wrap,
    };
    (body, left_leg, right_leg)
}

/// Carica il personaggio `galatto` cercando prima in `RUST-TEXTURE/objects/galatto`,
/// poi in `assets/objects/galatto` e infine usando la copia embedded nel binario.
pub fn load_galatto_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/galatto/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/galatto/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/galatto/object.json");

    load_object_with_fallback("galatto", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Scorpora il braccio sinistro anatomico di Galatto (`x < -0.415 && y > 0.40` nello spazio locale
/// post-rotazione 180° Y) dal resto del corpo usando le componenti connesse dei triangoli, così
/// nessun perno/cavo di collegamento viene tagliato a metà. I vertici del braccio vengono
/// ricentrati sul giunto spalla `GALATTO_LEFT_ARM_PIVOT` per ruotare in elevazione come i cannoni.
pub fn load_galatto_split_assets() -> (TexturedMeshData, TexturedMeshData) {
    let full = load_galatto_asset();
    let pivot = crate::characters::GALATTO_LEFT_ARM_PIVOT;
    let tri_count = full.indices.len() / 3;

    // Raggruppa i triangoli in componenti connesse tramite posizioni quantizzate al millimetro
    let mut pos_to_tris: std::collections::HashMap<(i32, i32, i32), Vec<usize>> =
        std::collections::HashMap::new();
    for ti in 0..tri_count {
        for k in 0..3 {
            let p = full.vertices[full.indices[ti * 3 + k] as usize].local_pos;
            let key = (
                (p[0] * 1000.0).round() as i32,
                (p[1] * 1000.0).round() as i32,
                (p[2] * 1000.0).round() as i32,
            );
            pos_to_tris.entry(key).or_default().push(ti);
        }
    }

    let mut visited = vec![false; tri_count];
    let mut is_arm_tri = vec![false; tri_count];
    let mut queue = std::collections::VecDeque::new();

    for start in 0..tri_count {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        queue.push_back(start);
        let mut comp = Vec::new();
        let mut all_in_left_arm = true;

        while let Some(ti) = queue.pop_front() {
            comp.push(ti);
            for k in 0..3 {
                let p = full.vertices[full.indices[ti * 3 + k] as usize].local_pos;
                if !(p[0] < -0.415 && p[1] > 0.40) {
                    all_in_left_arm = false;
                }
                let key = (
                    (p[0] * 1000.0).round() as i32,
                    (p[1] * 1000.0).round() as i32,
                    (p[2] * 1000.0).round() as i32,
                );
                if let Some(neighbors) = pos_to_tris.get(&key) {
                    for &nt in neighbors {
                        if !visited[nt] {
                            visited[nt] = true;
                            queue.push_back(nt);
                        }
                    }
                }
            }
        }

        if all_in_left_arm {
            for ti in comp {
                is_arm_tri[ti] = true;
            }
        }
    }

    let mut body_verts = Vec::new();
    let mut body_indices = Vec::new();
    let mut body_map: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();

    let mut arm_verts = Vec::new();
    let mut arm_indices = Vec::new();
    let mut arm_map: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();

    for ti in 0..tri_count {
        let target_is_arm = is_arm_tri[ti];
        for k in 0..3 {
            let old_idx = full.indices[ti * 3 + k];
            if target_is_arm {
                let new_idx = *arm_map.entry(old_idx).or_insert_with(|| {
                    let mut v = full.vertices[old_idx as usize];
                    v.local_pos[0] -= pivot.x;
                    v.local_pos[1] -= pivot.y;
                    v.local_pos[2] -= pivot.z;
                    let id = arm_verts.len() as u32;
                    arm_verts.push(v);
                    id
                });
                arm_indices.push(new_idx);
            } else {
                let new_idx = *body_map.entry(old_idx).or_insert_with(|| {
                    let v = full.vertices[old_idx as usize];
                    let id = body_verts.len() as u32;
                    body_verts.push(v);
                    id
                });
                body_indices.push(new_idx);
            }
        }
    }

    let body = TexturedMeshData {
        vertices: body_verts,
        indices: body_indices,
        tex_rgba: full.tex_rgba.clone(),
        tex_width: full.tex_width,
        tex_height: full.tex_height,
        linear_filter: full.linear_filter,
        repeat_wrap: full.repeat_wrap,
    };
    let arm = TexturedMeshData {
        vertices: arm_verts,
        indices: arm_indices,
        tex_rgba: full.tex_rgba,
        tex_width: full.tex_width,
        tex_height: full.tex_height,
        linear_filter: full.linear_filter,
        repeat_wrap: full.repeat_wrap,
    };
    (body, arm)
}

/// Carica l'oggetto `caccia_alieno` cercando prima in `RUST-TEXTURE/objects/caccia_alieno`,
/// poi in `assets/objects/caccia_alieno` e infine usando la copia embedded nel binario.
pub fn load_caccia_alieno_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/caccia_alieno/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/caccia_alieno/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/caccia_alieno/object.json");

    load_object_with_fallback("caccia_alieno", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica l'oggetto `corazzato_alieno` cercando prima in `RUST-TEXTURE/objects/corazzato_alieno`,
/// poi in `assets/objects/corazzato_alieno` e infine usando la copia embedded nel binario.
pub fn load_corazzato_alieno_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/corazzato_alieno/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/corazzato_alieno/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/corazzato_alieno/object.json");

    load_object_with_fallback(
        "corazzato_alieno",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto `torretta` cercando prima in `RUST-TEXTURE/objects/torretta`,
/// poi in `assets/objects/torretta` e infine usando la copia embedded nel binario.
pub fn load_torretta_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/torretta/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/torretta/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/torretta/object.json");

    load_object_with_fallback("torretta", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica l'oggetto `cannone` cercando prima in `RUST-TEXTURE/objects/cannone`,
/// poi in `assets/objects/cannone` e infine usando la copia embedded nel binario.
pub fn load_cannone_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/cannone/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/cannone/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/cannone/object.json");

    load_object_with_fallback("cannone", EMBED_OBJ, EMBED_PNG, Some(EMBED_JSON), true)
}

/// Carica l'oggetto `cannone_rinculo` (canna arretrata + fiamma laser in volata)
/// cercando prima in `RUST-TEXTURE/objects/cannone_rinculo`, poi in `assets/objects/cannone_rinculo`
/// e infine usando la copia embedded nel binario.
pub fn load_cannone_rinculo_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/cannone_rinculo/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/cannone_rinculo/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/cannone_rinculo/object.json");

    load_object_with_fallback(
        "cannone_rinculo",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `sonda_aliena_MH` (cercando prima in `RUST-TEXTURE/objects/sonda_aliena_MH`,
/// poi in `assets/objects/sonda_aliena_MH`, infine dalla copia embedded nel binario).
pub fn load_sonda_aliena_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/sonda_aliena_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/sonda_aliena_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/sonda_aliena_MH/object.json");

    load_object_with_fallback(
        "sonda_aliena_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `caccia_alieno_MH`.
pub fn load_caccia_alieno_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/caccia_alieno_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/caccia_alieno_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/caccia_alieno_MH/object.json");

    load_object_with_fallback(
        "caccia_alieno_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `corazzato_alieno_MH`.
pub fn load_corazzato_alieno_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/corazzato_alieno_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/corazzato_alieno_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/corazzato_alieno_MH/object.json");

    load_object_with_fallback(
        "corazzato_alieno_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `torretta_MH`.
pub fn load_torretta_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/torretta_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/torretta_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/torretta_MH/object.json");

    load_object_with_fallback(
        "torretta_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `cannone_MH`.
pub fn load_cannone_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/cannone_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/cannone_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/cannone_MH/object.json");

    load_object_with_fallback(
        "cannone_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica l'oggetto Medio-Alto `cannone_rinculo_MH`.
pub fn load_cannone_rinculo_mh_asset() -> TexturedMeshData {
    const EMBED_OBJ: &str = include_str!("../assets/objects/cannone_rinculo_MH/mesh.obj");
    const EMBED_PNG: &[u8] = include_bytes!("../assets/objects/cannone_rinculo_MH/texture.png");
    const EMBED_JSON: &str = include_str!("../assets/objects/cannone_rinculo_MH/object.json");

    load_object_with_fallback(
        "cannone_rinculo_MH",
        EMBED_OBJ,
        EMBED_PNG,
        Some(EMBED_JSON),
        true,
    )
}

/// Carica un pacchetto oggetto esportato da `RUST-TEXTURE` (`mesh.obj` + `texture.png` + `object.json`),
/// ruotandolo di 180° attorno a Y quando `align_forward_neg_z` è attivo e il manifest indica `+Z`
/// (in modo che il muso/direzione di sparo punti verso `-Z`, convenzione di `RUST-JOYSTICK`).
pub fn load_object_with_fallback(
    folder_name: &str,
    embedded_obj: &str,
    embedded_png: &[u8],
    embedded_json: Option<&str>,
    align_forward_neg_z: bool,
) -> TexturedMeshData {
    let candidates = candidate_object_dirs(folder_name);
    for dir in candidates {
        if dir.join("mesh.obj").exists() {
            match load_object_from_dir(&dir, align_forward_neg_z) {
                Ok(data) => {
                    if crate::is_verbose() {
                        eprintln!(
                            "[mesh_asset] Caricato '{}' da {} ({} vertici, {} triangoli, {}x{} px)",
                            folder_name,
                            dir.display(),
                            data.vertices.len(),
                            data.indices.len() / 3,
                            data.tex_width,
                            data.tex_height,
                        );
                    }
                    return data;
                }
                Err(err) => {
                    eprintln!(
                        "[mesh_asset] Avviso: impossibile caricare '{}' da {}: {err}",
                        folder_name,
                        dir.display()
                    );
                }
            }
        }
    }

    let data = parse_object_from_memory(
        embedded_obj,
        embedded_png,
        embedded_json,
        align_forward_neg_z,
    )
    .expect("Fallback embedded dell'oggetto 3D non valido");

    if crate::is_verbose() {
        eprintln!(
            "[mesh_asset] Caricato '{}' dal fallback embedded ({} vertici, {} triangoli, {}x{} px)",
            folder_name,
            data.vertices.len(),
            data.indices.len() / 3,
            data.tex_width,
            data.tex_height,
        );
    }
    data
}

fn candidate_object_dirs(folder_name: &str) -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(RUST_TEXTURE_OBJECTS_DIR).join(folder_name)];
    // 1. Cartella diretta di RUST-TEXTURE (così eventuali modifiche in RUST-TEXTURE si vedono subito)
    // 2. Percorso relativo ../RUST-TEXTURE/objects/<name> dalla directory corrente
    dirs.push(PathBuf::from("../RUST-TEXTURE/objects").join(folder_name));
    // 3. Cartella locale assets/objects/<name>
    dirs.push(PathBuf::from("assets/objects").join(folder_name));
    dirs
}

fn load_object_from_dir(dir: &Path, align_forward_neg_z: bool) -> Result<TexturedMeshData, String> {
    let manifest_raw = std::fs::read_to_string(dir.join("object.json")).ok();
    let manifest = manifest_raw
        .as_deref()
        .and_then(|s| serde_json::from_str::<ObjectManifestLite>(s).ok());

    let mesh_file = manifest
        .as_ref()
        .map(|m| m.mesh_file.as_str())
        .unwrap_or("mesh.obj");
    let tex_file = manifest
        .as_ref()
        .map(|m| m.texture_file.as_str())
        .unwrap_or("texture.png");

    let obj_raw = std::fs::read_to_string(dir.join(mesh_file))
        .map_err(|e| format!("errore lettura '{}': {e}", dir.join(mesh_file).display()))?;
    let png_bytes = std::fs::read(dir.join(tex_file))
        .map_err(|e| format!("errore lettura '{}': {e}", dir.join(tex_file).display()))?;

    parse_object_from_memory(
        &obj_raw,
        &png_bytes,
        manifest_raw.as_deref(),
        align_forward_neg_z,
    )
}

fn parse_object_from_memory(
    obj_raw: &str,
    png_bytes: &[u8],
    manifest_json: Option<&str>,
    align_forward_neg_z: bool,
) -> Result<TexturedMeshData, String> {
    let manifest = manifest_json.and_then(|s| serde_json::from_str::<ObjectManifestLite>(s).ok());

    let forward_is_pos_z = manifest
        .as_ref()
        .and_then(|m| m.coordinate_system.as_ref())
        .map(|cs| cs.forward.trim().eq_ignore_ascii_case("+Z"))
        .unwrap_or(true);
    let rotate_y_180 = align_forward_neg_z && forward_is_pos_z;

    let linear_filter = manifest
        .as_ref()
        .and_then(|m| m.filter_mode.as_deref())
        .map(|f| !f.eq_ignore_ascii_case("Nearest"))
        .unwrap_or(true);
    let repeat_wrap = manifest
        .as_ref()
        .and_then(|m| m.wrap_mode.as_deref())
        .map(|w| !w.eq_ignore_ascii_case("Clamp"))
        .unwrap_or(true);

    let (vertices, indices) = parse_obj_str(obj_raw, rotate_y_180)?;

    let dyn_img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("errore decodifica PNG: {e}"))?;
    let rgba = dyn_img.to_rgba8();
    let (tex_width, tex_height) = rgba.dimensions();

    Ok(TexturedMeshData {
        vertices,
        indices,
        tex_width,
        tex_height,
        tex_rgba: rgba.into_raw(),
        linear_filter,
        repeat_wrap,
    })
}

fn resolve_obj_index(raw: &str, len: usize) -> Option<usize> {
    let idx: isize = raw.parse().ok()?;
    if idx > 0 {
        let u = (idx - 1) as usize;
        if u < len { Some(u) } else { None }
    } else if idx < 0 {
        let u = len as isize + idx;
        if u >= 0 && (u as usize) < len {
            Some(u as usize)
        } else {
            None
        }
    } else {
        None
    }
}

fn parse_obj_str(
    obj_raw: &str,
    rotate_y_180: bool,
) -> Result<(Vec<TexturedMeshVertex>, Vec<u32>), String> {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();

    let mut vertices: Vec<TexturedMeshVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for line in obj_raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(tag) = tokens.next() else {
            continue;
        };
        match tag {
            "v" => {
                let mut x = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let mut z = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                if rotate_y_180 {
                    x = -x;
                    z = -z;
                }
                positions.push([x, y, z]);
            }
            "vt" => {
                let u = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let v_obj = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                // Convenzione OBJ: V=0 in basso; wgpu/PNG: V=0 in alto
                uvs.push([u, 1.0 - v_obj]);
            }
            "vn" => {
                let mut x = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                let y = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
                let mut z = tokens.next().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                if rotate_y_180 {
                    x = -x;
                    z = -z;
                }
                normals.push([x, y, z]);
            }
            "f" => {
                let mut face_verts: Vec<u32> = Vec::new();
                let mut missing_normal = false;
                for vert_tok in tokens {
                    let mut segs = vert_tok.split('/');
                    let p_idx = segs
                        .next()
                        .and_then(|s| resolve_obj_index(s, positions.len()));
                    let uv_idx = segs
                        .next()
                        .filter(|s| !s.is_empty())
                        .and_then(|s| resolve_obj_index(s, uvs.len()));
                    let n_idx = segs
                        .next()
                        .filter(|s| !s.is_empty())
                        .and_then(|s| resolve_obj_index(s, normals.len()));

                    let Some(pi) = p_idx else {
                        continue;
                    };
                    let pos = positions[pi];
                    let uv = uv_idx.map(|i| uvs[i]).unwrap_or([0.0, 0.0]);
                    let normal = match n_idx {
                        Some(ni) => normals[ni],
                        None => {
                            missing_normal = true;
                            [0.0, 1.0, 0.0]
                        }
                    };
                    let idx = vertices.len() as u32;
                    vertices.push(TexturedMeshVertex {
                        local_pos: pos,
                        local_normal: normal,
                        uv,
                    });
                    face_verts.push(idx);
                }

                if face_verts.len() >= 3 {
                    if missing_normal {
                        let p0 = Vec3::from(vertices[face_verts[0] as usize].local_pos);
                        let p1 = Vec3::from(vertices[face_verts[1] as usize].local_pos);
                        let p2 = Vec3::from(vertices[face_verts[2] as usize].local_pos);
                        let fn_vec = (p1 - p0).cross(p2 - p0).normalize_or_zero();
                        let fn_arr = if fn_vec.length_squared() > 1e-6 {
                            fn_vec.to_array()
                        } else {
                            [0.0, 1.0, 0.0]
                        };
                        for &vi in &face_verts {
                            vertices[vi as usize].local_normal = fn_arr;
                        }
                    }
                    for i in 1..(face_verts.len() - 1) {
                        indices.extend_from_slice(&[
                            face_verts[0],
                            face_verts[i],
                            face_verts[i + 1],
                        ]);
                    }
                }
            }
            _ => {}
        }
    }

    if indices.is_empty() {
        return Err("nessun triangolo valido trovato nel file OBJ".to_string());
    }

    Ok((vertices, indices))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sonda_aliena_loads_and_faces_neg_z() {
        let asset = load_sonda_aliena_asset();
        assert_eq!(asset.indices.len() / 3, 282);
        assert_eq!(asset.tex_width, 512);
        assert_eq!(asset.tex_height, 512);
        assert_eq!(asset.tex_rgba.len(), 512 * 512 * 4);

        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for v in &asset.vertices {
            min_z = min_z.min(v.local_pos[2]);
            max_z = max_z.max(v.local_pos[2]);
            let n = Vec3::from(v.local_normal);
            assert!(n.length() > 0.5, "normale nulla trovata");
        }
        // Il muso originale (+0.96) deve ora trovarsi a -0.96 (rivolto verso -Z)
        assert!((min_z + 0.96).abs() < 0.01, "min_z atteso ~-0.96, ottenuto {min_z}");
        assert!((max_z - 0.78).abs() < 0.01, "max_z atteso ~+0.78, ottenuto {max_z}");
    }

    #[test]
    fn caccia_alieno_loads_and_faces_neg_z() {
        let asset = load_caccia_alieno_asset();
        assert_eq!(asset.indices.len() / 3, 528);
        assert_eq!(asset.tex_width, 512);
        assert_eq!(asset.tex_height, 512);
        assert_eq!(asset.tex_rgba.len(), 512 * 512 * 4);

        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for v in &asset.vertices {
            min_z = min_z.min(v.local_pos[2]);
            max_z = max_z.max(v.local_pos[2]);
            let n = Vec3::from(v.local_normal);
            assert!(n.length() > 0.5, "normale nulla trovata");
        }
        // Il muso originale (+1.04) deve ora trovarsi a -1.04 (rivolto verso -Z)
        assert!((min_z + 1.04).abs() < 0.01, "min_z atteso ~-1.04, ottenuto {min_z}");
        assert!((max_z - 1.08).abs() < 0.01, "max_z atteso ~+1.08, ottenuto {max_z}");
    }

    #[test]
    fn corazzato_alieno_loads_and_faces_neg_z() {
        let asset = load_corazzato_alieno_asset();
        assert_eq!(asset.indices.len() / 3, 864);
        assert_eq!(asset.tex_width, 512);
        assert_eq!(asset.tex_height, 512);
        assert_eq!(asset.tex_rgba.len(), 512 * 512 * 4);

        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for v in &asset.vertices {
            min_z = min_z.min(v.local_pos[2]);
            max_z = max_z.max(v.local_pos[2]);
            let n = Vec3::from(v.local_normal);
            assert!(n.length() > 0.5, "normale nulla trovata");
        }
        // La prua originale (+2.08) deve ora trovarsi a -2.08 (rivolta verso -Z)
        assert!((min_z + 2.08).abs() < 0.01, "min_z atteso ~-2.08, ottenuto {min_z}");
        assert!((max_z - 2.20).abs() < 0.01, "max_z atteso ~+2.20, ottenuto {max_z}");
    }

    #[test]
    fn torretta_and_cannone_load_with_expected_bounds() {
        let turret = load_torretta_asset();
        assert_eq!(turret.indices.len() / 3, 440);
        assert_eq!(turret.tex_width, 512);
        assert_eq!(turret.tex_height, 512);
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for v in &turret.vertices {
            min_y = min_y.min(v.local_pos[1]);
            max_y = max_y.max(v.local_pos[1]);
        }
        assert!(min_y.abs() < 0.01, "base torretta attesa a y=0, ottenuto {min_y}");
        assert!((max_y - 4.37).abs() < 0.02, "altezza torretta attesa ~4.37, ottenuto {max_y}");

        let cannon = load_cannone_asset();
        assert_eq!(cannon.indices.len() / 3, 524);
        assert_eq!(cannon.tex_width, 512);
        assert_eq!(cannon.tex_height, 512);
        let mut min_z = f32::INFINITY;
        let mut max_z = f32::NEG_INFINITY;
        for v in &cannon.vertices {
            min_z = min_z.min(v.local_pos[2]);
            max_z = max_z.max(v.local_pos[2]);
        }
        // La volata originale (+2.06) deve ora trovarsi a -2.06 (rivolta verso -Z)
        assert!((min_z + 2.06).abs() < 0.01, "volata cannone attesa ~-2.06, ottenuto {min_z}");
        assert!((max_z - 0.74).abs() < 0.01, "culatta cannone attesa ~+0.74, ottenuto {max_z}");

        let recoil = load_cannone_rinculo_asset();
        assert_eq!(recoil.indices.len() / 3, 684);
        assert_eq!(recoil.tex_width, 512);
        assert_eq!(recoil.tex_height, 512);
        let mut r_min_z = f32::INFINITY;
        let mut r_max_z = f32::NEG_INFINITY;
        for v in &recoil.vertices {
            r_min_z = r_min_z.min(v.local_pos[2]);
            r_max_z = r_max_z.max(v.local_pos[2]);
        }
        // La fiamma laser originale (+2.90) deve ora trovarsi a -2.90 (rivolta verso -Z)
        assert!((r_min_z + 2.90).abs() < 0.01, "fiamma rinculo attesa ~-2.90, ottenuto {r_min_z}");
        assert!((r_max_z - 0.74).abs() < 0.01, "culatta rinculo attesa ~+0.74, ottenuto {r_max_z}");
    }

    #[test]
    fn shader_and_textured_mesh_pipeline_validate() {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let Some(adapter) = pollster::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            },
        )) else {
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor::default(),
            None,
        ))
        .expect("device wgpu non disponibile");

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("test_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
            label: None,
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&cam_bgl, &tex_bgl],
            push_constant_ranges: &[],
        });
        let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test_textured_mesh_pipeline"),
            layout: Some(&layout),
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
                        array_stride: std::mem::size_of::<SphereInstance>() as wgpu::BufferAddress,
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
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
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
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 4,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });
        let asset = load_sonda_aliena_asset();
        let gpu_mesh =
            GpuTexturedMesh::from_asset(&device, &queue, &tex_bgl, "sonda_test", &asset, 32);
        assert_eq!(gpu_mesh.index_count, 282 * 3);

        // Valida anche le pipeline della sfera universo e delle stelle billboard
        let cam_only_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&cam_bgl],
            push_constant_ranges: &[],
        });
        let _star_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test_universe_star_pipeline"),
            layout: Some(&cam_only_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_star"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<crate::geometry::StarVertex>()
                            as wgpu::BufferAddress,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<crate::geometry::StarInstance>()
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
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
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
                count: 4,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        });
    }

    #[test]
    fn universe_stars_generate_and_roundtrip_json() {
        let mut rng = crate::state::SimpleRng::from_time();
        let stars = crate::state::generate_universe_stars(&mut rng, crate::state::UNIVERSE_STAR_COUNT);
        assert_eq!(stars.len(), crate::state::UNIVERSE_STAR_COUNT);
        let mut north_count = 0usize;
        let mut south_count = 0usize;
        let mut dot_count = 0usize;
        let mut sparkle_count = 0usize;
        for s in &stars {
            let d = Vec3::from(s.dir);
            assert!((d.length() - 1.0).abs() < 1e-3, "direzione stella non unitaria");
            if s.dir[2] < 0.0 {
                north_count += 1;
            } else {
                south_count += 1;
            }
            if s.is_star_shape {
                sparkle_count += 1;
            } else {
                dot_count += 1;
            }
            assert!(s.twinkle_speed > 0.5);
        }
        assert!(north_count > 50 && south_count > 50, "distribuzione stelle sbilanciata");
        assert!(dot_count > 80 && sparkle_count > 60, "mix pallini/stelline sbilanciato");

        let mut saved = crate::state::SavedState::first_launch_default();
        saved.universe_stars = stars.clone();
        let json = serde_json::to_string(&saved).expect("serializzazione SavedState fallita");
        let parsed: crate::state::SavedState =
            serde_json::from_str(&json).expect("deserializzazione SavedState fallita");
        assert!(parsed.show_universe);
        assert_eq!(parsed.universe_stars.len(), stars.len());
        assert!((parsed.universe_stars[0].dir[0] - stars[0].dir[0]).abs() < 1e-6);
    }

    #[test]
    fn meridian_auto_elevation_detects_target_across_vertical_arc() {
        use crate::state::{find_enemy_on_meridian, Enemy, EnemyKind, PlayerState};

        let make_enemy = |id: u64, pos: Vec3| Enemy {
            id,
            kind: EnemyKind::Scout,
            pos,
            vel: Vec3::ZERO,
            heading: Vec3::NEG_Z,
            radius: 0.4,
            speed: 1.0,
            value: 150,
            hp: EnemyKind::Scout.max_hp(),
            hit_flash: 0.0,
            spin_yaw: 0.0,
            weave_time: 0.0,
            weave_phase_h: 0.0,
            weave_phase_v: 0.0,
            weave_freq_h: 0.0,
            weave_freq_v: 0.0,
            weave_amp_h: 0.0,
            weave_amp_v: 0.0,
            radar_blip_alpha: 0.0,
            radar_blip_pos: pos,
            thruster_on: false,
            thruster_timer: 1.0,
            thruster_intensity: 0.0,
            thruster_phase: 0.0,
            flight_phase: crate::state::EnemyFlightPhase::InsideDome,
            approach_style: crate::state::ApproachStyle::Direct,
            approach_progress: 1.0,
            approach_duration: 8.0,
            approach_start: pos,
            approach_entry: pos,
            approach_ctrl1: pos,
            approach_ctrl2: pos,
            approach_spiral_turns: 0.0,
            approach_spiral_radius: 0.0,
            retreat_plan: crate::state::RetreatPlan::None,
            retreat_dir: Vec3::new(0.0, 0.5, -0.866),
            retreat_time: 0.0,
            recon_turns_total: 0.0,
            recon_angle_accum: 0.0,
            recon_start_radius: 95.0,
            recon_dir_sign: 1.0,
            dome_random_spline: None,
        };

        let base = Vec3::new(0.0, 2.0, 0.0);
        // Bersaglio ad alta quota esattamente a Nord (-Z, yaw = 0) e uno lateralmente a Est (+X)
        let enemies = vec![
            make_enemy(1, Vec3::new(25.0, 10.0, 0.0)), // Est: fuori dal meridiano Nord
            make_enemy(2, Vec3::new(0.5, 22.0, -15.0)), // Nord, alzo ~53°: dentro il meridiano Nord
        ];
        // A yaw = 0 (Nord), anche se il cannone guarda orizzontale, trova subito il bersaglio #2 in alto
        let hit_north = find_enemy_on_meridian(
            base,
            0.0,
            crate::state::MIN_NOSE_PITCH_RAD,
            PlayerState::max_pitch_for(1),
            &enemies,
            1.0,
            None,
        );
        assert_eq!(hit_north, Some(1));
        // A yaw = PI (Sud), nessun bersaglio sul meridiano Sud
        let hit_south = find_enemy_on_meridian(
            base,
            std::f32::consts::PI,
            crate::state::MIN_NOSE_PITCH_RAD,
            PlayerState::max_pitch_for(1),
            &enemies,
            1.0,
            None,
        );
        assert_eq!(hit_south, None);

        // Verifica colpi richiesti per abbattere ciascuna categoria
        assert_eq!(EnemyKind::Scout.max_hp(), 1);
        assert_eq!(EnemyKind::Striker.max_hp(), 2);
        assert_eq!(EnemyKind::Heavy.max_hp(), 4);

        // Verifica progressione bruciacchiatura in funzione dei colpi incassati
        let mut scout = make_enemy(10, Vec3::ZERO);
        assert_eq!(scout.scorch_factor(), 0.0);

        scout.kind = EnemyKind::Striker;
        scout.hp = 2;
        assert_eq!(scout.scorch_factor(), 0.0);
        scout.hp = 1;
        let striker_hit1 = scout.scorch_factor();
        assert!(striker_hit1 > 0.5 && striker_hit1 < 0.8);

        scout.kind = EnemyKind::Heavy;
        scout.hp = 4;
        assert_eq!(scout.scorch_factor(), 0.0);
        scout.hp = 3;
        let heavy_hit1 = scout.scorch_factor();
        scout.hp = 2;
        let heavy_hit2 = scout.scorch_factor();
        scout.hp = 1;
        let heavy_hit3 = scout.scorch_factor();
        assert!(heavy_hit1 > 0.2 && heavy_hit1 < heavy_hit2);
        assert!(heavy_hit2 < heavy_hit3 && heavy_hit3 <= 0.95);
    }

    #[test]
    fn enemy_spawn_distribution_matches_6_3_1_ratio() {
        use crate::state::{spawn_enemy_on_dome, EnemyKind, SimpleRng};

        let mut rng = SimpleRng::from_time();
        let target = Vec3::new(0.0, 0.15, 0.0);
        let n = 60_000_usize;
        let (mut scouts, mut strikers, mut heavies) = (0_usize, 0_usize, 0_usize);
        for i in 0..n {
            match spawn_enemy_on_dome(&mut rng, target, i as u64 + 1).kind {
                EnemyKind::Scout => scouts += 1,
                EnemyKind::Striker => strikers += 1,
                EnemyKind::Heavy => heavies += 1,
            }
        }
        let s_pct = scouts as f64 / n as f64;
        let st_pct = strikers as f64 / n as f64;
        let h_pct = heavies as f64 / n as f64;
        // Atteso: Sonde ~64%, Caccia ~33%, Corazzate ~3% (molto più rare)
        assert!((s_pct - 0.64).abs() < 0.015, "Sonde {s_pct:.4} fuori tolleranza da 0.64");
        assert!((st_pct - 0.33).abs() < 0.015, "Caccia {st_pct:.4} fuori tolleranza da 0.33");
        assert!((h_pct - 0.03).abs() < 0.008, "Corazzate {h_pct:.4} fuori tolleranza da 0.03");
    }

    #[test]
    fn mh_assets_load_with_higher_detail_and_hd_textures() {
        let pairs = [
            (load_sonda_aliena_asset(), load_sonda_aliena_mh_asset(), "sonda_aliena"),
            (load_caccia_alieno_asset(), load_caccia_alieno_mh_asset(), "caccia_alieno"),
            (load_corazzato_alieno_asset(), load_corazzato_alieno_mh_asset(), "corazzato_alieno"),
            (load_torretta_asset(), load_torretta_mh_asset(), "torretta"),
            (load_cannone_asset(), load_cannone_mh_asset(), "cannone"),
            (load_cannone_rinculo_asset(), load_cannone_rinculo_mh_asset(), "cannone_rinculo"),
        ];
        for (low, mh, label) in pairs {
            assert!(
                mh.indices.len() > low.indices.len(),
                "{label}_MH dovrebbe avere piu triangoli della versione base ({} vs {})",
                mh.indices.len() / 3,
                low.indices.len() / 3
            );
            assert!(
                mh.tex_width >= 1024 && mh.tex_height >= 1024,
                "{label}_MH dovrebbe avere texture HD 1024x1024 (trovata {}x{})",
                mh.tex_width,
                mh.tex_height
            );
        }
    }

    #[test]
    fn enemy_heading_tracks_velocity_and_local_basis_is_orthonormal() {
        use crate::state::{spawn_enemy_on_dome, EnemyKind, SimpleRng};

        let mut rng = SimpleRng::from_time();
        let mut enemy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 99);
        enemy.kind = EnemyKind::Heavy;
        enemy.heading = Vec3::NEG_Z;
        let target_dir = Vec3::new(0.6, 0.25, -0.75).normalize();
        enemy.vel = target_dir * 2.0;

        for _ in 0..80 {
            enemy.update_heading(0.04);
        }
        assert!(
            enemy.heading.dot(target_dir) > 0.995,
            "heading {:?} non allineato alla traiettoria {:?}",
            enemy.heading,
            target_dir
        );
        let (right, up, forward) = enemy.local_basis();
        assert!((forward.dot(enemy.heading) - 1.0).abs() < 1e-4);
        assert!(right.dot(up).abs() < 1e-4);
        assert!(right.dot(forward).abs() < 1e-4);
        assert!(up.dot(forward).abs() < 1e-4);
        assert!((right.length() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn striker_thrusters_ignite_and_emit_geometry_only_for_strikers() {
        use crate::enemies::{append_striker_thrusters, EnemyOptions};
        use crate::state::{spawn_enemy_on_dome, EnemyKind, SimpleRng};

        let mut rng = SimpleRng::from_time();
        let mut striker = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 10);
        striker.kind = EnemyKind::Striker;
        striker.thruster_on = false;
        striker.thruster_timer = 0.05;
        striker.thruster_intensity = 0.0;

        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 11);
        heavy.kind = EnemyKind::Heavy;
        heavy.thruster_on = true;
        heavy.thruster_intensity = 1.0;

        let mut saw_on = false;
        for _ in 0..40 {
            striker.update_thruster(0.04, 1.0, &mut rng);
            heavy.update_thruster(0.04, 1.0, &mut rng);
            if striker.thruster_intensity > 0.5 {
                saw_on = true;
            }
        }
        assert!(saw_on, "Il Caccia dovrebbe accendere i reattori posteriori");
        assert!(heavy.thruster_intensity > 0.0, "La Corazzata deve attivare lo scarico dei propri ugelli");

        let opts = EnemyOptions::default();
        let mut verts = Vec::new();
        append_striker_thrusters(&[striker], &opts, &mut verts);
        assert!(!verts.is_empty(), "Le fiamme dei reattori del Caccia devono produrre geometria");
        let mut heavy_verts = Vec::new();
        crate::enemies::append_heavy_thrusters(&[heavy], &opts, &mut heavy_verts);
        assert!(!heavy_verts.is_empty(), "Gli scarichi dei sei ugelli devono produrre geometria");
    }

    #[test]
    fn universe_deepsky_generates_galaxies_and_nebulae_and_persists() {
        use crate::state::{
            generate_universe_deepsky, DeepSkyKind, SavedState, SimpleRng,
            UNIVERSE_GALAXY_COUNT, UNIVERSE_NEBULA_COUNT,
        };

        let mut rng = SimpleRng::from_time();
        let items = generate_universe_deepsky(&mut rng, UNIVERSE_GALAXY_COUNT, UNIVERSE_NEBULA_COUNT);
        assert_eq!(items.len(), UNIVERSE_GALAXY_COUNT + UNIVERSE_NEBULA_COUNT);
        let n_gal = items
            .iter()
            .filter(|o| matches!(o.kind, DeepSkyKind::SpiralGalaxy | DeepSkyKind::EllipticalGalaxy))
            .count();
        let n_neb = items.iter().filter(|o| o.kind == DeepSkyKind::Nebula).count();
        assert_eq!(n_gal, UNIVERSE_GALAXY_COUNT);
        assert_eq!(n_neb, UNIVERSE_NEBULA_COUNT);

        let mut saved = SavedState::first_launch_default();
        saved.universe_deepsky = items;
        saved.universe_seed = 42.5;
        let json = serde_json::to_string(&saved).expect("serializzazione SavedState fallita");
        let parsed: SavedState =
            serde_json::from_str(&json).expect("deserializzazione SavedState fallita");
        assert_eq!(parsed.universe_deepsky.len(), UNIVERSE_GALAXY_COUNT + UNIVERSE_NEBULA_COUNT);
        assert!((parsed.universe_seed - 42.5).abs() < 1e-5);
    }

    #[test]
    fn grid_and_deepsky_pipelines_validate_in_wgpu() {
        use crate::geometry::{DeepSkyInstance, LineVertex, StarVertex};

        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let Some(adapter) = pollster::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            },
        )) else {
            return;
        };
        let (device, _queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor::default(),
            None,
        ))
        .expect("device wgpu non disponibile");

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("test_shader_new_pipelines"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let cam_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&cam_bgl],
            push_constant_ranges: &[],
        });

        let _grid_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test_grid_pipeline"),
            layout: Some(&layout),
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
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let _deepsky_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("test_deepsky_pipeline"),
            layout: Some(&layout),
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
                        array_stride: std::mem::size_of::<DeepSkyInstance>() as wgpu::BufferAddress,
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
                    format: wgpu::TextureFormat::Bgra8UnormSrgb,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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
    }

    #[test]
    fn named_save_sanitizes_and_builds_expected_path() {
        use crate::state::{
            default_timestamped_match_name, is_timestamped_match_name, named_state_json_path,
            sanitize_save_name,
        };

        assert_eq!(sanitize_save_name("  Difesa Notturna #1!  "), "Difesa_Notturna_1");
        assert_eq!(sanitize_save_name("../evil/path"), "evilpath");
        assert_eq!(sanitize_save_name("   ---   "), "");
        assert!(named_state_json_path("   ").is_none());
        let p = named_state_json_path("partita-test 2").expect("path atteso");
        assert_eq!(
            p.file_name().and_then(|s| s.to_str()),
            Some("rust_joystick_state_partita-test_2.json")
        );

        let auto_name = default_timestamped_match_name();
        assert!(
            is_timestamped_match_name(&auto_name),
            "Nome automatico non conforme a partita-AAAA-MM-GG-HH-MM-SS: {auto_name}"
        );
        let auto_path = named_state_json_path(&auto_name).expect("path automatico atteso");
        assert_eq!(
            auto_path.file_name().and_then(|s| s.to_str()),
            Some(format!("{auto_name}.json").as_str())
        );
    }

    #[test]
    fn help_markdown_exports_all_sections_to_downloads_file() {
        use crate::state::{help_md_path, APP_VERSION};
        use crate::ui::{build_help_markdown, write_help_markdown, HELP_SECTIONS};

        let downloads_path = help_md_path();
        assert_eq!(
            downloads_path.file_name().and_then(|s| s.to_str()),
            Some("rust_joystick_help.md")
        );
        if std::env::var("HOME").is_ok() {
            assert_eq!(
                downloads_path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str()),
                Some("Downloads")
            );
        }

        let md = build_help_markdown();
        assert!(md.contains(APP_VERSION));
        for section in HELP_SECTIONS {
            assert!(
                md.contains(&format!("## {}", section.title)),
                "sezione mancante nel Markdown: {}",
                section.title
            );
        }

        let tmp = std::env::temp_dir().join("rust_joystick_help_test.md");
        write_help_markdown(&tmp).expect("scrittura help .md");
        let written = std::fs::read_to_string(&tmp).expect("lettura help .md");
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(written, md);
    }

    #[test]
    fn lower_cannon_fire_is_blocked_when_ray_hits_upper_cannon() {
        use crate::state::PlayerState;

        let mut player = PlayerState::default();
        player.use_turret_mesh = true;
        player.scale = 3.6;

        // Entrambi puntano a Nord (yaw = 0); il cannone superiore è orizzontale (0°),
        // quello inferiore è inclinato a 60°: il raggio laser passa dritto attraverso la canna superiore.
        player.facing_yaw = 0.0;
        player.nose_pitch = 60.0_f32.to_radians();
        player.cannon2_yaw = 0.0;
        player.cannon2_pitch = 0.0;
        assert!(
            player.lower_fire_upper_cannon_hit(true).is_some(),
            "lo sparo inferiore a 60° deve risultare bloccato dal cannone superiore orizzontale"
        );
        // Se il cannone superiore è disattivo (non montato), il tiro resta libero.
        assert!(player.lower_fire_upper_cannon_hit(false).is_none());

        // Con alzo inferiore più basso (35°), il raggio passa davanti alla volata superiore -> libero.
        player.nose_pitch = 35.0_f32.to_radians();
        assert!(
            player.lower_fire_upper_cannon_hit(true).is_none(),
            "a 35° il raggio inferiore passa oltre la volata superiore e deve poter sparare"
        );

        // Con cannone inferiore a 65° ma cannone superiore ruotato di 90° di lato -> libero.
        player.nose_pitch = 65.0_f32.to_radians();
        player.cannon2_yaw = std::f32::consts::FRAC_PI_2;
        player.cannon2_pitch = 0.0;
        assert!(
            player.lower_fire_upper_cannon_hit(true).is_none(),
            "con il cannone superiore ruotato di 90° la linea di tiro inferiore deve essere libera"
        );

        // Con cannone superiore inclinato a 25° nella stessa direzione:
        // a 50° il tiro inferiore passa davanti alla volata superiore (libero),
        // a 62° la traiettoria interseca la canna superiore (bloccato).
        player.cannon2_yaw = 0.0;
        player.cannon2_pitch = 25.0_f32.to_radians();
        player.nose_pitch = 50.0_f32.to_radians();
        assert!(
            player.lower_fire_upper_cannon_hit(true).is_none(),
            "a 50° con cannone superiore a 25° il tiro inferiore deve risultare libero"
        );
        player.nose_pitch = 62.0_f32.to_radians();
        assert!(
            player.lower_fire_upper_cannon_hit(true).is_some(),
            "a 62° con cannone superiore a 25° il tiro inferiore deve risultare bloccato"
        );

        // Verifica anche in modalità geometria primitiva (use_turret_mesh = false).
        player.use_turret_mesh = false;
        player.facing_yaw = 0.0;
        player.nose_pitch = 60.0_f32.to_radians();
        player.cannon2_yaw = 0.0;
        player.cannon2_pitch = 0.0;
        assert!(player.lower_fire_upper_cannon_hit(true).is_some());
        player.cannon2_yaw = std::f32::consts::FRAC_PI_2;
        assert!(player.lower_fire_upper_cannon_hit(true).is_none());
    }

    #[test]
    fn azimuth_detent_snaps_and_pauses_at_45_degree_multiples() {
        use crate::state::AzimuthDetent;

        let mut detent = AzimuthDetent::default();
        let mut yaw = 42.0_f32.to_radians();

        // Attraversamento di 45°: aggancia esattamente 45° e avvia la pausa configurata (150 ms)
        let applied = detent.step(yaw, 5.0_f32.to_radians(), 1.0, 150);
        yaw += applied;
        assert!(
            (yaw.to_degrees() - 45.0).abs() < 1e-3,
            "atteso aggancio a 45°, ottenuto {:.3}°",
            yaw.to_degrees()
        );

        // Durante la finestra di pausa (< 0.15 s) la rotazione resta ferma su 45°
        let paused_step = detent.step(yaw, 3.0_f32.to_radians(), 1.09, 150);
        assert_eq!(paused_step, 0.0);

        // Scaduta la pausa, la rotazione riprende normalmente oltre 45° senza riagganciare
        let resumed = detent.step(yaw, 3.0_f32.to_radians(), 1.18, 150);
        assert!((resumed.to_degrees() - 3.0).abs() < 1e-4);
        yaw += resumed;
        assert!((yaw.to_degrees() - 48.0).abs() < 1e-3);

        // Inversione di marcia verso 45°: riaggancia esattamente 45° e pausa di nuovo
        let back = detent.step(yaw, -4.0_f32.to_radians(), 1.30, 150);
        yaw += back;
        assert!((yaw.to_degrees() - 45.0).abs() < 1e-3);
        assert_eq!(detent.step(yaw, -4.0_f32.to_radians(), 1.38, 150), 0.0);

        // Con hold_ms == 0 la pausa è disattivata e passa l'intero delta
        let bypass = detent.step(42.0_f32.to_radians(), 5.0_f32.to_radians(), 1.40, 0);
        assert!((bypass.to_degrees() - 5.0).abs() < 1e-4);

        // Partenza da 0° esatti in qualsiasi direzione: non si blocca sullo 0° di partenza
        detent.reset();
        let from_zero_pos = detent.step(0.0, 2.0_f32.to_radians(), 2.0, 150);
        assert!((from_zero_pos.to_degrees() - 2.0).abs() < 1e-4);
        let from_zero_neg = detent.step(0.0, -2.0_f32.to_radians(), 2.5, 150);
        assert!((from_zero_neg.to_degrees() + 2.0).abs() < 1e-4);
    }

    #[test]
    fn fire_only_centered_requires_in_dome_enemy_on_cannon_ray() {
        use crate::state::{
            has_centered_enemy_in_dome, spawn_enemy_on_dome, EnemyFlightPhase, SimpleRng,
        };

        let mut rng = SimpleRng::from_time();
        let origin = Vec3::new(0.0, 2.0, 0.0);
        let dir = Vec3::new(0.0, 0.0, -1.0);

        let mut enemy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 901);
        enemy.flight_phase = EnemyFlightPhase::InsideDome;
        enemy.pos = Vec3::new(0.0, 2.0, -25.0);

        // Bersaglio centrato in cupola -> ok
        assert!(has_centered_enemy_in_dome(
            origin,
            dir,
            std::slice::from_ref(&enemy)
        ));

        // Bersaglio spostato fuori dal raggio (oltre enemy.radius) -> non centrato
        enemy.pos = Vec3::new(enemy.radius + 0.5, 2.0, -25.0);
        assert!(!has_centered_enemy_in_dome(
            origin,
            dir,
            std::slice::from_ref(&enemy)
        ));

        // Bersaglio allineato ma ancora fuori dalla cupola esterna (DeepApproach) -> non centrato
        enemy.flight_phase = EnemyFlightPhase::DeepApproach;
        enemy.pos = Vec3::new(0.0, 2.0, -120.0);
        assert!(!has_centered_enemy_in_dome(
            origin,
            dir,
            std::slice::from_ref(&enemy)
        ));

        // Bersaglio dietro al cannone -> non centrato
        enemy.flight_phase = EnemyFlightPhase::InsideDome;
        enemy.pos = Vec3::new(0.0, 2.0, 15.0);
        assert!(!has_centered_enemy_in_dome(
            origin,
            dir,
            std::slice::from_ref(&enemy)
        ));
    }

    #[test]
    fn heavy_trajectory_trail_tracks_only_heavies_and_respects_toggle() {
        use crate::enemies::{EnemyOptions, HeavyTrailsState};
        use crate::state::{spawn_enemy_on_dome, EnemyKind, SimpleRng};

        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 501);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(0.0, 12.0, -40.0);
        let mut scout = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 502);
        scout.kind = EnemyKind::Scout;
        scout.pos = Vec3::new(5.0, 12.0, -35.0);

        let mut enemies = vec![heavy, scout];
        let mut state = HeavyTrailsState::new();
        let mut opts = EnemyOptions::default();
        opts.show_heavy_trajectory = false;

        for _ in 0..20 {
            enemies[0].pos.z += 0.8;
            enemies[1].pos.z += 0.8;
            state.update(&enemies, &opts);
        }
        let mut verts = Vec::new();
        state.append_geometry(&opts, &mut verts);
        assert!(verts.is_empty(), "Con opzione OFF non deve disegnare la traiettoria");

        opts.show_heavy_trajectory = true;
        state.append_geometry(&opts, &mut verts);
        assert!(!verts.is_empty(), "Con Corazzati ON deve disegnare l'ultimo tratto del Corazzato");
        let heavy_verts = verts.len();

        opts.show_heavy_trajectory = false;
        opts.show_scout_trajectory = true;
        verts.clear();
        state.append_geometry(&opts, &mut verts);
        assert!(!verts.is_empty() && heavy_verts > 0, "Con Sonde ON deve disegnare l'ultimo tratto della Sonda");
    }

    #[test]
    fn spawn_origins_generate_single_visible_point_and_guide_enemy_spawns() {
        use crate::enemies::{append_spawn_origin_markers, EnemyOptions};
        use crate::state::{
            generate_visible_spawn_origin, spawn_enemy_deep_space_from_origin, CameraState,
            PlayerState, SimpleRng, MAX_ZOOM_DIST,
        };
        use glam::Mat4;

        let mut rng = SimpleRng::from_time();
        let cam = CameraState::default();
        let player = PlayerState::default();
        let aspect = 16.0 / 9.0;

        let wide_cam = CameraState {
            distance: MAX_ZOOM_DIST,
            first_person: false,
            ..cam
        };
        let (eye, target) = wide_cam.eye_and_target(&player);
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::from_translation(Vec3::new(
            wide_cam.screen_offset[0],
            wide_cam.screen_offset[1],
            0.0,
        )) * Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.05, 4500.0);
        let vp = proj * view;

        for _ in 0..30 {
            let origins = generate_visible_spawn_origin(&mut rng, &cam, &player, aspect);
            assert_eq!(origins.len(), 1);
            let v = Vec3::from_array(origins[0]);
            let ndc = vp.project_point3(v);
            assert!(
                ndc.x.abs() <= 0.86 && ndc.y.abs() <= 0.82 && ndc.z > 0.0 && ndc.z < 1.0,
                "L'origine {:?} dovrebbe essere visibile allo zoom massimo (ndc={ndc:?})",
                v
            );
        }

        let origins = generate_visible_spawn_origin(&mut rng, &cam, &player, aspect);
        let origin_v = Vec3::from_array(origins[0]);
        let enemy = spawn_enemy_deep_space_from_origin(&mut rng, Vec3::ZERO, 601, Some(origin_v));
        assert!(
            (enemy.pos - origin_v).length() < 30.0,
            "Il nemico dovrebbe nascere nei pressi dell'origine scelta"
        );

        let mut opts = EnemyOptions::default();
        opts.use_spawn_origins = true;
        opts.spawn_origins = origins;
        let mut fills = Vec::new();
        let mut lines = Vec::new();
        append_spawn_origin_markers(&opts, Vec3::new(0.0, 20.0, 60.0), 1.5, &mut fills, &mut lines);
        assert!(!fills.is_empty() && !lines.is_empty());
    }
}
