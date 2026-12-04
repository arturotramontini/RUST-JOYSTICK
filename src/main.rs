use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use dualsense_mac::{DualSenseReader, DualSenseState};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const TARGET_FPS: u32 = 25;
const FRAME_DURATION: Duration = Duration::from_millis(1000 / TARGET_FPS as u64); // 40 ms
const ROLLING_WINDOW: usize = 25;

const PLAYER_RADIUS: f32 = 0.125;
const PLAYER_HALF_HEIGHT: f32 = PLAYER_RADIUS * 0.5;
const NOSE_RADIUS: f32 = 0.04;
const NOSE_PROTRUSION: f32 = 0.32;
// Altezza asse del naso sopra il centro dello scafo: faccia superiore + metà altezza prisma + 8mm stacco
const NOSE_BASE_OFFSET_Y: f32 =
    PLAYER_HALF_HEIGHT + NOSE_RADIUS * std::f32::consts::FRAC_1_SQRT_2 + 0.008;
const MIN_ZOOM_DIST: f32 = 0.5;
const MAX_ZOOM_DIST: f32 = 60.0;
const EYE_HEIGHT: f32 = 1.65;
const GRAVITY: f32 = 18.0;
const JUMP_SPEED: f32 = 6.8;
#[allow(dead_code)]
const BASE_MOVE_SPEED: f32 = 5.5;
#[allow(dead_code)]
const SPRINT_MULT: f32 = 2.0;

const MAX_ARROW_VERTICES: usize = 128;
const MAX_OUTLINE_VERTICES: usize = 128;
const MAX_CYLINDER_INSTANCES: usize = 64;
const MAX_DOT_INSTANCES: usize = 64;
const MSAA_SAMPLE_COUNT: u32 = 4;
// Mezza cupola schiacciata: diametro = 90% del lato del piano (90 m -> raggio 45 m), ancora più bassa
const DOME_RADIUS_XZ: f32 = 50.0 * 0.90;
const DOME_HEIGHT_Y: f32 = DOME_RADIUS_XZ * 0.35;
const MIN_PITCH_RAD: f32 = 3.0 * std::f32::consts::PI / 180.0;
const MAX_PITCH_RAD: f32 = 98.0 * std::f32::consts::PI / 180.0;
const MIN_NOSE_PITCH_RAD: f32 = 0.0;
const MAX_NOSE_PITCH_RAD: f32 = 89.0 * std::f32::consts::PI / 180.0;

fn state_json_path() -> PathBuf {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("rust_joystick_state.json")
}

fn default_true() -> bool {
    true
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
fn default_speed_pct() -> f32 {
    100.0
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
fn default_sphere_alpha_pct() -> f32 {
    100.0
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
    #[serde(default = "default_true")]
    show_joystick_widget: bool,
    #[serde(default = "default_true")]
    show_grid: bool,
    #[serde(default = "default_true")]
    show_compass: bool,
    #[serde(default = "default_true")]
    show_arrow: bool,
    #[serde(default = "default_speed_pct")]
    move_speed_pct: f32,
    #[serde(default = "default_speed_pct")]
    rot_speed_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    sphere_alpha_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    nose_alpha_pct: f32,
    #[serde(default)]
    gyro_aim: bool,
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
    yaw_and_pad: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CylinderInstance {
    start_and_radius: [f32; 4],
    end_and_pad: [f32; 4],
    color: [f32; 4],
}

#[derive(Default)]
struct InputState {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    kb_smooth_x: f32,
    pitch_up: bool,
    pitch_down: bool,
    sprint: bool,
    jump_pressed: bool,
    fire_pressed: bool,
    mouse_left_down: bool,
    mouse_right_down: bool,
    last_mouse_pos: Option<(f64, f64)>,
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
fn smooth_axis(current: f32, target: f32, dt: f32) -> f32 {
    let rate = if target.abs() > 0.01 { 4.5 } else { 8.0 };
    let step = rate * dt;
    if (target - current).abs() <= step {
        target
    } else if target > current {
        current + step
    } else {
        current - step
    }
}

struct LaserShot {
    pos: Vec3,
    dir: Vec3,
    speed: f32,
    length: f32,
    ttl: f32,
}

struct DomeHitDot {
    pos: Vec3,
    ttl: f32,
    max_ttl: f32,
}

struct PlayerState {
    pos: Vec3,
    vel_y: f32,
    on_ground: bool,
    facing_yaw: f32,
    nose_pitch: f32,
    move_accel_mult: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            pos: Vec3::new(0.0, PLAYER_HALF_HEIGHT, 0.0),
            vel_y: 0.0,
            on_ground: true,
            facing_yaw: 0.0,
            nose_pitch: 0.0,
            move_accel_mult: 1.0,
        }
    }
}

impl PlayerState {
    fn nose_dir(&self) -> Vec3 {
        Vec3::new(
            self.facing_yaw.sin() * self.nose_pitch.cos(),
            self.nose_pitch.sin(),
            -self.facing_yaw.cos() * self.nose_pitch.cos(),
        )
        .normalize()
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
    fn nose_base(&self) -> Vec3 {
        self.pos + Vec3::Y * NOSE_BASE_OFFSET_Y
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
            let target = player.pos + Vec3::new(0.0, 0.10, 0.0);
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
fn build_cube() -> (Vec<MeshVertex>, Vec<u16>) {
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
fn build_dome_mesh(
    radius_xz: f32,
    height_y: f32,
    rings: u32,
    slices: u32,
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
    // Colore bordi intelaiatura: #30303050
    let wire_col = [48.0 / 255.0, 48.0 / 255.0, 48.0 / 255.0, 80.0 / 255.0];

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
fn build_dot_sphere(stacks: u32, slices: u32) -> (Vec<MeshVertex>, Vec<u16>) {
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
fn ray_hit_dome(origin: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
    let ox = origin.x / DOME_RADIUS_XZ;
    let oy = origin.y / DOME_HEIGHT_Y;
    let oz = origin.z / DOME_RADIUS_XZ;
    let dx = dir.x / DOME_RADIUS_XZ;
    let dy = dir.y / DOME_HEIGHT_Y;
    let dz = dir.z / DOME_RADIUS_XZ;

    let a = dx * dx + dy * dy + dz * dz;
    let b = 2.0 * (ox * dx + oy * dy + oz * dz);
    let c = ox * ox + oy * oy + oz * oz - 1.0;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 || a < 1e-8 {
        return None;
    }

    let sqrt_d = disc.sqrt();
    let t1 = (-b - sqrt_d) / (2.0 * a);
    let t2 = (-b + sqrt_d) / (2.0 * a);

    for t in [t1, t2] {
        if t > 0.01 {
            let hit = origin + dir * t;
            if hit.y >= -0.05 {
                return Some((t, Vec3::new(hit.x, hit.y.max(0.0), hit.z)));
            }
        }
    }
    None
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
fn build_cylinder(slices: u32) -> (Vec<MeshVertex>, Vec<u16>, u32) {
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

    // Tappo superiore (separato alla fine per poterlo disegnare solo sul tappo grigio)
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
fn build_direction_arrow(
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
        let nose_base = player.nose_base();
        let base = nose_base + fwd * (PLAYER_RADIUS + NOSE_PROTRUSION);
        let tip = nose_base + fwd * 1.05;
        let head_len = 0.26;
        let head_w = 0.16;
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
        append_mini_compass(&mut verts, player.pos);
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
fn append_mini_compass(verts: &mut Vec<LineVertex>, center: Vec3) {
    let y = 0.025;
    let half = 0.55;
    let ring_col = [0.45, 0.50, 0.60, 0.65];

    // Quadrato attorno al pallino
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
        // Lato Nord (-Z) e Sud (+Z): scorre lungo X
        (
            [tx, y, center.z - half - tick_len],
            [tx, y, center.z - half + tick_len],
        ),
        (
            [tx, y, center.z + half - tick_len],
            [tx, y, center.z + half + tick_len],
        ),
        // Lato Est (+X) e Ovest (-X): scorre lungo Z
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
fn build_body_outlines(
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
    let h = PLAYER_RADIUS + 0.002;
    let hy = PLAYER_HALF_HEIGHT + 0.002;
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
        (0, 1), (1, 2), (2, 3), (3, 0),
        (4, 5), (5, 6), (6, 7), (7, 4),
        (0, 4), (1, 5), (2, 6), (3, 7),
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
    let up_ref = if dir.y.abs() > 0.92 {
        Vec3::Z
    } else {
        Vec3::Y
    };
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

    let r0 = ring_pts(nose_start, nose_radius + 0.002);
    let r1 = ring_pts(nose_body_end, nose_radius + 0.002);
    let r2 = ring_pts(nose_tip, nose_radius * 0.45 + 0.002);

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
fn draw_stylized_joystick(ui: &mut egui::Ui, st: &DualSenseState, connected: bool) {
    let size = egui::vec2(244.0, 146.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let ox = rect.left() + 8.0;
    let oy = rect.top() + 2.0;

    let label_font = egui::FontId::proportional(8.5);
    let mono_font = egui::FontId::monospace(8.0);
    let label_col = egui::Color32::from_rgb(148, 160, 178);
    let val_col = egui::Color32::from_rgb(125, 200, 225);

    let stroke_col = if connected {
        egui::Color32::from_rgb(95, 135, 180)
    } else {
        egui::Color32::from_rgb(80, 85, 95)
    };
    let body_fill = egui::Color32::from_rgba_unmultiplied(24, 29, 38, 225);
    let off_fill = egui::Color32::from_rgb(42, 48, 60);
    let dim_stroke = egui::Stroke::new(1.0_f32, stroke_col);

    // Sagoma stilizzata DualSense (corpo + impugnature)
    let left_grip = egui::Rect::from_min_size(egui::pos2(ox + 16.0, oy + 52.0), egui::vec2(42.0, 68.0));
    let right_grip = egui::Rect::from_min_size(egui::pos2(ox + 170.0, oy + 52.0), egui::vec2(42.0, 68.0));
    let body = egui::Rect::from_min_size(egui::pos2(ox + 22.0, oy + 26.0), egui::vec2(184.0, 66.0));
    p.rect_filled(left_grip, 14.0, body_fill);
    p.rect_stroke(left_grip, 14.0, dim_stroke, egui::StrokeKind::Inside);
    p.rect_filled(right_grip, 14.0, body_fill);
    p.rect_stroke(right_grip, 14.0, dim_stroke, egui::StrokeKind::Inside);
    p.rect_filled(body, 18.0, body_fill);
    p.rect_stroke(body, 18.0, dim_stroke, egui::StrokeKind::Inside);

    // Helper per quadratino pulsante on/off
    let draw_sq = |cx: f32, cy: f32, half: f32, active: bool, active_col: egui::Color32| {
        let r = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(half * 2.0, half * 2.0));
        p.rect_filled(r, 1.5, if active { active_col } else { off_fill });
        p.rect_stroke(
            r,
            1.5,
            egui::Stroke::new(1.0_f32, if active { active_col } else { stroke_col }),
            egui::StrokeKind::Inside,
        );
    };

    // Grilletti analogici L2 / R2 (barre orizzontali in alto)
    let draw_trigger = |x: f32, val: f32| {
        let bg = egui::Rect::from_min_size(egui::pos2(x, oy + 6.0), egui::vec2(34.0, 6.0));
        p.rect_filled(bg, 2.0, off_fill);
        if val > 0.02 {
            let fg = egui::Rect::from_min_size(
                egui::pos2(x, oy + 6.0),
                egui::vec2(34.0 * val.clamp(0.0, 1.0), 6.0),
            );
            p.rect_filled(fg, 2.0, egui::Color32::from_rgb(100, 210, 255));
        }
    };
    draw_trigger(ox + 34.0, st.l2_analog);
    draw_trigger(ox + 160.0, st.r2_analog);
    p.text(
        egui::pos2(ox + 30.0, oy + 9.0),
        egui::Align2::RIGHT_CENTER,
        format!("L2 {:.0}%", st.l2_analog * 100.0),
        mono_font.clone(),
        label_col,
    );
    p.text(
        egui::pos2(ox + 198.0, oy + 9.0),
        egui::Align2::LEFT_CENTER,
        format!("R2 {:.0}%", st.r2_analog * 100.0),
        mono_font.clone(),
        label_col,
    );

    // Dorsali L1 / R1 (on/off)
    let l1_rect = egui::Rect::from_min_size(egui::pos2(ox + 34.0, oy + 15.0), egui::vec2(34.0, 7.0));
    let r1_rect = egui::Rect::from_min_size(egui::pos2(ox + 160.0, oy + 15.0), egui::vec2(34.0, 7.0));
    let bumper_on = egui::Color32::from_rgb(110, 235, 145);
    p.rect_filled(l1_rect, 2.0, if st.l1 { bumper_on } else { off_fill });
    p.rect_filled(r1_rect, 2.0, if st.r1 { bumper_on } else { off_fill });
    p.text(
        egui::pos2(ox + 30.0, oy + 18.5),
        egui::Align2::RIGHT_CENTER,
        "L1",
        label_font.clone(),
        label_col,
    );
    p.text(
        egui::pos2(ox + 198.0, oy + 18.5),
        egui::Align2::LEFT_CENTER,
        "R1",
        label_font.clone(),
        label_col,
    );

    // Touchpad centrale + Create / Options / PS
    let tp_rect = egui::Rect::from_min_size(egui::pos2(ox + 86.0, oy + 31.0), egui::vec2(56.0, 24.0));
    p.rect_filled(
        tp_rect,
        4.0,
        if st.touchpad_click {
            egui::Color32::from_rgb(90, 170, 230)
        } else {
            egui::Color32::from_rgb(32, 38, 48)
        },
    );
    p.rect_stroke(tp_rect, 4.0, dim_stroke, egui::StrokeKind::Inside);
    p.text(
        tp_rect.center(),
        egui::Align2::CENTER_CENTER,
        "TP",
        label_font.clone(),
        label_col,
    );
    draw_sq(ox + 77.0, oy + 38.0, 3.0, st.create_button, egui::Color32::WHITE);
    draw_sq(ox + 151.0, oy + 38.0, 3.0, st.options_button, egui::Color32::WHITE);
    p.text(
        egui::pos2(ox + 77.0, oy + 46.0),
        egui::Align2::CENTER_TOP,
        "CR",
        egui::FontId::proportional(7.5),
        label_col,
    );
    p.text(
        egui::pos2(ox + 151.0, oy + 46.0),
        egui::Align2::CENTER_TOP,
        "OP",
        egui::FontId::proportional(7.5),
        label_col,
    );
    draw_sq(ox + 114.0, oy + 68.0, 4.0, st.ps_button, egui::Color32::from_rgb(110, 200, 255));
    p.text(
        egui::pos2(ox + 114.0, oy + 75.0),
        egui::Align2::CENTER_TOP,
        "PS",
        egui::FontId::proportional(7.5),
        label_col,
    );

    // D-Pad (4 quadratini a croce a sinistra)
    let dcx = ox + 52.0;
    let dcy = oy + 52.0;
    let dp_col = egui::Color32::from_rgb(245, 210, 90);
    draw_sq(dcx, dcy - 10.0, 4.0, st.dpad_up, dp_col);
    draw_sq(dcx, dcy + 10.0, 4.0, st.dpad_down, dp_col);
    draw_sq(dcx - 10.0, dcy, 4.0, st.dpad_left, dp_col);
    draw_sq(dcx + 10.0, dcy, 4.0, st.dpad_right, dp_col);
    p.text(
        egui::pos2(dcx, dcy + 17.0),
        egui::Align2::CENTER_TOP,
        "D-PAD",
        egui::FontId::proportional(7.5),
        label_col,
    );

    // Tasti azione (4 quadratini a diamante a destra)
    let fcx = ox + 176.0;
    let fcy = oy + 52.0;
    draw_sq(fcx, fcy - 10.0, 4.0, st.triangle, egui::Color32::from_rgb(90, 225, 140));
    draw_sq(fcx + 10.0, fcy, 4.0, st.circle, egui::Color32::from_rgb(240, 100, 100));
    draw_sq(fcx, fcy + 10.0, 4.0, st.cross, egui::Color32::from_rgb(100, 175, 250));
    draw_sq(fcx - 10.0, fcy, 4.0, st.square, egui::Color32::from_rgb(225, 130, 220));
    p.text(
        egui::pos2(fcx, fcy - 17.0),
        egui::Align2::CENTER_BOTTOM,
        "△",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx + 17.0, fcy),
        egui::Align2::LEFT_CENTER,
        "○",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx, fcy + 17.0),
        egui::Align2::CENTER_TOP,
        "✕",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx - 17.0, fcy),
        egui::Align2::RIGHT_CENTER,
        "□",
        egui::FontId::proportional(8.0),
        label_col,
    );

    // Stick analogici L & R con quadratino mobile
    let (lx, ly) = st.left_stick(0.04);
    let (rx, ry) = st.right_stick(0.04);
    let draw_stick = |cx: f32, cy: f32, sx: f32, sy: f32, clicked: bool| {
        let center = egui::pos2(cx, cy);
        let well_r = 16.0;
        p.circle_filled(center, well_r, egui::Color32::from_rgb(18, 22, 28));
        p.circle_stroke(
            center,
            well_r,
            egui::Stroke::new(
                if clicked { 2.0_f32 } else { 1.0_f32 },
                if clicked {
                    egui::Color32::from_rgb(255, 195, 70)
                } else {
                    stroke_col
                },
            ),
        );
        // Croce guida interna
        p.line_segment(
            [egui::pos2(cx - well_r + 2.0, cy), egui::pos2(cx + well_r - 2.0, cy)],
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(45, 52, 64)),
        );
        p.line_segment(
            [egui::pos2(cx, cy - well_r + 2.0), egui::pos2(cx, cy + well_r - 2.0)],
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(45, 52, 64)),
        );
        // Quadratino mobile (in DualSense HID: sy < 0 è su, sy > 0 è giù)
        let travel = 11.0;
        let knob_pos = egui::pos2(cx + sx * travel, cy + sy * travel);
        let knob = egui::Rect::from_center_size(knob_pos, egui::vec2(8.0, 8.0));
        let moving = sx.abs() > 0.01 || sy.abs() > 0.01;
        let knob_col = if clicked {
            egui::Color32::from_rgb(255, 195, 70)
        } else if moving {
            egui::Color32::from_rgb(65, 225, 245)
        } else {
            egui::Color32::from_rgb(175, 190, 210)
        };
        p.rect_filled(knob, 1.5, knob_col);
    };

    draw_stick(ox + 82.0, oy + 84.0, lx, ly, st.l3);
    draw_stick(ox + 146.0, oy + 84.0, rx, ry, st.r3);

    p.text(
        egui::pos2(ox + 64.0, oy + 123.0),
        egui::Align2::CENTER_TOP,
        format!("L3({:+.2},{:+.2})", lx, ly),
        mono_font.clone(),
        val_col,
    );
    p.text(
        egui::pos2(ox + 164.0, oy + 123.0),
        egui::Align2::CENTER_TOP,
        format!("R3({:+.2},{:+.2})", rx, ry),
        mono_font,
        val_col,
    );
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
fn draw_minimap_square(ui: &mut egui::Ui, player: &PlayerState) {
    let size = egui::vec2(116.0, 116.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let half = 42.0_f32;

    let sq_rect = egui::Rect::from_center_size(center, egui::vec2(half * 2.0, half * 2.0));
    p.rect_filled(sq_rect, 2.0, egui::Color32::from_rgba_unmultiplied(18, 22, 30, 225));
    p.rect_stroke(
        sq_rect,
        2.0,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(100, 115, 140)),
        egui::StrokeKind::Inside,
    );

    // Assi X e Z tenui al centro
    p.line_segment(
        [egui::pos2(center.x - half, center.y), egui::pos2(center.x + half, center.y)],
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgba_unmultiplied(180, 70, 70, 90)),
    );
    p.line_segment(
        [egui::pos2(center.x, center.y - half), egui::pos2(center.x, center.y + half)],
        egui::Stroke::new(0.7_f32, egui::Color32::from_rgba_unmultiplied(70, 135, 220, 90)),
    );

    // Etichette cardinali N / E / S / O
    let lbl_font = egui::FontId::proportional(8.5);
    p.text(
        egui::pos2(center.x, center.y - half - 3.0),
        egui::Align2::CENTER_BOTTOM,
        "N",
        lbl_font.clone(),
        egui::Color32::from_rgb(80, 175, 255),
    );
    p.text(
        egui::pos2(center.x, center.y + half + 3.0),
        egui::Align2::CENTER_TOP,
        "S",
        lbl_font.clone(),
        egui::Color32::from_rgb(160, 168, 182),
    );
    p.text(
        egui::pos2(center.x + half + 4.0, center.y),
        egui::Align2::LEFT_CENTER,
        "E",
        lbl_font.clone(),
        egui::Color32::from_rgb(230, 90, 90),
    );
    p.text(
        egui::pos2(center.x - half - 4.0, center.y),
        egui::Align2::RIGHT_CENTER,
        "O",
        lbl_font,
        egui::Color32::from_rgb(160, 168, 182),
    );

    // Cerchio della cupola in scala (90% del lato del piano)
    p.circle_stroke(
        center,
        half * 0.90,
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(60, 150, 150, 120)),
    );

    // Posizione proporzionale sul piano (±50 m)
    let nx = (player.pos.x / 50.0).clamp(-1.0, 1.0);
    let nz = (player.pos.z / 50.0).clamp(-1.0, 1.0);
    let px = center.x + nx * half;
    let py = center.y + nz * half;

    // 4 tacchette verdi proporzionali sui lati del quadrato
    let tick = 5.0_f32;
    let tick_stroke = egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(65, 240, 155));
    p.line_segment([egui::pos2(px, center.y - half - tick), egui::pos2(px, center.y - half + tick)], tick_stroke);
    p.line_segment([egui::pos2(px, center.y + half - tick), egui::pos2(px, center.y + half + tick)], tick_stroke);
    p.line_segment([egui::pos2(center.x + half - tick, py), egui::pos2(center.x + half + tick, py)], tick_stroke);
    p.line_segment([egui::pos2(center.x - half - tick, py), egui::pos2(center.x - half + tick, py)], tick_stroke);

    // Direzione e punto di impatto sulla cupola del mirino laser verde (sempre visibile)
    let dot_pos = egui::pos2(px, py);
    let aim_dir = player.nose_dir();
    let aim_end = if let Some((_, hit)) = ray_hit_dome(player.nose_base(), aim_dir) {
        egui::pos2(
            center.x + (hit.x / 50.0).clamp(-1.0, 1.0) * half,
            center.y + (hit.z / 50.0).clamp(-1.0, 1.0) * half,
        )
    } else {
        let dir2d = egui::vec2(player.facing_yaw.sin(), -player.facing_yaw.cos());
        dot_pos + dir2d * (half * 0.90)
    };
    p.line_segment(
        [dot_pos, aim_end],
        egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(45, 220, 95)),
    );
    p.circle_filled(aim_end, 2.5, egui::Color32::from_rgb(80, 255, 120));
    p.circle_filled(dot_pos, 3.5, egui::Color32::from_rgb(40, 215, 245));
}

struct GpuState {
    game_window: Arc<Window>,
    game_surface: wgpu::Surface<'static>,
    game_config: wgpu::SurfaceConfiguration,
    hud_window: Arc<Window>,
    hud_surface: wgpu::Surface<'static>,
    hud_config: wgpu::SurfaceConfiguration,

    device: wgpu::Device,
    queue: wgpu::Queue,
    msaa_view: wgpu::TextureView,
    depth_view: wgpu::TextureView,

    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,

    line_pipeline: wgpu::RenderPipeline,
    grid_vertex_buffer: wgpu::Buffer,
    grid_vertex_count: u32,
    arrow_vertex_buffer: wgpu::Buffer,
    outline_vertex_buffer: wgpu::Buffer,

    sphere_pipeline: wgpu::RenderPipeline,
    sphere_vertex_buffer: wgpu::Buffer,
    sphere_index_buffer: wgpu::Buffer,
    sphere_index_count: u32,
    sphere_instance_buffer: wgpu::Buffer,

    cylinder_pipeline: wgpu::RenderPipeline,
    cylinder_vertex_buffer: wgpu::Buffer,
    cylinder_index_buffer: wgpu::Buffer,
    cylinder_index_count: u32,
    cylinder_open_index_count: u32,
    cylinder_instance_buffer: wgpu::Buffer,

    dome_pipeline: wgpu::RenderPipeline,
    dome_vertex_buffer: wgpu::Buffer,
    dome_index_buffer: wgpu::Buffer,
    dome_index_count: u32,
    dome_instance_buffer: wgpu::Buffer,
    dome_wire_vertex_buffer: wgpu::Buffer,
    dome_wire_vertex_count: u32,

    dot_vertex_buffer: wgpu::Buffer,
    dot_index_buffer: wgpu::Buffer,
    dot_index_count: u32,
    dot_instance_buffer: wgpu::Buffer,

    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
}

impl GpuState {
    fn new(game_window: Arc<Window>, hud_window: Arc<Window>) -> Self {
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
        let hud_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: hud_format,
            width: hud_size.width.max(1),
            height: hud_size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: hud_caps.alpha_modes[0],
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
            multisample: wgpu::MultisampleState {
                count: MSAA_SAMPLE_COUNT,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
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
            layout: Some(&pipeline_layout),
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
        let outline_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline_vb"),
            size: (std::mem::size_of::<LineVertex>() * MAX_OUTLINE_VERTICES) as u64,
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

        let (dome_verts, dome_indices, dome_wire_verts) =
            build_dome_mesh(DOME_RADIUS_XZ, DOME_HEIGHT_Y, 6, 16);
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
        // Colore vetri mezza cupola: #00404030
        let dome_instance = SphereInstance {
            pos_and_radius: [0.0, 0.0, 0.0, 1.0],
            color: [0.0, 64.0 / 255.0, 64.0 / 255.0, 48.0 / 255.0],
            yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
        };
        let dome_instance_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("dome_instance"),
            contents: bytemuck::cast_slice(&[dome_instance]),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let dome_wire_vertex_count = dome_wire_verts.len() as u32;
        let dome_wire_vertex_buffer =
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("dome_wire_vb"),
                contents: bytemuck::cast_slice(&dome_wire_verts),
                usage: wgpu::BufferUsages::VERTEX,
            });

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
            line_pipeline,
            grid_vertex_buffer,
            grid_vertex_count,
            arrow_vertex_buffer,
            outline_vertex_buffer,
            sphere_pipeline,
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
            dome_vertex_buffer,
            dome_index_buffer,
            dome_index_count,
            dome_instance_buffer,
            dome_wire_vertex_buffer,
            dome_wire_vertex_count,
            dot_vertex_buffer,
            dot_index_buffer,
            dot_index_count,
            dot_instance_buffer,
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
    fn create_msaa_view(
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
    fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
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
    fn resize_game(&mut self, width: u32, height: u32) {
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
    fn resize_hud(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.hud_config.width = width;
        self.hud_config.height = height;
        self.hud_surface.configure(&self.device, &self.hud_config);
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
    prev_create: bool,
    lasers: Vec<LaserShot>,
    dome_hits: Vec<DomeHitDot>,
    fire_cooldown: f32,
    pad_sight_active: bool,
    swap_sticks: bool,
    gyro_aim: bool,
    show_joystick_widget: bool,
    show_grid: bool,
    show_compass: bool,
    show_arrow: bool,
    show_help: bool,
    move_speed_pct: f32,
    rot_speed_pct: f32,
    sphere_alpha_pct: f32,
    nose_alpha_pct: f32,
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
        let mut gyro_aim = false;
        let mut show_joystick_widget = true;
        let mut show_grid = true;
        let mut show_compass = true;
        let mut show_arrow = true;
        let mut move_speed_pct = 100.0_f32;
        let mut rot_speed_pct = 100.0_f32;
        let mut sphere_alpha_pct = default_sphere_alpha_pct();
        let mut nose_alpha_pct = default_sphere_alpha_pct();

        if path.exists() {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(saved) = serde_json::from_str::<SavedState>(&raw) {
                    // Personaggio sempre al centro del piano
                    player.pos = Vec3::new(0.0, PLAYER_HALF_HEIGHT, 0.0);
                    player.facing_yaw = saved.player_facing_yaw;
                    camera.yaw = saved.camera_yaw;
                    camera.pitch = saved.camera_pitch;
                    camera.distance = saved.camera_distance.clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
                    camera.first_person = saved.first_person;
                    camera.clamp_pitch();
                    swap_sticks = saved.swap_sticks;
                    gyro_aim = saved.gyro_aim;
                    show_joystick_widget = saved.show_joystick_widget;
                    show_grid = saved.show_grid;
                    show_compass = saved.show_compass;
                    show_arrow = saved.show_arrow;
                    move_speed_pct = saved.move_speed_pct.clamp(10.0, 150.0);
                    rot_speed_pct = saved.rot_speed_pct.clamp(10.0, 150.0);
                    sphere_alpha_pct = saved.sphere_alpha_pct.clamp(0.0, 100.0);
                    nose_alpha_pct = saved.nose_alpha_pct.clamp(10.0, 100.0);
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
            prev_create: false,
            lasers: Vec::new(),
            dome_hits: Vec::new(),
            fire_cooldown: 0.0,
            pad_sight_active: false,
            swap_sticks,
            gyro_aim,
            show_joystick_widget,
            show_grid,
            show_compass,
            show_arrow,
            show_help: false,
            move_speed_pct,
            rot_speed_pct,
            sphere_alpha_pct,
            nose_alpha_pct,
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
            show_joystick_widget: self.show_joystick_widget,
            show_grid: self.show_grid,
            show_compass: self.show_compass,
            show_arrow: self.show_arrow,
            move_speed_pct: self.move_speed_pct,
            rot_speed_pct: self.rot_speed_pct,
            sphere_alpha_pct: self.sphere_alpha_pct,
            nose_alpha_pct: self.nose_alpha_pct,
            gyro_aim: self.gyro_aim,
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
        let mut jump = self.input.jump_pressed;
        let mut fire_laser = self.input.fire_pressed || self.input.mouse_left_down;
        self.input.jump_pressed = false;
        self.input.fire_pressed = false;
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);

        let pad_connected = self.pad.is_connected();
        self.pad_sight_active = false;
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

            if st.r1 {
                fire_laser = true;
            }
            if st.l1 {
                self.pad_sight_active = true;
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
                self.camera.roll = 0.0;
            }
            if !self.camera.first_person {
                let zoom_step = (self.camera.distance * 1.4).max(1.5);
                self.camera.distance =
                    (self.camera.distance + (st.l2_analog - st.r2_analog) * zoom_step * dt)
                        .clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
            }

            self.prev_cross = st.cross;
            self.prev_triangle = st.triangle;
            self.prev_circle = st.circle;
            if st.create_button && !self.prev_create {
                self.reset_view();
            }
            self.prev_create = st.create_button;
        }

        // Fallback tastiera Q/E per alzo del naso
        let kb_pitch = (self.input.pitch_up as i32 - self.input.pitch_down as i32) as f32;
        if kb_pitch != 0.0 {
            let rot_mult = self.rot_speed_pct / 100.0;
            self.player.nose_pitch = (self.player.nose_pitch + kb_pitch * 1.4 * rot_mult * dt)
                .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
        }

        let kb_target_x = (self.input.right as i32 - self.input.left as i32) as f32;
        self.input.kb_smooth_x = smooth_axis(self.input.kb_smooth_x, kb_target_x, dt);
        let orbit_x = (lx + self.input.kb_smooth_x).clamp(-1.0, 1.0);
        let rot_mult = self.rot_speed_pct / 100.0;

        // Stick sinistro (solo laterale, su/giù non fa niente): ruota la visione del mondo
        if orbit_x.abs() > 1e-4 {
            self.camera.yaw += orbit_x * 2.4 * rot_mult * dt;
        }

        // Stick destro: laterale ruota il personaggio, su/giù regola l'alzo del cannone (0°..89°)
        if rx.abs() > 0.0 || ry.abs() > 0.0 {
            if self.camera.first_person {
                self.camera.yaw += rx * 2.4 * rot_mult * dt;
                self.camera.pitch += ry * 1.8 * rot_mult * dt;
                self.camera.clamp_pitch();
                self.player.facing_yaw = self.camera.yaw;
            } else {
                self.player.facing_yaw += rx * 2.4 * rot_mult * dt;
                self.player.nose_pitch = (self.player.nose_pitch - ry * 1.8 * rot_mult * dt)
                    .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
            }
        }

        // Personaggio sempre al centro (X=0, Z=0)
        self.player.pos.x = 0.0;
        self.player.pos.z = 0.0;
        self.player.move_accel_mult = 1.0;

        if jump && self.player.on_ground {
            self.player.vel_y = JUMP_SPEED;
            self.player.on_ground = false;
        }
        if !self.player.on_ground {
            self.player.vel_y -= GRAVITY * dt;
            self.player.pos.y += self.player.vel_y * dt;
            if self.player.pos.y <= PLAYER_HALF_HEIGHT {
                self.player.pos.y = PLAYER_HALF_HEIGHT;
                self.player.vel_y = 0.0;
                self.player.on_ground = true;
            }
        }

        // Lancio raggio laser (R1 DualSense o tasto F)
        if fire_laser && self.fire_cooldown <= 0.0 && self.lasers.len() < MAX_CYLINDER_INSTANCES - 4
        {
            let (spawn_pos, shot_dir) = if self.camera.first_person {
                let (eye, target) = self.camera.eye_and_target(&self.player);
                let dir = (target - eye).normalize();
                (eye - Vec3::Y * 0.14 + dir * 0.45, dir)
            } else {
                let dir = self.player.nose_dir();
                let tip = self.player.nose_base() + dir * (PLAYER_RADIUS + NOSE_PROTRUSION);
                (tip, dir)
            };
            self.lasers.push(LaserShot {
                pos: spawn_pos,
                dir: shot_dir,
                speed: 38.0,
                length: 1.35,
                ttl: 4.5,
            });
            self.fire_cooldown = 0.14;
        }

        // Avanzamento dei raggi laser + rilevamento impatto sulla mezza cupola
        let mut surviving_lasers = Vec::with_capacity(self.lasers.len());
        for mut laser in self.lasers.drain(..) {
            let prev_pos = laser.pos;
            let step = laser.speed * dt;
            let next_pos = prev_pos + laser.dir * step;
            laser.ttl -= dt;

            let hit_dome = ray_hit_dome(prev_pos, laser.dir)
                .filter(|(t, _)| *t <= step + 0.08);
            if let Some((_, hit_pos)) = hit_dome {
                if self.dome_hits.len() >= MAX_DOT_INSTANCES - 4 {
                    self.dome_hits.remove(0);
                }
                self.dome_hits.push(DomeHitDot {
                    pos: hit_pos,
                    ttl: 2.5,
                    max_ttl: 2.5,
                });
                continue;
            }

            laser.pos = next_pos;
            if laser.ttl > 0.0 && laser.pos.y > -0.05 {
                surviving_lasers.push(laser);
            }
        }
        self.lasers = surviving_lasers;

        for hit in &mut self.dome_hits {
            hit.ttl -= dt;
        }
        self.dome_hits.retain(|h| h.ttl > 0.0);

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
        let raw_pad_state = if pad_connected {
            self.pad.state()
        } else {
            DualSenseState::default()
        };

        let mut save_clicked = false;
        let mut reset_clicked = false;
        let mut reset_view_clicked = false;
        let mut exit_action: Option<bool> = None;
        let mut cancel_exit = false;

        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let aspect = gpu.game_config.width as f32 / gpu.game_config.height.max(1) as f32;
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
        let proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.05, 400.0);
        let view_proj = proj * view;

        let cam_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [eye.x, eye.y, eye.z, 1.0],
        };
        gpu.queue
            .write_buffer(&gpu.camera_buffer, 0, bytemuck::cast_slice(&[cam_uniform]));

        let mut instances = vec![SphereInstance {
            pos_and_radius: [0.0, 0.03, 0.0, 0.06],
            color: [0.95, 0.78, 0.25, 1.0],
            yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
        }];
        let mut cyl_instances = Vec::new();
        let mut nose_cyl_count: usize = 0;
        let mut arrow_verts = Vec::new();
        let mut outline_verts = Vec::new();
        if !self.camera.first_person {
            let sphere_alpha = (self.sphere_alpha_pct / 100.0).clamp(0.0, 1.0);
            if sphere_alpha > 0.001 {
                instances.push(SphereInstance {
                    pos_and_radius: [
                        self.player.pos.x,
                        self.player.pos.y,
                        self.player.pos.z,
                        PLAYER_RADIUS,
                    ],
                    color: [0.15, 0.85, 0.95, sphere_alpha],
                    yaw_and_pad: [self.player.facing_yaw, 0.0, 0.0, 0.0],
                });
            }
            let nose_dir = self.player.nose_dir();
            let nose_radius = NOSE_RADIUS;
            let nose_protrusion = NOSE_PROTRUSION;
            let front_len = PLAYER_RADIUS + nose_protrusion;
            let rear_overhang = 0.04_f32;
            let cone_len = front_len * 0.2;
            let nose_base = self.player.nose_base();
            let nose_start = nose_base - nose_dir * (PLAYER_RADIUS + rear_overhang);
            let nose_body_end = nose_base + nose_dir * (front_len - cone_len);
            let nose_tip = nose_base + nose_dir * front_len;
            let nose_alpha = (self.nose_alpha_pct / 100.0).clamp(0.1, 1.0);
            cyl_instances.push(CylinderInstance {
                start_and_radius: [nose_start.x, nose_start.y, nose_start.z, nose_radius],
                end_and_pad: [
                    nose_body_end.x,
                    nose_body_end.y,
                    nose_body_end.z,
                    nose_radius,
                ],
                color: [1.0, 0.45, 0.15, nose_alpha],
            });
            // Piramide tronca frontale (altezza ~1/5 della lunghezza anteriore del naso)
            cyl_instances.push(CylinderInstance {
                start_and_radius: [
                    nose_body_end.x,
                    nose_body_end.y,
                    nose_body_end.z,
                    nose_radius,
                ],
                end_and_pad: [nose_tip.x, nose_tip.y, nose_tip.z, nose_radius * 0.45],
                color: [0.18, 0.20, 0.24, nose_alpha],
            });
            nose_cyl_count = 2;
            arrow_verts = build_direction_arrow(&self.player, self.show_arrow, self.show_compass);
            if !arrow_verts.is_empty() {
                gpu.queue.write_buffer(
                    &gpu.arrow_vertex_buffer,
                    0,
                    bytemuck::cast_slice(&arrow_verts),
                );
            }
            outline_verts =
                build_body_outlines(&self.player, nose_start, nose_body_end, nose_tip, nose_radius);
        }

        let mut dot_instances: Vec<SphereInstance> = Vec::with_capacity(MAX_DOT_INSTANCES);

        // Calcolo punto di arrivo del mirino sulla cupola (sempre visibile come crocetta verde)
        let (sight_start, sight_dir) = if self.camera.first_person {
            let dir = (target - eye).normalize();
            (eye - Vec3::Y * 0.14 + dir * 0.45, dir)
        } else {
            let dir = self.player.nose_dir();
            let tip = self.player.nose_base() + dir * (PLAYER_RADIUS + NOSE_PROTRUSION);
            (tip, dir)
        };
        let dome_hit = ray_hit_dome(sight_start, sight_dir);
        let sight_green = [0.0, 240.0 / 255.0, 0.0, 1.0]; // #00F000FF

        // Crocetta verde piccolina tangente alla superficie della cupola
        if let Some((_, hit_pos)) = dome_hit {
            let n = Vec3::new(
                hit_pos.x / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
                hit_pos.y / (DOME_HEIGHT_Y * DOME_HEIGHT_Y),
                hit_pos.z / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
            )
            .normalize_or_zero();
            let up_ref = if n.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
            let t1 = n.cross(up_ref).normalize_or_zero();
            let t2 = n.cross(t1).normalize_or_zero();
            let p = hit_pos - n * 0.06;
            let cross_r = 0.60_f32;
            for (a, b) in [
                (p - t1 * cross_r, p + t1 * cross_r),
                (p - t2 * cross_r, p + t2 * cross_r),
            ] {
                outline_verts.push(LineVertex {
                    world_pos: a.to_array(),
                    color: sight_green,
                });
                outline_verts.push(LineVertex {
                    world_pos: b.to_array(),
                    color: sight_green,
                });
            }
        }
        if !outline_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.outline_vertex_buffer,
                0,
                bytemuck::cast_slice(&outline_verts),
            );
        }

        // Raggio mirino laser verde (#00F000FF) finché Mouse DX o L1 è premuto
        if (self.input.mouse_right_down || self.pad_sight_active)
            && cyl_instances.len() < MAX_CYLINDER_INSTANCES
        {
            let max_len = if let Some((t_dome, _)) = dome_hit {
                t_dome
            } else if sight_dir.y < -1e-4 {
                (-sight_start.y / sight_dir.y).clamp(0.2, 160.0)
            } else {
                160.0
            };
            let sight_end = sight_start + sight_dir * max_len;
            let sight_r = 0.0045_f32;
            cyl_instances.push(CylinderInstance {
                start_and_radius: [sight_start.x, sight_start.y, sight_start.z, sight_r],
                end_and_pad: [sight_end.x, sight_end.y, sight_end.z, -sight_r],
                color: sight_green,
            });
            // Puntino verde luminoso sulla cupola dove arriva il mirino
            if let Some((_, hit_pos)) = dome_hit {
                dot_instances.push(SphereInstance {
                    pos_and_radius: [hit_pos.x, hit_pos.y, hit_pos.z, 0.24],
                    color: sight_green,
                    yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                });
            }
        }

        // Punti rossi (un pelino più grandi del mirino verde) dove i burst colpiscono la cupola
        for hit in &self.dome_hits {
            if dot_instances.len() >= MAX_DOT_INSTANCES {
                break;
            }
            let fade = (hit.ttl / hit.max_ttl).clamp(0.0, 1.0);
            dot_instances.push(SphereInstance {
                pos_and_radius: [hit.pos.x, hit.pos.y, hit.pos.z, 0.42],
                color: [1.0, 0.0, 0.0, fade],
                yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
            });
        }
        if !dot_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.dot_instance_buffer,
                0,
                bytemuck::cast_slice(&dot_instances),
            );
        }

        // Raggi laser emissivi (#ff0000ff)
        for laser in &self.lasers {
            if cyl_instances.len() >= MAX_CYLINDER_INSTANCES {
                break;
            }
            let tail = laser.pos;
            let head = laser.pos + laser.dir * laser.length;
            let laser_r = 0.013_f32;
            cyl_instances.push(CylinderInstance {
                start_and_radius: [tail.x, tail.y, tail.z, laser_r],
                end_and_pad: [head.x, head.y, head.z, -laser_r],
                color: [1.0, 0.0, 0.0, 1.0],
            });
        }
        if !cyl_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.cylinder_instance_buffer,
                0,
                bytemuck::cast_slice(&cyl_instances),
            );
        }
        gpu.queue.write_buffer(
            &gpu.sphere_instance_buffer,
            0,
            bytemuck::cast_slice(&instances),
        );

        let game_frame = match gpu.game_surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                let size = gpu.game_window.inner_size();
                gpu.resize_game(size.width, size.height);
                return;
            }
            Err(_) => return,
        };
        let game_color_view = game_frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let hud_frame = match gpu.hud_surface.get_current_texture() {
            Ok(f) => Some(f),
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                let size = gpu.hud_window.inner_size();
                gpu.resize_hud(size.width, size.height);
                None
            }
            Err(_) => None,
        };

        let raw_input = gpu.egui_state.take_egui_input(&gpu.hud_window);
        let budget_ms = FRAME_DURATION.as_secs_f64() * 1000.0;
        let calc_pct = (self.avg_calc_ms / budget_ms * 100.0).min(999.0);

        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::central_panel(&ctx.style())
                        .fill(egui::Color32::from_rgb(16, 19, 26))
                        .inner_margin(egui::Margin::same(12)),
                )
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!(
                                "FPS: {:.1} / {} ({:.0} ms)",
                                self.fps, TARGET_FPS, budget_ms
                            ))
                            .strong()
                            .size(18.0)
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
                            ui.small(format!(
                                "Gyro: ({}, {}, {})",
                                raw_pad_state.motion.gyro[0],
                                raw_pad_state.motion.gyro[1],
                                raw_pad_state.motion.gyro[2]
                            ));
                        }
                        ui.label(format!(
                            "Pos: ({:.2}, {:.2}, {:.2}) | Accel: {:.2}x",
                            self.player.pos.x,
                            self.player.pos.y,
                            self.player.pos.z,
                            self.player.move_accel_mult
                        ));
                        ui.label(format!(
                            "Yaw: {:.1}° | Pitch: {:.1}° | Roll: {:.1}°",
                            self.camera.yaw.to_degrees(),
                            self.camera.pitch.to_degrees(),
                            self.camera.roll.to_degrees()
                        ));
                        ui.label(format!(
                            "Alzo naso: {:.1}° | Laser attivi: {}",
                            self.player.nose_pitch.to_degrees(),
                            self.lasers.len()
                        ));
                        ui.add_space(4.0);
                        ui.checkbox(&mut self.swap_sticks, "Inverti stick (SX <-> DX)");
                        ui.checkbox(&mut self.show_joystick_widget, "Mostra joystick");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.show_grid, "Griglia");
                            ui.checkbox(&mut self.show_compass, "Bussola");
                            ui.checkbox(&mut self.show_arrow, "Freccia");
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Slider::new(&mut self.move_speed_pct, 10.0..=150.0)
                                .text("Velocità")
                                .suffix("%")
                                .step_by(1.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.rot_speed_pct, 10.0..=150.0)
                                .text("Rotazione")
                                .suffix("%")
                                .step_by(1.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.sphere_alpha_pct, 0.0..=100.0)
                                .text("Opacità cubo")
                                .suffix("%")
                                .step_by(1.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut self.nose_alpha_pct, 10.0..=100.0)
                                .text("Opacità naso")
                                .suffix("%")
                                .step_by(1.0),
                        );
                        ui.add_space(4.0);
                        let (view_text, view_bg) = if self.camera.first_person {
                            (
                                " Vista: 1ª Persona (FPS) ",
                                egui::Color32::from_rgb(35, 130, 65),
                            )
                        } else {
                            (
                                " Vista: 3ª Persona ",
                                egui::Color32::from_rgb(165, 45, 45),
                            )
                        };
                        ui.label(
                            egui::RichText::new(view_text)
                                .strong()
                                .color(egui::Color32::WHITE)
                                .background_color(view_bg),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button("Salva JSON").clicked() {
                                save_clicked = true;
                            }
                            if ui.button("Reset Pos").clicked() {
                                reset_clicked = true;
                            }
                            if ui.button("Reset Vista").clicked() {
                                reset_view_clicked = true;
                            }
                        });
                        ui.small(&self.last_save_status);
                        ui.separator();
                        ui.small("Mouse SX / R1 / F: Raffiche continue laser rosso");
                        ui.small("Mouse DX / L1: Mirino verde | Stick DX: Ruota + Alzo (0°–89°)");
                        ui.small("Stick SX (SX/DX) / A-D: Ruota mondo | △ / V: 1ª/3ª | H: Help");

                        if self.show_joystick_widget || self.show_compass {
                            ui.add_space(8.0);
                            ui.separator();
                            ui.horizontal_top(|ui| {
                                if self.show_joystick_widget {
                                    draw_stylized_joystick(ui, &raw_pad_state, pad_connected);
                                }
                                if self.show_compass {
                                    draw_minimap_square(ui, &self.player);
                                }
                            });
                        }
                    });
                });

            if self.show_help {
                let mut open = self.show_help;
                egui::Window::new("Help — Comandi e HUD (H)")
                    .open(&mut open)
                    .resizable(true)
                    .default_width(350.0)
                    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                    .show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(460.0)
                            .show(ui, |ui| {
                                ui.heading("Movimenti DualSense");
                                ui.label("• Stick movimento (SX, o DX se invertito): in 3ª persona SX/DX ruota, SU/GIÙ avanza/arretra; in 1ª persona movimento FPS.");
                                ui.label("• Stick visuale (DX, o SX se invertito): ruota Yaw e Pitch.");
                                ui.label("• L1 / R1: Sprint (raddoppia la velocità).");
                                ui.label("• X (Croce): Salto verticale con gravità sul piano Y = 0.");
                                ui.label("• △ (Triangolo): Alterna Vista 1ª Persona (FPS) / 3ª Persona.");
                                ui.label("• L2 / R2: Zoom avanti/indietro in 3ª persona (0.5 m – 60 m).");
                                ui.label("• O (Cerchio): Riporta il cubo all'origine e azzera Roll.");
                                ui.add_space(6.0);

                                ui.heading("Tastiera e Mouse");
                                ui.label("• W/A/S/D o Frecce: Movimento fluido sul piano XZ.");
                                ui.label("• Mouse SX + trascina (finestra 3D): Ruota la telecamera.");
                                ui.label("• Rotellina Mouse (finestra 3D): Zoom in 3ª persona.");
                                ui.label("• Spazio: Salta | Shift: Sprint | V: 1ª/3ª | R: Reset | H: Help | Esc: Esci.");
                                ui.add_space(6.0);

                                ui.heading("Pannello Controlli");
                                ui.label("• FPS & Calcolo frame: 25 Hz fissi (budget 40 ms) e tempo di calcolo.");
                                ui.label("• Gyro: ruota Yaw/Pitch/Roll inclinando il DualSense.");
                                ui.label("• Opacità cubo (0%–100%) / Opacità naso (10%–100%).");
                                ui.label("• Griglia / Bussola / Mostra joystick: on/off separati.");
                            });
                    });
                self.show_help = open;
            }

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
                            if ui.button("Sì [S] (Salva ed esci)").clicked() {
                                exit_action = Some(true);
                            }
                            if ui.button("No [N] (Esci senza salvare)").clicked() {
                                exit_action = Some(false);
                            }
                            if ui.button("Cancella [Esc]").clicked() {
                                cancel_exit = true;
                            }
                        });
                    });
            }
        });

        gpu.egui_state
            .handle_platform_output(&gpu.hud_window, full_output.platform_output);
        let paint_jobs = gpu
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [gpu.hud_config.width, gpu.hud_config.height],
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

        // Pass 1: Scena 3D pulita sulla finestra Gioco 3D
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu.msaa_view,
                    resolve_target: Some(&game_color_view),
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
            if self.show_grid {
                pass.set_vertex_buffer(0, gpu.grid_vertex_buffer.slice(..));
                pass.draw(0..gpu.grid_vertex_count, 0..1);
            }

            // 2. Freccia direzionale del pallino
            if !arrow_verts.is_empty() {
                pass.set_vertex_buffer(0, gpu.arrow_vertex_buffer.slice(..));
                pass.draw(0..arrow_verts.len() as u32, 0..1);
            }

            // 3. Naso (parallelepipedo + piramide) e raggi laser
            if !cyl_instances.is_empty() {
                pass.set_pipeline(&gpu.cylinder_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.cylinder_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.cylinder_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.cylinder_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                if nose_cyl_count >= 1 {
                    // Corpo (istanza 0): solo pareti, senza tappo superiore piatto
                    pass.draw_indexed(0..gpu.cylinder_open_index_count, 0, 0..1);
                }
                if nose_cyl_count >= 2 {
                    // Punta piramide tronca (istanza 1): chiusa
                    pass.draw_indexed(0..gpu.cylinder_index_count, 0, 1..2);
                }
                if cyl_instances.len() > nose_cyl_count {
                    // Raggi laser (da nose_cyl_count in poi): chiusi ed emissivi
                    pass.draw_indexed(
                        0..gpu.cylinder_index_count,
                        0,
                        nose_cyl_count as u32..cyl_instances.len() as u32,
                    );
                }
            }

            // 4. Pallino (con alpha blending) e marker origine
            pass.set_pipeline(&gpu.sphere_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.sphere_vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gpu.sphere_instance_buffer.slice(..));
            pass.set_index_buffer(gpu.sphere_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.sphere_index_count, 0, 0..instances.len() as u32);

            // 5. Contorni spigoli (dopo i solidi così lo Z-buffer nasconde i lati posteriori)
            if !outline_verts.is_empty() {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.outline_vertex_buffer.slice(..));
                pass.draw(0..outline_verts.len() as u32, 0..1);
            }

            // 6. Intelaiatura (#30303050) + vetri trasparenti (#00404030) della mezza cupola
            pass.set_pipeline(&gpu.line_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.dome_wire_vertex_buffer.slice(..));
            pass.draw(0..gpu.dome_wire_vertex_count, 0..1);

            pass.set_pipeline(&gpu.dome_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.dome_vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gpu.dome_instance_buffer.slice(..));
            pass.set_index_buffer(gpu.dome_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.dome_index_count, 0, 0..1);

            // 7. Puntino mirino verde e punti di impatto rossi sulla cupola
            if !dot_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.dot_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dot_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dot_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dot_index_count, 0, 0..dot_instances.len() as u32);
            }
        }

        // Pass 2: Pannello egui + joystick + minimappa sulla finestra Controlli
        if let Some(ref hf) = hud_frame {
            let hud_color_view = hf
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default());
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hud_color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.06,
                            g: 0.07,
                            b: 0.09,
                            a: 1.0,
                        }),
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
        game_frame.present();
        if let Some(hf) = hud_frame {
            hf.present();
        }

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
            self.camera.roll = 0.0;
        }
        if reset_view_clicked {
            self.reset_view();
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
    fn reset_view(&mut self) {
        let def = CameraState::default();
        self.camera.yaw = def.yaw;
        self.camera.pitch = if self.camera.first_person {
            0.0
        } else {
            def.pitch
        };
        self.camera.roll = 0.0;
        self.player.nose_pitch = 0.0;
        self.camera.clamp_pitch();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let hud_attrs = Window::default_attributes()
                .with_title("RUST-JOYSTICK — Controlli & Telemetria")
                .with_inner_size(LogicalSize::new(395.0, 760.0))
                .with_position(LogicalPosition::new(30.0, 60.0));
            let hud_window = Arc::new(
                event_loop
                    .create_window(hud_attrs)
                    .expect("Impossibile creare la finestra Controlli"),
            );

            let game_attrs = Window::default_attributes()
                .with_title("RUST-JOYSTICK — Area Gioco 3D (25 FPS)")
                .with_inner_size(LogicalSize::new(960.0, 760.0))
                .with_position(LogicalPosition::new(440.0, 60.0));
            let game_window = Arc::new(
                event_loop
                    .create_window(game_attrs)
                    .expect("Impossibile creare la finestra 3D"),
            );

            self.gpu = Some(GpuState::new(game_window, hud_window));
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
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let (is_game, is_hud) = if let Some(gpu) = self.gpu.as_mut() {
            let is_hud = window_id == gpu.hud_window.id();
            let is_game = window_id == gpu.game_window.id();
            if is_hud {
                let _ = gpu.egui_state.on_window_event(&gpu.hud_window, &event);
            }
            (is_game, is_hud)
        } else {
            (false, false)
        };

        match event {
            WindowEvent::CloseRequested => {
                // Chiudendo una qualsiasi delle due finestre, mostra la conferma sulla finestra Controlli
                self.show_exit_confirm = true;
                if let Some(gpu) = self.gpu.as_ref() {
                    gpu.hud_window.set_minimized(false);
                    gpu.hud_window.focus_window();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(gpu) = self.gpu.as_mut() {
                    if is_game {
                        gpu.resize_game(size.width, size.height);
                    } else if is_hud {
                        gpu.resize_hud(size.width, size.height);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    if self.show_exit_confirm {
                        if pressed && !event.repeat {
                            match code {
                                KeyCode::KeyS => {
                                    self.save_state();
                                    self.show_exit_confirm = false;
                                    self.should_exit = true;
                                }
                                KeyCode::KeyN => {
                                    self.show_exit_confirm = false;
                                    self.should_exit = true;
                                }
                                KeyCode::Escape => {
                                    self.show_exit_confirm = false;
                                }
                                _ => {}
                            }
                        }
                        return;
                    }
                    match code {
                        KeyCode::KeyW | KeyCode::ArrowUp => self.input.forward = pressed,
                        KeyCode::KeyS | KeyCode::ArrowDown => self.input.backward = pressed,
                        KeyCode::KeyA | KeyCode::ArrowLeft => self.input.left = pressed,
                        KeyCode::KeyD | KeyCode::ArrowRight => self.input.right = pressed,
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => self.input.sprint = pressed,
                        KeyCode::KeyE => self.input.pitch_up = pressed,
                        KeyCode::KeyQ => self.input.pitch_down = pressed,
                        KeyCode::KeyF if pressed => self.input.fire_pressed = true,
                        KeyCode::Space if pressed => self.input.jump_pressed = true,
                        KeyCode::KeyV if pressed && !event.repeat => {
                            self.camera.first_person = !self.camera.first_person;
                            self.camera.clamp_pitch();
                        }
                        KeyCode::KeyR if pressed && !event.repeat => {
                            self.player = PlayerState::default();
                            self.camera.roll = 0.0;
                        }
                        KeyCode::KeyH if pressed && !event.repeat => {
                            self.show_help = !self.show_help;
                            if self.show_help {
                                if let Some(gpu) = self.gpu.as_ref() {
                                    gpu.hud_window.set_minimized(false);
                                    gpu.hud_window.focus_window();
                                }
                            }
                        }
                        KeyCode::Escape if pressed && !event.repeat => {
                            self.show_exit_confirm = !self.show_exit_confirm;
                            if self.show_exit_confirm {
                                if let Some(gpu) = self.gpu.as_ref() {
                                    gpu.hud_window.set_minimized(false);
                                    gpu.hud_window.focus_window();
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if is_game => {
                match button {
                    MouseButton::Left => {
                        self.input.mouse_left_down = state == ElementState::Pressed;
                        if self.input.mouse_left_down {
                            self.input.fire_pressed = true;
                        }
                    }
                    MouseButton::Right => {
                        self.input.mouse_right_down = state == ElementState::Pressed;
                        if !self.input.mouse_right_down {
                            self.input.last_mouse_pos = None;
                        }
                    }
                    MouseButton::Middle if state == ElementState::Pressed => {
                        self.input.fire_pressed = true;
                    }
                    _ => {}
                }
            }
            WindowEvent::CursorMoved { position, .. } if is_game => {
                if self.input.mouse_right_down {
                    if let Some((lx, ly)) = self.input.last_mouse_pos {
                        let dx = (position.x - lx) as f32;
                        let dy = (position.y - ly) as f32;
                        let rot_mult = self.rot_speed_pct / 100.0;
                        // Tasto destro: mirino laser verde + rotazione personaggio (orario/antiorario) + alzo (0°..89°)
                        self.player.facing_yaw += dx * 0.005 * rot_mult;
                        self.player.nose_pitch =
                            (self.player.nose_pitch - dy * 0.006 * rot_mult)
                                .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
                    }
                    self.input.last_mouse_pos = Some((position.x, position.y));
                }
            }
            WindowEvent::MouseWheel { delta, .. } if is_game => {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                };
                if !self.camera.first_person {
                    let step = (self.camera.distance * 0.15).max(0.12);
                    self.camera.distance =
                        (self.camera.distance - scroll * step).clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
                }
            }
            WindowEvent::RedrawRequested if is_game => {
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
                gpu.game_window.request_redraw();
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
