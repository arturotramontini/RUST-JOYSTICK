use std::path::PathBuf;
use std::time::Duration;

use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const TARGET_FPS: u32 = 25;
pub const FRAME_DURATION: Duration = Duration::from_millis(1000 / TARGET_FPS as u64); // 40 ms
pub const ROLLING_WINDOW: usize = 25;

pub const PLAYER_RADIUS: f32 = 0.125;
pub const PLAYER_HALF_HEIGHT: f32 = PLAYER_RADIUS * 0.5;
pub const NOSE_RADIUS: f32 = 0.04;
pub const NOSE_PROTRUSION: f32 = 0.32;
// Altezza asse del naso sopra il centro dello scafo: faccia superiore + metà altezza prisma + 8mm stacco
pub const NOSE_BASE_OFFSET_Y: f32 =
    PLAYER_HALF_HEIGHT + NOSE_RADIUS * std::f32::consts::FRAC_1_SQRT_2 + 0.008;
pub const MIN_ZOOM_DIST: f32 = 0.5;
pub const MAX_ZOOM_DIST: f32 = 60.0;
pub const EYE_HEIGHT: f32 = 1.65;
pub const GRAVITY: f32 = 18.0;
pub const JUMP_SPEED: f32 = 6.8;
#[allow(dead_code)]
pub const BASE_MOVE_SPEED: f32 = 5.5;
#[allow(dead_code)]
pub const SPRINT_MULT: f32 = 2.0;

pub const MAX_ARROW_VERTICES: usize = 128;
pub const MAX_OUTLINE_VERTICES: usize = 128;
pub const MAX_CYLINDER_INSTANCES: usize = 64;
pub const MAX_DOT_INSTANCES: usize = 64;
pub const MSAA_SAMPLE_COUNT: u32 = 4;

// Mezza cupola schiacciata: diametro = 90% del lato del piano (90 m -> raggio 45 m)
pub const DOME_RADIUS_XZ: f32 = 50.0 * 0.90;
pub const DOME_HEIGHT_Y: f32 = DOME_RADIUS_XZ * 0.35;

pub const MIN_PITCH_RAD: f32 = 3.0 * std::f32::consts::PI / 180.0;
pub const MAX_PITCH_RAD: f32 = 98.0 * std::f32::consts::PI / 180.0;
pub const MIN_NOSE_PITCH_RAD: f32 = 0.0;
pub const MAX_NOSE_PITCH_RAD: f32 = 89.0 * std::f32::consts::PI / 180.0;

pub fn state_json_path() -> PathBuf {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("rust_joystick_state.json")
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
pub fn default_true() -> bool {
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
pub fn default_speed_pct() -> f32 {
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
pub fn default_sphere_alpha_pct() -> f32 {
    100.0
}

#[derive(Serialize, Deserialize)]
pub struct SavedState {
    pub player_pos: [f32; 3],
    pub player_facing_yaw: f32,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_distance: f32,
    pub first_person: bool,
    #[serde(default)]
    pub swap_sticks: bool,
    #[serde(default)]
    pub invert_cannon_y: bool,
    #[serde(default = "default_true")]
    pub show_joystick_widget: bool,
    #[serde(default = "default_true")]
    pub show_grid: bool,
    #[serde(default = "default_true")]
    pub show_compass: bool,
    #[serde(default = "default_true")]
    pub show_arrow: bool,
    #[serde(default = "default_speed_pct")]
    pub move_speed_pct: f32,
    #[serde(default = "default_speed_pct")]
    pub rot_speed_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    pub sphere_alpha_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    pub nose_alpha_pct: f32,
    #[serde(default)]
    pub gyro_aim: bool,
}

#[derive(Default)]
pub struct InputState {
    pub forward: bool,
    pub backward: bool,
    pub left: bool,
    pub right: bool,
    pub kb_smooth_x: f32,
    pub pitch_up: bool,
    pub pitch_down: bool,
    pub sprint: bool,
    pub jump_pressed: bool,
    pub fire_pressed: bool,
    pub mouse_left_down: bool,
    pub mouse_middle_down: bool,
    pub mouse_right_down: bool,
    pub last_mouse_pos: Option<(f64, f64)>,
    pub mouse_target_yaw_delta: f32,
    pub mouse_target_pitch_delta: f32,
    pub mouse_target_world_yaw_delta: f32,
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
pub fn smooth_axis(current: f32, target: f32, dt: f32) -> f32 {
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
pub fn step_toward_delta(delta: &mut f32, max_speed: f32, gain: f32, dt: f32) -> f32 {
    if delta.abs() < 1e-4 {
        let step = *delta;
        *delta = 0.0;
        return step;
    }
    let speed = (*delta * gain).clamp(-max_speed, max_speed);
    let mut step = speed * dt;
    if step.abs() > delta.abs() {
        step = *delta;
    }
    *delta -= step;
    step
}

pub struct LaserShot {
    pub pos: Vec3,
    pub dir: Vec3,
    pub speed: f32,
    pub length: f32,
    pub ttl: f32,
}

pub struct DomeHitDot {
    pub pos: Vec3,
    pub ttl: f32,
    pub max_ttl: f32,
}

pub struct PlayerState {
    pub pos: Vec3,
    pub vel_y: f32,
    pub on_ground: bool,
    pub facing_yaw: f32,
    pub nose_pitch: f32,
    pub move_accel_mult: f32,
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
    pub fn nose_dir(&self) -> Vec3 {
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
    pub fn nose_base(&self) -> Vec3 {
        self.pos + Vec3::Y * NOSE_BASE_OFFSET_Y
    }
}

pub struct CameraState {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub distance: f32,
    pub first_person: bool,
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
    pub fn clamp_pitch(&mut self) {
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
    pub fn eye_and_target(&self, player: &PlayerState) -> (Vec3, Vec3) {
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
pub fn ray_hit_dome(origin: Vec3, dir: Vec3) -> Option<(f32, Vec3)> {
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
