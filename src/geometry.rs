use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::state::PlayerState;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
    pub camera_pos: [f32; 4],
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
pub fn build_direction_arrow(
    player: &PlayerState,
    show_arrow: bool,
    show_compass: bool,
) -> Vec<LineVertex> {
    let fwd = player.nose_dir();
    let right = fwd.cross(Vec3::Y).normalize_or_zero();

    let arrow_col = [1.0, 0.85, 0.15, 1.0];

    let mut verts = Vec::with_capacity(64);

    // Unica freccia direzionale allineata all'alzo del naso
    if show_arrow {
        let s = player.scale;
        let nose_base = player.nose_base();
        let base = player.nose_tip();
        let tip = nose_base + fwd * (1.05 * s);
        let head_len = 0.26 * s;
        let head_w = 0.16 * s;
        let left_wing = tip - fwd * head_len - right * head_w;
        let right_wing = tip - fwd * head_len + right * head_w;

        verts.push(LineVertex {
            world_pos: base.to_array(),
            color: arrow_col,
        });
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: arrow_col,
        });
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: arrow_col,
        });
        verts.push(LineVertex {
            world_pos: left_wing.to_array(),
            color: arrow_col,
        });
        verts.push(LineVertex {
            world_pos: tip.to_array(),
            color: arrow_col,
        });
        verts.push(LineVertex {
            world_pos: right_wing.to_array(),
            color: arrow_col,
        });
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
    nose_start: Vec3,
    nose_body_end: Vec3,
    nose_tip: Vec3,
    nose_radius: f32,
) -> Vec<LineVertex> {
    let mut verts = Vec::with_capacity(64);
    let edge_col = [0.06, 0.08, 0.12, 0.95];

    let c = player.facing_yaw.cos();
    let s = player.facing_yaw.sin();
    let rot_y = |v: Vec3| Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c);

    // 1. Contorni dello scafo (12 spigoli, altezza dimezzata, leggermente scostati per evitare z-fighting)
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
            world_pos: (player.pos + rot_y(corners[i0])).to_array(),
            color: edge_col,
        });
        verts.push(LineVertex {
            world_pos: (player.pos + rot_y(corners[i1])).to_array(),
            color: edge_col,
        });
    }

    // 2. Contorni del parallelepipedo + piramide tronca (stessa base destrorsa di vs_cylinder)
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
