use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::state::{
    cannon_aim_basis, scan_pyramid_half_side, DOME_HEIGHT_Y, DOME_RADIUS_XZ, ENEMY_LOCK_TAN,
    PlayerState,
};

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
    /// x = tempo universo (s), y = baluginio stelle on/off (1.0 / 0.0), z/w = riservati
    pub sky_params: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct LineVertex {
    pub world_pos: [f32; 3],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct MeshVertex {
    pub local_pos: [f32; 3],
    pub local_normal: [f32; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct SphereInstance {
    pub pos_and_radius: [f32; 4],
    pub color: [f32; 4],
    pub yaw_and_pad: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct CylinderInstance {
    pub start_and_radius: [f32; 4],
    pub end_and_pad: [f32; 4],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct GroundVertex {
    pub world_pos: [f32; 3],
    pub uv: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct StarVertex {
    pub quad_uv: [f32; 2],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct StarInstance {
    pub pos_and_size: [f32; 4],
    pub color: [f32; 4],
    /// x = forma (0.0 pallino, 1.0 stellina 4 punte), y = fase baluginio, z = velocità baluginio, w = angolo punte
    pub style: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct DeepSkyInstance {
    /// xyz = posizione sulla sfera universo, w = semi-ampiezza angolare (rad)
    pub pos_and_size: [f32; 4],
    /// rgb = colore nucleo/emissione principale, a = opacità
    pub color_core: [f32; 4],
    /// rgb = colore bracci/alone esterno, a = tipo (0 spirale, 1 ellittica, 2 nebulosa)
    pub color_outer_and_kind: [f32; 4],
    /// x = roll nel piano tangente, y = aspect/inclinazione, z = seed/avvolgimento, w = riservato
    pub params: [f32; 4],
}

pub fn build_star_quad() -> ([StarVertex; 4], [u16; 6]) {
    let verts = [
        StarVertex { quad_uv: [-1.0, -1.0] },
        StarVertex { quad_uv: [1.0, -1.0] },
        StarVertex { quad_uv: [1.0, 1.0] },
        StarVertex { quad_uv: [-1.0, 1.0] },
    ];
    let indices = [0, 1, 2, 0, 2, 3];
    (verts, indices)
}

pub fn build_cube() -> (Vec<MeshVertex>, Vec<u16>) {
    // Scafo basso: larghezza/profondità ±1.0, altezza dimezzata ±0.5
    let hy = 0.5_f32;
    let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
        // +Z (fronte)
        ([0.0, 0.0, 1.0], [[-1.0, -hy, 1.0], [1.0, -hy, 1.0], [1.0, hy, 1.0], [-1.0, hy, 1.0]]),
        // -Z (retro)
        ([0.0, 0.0, -1.0], [[1.0, -hy, -1.0], [-1.0, -hy, -1.0], [-1.0, hy, -1.0], [1.0, hy, -1.0]]),
        // +X (destra)
        ([1.0, 0.0, 0.0], [[1.0, -hy, 1.0], [1.0, -hy, -1.0], [1.0, hy, -1.0], [1.0, hy, 1.0]]),
        // -X (sinistra)
        ([-1.0, 0.0, 0.0], [[-1.0, -hy, -1.0], [-1.0, -hy, 1.0], [-1.0, hy, 1.0], [-1.0, hy, -1.0]]),
        // +Y (alto)
        ([0.0, 1.0, 0.0], [[-1.0, hy, 1.0], [1.0, hy, 1.0], [1.0, hy, -1.0], [-1.0, hy, -1.0]]),
        // -Y (basso)
        ([0.0, -1.0, 0.0], [[-1.0, -hy, -1.0], [1.0, -hy, -1.0], [1.0, -hy, 1.0], [-1.0, -hy, 1.0]]),
    ];

    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (n, corners) in faces {
        let base = vertices.len() as u16;
        for pos in corners {
            vertices.push(MeshVertex {
                local_pos: pos,
                local_normal: n,
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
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
pub fn build_dome_mesh(
    radius_xz: f32,
    height_y: f32,
    rings: u32,
    slices: u32,
    wire_col: [f32; 4],
) -> (Vec<MeshVertex>, Vec<u16>, Vec<LineVertex>) {
    let mut vertices = Vec::with_capacity(((rings + 1) * (slices + 1)) as usize);
    let mut indices = Vec::with_capacity((rings * slices * 6) as usize);
    let mut grid_pos = Vec::with_capacity(((rings + 1) * (slices + 1)) as usize);

    for i in 0..=rings {
        // phi da 0 (zenit) a PI/2 (equatore sul piano Y=0)
        let v = i as f32 / rings as f32;
        let phi = v * std::f32::consts::FRAC_PI_2;
        let sin_phi = phi.sin();
        let cos_phi = phi.cos();

        for j in 0..=slices {
            let u = j as f32 / slices as f32;
            let theta = u * std::f32::consts::TAU;
            let x = radius_xz * sin_phi * theta.cos();
            let y = height_y * cos_phi;
            let z = radius_xz * sin_phi * theta.sin();
            let normal = Vec3::new(
                x / (radius_xz * radius_xz),
                y / (height_y * height_y),
                z / (radius_xz * radius_xz),
            )
            .normalize_or_zero();
            grid_pos.push([x, y, z]);
            vertices.push(MeshVertex {
                local_pos: [x, y, z],
                local_normal: normal.to_array(),
            });
        }
    }

    let stride = slices + 1;
    let mut wire_verts = Vec::with_capacity((rings * slices * 4) as usize);

    for i in 0..rings {
        for j in 0..slices {
            let a = (i * stride + j) as u16;
            let b = ((i + 1) * stride + j) as u16;
            let c = ((i + 1) * stride + j + 1) as u16;
            let d = (i * stride + j + 1) as u16;
            indices.extend_from_slice(&[a, d, b, b, d, c]);

            // Archi meridiani (verticali)
            wire_verts.push(LineVertex {
                world_pos: grid_pos[a as usize],
                color: wire_col,
            });
            wire_verts.push(LineVertex {
                world_pos: grid_pos[b as usize],
                color: wire_col,
            });

            // Anelli paralleli (orizzontali) sul bordo inferiore del pannello
            wire_verts.push(LineVertex {
                world_pos: grid_pos[b as usize],
                color: wire_col,
            });
            wire_verts.push(LineVertex {
                world_pos: grid_pos[c as usize],
                color: wire_col,
            });
        }
    }

    (vertices, indices, wire_verts)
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
pub fn build_dot_sphere(stacks: u32, slices: u32) -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(((stacks + 1) * (slices + 1)) as usize);
    let mut indices = Vec::with_capacity((stacks * slices * 6) as usize);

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
            indices.extend_from_slice(&[a, d, b, b, d, c]);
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
pub fn build_cylinder(slices: u32) -> (Vec<MeshVertex>, Vec<u16>, u32) {
    let slices = slices.clamp(3, 48);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();

    let mut push_tri = |p0: Vec3, p1: Vec3, p2: Vec3| {
        let n = (p1 - p0).cross(p2 - p0).normalize_or_zero().to_array();
        let base = vertices.len() as u16;
        vertices.push(MeshVertex {
            local_pos: p0.to_array(),
            local_normal: n,
        });
        vertices.push(MeshVertex {
            local_pos: p1.to_array(),
            local_normal: n,
        });
        vertices.push(MeshVertex {
            local_pos: p2.to_array(),
            local_normal: n,
        });
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    };

    let angle_offset = if slices == 4 {
        std::f32::consts::FRAC_PI_4
    } else {
        0.0
    };

    for i in 0..slices {
        let a0 = angle_offset + (i as f32 / slices as f32) * std::f32::consts::TAU;
        let a1 = angle_offset + ((i + 1) as f32 / slices as f32) * std::f32::consts::TAU;
        let b0 = Vec3::new(a0.cos(), 0.0, a0.sin());
        let b1 = Vec3::new(a1.cos(), 0.0, a1.sin());
        let t0 = Vec3::new(a0.cos(), 1.0, a0.sin());
        let t1 = Vec3::new(a1.cos(), 1.0, a1.sin());

        // Parete laterale (winding esterno)
        push_tri(b0, t0, b1);
        push_tri(t0, t1, b1);

        // Tappo inferiore
        push_tri(Vec3::ZERO, b0, b1);
    }

    // 3 triangoli per slice (2 parete + 1 tappo inferiore) = 9 indici per slice
    let open_index_count = slices * 9;

    // Tappo superiore (separato alla fine per poterlo disegnare solo sulla punta / laser)
    for i in 0..slices {
        let a0 = angle_offset + (i as f32 / slices as f32) * std::f32::consts::TAU;
        let a1 = angle_offset + ((i + 1) as f32 / slices as f32) * std::f32::consts::TAU;
        let t0 = Vec3::new(a0.cos(), 1.0, a0.sin());
        let t1 = Vec3::new(a1.cos(), 1.0, a1.sin());
        push_tri(Vec3::Y, t1, t0);
    }

    (vertices, indices, open_index_count)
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
pub fn build_ground_grid(half_cells: i32, step: f32) -> Vec<LineVertex> {
    let mut lines = Vec::new();
    let extent = half_cells as f32 * step;

    let minor_col = [0.16, 0.19, 0.24, 1.0];
    let major_col = [0.28, 0.33, 0.42, 1.0];
    let axis_north_col = [0.25, 0.55, 0.95, 1.0]; // Nord (-Z): blu
    let axis_east_col = [0.85, 0.25, 0.25, 1.0];  // Est  (+X): rosso
    let axis_south_col = [0.95, 0.95, 0.95, 1.0]; // Sud  (+Z): bianco
    let axis_west_col = [0.25, 0.85, 0.35, 1.0];  // Ovest (-X): verde

    for i in -half_cells..=half_cells {
        if i == 0 {
            // 4 semi-assi cardinali dall'origine
            lines.push(LineVertex {
                world_pos: [0.0, 0.0, 0.0],
                color: axis_north_col,
            });
            lines.push(LineVertex {
                world_pos: [0.0, 0.0, -extent],
                color: axis_north_col,
            });

            lines.push(LineVertex {
                world_pos: [0.0, 0.0, 0.0],
                color: axis_east_col,
            });
            lines.push(LineVertex {
                world_pos: [extent, 0.0, 0.0],
                color: axis_east_col,
            });

            lines.push(LineVertex {
                world_pos: [0.0, 0.0, 0.0],
                color: axis_south_col,
            });
            lines.push(LineVertex {
                world_pos: [0.0, 0.0, extent],
                color: axis_south_col,
            });

            lines.push(LineVertex {
                world_pos: [0.0, 0.0, 0.0],
                color: axis_west_col,
            });
            lines.push(LineVertex {
                world_pos: [-extent, 0.0, 0.0],
                color: axis_west_col,
            });
            continue;
        }

        let offset = i as f32 * step;
        let col = if i % 5 == 0 { major_col } else { minor_col };

        lines.push(LineVertex {
            world_pos: [-extent, 0.0, offset],
            color: col,
        });
        lines.push(LineVertex {
            world_pos: [extent, 0.0, offset],
            color: col,
        });

        lines.push(LineVertex {
            world_pos: [offset, 0.0, -extent],
            color: col,
        });
        lines.push(LineVertex {
            world_pos: [offset, 0.0, extent],
            color: col,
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
pub fn build_direction_arrow(
    player: &PlayerState,
    show_arrow: bool,
    show_compass: bool,
    active_slots: [bool; 2],
) -> Vec<LineVertex> {
    let mut verts = Vec::with_capacity(80);

    // Frecce direzionali allineate all'alzo dei due cannoni attivi (G1 giallo, G2 ciano)
    if show_arrow {
        let s = player.scale;
        let colors = [[1.0, 0.85, 0.15, 1.0], [0.20, 0.90, 1.0, 1.0]];
        for slot in 0..2 {
            if !active_slots[slot] {
                continue;
            }
            let fwd = player.cannon_dir(slot);
            let right = fwd.cross(Vec3::Y).normalize_or_zero();
            let arrow_col = colors[slot];
            let nose_base = player.cannon_base(slot);
            let base = player.cannon_tip(slot);
            let tip = nose_base + fwd * (1.05 * s);
            let head_len = 0.26 * s;
            let head_w = 0.16 * s;
            let left_wing = tip - fwd * head_len - right * head_w;
            let right_wing = tip - fwd * head_len + right * head_w;

            for (a, b) in [(base, tip), (tip, left_wing), (tip, right_wing)] {
                verts.push(LineVertex {
                    world_pos: a.to_array(),
                    color: arrow_col,
                });
                verts.push(LineVertex {
                    world_pos: b.to_array(),
                    color: arrow_col,
                });
            }
        }
    }

    // Bussolina stilizzata intorno al cubo sul piano Y=0.025 (N=-Z, E=+X, S=+Z, W=-X)
    if show_compass {
        append_mini_compass(&mut verts, player.pos, player.scale);
    }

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
pub fn append_mini_compass(verts: &mut Vec<LineVertex>, center: Vec3, scale: f32) {
    let y = 0.025;
    let half = 0.55 * scale;
    let ring_col = [0.45, 0.50, 0.60, 0.65];

    // Quadrato attorno al personaggio
    let nw = [center.x - half, y, center.z - half];
    let ne = [center.x + half, y, center.z - half];
    let se = [center.x + half, y, center.z + half];
    let sw = [center.x - half, y, center.z + half];
    for (a, b) in [(nw, ne), (ne, se), (se, sw), (sw, nw)] {
        verts.push(LineVertex {
            world_pos: a,
            color: ring_col,
        });
        verts.push(LineVertex {
            world_pos: b,
            color: ring_col,
        });
    }

    // Tacchette sui 4 lati in posizione proporzionale a (X, Z) sul piano (±50 m)
    let nx = (center.x / 50.0).clamp(-1.0, 1.0);
    let nz = (center.z / 50.0).clamp(-1.0, 1.0);
    let tx = center.x + nx * half;
    let tz = center.z + nz * half;
    let tick_len = 0.09;
    let tick_col = [0.25, 0.95, 0.60, 0.95];
    for (a, b) in [
        (
            [tx, y, center.z - half - tick_len],
            [tx, y, center.z - half + tick_len],
        ),
        (
            [tx, y, center.z + half - tick_len],
            [tx, y, center.z + half + tick_len],
        ),
        (
            [center.x + half - tick_len, y, tz],
            [center.x + half + tick_len, y, tz],
        ),
        (
            [center.x - half - tick_len, y, tz],
            [center.x - half + tick_len, y, tz],
        ),
    ] {
        verts.push(LineVertex {
            world_pos: a,
            color: tick_col,
        });
        verts.push(LineVertex {
            world_pos: b,
            color: tick_col,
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
pub fn build_body_outlines(
    player: &PlayerState,
    cannons: &[(Vec3, Vec3, Vec3)],
    nose_radius: f32,
) -> Vec<LineVertex> {
    let mut verts = Vec::with_capacity(128);
    let edge_col = [0.06, 0.08, 0.12, 0.95];

    // 1. Contorni dello scafo base (fisso, sostiene il tubo verticale centrale e i 2 cannoni)
    let pad = 0.002 * player.scale;
    let h = player.radius() + pad;
    let hy = player.half_height() + pad;
    let corners = [
        Vec3::new(-h, -hy, -h),
        Vec3::new(h, -hy, -h),
        Vec3::new(h, -hy, h),
        Vec3::new(-h, -hy, h),
        Vec3::new(-h, hy, -h),
        Vec3::new(h, hy, -h),
        Vec3::new(h, hy, h),
        Vec3::new(-h, hy, h),
    ];
    let cube_edges = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (i0, i1) in cube_edges {
        verts.push(LineVertex {
            world_pos: (player.pos + corners[i0]).to_array(),
            color: edge_col,
        });
        verts.push(LineVertex {
            world_pos: (player.pos + corners[i1]).to_array(),
            color: edge_col,
        });
    }

    // 2. Contorni di ciascun cannone (parallelepipedo + piramide tronca)
    for &(nose_start, nose_body_end, nose_tip) in cannons {
        let dir = (nose_tip - nose_start).normalize_or_zero();
        let up_ref = if dir.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
        let tangent = dir.cross(up_ref).normalize_or_zero();
        let bitangent = tangent.cross(dir);
        let ring_pts = |center: Vec3, r: f32| -> [Vec3; 4] {
            let mut pts = [Vec3::ZERO; 4];
            for (i, pt) in pts.iter_mut().enumerate() {
                let a = std::f32::consts::FRAC_PI_4 + (i as f32) * std::f32::consts::FRAC_PI_2;
                *pt = center + (tangent * a.cos() + bitangent * a.sin()) * r;
            }
            pts
        };

        let r0 = ring_pts(nose_start, nose_radius + pad);
        let r1 = ring_pts(nose_body_end, nose_radius + pad);
        let r2 = ring_pts(nose_tip, nose_radius * 0.45 + pad);

        for i in 0..4 {
            let j = (i + 1) % 4;
            for (p0, p1) in [
                (r0[i], r0[j]),
                (r1[i], r1[j]),
                (r2[i], r2[j]),
                (r0[i], r1[i]),
                (r1[i], r2[i]),
            ] {
                verts.push(LineVertex {
                    world_pos: p0.to_array(),
                    color: edge_col,
                });
                verts.push(LineVertex {
                    world_pos: p1.to_array(),
                    color: edge_col,
                });
            }
        }
    }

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
pub fn build_octahedron() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(24);

    let top = Vec3::new(0.0, 1.15, 0.0);
    let bot = Vec3::new(0.0, -1.15, 0.0);
    let px = Vec3::new(1.0, 0.0, 0.0);
    let nx = Vec3::new(-1.0, 0.0, 0.0);
    let pz = Vec3::new(0.0, 0.0, 1.0);
    let nz = Vec3::new(0.0, 0.0, -1.0);

    let faces = [
        (top, pz, px),
        (top, px, nz),
        (top, nz, nx),
        (top, nx, pz),
        (bot, px, pz),
        (bot, nz, px),
        (bot, nx, nz),
        (bot, pz, nx),
    ];

    for (p0, p1, p2) in faces {
        let mut n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
        let centroid = (p0 + p1 + p2) / 3.0;
        let (v0, v1, v2) = if n.dot(centroid) < 0.0 {
            n = -n;
            (p0, p2, p1)
        } else {
            (p0, p1, p2)
        };
        let base = vertices.len() as u16;
        for p in [v0, v1, v2] {
            vertices.push(MeshVertex {
                local_pos: p.to_array(),
                local_normal: n.to_array(),
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2]);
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
pub fn build_enemy_cube() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(36);
    let mut indices = Vec::with_capacity(36);

    let s = 0.85_f32;
    let c = [
        Vec3::new(-s, -s, -s),
        Vec3::new(s, -s, -s),
        Vec3::new(s, -s, s),
        Vec3::new(-s, -s, s),
        Vec3::new(-s, s, -s),
        Vec3::new(s, s, -s),
        Vec3::new(s, s, s),
        Vec3::new(-s, s, s),
    ];
    let quads = [
        (4, 5, 6, 7), // +Y
        (0, 3, 2, 1), // -Y
        (1, 2, 6, 5), // +X
        (0, 4, 7, 3), // -X
        (3, 7, 6, 2), // +Z
        (0, 1, 5, 4), // -Z
    ];

    for (a, b, d, e) in quads {
        for (p0, p1, p2) in [(c[a], c[b], c[d]), (c[a], c[d], c[e])] {
            let mut n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
            let centroid = (p0 + p1 + p2) / 3.0;
            let (v0, v1, v2) = if n.dot(centroid) < 0.0 {
                n = -n;
                (p0, p2, p1)
            } else {
                (p0, p1, p2)
            };
            let base = vertices.len() as u16;
            for p in [v0, v1, v2] {
                vertices.push(MeshVertex {
                    local_pos: p.to_array(),
                    local_normal: n.to_array(),
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    (vertices, indices)
}

//--------------------------------------
//
//blk
//--------------------------------------
/// Tronco di piramide a base quadrata centrato nell'origine, con la punta stretta rivolta
/// verso `-Z` (in modo che con `yaw`/`pitch` punti sempre direttamente verso la torretta).
pub fn build_enemy_frustum() -> (Vec<MeshVertex>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(36);
    let mut indices = Vec::with_capacity(36);

    let z_rear = 0.95_f32;  // base posteriore larga
    let z_tip = -1.05_f32;  // punta anteriore stretta (rivolta verso la torretta)
    let b = 0.82_f32;       // semi-lato base posteriore
    let t = 0.24_f32;       // semi-lato punta anteriore

    let c = [
        // Base posteriore (+Z): 0..4
        Vec3::new(-b, -b, z_rear),
        Vec3::new(b, -b, z_rear),
        Vec3::new(b, b, z_rear),
        Vec3::new(-b, b, z_rear),
        // Punta anteriore (-Z): 4..8
        Vec3::new(-t, -t, z_tip),
        Vec3::new(t, -t, z_tip),
        Vec3::new(t, t, z_tip),
        Vec3::new(-t, t, z_tip),
    ];

    let quads = [
        (0, 1, 2, 3), // base posteriore (+Z)
        (4, 7, 6, 5), // punta anteriore (-Z)
        (3, 2, 6, 7), // faccia superiore (+Y)
        (0, 4, 5, 1), // faccia inferiore (-Y)
        (1, 5, 6, 2), // faccia destra (+X)
        (0, 3, 7, 4), // faccia sinistra (-X)
    ];

    for (a, b_i, d, e) in quads {
        for (p0, p1, p2) in [(c[a], c[b_i], c[d]), (c[a], c[d], c[e])] {
            let mut n = (p1 - p0).cross(p2 - p0).normalize_or_zero();
            let centroid = (p0 + p1 + p2) / 3.0;
            let (v0, v1, v2) = if n.dot(centroid) < 0.0 {
                n = -n;
                (p0, p2, p1)
            } else {
                (p0, p1, p2)
            };
            let base = vertices.len() as u16;
            for p in [v0, v1, v2] {
                vertices.push(MeshVertex {
                    local_pos: p.to_array(),
                    local_normal: n.to_array(),
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    (vertices, indices)
}

//--------------------------------------
//
//blk
//--------------------------------------
pub fn project_ray_onto_dome(origin: Vec3, ray_dir: Vec3) -> Vec3 {
    let ox = origin.x / DOME_RADIUS_XZ;
    let oy = origin.y / DOME_HEIGHT_Y;
    let oz = origin.z / DOME_RADIUS_XZ;
    let dx = ray_dir.x / DOME_RADIUS_XZ;
    let dy = ray_dir.y / DOME_HEIGHT_Y;
    let dz = ray_dir.z / DOME_RADIUS_XZ;

    let a = (dx * dx + dy * dy + dz * dz).max(1e-8);
    let b = 2.0 * (ox * dx + oy * dy + oz * dz);
    let c = ox * ox + oy * oy + oz * oz - 1.0;
    let disc = (b * b - 4.0 * a * c).max(0.0);
    let t = ((-b + disc.sqrt()) / (2.0 * a)).max(0.1);

    let mut hit = origin + ray_dir * t;
    if hit.y < 0.0 {
        let xz = Vec3::new(hit.x, 0.0, hit.z);
        let xz_len = xz.length();
        hit = if xz_len > 1e-4 {
            xz * (DOME_RADIUS_XZ / xz_len)
        } else {
            Vec3::new(DOME_RADIUS_XZ, 0.0, 0.0)
        };
        hit.y = 0.04;
    }

    let normal = Vec3::new(
        hit.x / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
        hit.y / (DOME_HEIGHT_Y * DOME_HEIGHT_Y),
        hit.z / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
    )
    .normalize_or_zero();
    let p = hit - normal * 0.08;
    Vec3::new(p.x, p.y.max(0.03), p.z)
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
/// Aggiunge il quadrato esplorativo (4 lati) curvo sulla cupola esterna con opacità dimezzata
/// (alpha 24/255) e il solido piramidale traslucido dalla punta del cannone ai 4 lati del quadrato
/// con opacità ancora più bassa (tinta simile al laser-mirino del giocatore).
pub fn append_dome_scan_pyramid_square(
    origin: Vec3,
    dir: Vec3,
    sight_col: [f32; 4],
    scan_scale: f32,
    proximity: f32,
    fill_verts: &mut Vec<LineVertex>,
    outline_verts: &mut Vec<LineVertex>,
) {
    const SIDES: usize = 4;
    const SUBDIVS: usize = 4;
    const SAMPLES: usize = SIDES * SUBDIVS;
    const RING_FRACS: [f32; 3] = [0.34, 0.68, 1.0];

    // Modula luminosità e opacità del cono in funzione della vicinanza del bersaglio (0 = lontano/vuoto, 1 = vicinissimo)
    let prox = proximity.clamp(0.0, 1.0);
    let rgb_gain = 0.58 + 0.55 * prox;
    let alpha_gain = 0.45 + 1.95 * prox;
    let scale_rgba = |rgb_mul: f32, base_alpha: f32| -> [f32; 4] {
        [
            (sight_col[0] * rgb_mul * rgb_gain).clamp(0.0, 1.0),
            (sight_col[1] * rgb_mul * rgb_gain).clamp(0.0, 1.0),
            (sight_col[2] * rgb_mul * rgb_gain).clamp(0.0, 1.0),
            (base_alpha * alpha_gain).clamp(0.0, 0.55),
        ]
    };

    // Quadrato esplorativo sulla cupola
    let fill_col = scale_rgba(0.72, 24.0 / 255.0);
    let edge_col = scale_rgba(0.85, 48.0 / 255.0);
    // Facce laterali della piramide (sfumano dal cannone verso la cupola)
    let pyr_apex_col = scale_rgba(0.75, 12.0 / 255.0);
    let pyr_base_col = scale_rgba(0.72, 7.0 / 255.0);
    let pyr_edge_col = scale_rgba(0.80, 24.0 / 255.0);

    let (right_d, up_d) = cannon_aim_basis(dir);

    // 4 vertici del quadrato orientati a 45°/135°/225°/315° (lati orizzontali e verticali)
    let mut corners = [Vec3::ZERO; SIDES];
    for (k, corner) in corners.iter_mut().enumerate() {
        let angle = std::f32::consts::FRAC_PI_4 + (k as f32) * std::f32::consts::FRAC_PI_2;
        *corner = right_d * angle.cos() + up_d * angle.sin();
    }

    let center_pt = project_ray_onto_dome(origin, dir);
    let mut rings = [[Vec3::ZERO; SAMPLES]; RING_FRACS.len()];

    for (ring, &frac) in rings.iter_mut().zip(RING_FRACS.iter()) {
        for (i, slot_pt) in ring.iter_mut().enumerate() {
            let side = i / SUBDIVS;
            let sub = (i % SUBDIVS) as f32 / SUBDIVS as f32;
            let offset_vec = corners[side].lerp(corners[(side + 1) % SIDES], sub);
            let ray = (dir + offset_vec * (ENEMY_LOCK_TAN * scan_scale * frac)).normalize_or_zero();
            *slot_pt = project_ray_onto_dome(origin, ray);
        }
    }

    // Ventaglio interno dal centro al primo anello
    for i in 0..SAMPLES {
        let j = (i + 1) % SAMPLES;
        for p in [center_pt, rings[0][i], rings[0][j]] {
            fill_verts.push(LineVertex {
                world_pos: p.to_array(),
                color: fill_col,
            });
        }
    }

    // Fasce concentriche curve fino al bordo esterno del quadrato
    for r_idx in 0..(RING_FRACS.len() - 1) {
        for i in 0..SAMPLES {
            let j = (i + 1) % SAMPLES;
            let a = rings[r_idx][i];
            let b = rings[r_idx + 1][i];
            let c = rings[r_idx + 1][j];
            let d = rings[r_idx][j];
            for p in [a, b, c, a, c, d] {
                fill_verts.push(LineVertex {
                    world_pos: p.to_array(),
                    color: fill_col,
                });
            }
        }
    }

    // Solido piramidale: triangoli dalla punta del cannone a ciascun segmento del perimetro del quadrato
    let outer = &rings[RING_FRACS.len() - 1];
    for i in 0..SAMPLES {
        let j = (i + 1) % SAMPLES;
        fill_verts.push(LineVertex {
            world_pos: origin.to_array(),
            color: pyr_apex_col,
        });
        fill_verts.push(LineVertex {
            world_pos: outer[i].to_array(),
            color: pyr_base_col,
        });
        fill_verts.push(LineVertex {
            world_pos: outer[j].to_array(),
            color: pyr_base_col,
        });
    }

    // Bordo perimetrale sottile del quadrato sulla cupola + 4 spigoli tenui della piramide
    for i in 0..SAMPLES {
        let j = (i + 1) % SAMPLES;
        outline_verts.push(LineVertex {
            world_pos: outer[i].to_array(),
            color: edge_col,
        });
        outline_verts.push(LineVertex {
            world_pos: outer[j].to_array(),
            color: edge_col,
        });
    }
    for k in 0..SIDES {
        let corner_pt = outer[k * SUBDIVS];
        outline_verts.push(LineVertex {
            world_pos: origin.to_array(),
            color: pyr_edge_col,
        });
        outline_verts.push(LineVertex {
            world_pos: corner_pt.to_array(),
            color: pyr_edge_col,
        });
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
/// Disegna le cornici fisse ("tunnel" A) lungo la piramide di intercettazione ogni 10 m,
/// mostrando l'ampiezza reale della zona di intercettazione alle varie profondità.
pub fn append_scan_tunnel_frames(
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    sight_col: [f32; 4],
    scan_scale: f32,
    outline_verts: &mut Vec<LineVertex>,
) {
    let (right_d, up_d) = cannon_aim_basis(dir);
    let frame_col = [
        sight_col[0] * 0.92,
        sight_col[1] * 0.92,
        sight_col[2] * 0.92,
        92.0 / 255.0,
    ];
    for d in [5.0_f32, 10.0, 20.0, 30.0, 40.0] {
        if d >= max_dist - 0.6 {
            break;
        }
        let center = origin + dir * d;
        let half = scan_pyramid_half_side(d, scan_scale);
        let c = [
            center + (right_d + up_d) * half,
            center + (-right_d + up_d) * half,
            center + (-right_d - up_d) * half,
            center + (right_d - up_d) * half,
        ];
        for i in 0..4 {
            let j = (i + 1) % 4;
            outline_verts.push(LineVertex {
                world_pos: c[i].to_array(),
                color: frame_col,
            });
            outline_verts.push(LineVertex {
                world_pos: c[j].to_array(),
                color: frame_col,
            });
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
/// Disegna la sezione quadrata esatta della zona di intercettazione (B) sul piano
/// perpendicolare al cannone alla distanza del bersaglio, con crocetta centrale e tratto verso il nemico.
pub fn append_scan_target_slice(
    origin: Vec3,
    dir: Vec3,
    enemy_pos: Vec3,
    is_locked: bool,
    sight_col: [f32; 4],
    scan_scale: f32,
    outline_verts: &mut Vec<LineVertex>,
) {
    let to_enemy = enemy_pos - origin;
    let proj = to_enemy.dot(dir);
    if proj <= 0.1 {
        return;
    }
    let (right_d, up_d) = cannon_aim_basis(dir);
    let center = origin + dir * proj;
    let half = scan_pyramid_half_side(proj, scan_scale);

    let frame_col = if is_locked {
        [1.0, 0.95, 0.35, 0.92]
    } else {
        [sight_col[0], sight_col[1], sight_col[2], 0.85]
    };
    let link_col = if is_locked {
        [1.0, 0.95, 0.35, 0.45]
    } else {
        [sight_col[0], sight_col[1], sight_col[2], 0.42]
    };

    let c = [
        center + (right_d + up_d) * half,
        center + (-right_d + up_d) * half,
        center + (-right_d - up_d) * half,
        center + (right_d - up_d) * half,
    ];
    for i in 0..4 {
        let j = (i + 1) % 4;
        outline_verts.push(LineVertex {
            world_pos: c[i].to_array(),
            color: frame_col,
        });
        outline_verts.push(LineVertex {
            world_pos: c[j].to_array(),
            color: frame_col,
        });
    }

    // Piccola crocetta al centro del piano di sezione + linea di riferimento verso il bersaglio
    let tick = (half * 0.14).clamp(0.12, 0.45);
    for (a, b) in [
        (center - right_d * tick, center + right_d * tick),
        (center - up_d * tick, center + up_d * tick),
    ] {
        outline_verts.push(LineVertex {
            world_pos: a.to_array(),
            color: frame_col,
        });
        outline_verts.push(LineVertex {
            world_pos: b.to_array(),
            color: frame_col,
        });
    }
    outline_verts.push(LineVertex {
        world_pos: center.to_array(),
        color: link_col,
    });
    outline_verts.push(LineVertex {
        world_pos: enemy_pos.to_array(),
        color: link_col,
    });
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
/// Costruisce il quad del piano terreno (`-half_extent..+half_extent`, `Y = -0.012`) con UV ripetute.
pub fn build_ground_plane(half_extent: f32, tile_repeats: f32) -> Vec<GroundVertex> {
    let y = -0.012_f32;
    let p00 = GroundVertex {
        world_pos: [-half_extent, y, -half_extent],
        uv: [0.0, 0.0],
    };
    let p10 = GroundVertex {
        world_pos: [half_extent, y, -half_extent],
        uv: [tile_repeats, 0.0],
    };
    let p11 = GroundVertex {
        world_pos: [half_extent, y, half_extent],
        uv: [tile_repeats, tile_repeats],
    };
    let p01 = GroundVertex {
        world_pos: [-half_extent, y, half_extent],
        uv: [0.0, tile_repeats],
    };
    vec![p00, p01, p11, p00, p11, p10]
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
fn hash_grid(ix: u32, iy: u32, seed: u32) -> f32 {
    let mut n = ix
        .wrapping_mul(374_761_393)
        .wrapping_add(iy.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    n ^= n >> 16;
    (n & 0x00FF_FFFF) as f32 / 16_777_215.0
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
/// Rumore 2D periodico (tiling senza cuciture) su griglia `period × period` mappata su `128 × 128`.
fn periodic_noise(x: f32, y: f32, period: u32, seed: u32) -> f32 {
    let gx = x * period as f32;
    let gy = y * period as f32;
    let x0 = (gx.floor() as i32).rem_euclid(period as i32) as u32;
    let y0 = (gy.floor() as i32).rem_euclid(period as i32) as u32;
    let x1 = (x0 + 1) % period;
    let y1 = (y0 + 1) % period;
    let fx = gx - gx.floor();
    let fy = gy - gy.floor();
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let v00 = hash_grid(x0, y0, seed);
    let v10 = hash_grid(x1, y0, seed);
    let v01 = hash_grid(x0, y1, seed);
    let v11 = hash_grid(x1, y1, seed);
    let a = v00 + (v10 - v00) * ux;
    let b = v01 + (v11 - v01) * ux;
    a + (b - a) * uy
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
fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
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
/// Genera le 4 texture RGBA8 seamless 128×128: `[erba, sabbia, terriccio, vetro]`.
pub fn build_terrain_textures_128() -> [Vec<u8>; 4] {
    const SIZE: usize = 128;
    let mut grass = vec![0u8; SIZE * SIZE * 4];
    let mut sand = vec![0u8; SIZE * SIZE * 4];
    let mut soil = vec![0u8; SIZE * SIZE * 4];
    let mut glass = vec![0u8; SIZE * SIZE * 4];

    for py in 0..SIZE {
        let v = py as f32 / SIZE as f32;
        for px in 0..SIZE {
            let u = px as f32 / SIZE as f32;
            let idx = (py * SIZE + px) * 4;

            // 1. ERBA: chiazze di prato naturali + fili d'erba fini e leggero muschio
            let g_macro = periodic_noise(u, v, 8, 11);
            let g_mid = periodic_noise(u, v, 16, 23);
            let g_fine = periodic_noise(u, v, 64, 37);
            // Fili sottili leggermente allungati (100% periodici sui bordi)
            let blades = periodic_noise(u * 2.0, v, 32, 53) * 0.5
                + periodic_noise(u, v * 2.0, 32, 67) * 0.5;
            let g_t = (g_macro * 0.42 + g_mid * 0.28 + blades * 0.20 + g_fine * 0.10).clamp(0.0, 1.0);
            let mut g_col = lerp_rgb([28.0, 62.0, 24.0], [74.0, 118.0, 44.0], g_t);
            let straw = periodic_noise(u, v, 32, 83);
            if straw > 0.78 {
                let s = ((straw - 0.78) / 0.22).clamp(0.0, 1.0) * 0.45;
                g_col = lerp_rgb(g_col, [104.0, 128.0, 56.0], s);
            }
            let grain_g = (hash_grid(px as u32, py as u32, 97) - 0.5) * 14.0;
            grass[idx] = (g_col[0] + grain_g).clamp(0.0, 255.0) as u8;
            grass[idx + 1] = (g_col[1] + grain_g * 1.15).clamp(0.0, 255.0) as u8;
            grass[idx + 2] = (g_col[2] + grain_g * 0.7).clamp(0.0, 255.0) as u8;
            grass[idx + 3] = 255;

            // 2. SABBIA TIPO SPIAGGIA: onde leggere da vento + granelli chiari e scuri
            let warp = periodic_noise(u, v, 8, 101) * 0.85 + periodic_noise(u, v, 16, 113) * 0.35;
            let ripple = ((u * 5.0 + v * 1.0) * std::f32::consts::TAU + warp * 5.2).sin() * 0.5 + 0.5;
            let s_macro = periodic_noise(u, v, 8, 127);
            let s_fine = periodic_noise(u, v, 64, 139);
            let s_t = (ripple * 0.46 + s_macro * 0.34 + s_fine * 0.20).clamp(0.0, 1.0);
            let mut s_col = lerp_rgb([162.0, 138.0, 98.0], [216.0, 194.0, 148.0], s_t);
            let speckle = hash_grid(px as u32, py as u32, 151);
            if speckle > 0.90 {
                // Micro-granelli di quarzo chiari
                s_col = lerp_rgb(s_col, [242.0, 230.0, 198.0], 0.55);
            } else if speckle < 0.08 {
                // Micro-granelli minerali scuri
                s_col = lerp_rgb(s_col, [118.0, 98.0, 68.0], 0.50);
            } else {
                let d = (speckle - 0.5) * 14.0;
                s_col = [s_col[0] + d, s_col[1] + d * 0.95, s_col[2] + d * 0.85];
            }
            sand[idx] = s_col[0].clamp(0.0, 255.0) as u8;
            sand[idx + 1] = s_col[1].clamp(0.0, 255.0) as u8;
            sand[idx + 2] = s_col[2].clamp(0.0, 255.0) as u8;
            sand[idx + 3] = 255;

            // 3. TERRICCIO: zolle organiche brune, zone umide scure e piccoli sassolini
            let d_macro = periodic_noise(u, v, 8, 211);
            let d_clod = periodic_noise(u, v, 16, 223);
            let d_mid = periodic_noise(u, v, 32, 239);
            let d_fine = periodic_noise(u, v, 64, 251);
            let d_t = (d_macro * 0.35 + d_clod * 0.30 + d_mid * 0.20 + d_fine * 0.15).clamp(0.0, 1.0);
            let mut d_col = lerp_rgb([48.0, 34.0, 22.0], [108.0, 78.0, 52.0], d_t);
            let pebble = periodic_noise(u, v, 64, 269);
            if pebble > 0.84 {
                let p = ((pebble - 0.84) / 0.16).clamp(0.0, 1.0) * 0.65;
                d_col = lerp_rgb(d_col, [132.0, 118.0, 100.0], p);
            }
            let grain_d = (hash_grid(px as u32, py as u32, 281) - 0.5) * 18.0;
            soil[idx] = (d_col[0] + grain_d).clamp(0.0, 255.0) as u8;
            soil[idx + 1] = (d_col[1] + grain_d * 0.88).clamp(0.0, 255.0) as u8;
            soil[idx + 2] = (d_col[2] + grain_d * 0.75).clamp(0.0, 255.0) as u8;
            soil[idx + 3] = 255;

            // 4. VETRO: azzurrino chiaro con trasparenza quasi totale
            let gl_macro = periodic_noise(u, v, 8, 307);
            let gl_fine = periodic_noise(u, v, 32, 331);
            let gl_t = (gl_macro * 0.65 + gl_fine * 0.35).clamp(0.0, 1.0);
            let gl_col = lerp_rgb([135.0, 210.0, 250.0], [175.0, 232.0, 255.0], gl_t);
            glass[idx] = gl_col[0] as u8;
            glass[idx + 1] = gl_col[1] as u8;
            glass[idx + 2] = gl_col[2] as u8;
            glass[idx + 3] = (24.0 + gl_t * 14.0).round().clamp(20.0, 42.0) as u8;
        }
    }

    [grass, sand, soil, glass]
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
/// Filtra i segmenti dell'intelaiatura di una cupola ellissoidale (`radius_xz`, `height_y`)
/// mantenendo solo quelli sul lato frontale rivolto verso la camera `eye`.
/// Se la camera è all'interno della cupola (es. zoom dentro la cupola esterna) mantiene tutti i segmenti.
pub fn filter_dome_wire_front(
    all_verts: &[LineVertex],
    eye: Vec3,
    radius_xz: f32,
    height_y: f32,
) -> Vec<LineVertex> {
    let r2 = radius_xz * radius_xz;
    let h2 = height_y * height_y;
    let eye_ellipsoid = (eye.x * eye.x + eye.z * eye.z) / r2 + (eye.y * eye.y) / h2;
    if eye_ellipsoid <= 1.0 {
        return all_verts.to_vec();
    }

    let mut out = Vec::with_capacity(all_verts.len());
    for pair in all_verts.chunks_exact(2) {
        let a = Vec3::from_array(pair[0].world_pos);
        let b = Vec3::from_array(pair[1].world_pos);
        let mid = (a + b) * 0.5;
        let n = Vec3::new(mid.x / r2, mid.y / h2, mid.z / r2);
        if n.dot(eye - mid) >= 0.0 {
            out.push(pair[0]);
            out.push(pair[1]);
        }
    }
    out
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
/// Disegna il filo a piombo verticale semitrasparente + cerchietto e ombra sul pavimento Y=0
/// per facilitare la lettura immediata della posizione 3D di un bersaglio nella cupola.
pub fn append_enemy_dropline(
    pos: Vec3,
    radius: f32,
    tint: [f32; 3],
    highlight: Option<([f32; 3], bool)>,
    fill_verts: &mut Vec<LineVertex>,
    outline_verts: &mut Vec<LineVertex>,
) {
    let ground_y = 0.032_f32;
    let top_y = (pos.y - radius * 0.9).max(ground_y);

    // 1. Filo a piombo verticale semitrasparente (più nitido vicino al bersaglio, più tenue a terra)
    let (top_col, bot_col) = match highlight {
        Some((lc, true)) => ([lc[0], lc[1], lc[2], 0.68], [lc[0], lc[1], lc[2], 0.34]),
        Some((lc, false)) => ([lc[0], lc[1], lc[2], 0.46], [lc[0], lc[1], lc[2], 0.20]),
        None => ([tint[0], tint[1], tint[2], 0.42], [tint[0], tint[1], tint[2], 0.18]),
    };
    outline_verts.push(LineVertex {
        world_pos: [pos.x, top_y, pos.z],
        color: top_col,
    });
    outline_verts.push(LineVertex {
        world_pos: [pos.x, ground_y, pos.z],
        color: bot_col,
    });

    // 2. Ombra morbida radiale sul pavimento (leggermente più stretta man mano che il nemico è alto)
    let alt_scale = 1.0 - (pos.y / 38.0).clamp(0.0, 0.42);
    let shadow_r = (radius * 1.45 * alt_scale).max(0.32);
    let ring_r = (radius * 1.25 * alt_scale).max(0.28);
    let shadow_center = [pos.x, 0.025, pos.z];
    let center_col = [0.02, 0.03, 0.05, 0.48];
    let edge_shadow_col = [0.02, 0.03, 0.05, 0.04];

    const SHADOW_SEGS: usize = 12;
    for i in 0..SHADOW_SEGS {
        let a0 = (i as f32 / SHADOW_SEGS as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / SHADOW_SEGS as f32) * std::f32::consts::TAU;
        let p0 = [pos.x + a0.cos() * shadow_r, 0.025, pos.z + a0.sin() * shadow_r];
        let p1 = [pos.x + a1.cos() * shadow_r, 0.025, pos.z + a1.sin() * shadow_r];
        fill_verts.push(LineVertex {
            world_pos: shadow_center,
            color: center_col,
        });
        fill_verts.push(LineVertex {
            world_pos: p0,
            color: edge_shadow_col,
        });
        fill_verts.push(LineVertex {
            world_pos: p1,
            color: edge_shadow_col,
        });
    }

    // 3. Cerchietto nitido a terra sul punto di proiezione (X, Z)
    let ring_col = match highlight {
        Some((lc, true)) => [lc[0], lc[1], lc[2], 0.82],
        Some((lc, false)) => [lc[0], lc[1], lc[2], 0.56],
        None => [tint[0], tint[1], tint[2], 0.52],
    };
    const RING_SEGS: usize = 16;
    for i in 0..RING_SEGS {
        let a0 = (i as f32 / RING_SEGS as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / RING_SEGS as f32) * std::f32::consts::TAU;
        outline_verts.push(LineVertex {
            world_pos: [pos.x + a0.cos() * ring_r, ground_y, pos.z + a0.sin() * ring_r],
            color: ring_col,
        });
        outline_verts.push(LineVertex {
            world_pos: [pos.x + a1.cos() * ring_r, ground_y, pos.z + a1.sin() * ring_r],
            color: ring_col,
        });
    }
}

/// Disegna uno squarcio frastagliato sulla cupola esterna che si apre rapidamente e poi si autoripara.
pub fn append_dome_breach_crack(
    breach: &crate::state::DomeBreach,
    fill_verts: &mut Vec<LineVertex>,
    outline_verts: &mut Vec<LineVertex>,
) {
    let open_t = (breach.age / 0.14).clamp(0.0, 1.0);
    let heal_t = ((breach.age - 0.14) / (breach.duration - 0.14).max(0.1)).clamp(0.0, 1.0);
    let scale = open_t * (1.0 - heal_t * heal_t);
    if scale <= 0.01 {
        return;
    }

    let n = breach.normal.normalize_or_zero();
    let up_ref = if n.y.abs() < 0.92 { Vec3::Y } else { Vec3::X };
    let tangent = up_ref.cross(n).normalize_or_zero();
    let bitangent = n.cross(tangent).normalize_or_zero();

    let project = |offset: Vec3| -> [f32; 3] {
        let (p, pn) = crate::state::project_pos_onto_dome(breach.pos + offset);
        (p + pn * 0.10).to_array()
    };

    // Colore: arancio caldo all'impatto, poi ciano energetico durante l'autoriparazione
    let glow_mix = (heal_t * 1.4).clamp(0.0, 1.0);
    let edge_col = [
        1.0 * (1.0 - glow_mix) + 0.25 * glow_mix,
        0.58 * (1.0 - glow_mix) + 0.92 * glow_mix,
        0.14 * (1.0 - glow_mix) + 1.0 * glow_mix,
        (0.95 * (1.0 - heal_t * 0.85)).clamp(0.0, 1.0),
    ];
    let core_col = [0.02, 0.03, 0.07, (0.72 * (1.0 - heal_t)).clamp(0.0, 1.0)];

    const RAYS: usize = 7;
    let center_wp = project(Vec3::ZERO);
    let mut ring_pts = Vec::with_capacity(RAYS);

    for i in 0..RAYS {
        let h = breach
            .seed
            .wrapping_add((i as u32).wrapping_mul(747796405))
            .wrapping_mul(2891336453);
        let jitter_a = ((h & 0xff) as f32 / 255.0 - 0.5) * 0.42;
        let jitter_r = 0.65 + (((h >> 8) & 0xff) as f32 / 255.0) * 0.55;
        let angle = (i as f32 / RAYS as f32) * std::f32::consts::TAU + jitter_a;
        let dir = tangent * angle.cos() + bitangent * angle.sin();

        let inner_r = breach.max_radius * 0.42 * scale * jitter_r;
        let outer_r = breach.max_radius * scale * (0.9 + 0.35 * jitter_r);

        let mid_jitter = (((h >> 16) & 0xff) as f32 / 255.0 - 0.5) * 0.35 * breach.max_radius * scale;
        let perp = -tangent * angle.sin() + bitangent * angle.cos();

        let p_inner = project(dir * inner_r);
        let p_mid = project(dir * (inner_r + (outer_r - inner_r) * 0.52) + perp * mid_jitter);
        let p_tip = project(dir * outer_r);

        ring_pts.push(p_inner);

        // Crepa radiale spezzata in 2 segmenti
        outline_verts.push(LineVertex { world_pos: p_inner, color: edge_col });
        outline_verts.push(LineVertex { world_pos: p_mid, color: edge_col });
        outline_verts.push(LineVertex { world_pos: p_mid, color: edge_col });
        outline_verts.push(LineVertex { world_pos: p_tip, color: edge_col });
    }

    // Alone luminoso sulla cupola attorno allo squarcio (sfuma verso l'esterno)
    {
        const SEG: usize = 64;
        let seed_f = (breach.seed % 1024) as f32 * 0.37;
        let wob = |a: f32, ph: f32| -> f32 {
            0.5 * (a * 3.0 + seed_f + ph).sin()
                + 0.3 * (a * 7.0 + seed_f * 1.7 + ph * 2.0).sin()
                + 0.2 * (a * 13.0 + seed_f * 2.3 + ph * 3.0).sin()
        };
        let r_in = breach.max_radius * 0.9 * scale;
        let r_out = breach.max_radius * 1.8 * scale;
        let a_in = 0.38 * (1.0 - heal_t);
        let in_col = [edge_col[0], edge_col[1], edge_col[2], a_in.clamp(0.0, 1.0)];
        let out_col = [edge_col[0], edge_col[1], edge_col[2], 0.0];
        let ring = |r: f32, k: usize, ph: f32, amp: f32| {
            let a = (k % SEG) as f32 / SEG as f32 * std::f32::consts::TAU;
            let rr = r * (1.0 + amp * wob(a, ph));
            project((tangent * a.cos() + bitangent * a.sin()) * rr)
        };
        for k in 0..SEG {
            let (i0, i1) = (ring(r_in, k, 0.0, 0.18), ring(r_in, k + 1, 0.0, 0.18));
            let (o0, o1) = (ring(r_out, k, 2.1, 0.25), ring(r_out, k + 1, 2.1, 0.25));
            for (p, c) in [(i0, in_col), (o0, out_col), (o1, out_col), (i0, in_col), (o1, out_col), (i1, in_col)] {
                fill_verts.push(LineVertex { world_pos: p, color: c });
            }
            // Anello sottile esterno dell'alone
            let rr = r_out * 0.8;
            let ring_col = [edge_col[0], edge_col[1], edge_col[2], 0.35 * (1.0 - heal_t)];
            outline_verts.push(LineVertex { world_pos: ring(rr, k, 2.1, 0.25), color: ring_col });
            outline_verts.push(LineVertex { world_pos: ring(rr, k + 1, 2.1, 0.25), color: ring_col });
        }
    }

    // Nucleo dello squarcio + bordo frastagliato
    for i in 0..RAYS {
        let p0 = ring_pts[i];
        let p1 = ring_pts[(i + 1) % RAYS];
        fill_verts.push(LineVertex { world_pos: center_wp, color: core_col });
        fill_verts.push(LineVertex { world_pos: p0, color: core_col });
        fill_verts.push(LineVertex { world_pos: p1, color: core_col });

        outline_verts.push(LineVertex { world_pos: p0, color: edge_col });
        outline_verts.push(LineVertex { world_pos: p1, color: edge_col });
    }
}
