use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const TARGET_FPS: u32 = 25;
pub const FRAME_DURATION: Duration = Duration::from_millis(1000 / TARGET_FPS as u64); // 40 ms
pub const ROLLING_WINDOW: usize = 25;

pub const PLAYER_RADIUS: f32 = 0.125;
pub const PLAYER_HALF_HEIGHT: f32 = PLAYER_RADIUS * 0.5;
pub const NOSE_RADIUS: f32 = 0.04;
pub const NOSE_PROTRUSION: f32 = 0.32;
// Altezza asse del cannone inferiore sopra il centro dello scafo + distanza al cannone superiore
pub const NOSE_BASE_OFFSET_Y: f32 =
    PLAYER_HALF_HEIGHT + NOSE_RADIUS * std::f32::consts::FRAC_1_SQRT_2 + 0.008;
pub const CANNON_SPACING_Y: f32 = 0.35; // Distanza verticale tra cannone 1 (sotto) e 2 (sopra) a scala 1x
pub const MAST_RADIUS: f32 = 0.024;
pub const MIN_ZOOM_DIST: f32 = 0.5;
pub const MAX_ZOOM_DIST: f32 = 130.0;
pub const EYE_HEIGHT: f32 = 1.65;
pub const GRAVITY: f32 = 18.0;
pub const JUMP_SPEED: f32 = 6.8;
#[allow(dead_code)]
pub const BASE_MOVE_SPEED: f32 = 5.5;
#[allow(dead_code)]
pub const SPRINT_MULT: f32 = 2.0;

pub const MAX_ARROW_VERTICES: usize = 128;
pub const MAX_OUTLINE_VERTICES: usize = 512;
pub const MAX_CYLINDER_INSTANCES: usize = 96;
pub const MAX_DOT_INSTANCES: usize = 128;
pub const MSAA_SAMPLE_COUNT: u32 = 4;

// Parametri laser, nemici (6 attivi, 3 categorie), barriera protettiva e aggancio automatico
pub const LASER_SPEED: f32 = 38.0;
pub const ENEMY_SPEED: f32 = 0.38; // velocità base di riferimento
pub const MAX_ACTIVE_ENEMIES: usize = 6;
pub const BARRIER_RADIUS: f32 = 4.5;
pub const ENEMY_LOCK_TAN: f32 = 0.66; // ~33.4° (3x) -> ~30 m di raggio aggancio sulla cupola
pub const ENEMY_LOCK_MIN_RADIUS: f32 = 10.5;
pub const ENEMY_HIT_RADIUS: f32 = 0.95;

// Mezza cupola schiacciata: diametro = 90% del lato del piano (90 m -> raggio 45 m)
pub const DOME_RADIUS_XZ: f32 = 50.0 * 0.90;
pub const DOME_HEIGHT_Y: f32 = DOME_RADIUS_XZ * 0.35;

pub const MIN_PITCH_RAD: f32 = 3.0 * std::f32::consts::PI / 180.0;
pub const MAX_PITCH_RAD: f32 = 98.0 * std::f32::consts::PI / 180.0;
pub const MIN_NOSE_PITCH_RAD: f32 = 0.0;
pub const MAX_LOWER_CANNON_PITCH_RAD: f32 = 65.0 * std::f32::consts::PI / 180.0;
pub const MAX_NOSE_PITCH_RAD: f32 = 89.0 * std::f32::consts::PI / 180.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchPhase {
    Idle,
    Running,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlDevice {
    None,
    Joystick1,
    Joystick2,
    Mouse,
    Keyboard,
}

impl ControlDevice {
    pub const ALL: [ControlDevice; 5] = [
        ControlDevice::None,
        ControlDevice::Joystick1,
        ControlDevice::Joystick2,
        ControlDevice::Mouse,
        ControlDevice::Keyboard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ControlDevice::None => "Nessuno",
            ControlDevice::Joystick1 => "Joystick 1",
            ControlDevice::Joystick2 => "Joystick 2",
            ControlDevice::Mouse => "Mouse",
            ControlDevice::Keyboard => "Tastiera",
        }
    }
}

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
pub fn default_turret_scale() -> f32 {
    1.0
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
pub fn default_audio_volume_pct() -> f32 {
    70.0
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
pub fn default_p1_device() -> ControlDevice {
    ControlDevice::Mouse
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
pub fn default_p2_device() -> ControlDevice {
    ControlDevice::Keyboard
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
pub fn default_p2_yaw() -> f32 {
    std::f32::consts::PI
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
pub fn default_match_duration_secs() -> u32 {
    60
}

#[derive(Serialize, Deserialize)]
pub struct SavedState {
    pub player_pos: [f32; 3],
    pub player_facing_yaw: f32,
    #[serde(default = "default_p2_yaw")]
    pub player2_facing_yaw: f32,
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
    #[serde(default = "default_true")]
    pub sight_laser_on: bool,
    #[serde(default = "default_true")]
    pub p2_sight_laser_on: bool,
    #[serde(default = "default_p1_device")]
    pub p1_device: ControlDevice,
    #[serde(default = "default_p2_device")]
    pub p2_device: ControlDevice,
    #[serde(default = "default_true")]
    pub show_barrier_dome: bool,
    #[serde(default = "default_true")]
    pub audio_enabled: bool,
    #[serde(default = "default_audio_volume_pct")]
    pub audio_volume_pct: f32,
    #[serde(default = "default_match_duration_secs")]
    pub match_duration_secs: u32,
    #[serde(default = "default_speed_pct")]
    pub move_speed_pct: f32,
    #[serde(default = "default_speed_pct")]
    pub rot_speed_pct: f32,
    #[serde(default = "default_speed_pct")]
    pub mouse_sens_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    pub sphere_alpha_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    pub nose_alpha_pct: f32,
    #[serde(default = "default_turret_scale")]
    pub turret_scale: f32,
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
    pub kb_smooth_y: f32,
    pub pitch_up: bool,
    pub pitch_down: bool,
    pub sprint: bool,
    pub jump_pressed: bool,
    pub fire_pressed: bool,
    pub fire_held: bool,
    pub mouse_left_down: bool,
    pub mouse_middle_down: bool,
    pub mouse_right_down: bool,
    pub last_mouse_pos: Option<(f64, f64)>,
    pub mouse_aim_dx: f32,
    pub mouse_aim_dy: f32,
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
    pub owner: u8,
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
    pub cannon2_yaw: f32,
    pub cannon2_pitch: f32,
    pub move_accel_mult: f32,
    pub scale: f32,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            pos: Vec3::new(0.0, PLAYER_HALF_HEIGHT, 0.0),
            vel_y: 0.0,
            on_ground: true,
            facing_yaw: 0.0,
            nose_pitch: 0.0,
            cannon2_yaw: std::f32::consts::PI,
            cannon2_pitch: 0.0,
            move_accel_mult: 1.0,
            scale: 1.0,
        }
    }
}

impl PlayerState {
    pub fn radius(&self) -> f32 {
        PLAYER_RADIUS * self.scale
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
    pub fn half_height(&self) -> f32 {
        PLAYER_HALF_HEIGHT * self.scale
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
    pub fn nose_radius(&self) -> f32 {
        NOSE_RADIUS * self.scale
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
    pub fn nose_front_len(&self) -> f32 {
        (PLAYER_RADIUS + NOSE_PROTRUSION) * self.scale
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
    pub fn cannon_yaw(&self, slot: usize) -> f32 {
        if slot == 0 {
            self.facing_yaw
        } else {
            self.cannon2_yaw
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
    pub fn cannon_pitch(&self, slot: usize) -> f32 {
        if slot == 0 {
            self.nose_pitch
        } else {
            self.cannon2_pitch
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
    pub fn max_pitch_for(slot: usize) -> f32 {
        if slot == 0 {
            MAX_LOWER_CANNON_PITCH_RAD
        } else {
            MAX_NOSE_PITCH_RAD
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
    pub fn cannon_dir(&self, slot: usize) -> Vec3 {
        let yaw = self.cannon_yaw(slot);
        let pitch = self.cannon_pitch(slot);
        Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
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
    pub fn cannon_base(&self, slot: usize) -> Vec3 {
        let extra_y = if slot == 0 { 0.0 } else { CANNON_SPACING_Y };
        self.pos + Vec3::Y * ((NOSE_BASE_OFFSET_Y + extra_y) * self.scale)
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
    pub fn cannon_tip(&self, slot: usize) -> Vec3 {
        self.cannon_base(slot) + self.cannon_dir(slot) * self.nose_front_len()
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
    pub fn mast_top(&self) -> Vec3 {
        self.cannon_base(1) + Vec3::Y * (NOSE_RADIUS * 1.35 * self.scale)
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
                player.pos.y - player.radius() + EYE_HEIGHT,
                player.pos.z,
            );
            (eye, eye + forward)
        } else {
            let target = player.pos + Vec3::new(0.0, 0.10 * player.scale, 0.0);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    /// Sfera arancione: più piccola e veloce
    Scout,
    /// Ottaedro (diamante) magenta: bilanciato
    Striker,
    /// Cubo indaco-azzurro: più grande e lento
    Heavy,
}

impl EnemyKind {
    pub fn radius(self) -> f32 {
        match self {
            EnemyKind::Scout => 0.40,
            EnemyKind::Striker => 0.50,
            EnemyKind::Heavy => 0.62,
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
    pub fn speed(self) -> f32 {
        match self {
            EnemyKind::Scout => ENEMY_SPEED * 1.22,
            EnemyKind::Striker => ENEMY_SPEED,
            EnemyKind::Heavy => ENEMY_SPEED * 0.78,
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
    pub fn value(self) -> u32 {
        match self {
            EnemyKind::Scout => 150,
            EnemyKind::Striker => 100,
            EnemyKind::Heavy => 200,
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
    pub fn label(self) -> &'static str {
        match self {
            EnemyKind::Scout => "Sonda",
            EnemyKind::Striker => "Caccia",
            EnemyKind::Heavy => "Corazzato",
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
    pub fn spin_speed(self) -> f32 {
        match self {
            EnemyKind::Scout => 0.0,
            EnemyKind::Striker => 1.5,
            EnemyKind::Heavy => 0.85,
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
    pub fn color_for_far_t(self, far_t: f32) -> [f32; 4] {
        // Più scuro vicino allo schermo (far_t = 0) -> più chiaro lontano (far_t = 1)
        match self {
            EnemyKind::Scout => [
                0.48 + 0.52 * far_t,
                0.22 + 0.62 * far_t,
                0.02 + 0.46 * far_t,
                1.0,
            ],
            EnemyKind::Striker => [
                0.52 + 0.48 * far_t,
                0.10 + 0.48 * far_t,
                0.44 + 0.52 * far_t,
                1.0,
            ],
            EnemyKind::Heavy => [
                0.22 + 0.48 * far_t,
                0.34 + 0.52 * far_t,
                0.60 + 0.40 * far_t,
                1.0,
            ],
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
    pub fn explosion_rgb(self) -> [f32; 3] {
        match self {
            EnemyKind::Scout => [1.0, 0.40, 0.05],
            EnemyKind::Striker => [1.0, 0.25, 0.78],
            EnemyKind::Heavy => [0.45, 0.65, 1.0],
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
    pub fn minimap_rgb(self) -> (u8, u8, u8) {
        match self {
            EnemyKind::Scout => (255, 145, 25),
            EnemyKind::Striker => (240, 85, 220),
            EnemyKind::Heavy => (115, 165, 255),
        }
    }
}

pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub speed: f32,
    pub value: u32,
    pub spin_yaw: f32,
}

pub struct BurstParticle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub color: [f32; 3],
    pub radius: f32,
    pub ttl: f32,
    pub max_ttl: f32,
}

pub struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    pub fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self {
            state: nanos ^ 0xA076_1D64_78BD_642F,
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
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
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
    pub fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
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
    pub fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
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
pub fn spawn_enemy_on_dome(rng: &mut SimpleRng, target_pos: Vec3) -> Enemy {
    let kind = match rng.next_u64() % 3 {
        0 => EnemyKind::Scout,
        1 => EnemyKind::Striker,
        _ => EnemyKind::Heavy,
    };
    let theta = rng.range_f32(0.0, std::f32::consts::TAU);
    let phi = rng.range_f32(10.0_f32.to_radians(), 68.0_f32.to_radians());
    let pos = Vec3::new(
        DOME_RADIUS_XZ * phi.cos() * theta.sin(),
        (DOME_HEIGHT_Y * phi.sin()).max(1.2),
        -DOME_RADIUS_XZ * phi.cos() * theta.cos(),
    );
    let speed = kind.speed();
    let dir = (target_pos - pos).normalize_or_zero();
    Enemy {
        kind,
        pos,
        vel: dir * speed,
        radius: kind.radius(),
        speed,
        value: kind.value(),
        spin_yaw: rng.range_f32(0.0, std::f32::consts::TAU),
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
pub fn find_locked_enemy(origin: Vec3, dir: Vec3, enemies: &[Enemy]) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, enemy) in enemies.iter().enumerate() {
        let to_enemy = enemy.pos - origin;
        let proj = to_enemy.dot(dir);
        if proj <= 0.1 {
            continue;
        }
        let perp = (to_enemy - dir * proj).length();
        let lock_r = (proj * ENEMY_LOCK_TAN).max(ENEMY_LOCK_MIN_RADIUS);
        if perp <= lock_r {
            let score = perp / proj.max(0.1);
            if best.is_none_or(|(_, best_score)| score < best_score) {
                best = Some((i, score));
            }
        }
    }
    best.map(|(i, _)| i)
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
pub fn segment_hits_sphere(a: Vec3, b: Vec3, center: Vec3, radius: f32) -> bool {
    let ab = b - a;
    let len_sq = ab.length_squared();
    let closest = if len_sq < 1e-8 {
        a
    } else {
        let t = ((center - a).dot(ab) / len_sq).clamp(0.0, 1.0);
        a + ab * t
    };
    (center - closest).length_squared() <= radius * radius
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
pub fn spawn_disintegration_burst(
    rng: &mut SimpleRng,
    center: Vec3,
    color: [f32; 3],
    count: usize,
) -> Vec<BurstParticle> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let theta = rng.range_f32(0.0, std::f32::consts::TAU);
        let z = rng.range_f32(-0.6, 1.0);
        let r = (1.0 - z * z).max(0.0).sqrt();
        let dir = Vec3::new(r * theta.cos(), z.abs() * 0.7 + 0.15, r * theta.sin()).normalize();
        let speed = rng.range_f32(2.5, 8.5);
        let ttl = rng.range_f32(0.45, 0.85);
        out.push(BurstParticle {
            pos: center,
            vel: dir * speed,
            color,
            radius: rng.range_f32(0.14, 0.28),
            ttl,
            max_ttl: ttl,
        });
    }
    out
}
