use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::enemies::EnemyOptions;
use crate::haptics::HapticsOptions;

pub const APP_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
pub const TARGET_FPS: u32 = 25;
pub const FRAME_DURATION: Duration = Duration::from_millis(1000 / TARGET_FPS as u64); // 40 ms
pub const ROLLING_WINDOW: usize = 25;

pub const PLAYER_RADIUS: f32 = 0.125;
pub const PLAYER_HALF_HEIGHT: f32 = PLAYER_RADIUS * 0.5;
pub const NOSE_RADIUS: f32 = 0.04;
pub const NOSE_PROTRUSION: f32 = 0.32;
// Altezza asse del cannone inferiore sopra il centro dello scafo + distanza al cannone superiore (+40%)
pub const NOSE_BASE_OFFSET_Y: f32 =
    (PLAYER_HALF_HEIGHT + NOSE_RADIUS * std::f32::consts::FRAC_1_SQRT_2 + 0.008) * 1.40;
pub const CANNON_SPACING_Y: f32 = 0.35 * 1.40; // Distanza verticale tra cannone 1 (sotto) e 2 (sopra) a scala 1x (+40%)
pub const MAST_RADIUS: f32 = 0.024;
// Costanti di aggancio delle mesh 3D `torretta` e `cannone` esportate da RUST-TEXTURE
pub const TURRET_MESH_UNIT_SCALE: f32 = 0.18; // a scala slider 3.6x -> ~0.65 (altezza ~2.83 m, base ~1.63 m)
pub const TURRET_MOUNT_LOW_Y: f32 = 1.65; // collare 360° inferiore in torretta/object.json
pub const TURRET_MOUNT_HIGH_Y: f32 = 4.35; // collare 360° superiore in torretta/object.json
pub const CANNON_MUZZLE_Z: f32 = 2.06; // distanza pivot -> volata in cannone/object.json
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
pub const MAX_AIM_GUIDE_VERTICES: usize = 256;
pub const MAX_OUTLINE_VERTICES: usize = 8192;
pub const MAX_HEX_FILL_VERTICES: usize = 4608;
pub const MAX_CYLINDER_INSTANCES: usize = 96;
pub const MAX_DOT_INSTANCES: usize = 256;
pub const MAX_ENEMY_INSTANCES: usize = 128;
pub const MSAA_SAMPLE_COUNT: u32 = 4;

// Parametri laser, nemici (3 categorie), barriera protettiva e aggancio automatico
pub const LASER_SPEED: f32 = 152.0;
pub const ENEMY_SPEED: f32 = 0.38; // velocità base di riferimento
pub const MAX_ACTIVE_ENEMIES: usize = 3;
pub const BARRIER_RADIUS: f32 = 4.5;
pub const ENEMY_LOCK_TAN: f32 = 0.2475; // ~13.9° (base 2x) -> ~11 m di raggio diagonale quadrato/piramide sulla cupola
pub const ENEMY_LOCK_MIN_HALF_SIDE: f32 = 1.90; // Semi-lato minimo vicino alla cupola interna (base 2x)
pub const ENEMY_HIT_RADIUS: f32 = 0.95;

// Cupola esterna: diametro = 90% del lato del piano (90 m -> raggio 45 m), altezza 65% del raggio (~29.25 m)
pub const DOME_RADIUS_XZ: f32 = 50.0 * 0.90;
pub const DOME_HEIGHT_Y: f32 = DOME_RADIUS_XZ * 0.65;

// Sfera universo esterna: diametro base 200 m (doppio del piano quadrato 100×100 m -> raggio base 100 m)
pub const UNIVERSE_BASE_RADIUS: f32 = 100.0;
pub const UNIVERSE_STAR_COUNT: usize = 280;
pub const MAX_UNIVERSE_STARS: usize = 512;

pub const MIN_PITCH_RAD: f32 = -15.0 * std::f32::consts::PI / 180.0;
pub const MAX_PITCH_RAD: f32 = 90.0 * std::f32::consts::PI / 180.0;
pub const MIN_NOSE_PITCH_RAD: f32 = -20.0 * std::f32::consts::PI / 180.0;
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
    3.6
}

pub fn default_use_turret_mesh() -> bool {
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
    ControlDevice::Joystick1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShotSound {
    Laser,
    MachineGun,
    Pistol,
    Rifle,
    Whistle,
    Plasma,
}

impl ShotSound {
    pub const ALL: [ShotSound; 6] = [
        ShotSound::Laser,
        ShotSound::MachineGun,
        ShotSound::Pistol,
        ShotSound::Rifle,
        ShotSound::Whistle,
        ShotSound::Plasma,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShotSound::Laser => "Laser (tsium)",
            ShotSound::MachineGun => "Mitragliatrice",
            ShotSound::Pistol => "Pistola",
            ShotSound::Rifle => "Fucile",
            ShotSound::Whistle => "Sibilo",
            ShotSound::Plasma => "Plasma",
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
pub fn default_p1_shot_sound() -> ShotSound {
    ShotSound::Laser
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
pub fn default_p2_shot_sound() -> ShotSound {
    ShotSound::MachineGun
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
    600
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
pub fn default_burst_count() -> u8 {
    1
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
pub fn default_scan_scale() -> u8 {
    1
}

//--------------------------------------
//
//blk
//--------------------------------------
pub fn default_multishot() -> u8 {
    0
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
pub fn default_match_total_enemies() -> u32 {
    500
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
pub fn default_max_concurrent_enemies() -> u32 {
    MAX_ACTIVE_ENEMIES as u32
}

//--------------------------------------
//
//blk
//--------------------------------------
pub fn default_enemy_speed_mult() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WindowRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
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
    #[serde(default)]
    pub rotate_turret_with_world: bool,
    #[serde(default = "default_true")]
    pub show_joystick_widget: bool,
    #[serde(default = "default_true")]
    pub show_grid: bool,
    #[serde(default = "default_true")]
    pub show_compass: bool,
    #[serde(default = "default_true")]
    pub show_minimap: bool,
    #[serde(default = "default_true")]
    pub show_arrow: bool,
    #[serde(default = "default_true")]
    pub p1_enabled: bool,
    #[serde(default = "default_true")]
    pub p2_enabled: bool,
    #[serde(default)]
    pub p1_auto: bool,
    #[serde(default)]
    pub p2_auto: bool,
    #[serde(default)]
    pub p1_sniffer: bool,
    #[serde(default)]
    pub p2_sniffer: bool,
    #[serde(default)]
    pub p1_auto_elevation: bool,
    #[serde(default)]
    pub p2_auto_elevation: bool,
    #[serde(default = "default_true")]
    pub sight_laser_on: bool,
    #[serde(default = "default_true")]
    pub p2_sight_laser_on: bool,
    #[serde(default = "default_p1_device")]
    pub p1_device: ControlDevice,
    #[serde(default = "default_p2_device")]
    pub p2_device: ControlDevice,
    #[serde(default = "default_burst_count")]
    pub p1_burst_count: u8,
    #[serde(default = "default_burst_count")]
    pub p2_burst_count: u8,
    #[serde(default = "default_scan_scale")]
    pub p1_scan_scale: u8,
    #[serde(default = "default_scan_scale")]
    pub p2_scan_scale: u8,
    #[serde(default = "default_multishot")]
    pub p1_multishot: u8,
    #[serde(default = "default_multishot")]
    pub p2_multishot: u8,
    #[serde(default = "default_true")]
    pub show_outer_dome: bool,
    #[serde(default = "default_true")]
    pub show_barrier_dome: bool,
    #[serde(default = "default_true")]
    pub show_outer_wire: bool,
    #[serde(default = "default_true")]
    pub show_barrier_wire: bool,
    #[serde(default = "default_true")]
    pub cull_outer_wire_back: bool,
    #[serde(default = "default_true")]
    pub cull_barrier_wire_back: bool,
    #[serde(default)]
    pub ground_terrain: u8,
    #[serde(default = "default_true")]
    pub show_enemy_droplines: bool,
    #[serde(default = "default_true")]
    pub show_aim_arc_guides: bool,
    #[serde(default = "default_true")]
    pub depth_lighting_fog: bool,
    #[serde(default)]
    pub hide_scan_on_lock: bool,
    #[serde(default = "default_true")]
    pub show_scan_tunnel: bool,
    #[serde(default = "default_true")]
    pub show_scan_target_slice: bool,
    #[serde(default = "default_true")]
    pub audio_enabled: bool,
    #[serde(default = "default_true")]
    pub audio_laser_enabled: bool,
    #[serde(default = "default_p1_shot_sound")]
    pub p1_shot_sound: ShotSound,
    #[serde(default = "default_p2_shot_sound")]
    pub p2_shot_sound: ShotSound,
    #[serde(default = "default_true")]
    pub audio_hit_enabled: bool,
    #[serde(default = "default_true")]
    pub audio_barrier_enabled: bool,
    #[serde(default = "default_audio_volume_pct")]
    pub audio_volume_pct: f32,
    #[serde(default = "default_match_duration_secs")]
    pub match_duration_secs: u32,
    #[serde(default)]
    pub continuous_mode: bool,
    #[serde(default = "default_match_total_enemies")]
    pub match_total_enemies: u32,
    #[serde(default = "default_max_concurrent_enemies")]
    pub max_concurrent_enemies: u32,
    #[serde(default = "default_enemy_speed_mult")]
    pub enemy_speed_mult: f32,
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
    #[serde(default = "default_use_turret_mesh")]
    pub use_turret_mesh: bool,
    #[serde(default)]
    pub turret_mesh_mh: bool,
    #[serde(default)]
    pub gyro_aim: bool,
    #[serde(default)]
    pub game_window_rect: Option<WindowRect>,
    #[serde(default)]
    pub hud_window_rect: Option<WindowRect>,
    #[serde(default)]
    pub saved_enemies: Vec<SavedEnemy>,
    #[serde(default)]
    pub enemies_spawned_total: u32,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub enemy_options: EnemyOptions,
    #[serde(default)]
    pub haptics_options: HapticsOptions,
    #[serde(default = "default_true")]
    pub show_universe: bool,
    #[serde(default = "default_true")]
    pub universe_twinkle: bool,
    #[serde(default)]
    pub universe_stars: Vec<UniverseStar>,
}

impl SavedState {
    /// Setup completo di default usato al primo avvio (nessun JSON presente)
    /// e dal pulsante "Simula primo avvio".
    pub fn first_launch_default() -> Self {
        Self {
            player_pos: [0.0, PLAYER_HALF_HEIGHT * 10.0, 0.0],
            player_facing_yaw: -4.3903685,
            player2_facing_yaw: -3.013791,
            camera_yaw: 1.6363887,
            camera_pitch: 0.76582247,
            camera_distance: 33.73425,
            first_person: false,
            swap_sticks: false,
            invert_cannon_y: false,
            rotate_turret_with_world: true,
            show_joystick_widget: true,
            show_grid: false,
            show_compass: false,
            show_minimap: true,
            show_arrow: false,
            p1_enabled: false,
            p2_enabled: true,
            p1_auto: false,
            p2_auto: false,
            p1_sniffer: false,
            p2_sniffer: false,
            p1_auto_elevation: false,
            p2_auto_elevation: true,
            sight_laser_on: true,
            p2_sight_laser_on: true,
            p1_device: ControlDevice::Mouse,
            p2_device: ControlDevice::Joystick1,
            p1_burst_count: 1,
            p2_burst_count: 1,
            p1_scan_scale: 1,
            p2_scan_scale: 1,
            p1_multishot: 0,
            p2_multishot: 0,
            show_outer_dome: false,
            show_barrier_dome: false,
            show_outer_wire: false,
            show_barrier_wire: true,
            cull_outer_wire_back: true,
            cull_barrier_wire_back: true,
            ground_terrain: 0,
            show_enemy_droplines: true,
            show_aim_arc_guides: true,
            depth_lighting_fog: true,
            hide_scan_on_lock: true,
            show_scan_tunnel: false,
            show_scan_target_slice: false,
            audio_enabled: true,
            audio_laser_enabled: true,
            p1_shot_sound: ShotSound::Laser,
            p2_shot_sound: ShotSound::MachineGun,
            audio_hit_enabled: true,
            audio_barrier_enabled: true,
            audio_volume_pct: 70.0,
            match_duration_secs: 600,
            continuous_mode: false,
            match_total_enemies: 500,
            max_concurrent_enemies: 3,
            enemy_speed_mult: 3.0,
            move_speed_pct: 100.0,
            rot_speed_pct: 100.0,
            mouse_sens_pct: 100.0,
            sphere_alpha_pct: 100.0,
            nose_alpha_pct: 100.0,
            turret_scale: 10.0,
            use_turret_mesh: true,
            turret_mesh_mh: false,
            gyro_aim: false,
            game_window_rect: None,
            hud_window_rect: None,
            saved_enemies: Vec::new(),
            enemies_spawned_total: 0,
            paused: false,
            enemy_options: EnemyOptions {
                show_turret_lines: false,
                toxic_trails_enabled: false,
                toxic_trails_max_emitters: 3,
                striker_trails_enabled: true,
                striker_trails_max_emitters: 3,
                use_scout_mesh: true,
                scout_mesh_mh: false,
                scout_mesh_scale: 3.0,
                use_striker_mesh: true,
                striker_mesh_mh: false,
                striker_mesh_scale: 3.0,
                use_heavy_mesh: true,
                heavy_mesh_mh: false,
                heavy_mesh_scale: 3.0,
            },
            haptics_options: HapticsOptions::default(),
            show_universe: true,
            universe_twinkle: true,
            universe_stars: Vec::new(),
        }
    }
}

fn default_star_brightness() -> f32 {
    0.85
}

/// Stella ancorata alla sfera universo in coordinate mondo (Nord = -Z, Est = +X, Alto = +Y).
/// `is_star_shape`: `false` = pallino, `true` = stellina a 4 punte.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniverseStar {
    pub dir: [f32; 3],
    pub color: [f32; 3],
    pub size: f32,
    #[serde(default = "default_star_brightness")]
    pub brightness: f32,
    #[serde(default)]
    pub is_star_shape: bool,
    #[serde(default)]
    pub twinkle_phase: f32,
    #[serde(default)]
    pub twinkle_speed: f32,
    #[serde(default)]
    pub spike_angle: f32,
}

/// Genera un insieme rado e uniforme di stelle sull'intera sfera universo (bianche, gialle,
/// arancioni, rosse, azzurro scuro), mescolando pallini (~58%) e stelline a 4 punte (~42%),
/// con orientamento coerente col Nord (-Z) del piano.
pub fn generate_universe_stars(rng: &mut SimpleRng, count: usize) -> Vec<UniverseStar> {
    let n = count.min(MAX_UNIVERSE_STARS);
    let mut stars = Vec::with_capacity(n);
    for _ in 0..n {
        // Distribuzione uniforme sulla sfera (nessun addensamento ai poli)
        let y = rng.range_f32(-1.0, 1.0);
        let theta = rng.range_f32(0.0, std::f32::consts::TAU);
        let r_xz = (1.0 - y * y).max(0.0).sqrt();
        let dir = Vec3::new(r_xz * theta.cos(), y, r_xz * theta.sin()).normalize_or_zero();
        let dir_arr = if dir.length_squared() > 0.5 {
            dir.to_array()
        } else {
            [0.0, 1.0, 0.0]
        };

        // Colori in spazio lineare (per resa nitida su surface sRGB):
        // bianco, giallo, arancione, rosso, azzurro scuro
        let roll = rng.next_f32();
        let color = if roll < 0.34 {
            // Bianca
            let w = rng.range_f32(0.88, 1.0);
            [w, w * rng.range_f32(0.96, 1.0), 1.0]
        } else if roll < 0.58 {
            // Gialla
            [1.0, rng.range_f32(0.68, 0.84), rng.range_f32(0.10, 0.22)]
        } else if roll < 0.74 {
            // Arancione
            [rng.range_f32(0.92, 1.0), rng.range_f32(0.22, 0.34), rng.range_f32(0.02, 0.05)]
        } else if roll < 0.87 {
            // Rossa
            [rng.range_f32(0.85, 1.0), rng.range_f32(0.05, 0.11), rng.range_f32(0.03, 0.07)]
        } else {
            // Azzurro scuro
            [rng.range_f32(0.03, 0.07), rng.range_f32(0.13, 0.22), rng.range_f32(0.65, 0.86)]
        };

        // Mix pallino (~58%) e stellina a 4 punte (~42%) + parametri di baluginio dolce
        let is_star_shape = rng.next_f32() < 0.42;
        let size = if is_star_shape {
            rng.range_f32(0.0014, 0.0028)
        } else {
            rng.range_f32(0.0012, 0.0024)
        };
        let brightness = rng.range_f32(0.62, 1.0);
        let twinkle_phase = rng.range_f32(0.0, std::f32::consts::TAU);
        let twinkle_speed = rng.range_f32(1.1, 3.6);
        let spike_angle = rng.range_f32(0.0, std::f32::consts::FRAC_PI_2);
        stars.push(UniverseStar {
            dir: dir_arr,
            color,
            size,
            brightness,
            is_star_shape,
            twinkle_phase,
            twinkle_speed,
            spike_angle,
        });
    }
    stars
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedEnemy {
    pub id: u64,
    pub kind: EnemyKind,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub radius: f32,
    pub speed: f32,
    pub value: u32,
    pub spin_yaw: f32,
    pub weave_time: f32,
    pub weave_phase_h: f32,
    pub weave_phase_v: f32,
    pub weave_freq_h: f32,
    pub weave_freq_v: f32,
    pub weave_amp_h: f32,
    pub weave_amp_v: f32,
    #[serde(default)]
    pub hp: u8,
}

impl SavedEnemy {
    pub fn from_enemy(e: &Enemy) -> Self {
        Self {
            id: e.id,
            kind: e.kind,
            pos: e.pos.to_array(),
            vel: e.vel.to_array(),
            radius: e.radius,
            speed: e.speed,
            value: e.value,
            spin_yaw: e.spin_yaw,
            weave_time: e.weave_time,
            weave_phase_h: e.weave_phase_h,
            weave_phase_v: e.weave_phase_v,
            weave_freq_h: e.weave_freq_h,
            weave_freq_v: e.weave_freq_v,
            weave_amp_h: e.weave_amp_h,
            weave_amp_v: e.weave_amp_v,
            hp: e.hp,
        }
    }

    pub fn into_enemy(self) -> Enemy {
        let pos = Vec3::from_array(self.pos);
        let max_hp = self.kind.max_hp();
        let hp = if self.hp == 0 {
            max_hp
        } else {
            self.hp.min(max_hp)
        };
        Enemy {
            id: self.id,
            kind: self.kind,
            pos,
            vel: Vec3::from_array(self.vel),
            radius: self.radius,
            speed: self.speed,
            value: self.value,
            hp,
            hit_flash: 0.0,
            spin_yaw: self.spin_yaw,
            weave_time: self.weave_time,
            weave_phase_h: self.weave_phase_h,
            weave_phase_v: self.weave_phase_v,
            weave_freq_h: self.weave_freq_h,
            weave_freq_v: self.weave_freq_v,
            weave_amp_h: self.weave_amp_h,
            weave_amp_v: self.weave_amp_v,
            radar_blip_alpha: 0.0,
            radar_blip_pos: pos,
        }
    }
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
    pub mouse_fire_pressed: bool,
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
    pub use_turret_mesh: bool,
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
            use_turret_mesh: default_use_turret_mesh(),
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
    pub fn turret_ground_origin(&self) -> Vec3 {
        self.pos - Vec3::Y * self.half_height()
    }

    pub fn turret_mesh_scale(&self) -> f32 {
        TURRET_MESH_UNIT_SCALE * self.scale
    }

    pub fn nose_front_len(&self) -> f32 {
        if self.use_turret_mesh {
            CANNON_MUZZLE_Z * self.turret_mesh_scale()
        } else {
            (PLAYER_RADIUS + NOSE_PROTRUSION) * self.scale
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
        if self.use_turret_mesh {
            let mount_y = if slot == 0 {
                TURRET_MOUNT_LOW_Y
            } else {
                TURRET_MOUNT_HIGH_Y
            };
            self.turret_ground_origin() + Vec3::Y * (mount_y * self.turret_mesh_scale())
        } else {
            let extra_y = if slot == 0 { 0.0 } else { CANNON_SPACING_Y };
            self.pos + Vec3::Y * ((NOSE_BASE_OFFSET_Y + extra_y) * self.scale)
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
    pub fn mast_top_for(&self, top_slot: usize) -> Vec3 {
        self.cannon_base(top_slot) + Vec3::Y * (NOSE_RADIUS * 1.35 * self.scale)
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
    /// Verifica che le due canne (cannone inferiore e superiore) non si sovrappongano in 3D.
    pub fn cannons_clear(yaw0: f32, pitch0: f32, yaw1: f32, pitch1: f32) -> bool {
        let dir0 = Vec3::new(
            yaw0.sin() * pitch0.cos(),
            pitch0.sin(),
            -yaw0.cos() * pitch0.cos(),
        );
        let dir1 = Vec3::new(
            yaw1.sin() * pitch1.cos(),
            pitch1.sin(),
            -yaw1.cos() * pitch1.cos(),
        );
        let base0 = Vec3::new(0.0, NOSE_BASE_OFFSET_Y, 0.0);
        let base1 = Vec3::new(0.0, NOSE_BASE_OFFSET_Y + CANNON_SPACING_Y, 0.0);
        let rear = PLAYER_RADIUS + 0.04;
        let front = PLAYER_RADIUS + NOSE_PROTRUSION;

        let s0 = base0 - dir0 * rear;
        let t0 = base0 + dir0 * front;
        let s1 = base1 - dir1 * rear;
        let t1 = base1 + dir1 * front;

        let min_clear = NOSE_RADIUS * 2.0;
        segment_segment_dist_sq(s0, t0, s1, t1) >= min_clear * min_clear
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
    /// Applica il nuovo orientamento (yaw, pitch) al cannone `slot` impedendo la sovrapposizione con l'altro (se attivo).
    pub fn apply_cannon_aim(
        &mut self,
        slot: usize,
        target_yaw: f32,
        target_pitch: f32,
        other_enabled: bool,
    ) {
        let clamped_pitch = target_pitch.clamp(MIN_NOSE_PITCH_RAD, Self::max_pitch_for(slot));
        let (final_yaw, final_pitch) = if !other_enabled {
            (target_yaw, clamped_pitch)
        } else {
            let (old_yaw, old_pitch) = (self.cannon_yaw(slot), self.cannon_pitch(slot));
            let (other_yaw, other_pitch) =
                (self.cannon_yaw(1 - slot), self.cannon_pitch(1 - slot));

            let is_clear = |y: f32, p: f32| {
                if slot == 0 {
                    Self::cannons_clear(y, p, other_yaw, other_pitch)
                } else {
                    Self::cannons_clear(other_yaw, other_pitch, y, p)
                }
            };

            if is_clear(target_yaw, clamped_pitch) {
                (target_yaw, clamped_pitch)
            } else if is_clear(target_yaw, old_pitch) {
                (target_yaw, old_pitch)
            } else if is_clear(old_yaw, clamped_pitch) {
                (old_yaw, clamped_pitch)
            } else {
                (old_yaw, old_pitch)
            }
        };

        if slot == 0 {
            self.facing_yaw = final_yaw;
            self.nose_pitch = final_pitch;
        } else {
            self.cannon2_yaw = final_yaw;
            self.cannon2_pitch = final_pitch;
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
fn segment_segment_dist_sq(p1: Vec3, q1: Vec3, p2: Vec3, q2: Vec3) -> f32 {
    let d1 = q1 - p1;
    let d2 = q2 - p2;
    let r = p1 - p2;
    let a = d1.dot(d1);
    let e = d2.dot(d2);
    let f = d2.dot(r);

    let (s, t) = if a <= 1e-8 && e <= 1e-8 {
        (0.0, 0.0)
    } else if a <= 1e-8 {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= 1e-8 {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom != 0.0 {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };

    let c1 = p1 + d1 * s;
    let c2 = p2 + d2 * t;
    (c1 - c2).length_squared()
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
            yaw: -0.7988736,
            pitch: 0.8601597,
            roll: 0.0,
            distance: 90.47695,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
        // Più veloci i più piccoli (Sonda), più lenti i più grandi (Corazzato)
        match self {
            EnemyKind::Scout => ENEMY_SPEED * 1.65,
            EnemyKind::Striker => ENEMY_SPEED,
            EnemyKind::Heavy => ENEMY_SPEED * 0.58,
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
    pub fn base_color(self) -> [f32; 4] {
        // Colore fisso normale per categoria (nessuna variazione legata a distanza o nebbia)
        match self {
            EnemyKind::Scout => [0.76, 0.30, 0.03, 1.0], // Arancione scuro
            EnemyKind::Striker => [0.72, 0.16, 0.66, 1.0],
            EnemyKind::Heavy => [0.20, 0.44, 0.78, 1.0],
        }
    }

    pub fn captured_color(self) -> [f32; 4] {
        // Stessa colorazione normale, giusto un po' più luminosa quando catturato nel cono
        match self {
            EnemyKind::Scout => [0.88, 0.37, 0.05, 1.0],
            EnemyKind::Striker => [0.88, 0.24, 0.82, 1.0],
            EnemyKind::Heavy => [0.28, 0.58, 0.94, 1.0],
        }
    }

    pub fn primary_color(self) -> [f32; 4] {
        // Stessa colorazione normale leggermente più luminosa per il bersaglio primario agganciato
        match self {
            EnemyKind::Scout => [0.96, 0.44, 0.08, 1.0],
            EnemyKind::Striker => [0.98, 0.34, 0.92, 1.0],
            EnemyKind::Heavy => [0.38, 0.68, 1.0, 1.0],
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
            EnemyKind::Scout => [0.92, 0.38, 0.05],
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
    /// Colpi a segno necessari per abbattere questa categoria:
    /// Sonda = 1, Caccia = 2, Corazzato = 4.
    pub fn max_hp(self) -> u8 {
        match self {
            EnemyKind::Scout => 1,
            EnemyKind::Striker => 2,
            EnemyKind::Heavy => 4,
        }
    }

    /// Estrazione casuale pesata con proporzione media 6 : 3 : 1:
    /// - Sonde (`Scout`): 60% (base)
    /// - Caccia (`Striker`): 30% (metà delle sonde)
    /// - Corazzate (`Heavy`): 10% (un sesto delle sonde)
    pub fn sample_weighted(rng: &mut SimpleRng) -> Self {
        match (rng.next_u64() >> 32) % 10 {
            0..=5 => EnemyKind::Scout,
            6..=8 => EnemyKind::Striker,
            _ => EnemyKind::Heavy,
        }
    }

    pub fn minimap_rgb(self) -> (u8, u8, u8) {
        match self {
            EnemyKind::Scout => (194, 77, 8),
            EnemyKind::Striker => (184, 41, 168),
            EnemyKind::Heavy => (51, 112, 199),
        }
    }

    pub fn minimap_captured_rgb(self, primary: bool) -> (u8, u8, u8) {
        if primary {
            match self {
                EnemyKind::Scout => (248, 120, 26),
                EnemyKind::Striker => (250, 92, 235),
                EnemyKind::Heavy => (98, 174, 255),
            }
        } else {
            match self {
                EnemyKind::Scout => (224, 96, 14),
                EnemyKind::Striker => (224, 62, 209),
                EnemyKind::Heavy => (72, 148, 240),
            }
        }
    }
}

pub struct Enemy {
    pub id: u64,
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub speed: f32,
    pub value: u32,
    pub hp: u8,
    pub hit_flash: f32,
    pub spin_yaw: f32,
    pub weave_time: f32,
    pub weave_phase_h: f32,
    pub weave_phase_v: f32,
    pub weave_freq_h: f32,
    pub weave_freq_v: f32,
    pub weave_amp_h: f32,
    pub weave_amp_v: f32,
    pub radar_blip_alpha: f32,
    pub radar_blip_pos: Vec3,
}

impl Enemy {
    /// Grado di "bruciacchiatura" (`0.0..=1.0`) proporzionale ai colpi già incassati:
    /// 0 colpi -> `0.0`, 1/4 -> `~0.34`, 1/2 o 2/4 -> `~0.63`, 3/4 -> `~0.93`.
    pub fn scorch_factor(&self) -> f32 {
        let max_hp = self.kind.max_hp().max(1);
        let hits_taken = max_hp.saturating_sub(self.hp.min(max_hp));
        if hits_taken == 0 {
            0.0
        } else {
            let frac = hits_taken as f32 / max_hp as f32;
            (frac * 1.18 + 0.04).clamp(0.0, 0.95)
        }
    }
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
pub fn spawn_enemy_on_dome(rng: &mut SimpleRng, target_pos: Vec3, id: u64) -> Enemy {
    let kind = EnemyKind::sample_weighted(rng);
    let theta = rng.range_f32(0.0, std::f32::consts::TAU);
    let phi = rng.range_f32(10.0_f32.to_radians(), 68.0_f32.to_radians());
    let pos = Vec3::new(
        DOME_RADIUS_XZ * phi.cos() * theta.sin(),
        (DOME_HEIGHT_Y * phi.sin()).max(1.2),
        -DOME_RADIUS_XZ * phi.cos() * theta.cos(),
    );
    // Piccola variazione casuale (±12%) sulla velocità di ogni singolo nemico
    let speed = kind.speed() * rng.range_f32(0.88, 1.12);
    let (weave_amp_h, weave_freq_h) = match kind {
        EnemyKind::Scout => (rng.range_f32(0.62, 0.92), rng.range_f32(0.45, 0.68)),
        EnemyKind::Striker => (rng.range_f32(0.45, 0.72), rng.range_f32(0.32, 0.50)),
        EnemyKind::Heavy => (rng.range_f32(0.28, 0.46), rng.range_f32(0.22, 0.34)),
    };
    let weave_amp_v = weave_amp_h * rng.range_f32(0.35, 0.55);
    let weave_freq_v = weave_freq_h * rng.range_f32(0.72, 1.28);
    let dir = (target_pos - pos).normalize_or_zero();
    Enemy {
        id,
        kind,
        pos,
        vel: dir * speed,
        radius: kind.radius(),
        speed,
        value: kind.value(),
        hp: kind.max_hp(),
        hit_flash: 0.0,
        spin_yaw: rng.range_f32(0.0, std::f32::consts::TAU),
        weave_time: 0.0,
        weave_phase_h: rng.range_f32(0.0, std::f32::consts::TAU),
        weave_phase_v: rng.range_f32(0.0, std::f32::consts::TAU),
        weave_freq_h,
        weave_freq_v,
        weave_amp_h,
        weave_amp_v,
        radar_blip_alpha: 0.0,
        radar_blip_pos: pos,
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
/// Restituisce la base ortonormale `(right, up)` coerente con il quadrato/piramide di scansione.
pub fn cannon_aim_basis(dir: Vec3) -> (Vec3, Vec3) {
    let up_ref = if dir.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
    let right_d = dir.cross(up_ref).normalize_or_zero();
    let up_d = right_d.cross(dir).normalize_or_zero();
    (right_d, up_d)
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
/// Semi-lato della sezione quadrata di intercettazione alla distanza `proj`
/// (con soglia minima ravvicinata così la zona non si restringe troppo vicino alla cupola interna).
pub fn scan_pyramid_half_side(proj: f32, scan_scale: f32) -> f32 {
    let pyr_half = proj * ENEMY_LOCK_TAN * std::f32::consts::FRAC_1_SQRT_2 * scan_scale;
    pyr_half.max(ENEMY_LOCK_MIN_HALF_SIDE * scan_scale)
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
/// Cerca istantaneamente un bersaglio nella fetta meridiana verticale (da orizzontale
/// fino a `max_pitch`) allineata all'azimut/longitudine corrente `yaw` del cannone,
/// usando la stessa semilarghezza laterale dell'area di intercettazione (`scan_scale`).
pub fn find_enemy_on_meridian(
    cannon_base: Vec3,
    yaw: f32,
    max_pitch: f32,
    enemies: &[Enemy],
    scan_scale: f32,
    exclude_idx: Option<usize>,
) -> Option<usize> {
    let horiz_fwd = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
    let horiz_right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
    let mut best: Option<(usize, f32)> = None;

    for (idx, enemy) in enemies.iter().enumerate() {
        if Some(idx) == exclude_idx {
            continue;
        }
        let v = enemy.pos - cannon_base;
        let dist = v.length();
        if dist <= 0.1 {
            continue;
        }
        let fwd = v.x * horiz_fwd.x + v.z * horiz_fwd.z;
        let near_zenith = v.y / dist > 0.96;
        if fwd <= 0.05 && !near_zenith {
            continue;
        }
        let pitch = (v.y / dist).clamp(-1.0, 1.0).asin();
        if pitch < MIN_NOSE_PITCH_RAD || pitch > max_pitch {
            continue;
        }
        let lat = (v.x * horiz_right.x + v.z * horiz_right.z).abs();
        let eff_half = scan_pyramid_half_side(dist, scan_scale) + enemy.radius;
        if lat <= eff_half {
            let norm_lat = lat / eff_half.max(1e-4);
            let score = norm_lat + dist * 0.001;
            if best.map(|(_, bs)| score < bs).unwrap_or(true) {
                best = Some((idx, score));
            }
        }
    }
    best.map(|(i, _)| i)
}

/// Restituisce uno score di centratura (`0.0` = centro perfetto, `<= 1.0` = dentro la piramide)
/// se il nemico rientra nella sezione quadrata di intercettazione del cannone.
pub fn enemy_lock_score(
    origin: Vec3,
    dir: Vec3,
    enemy: &Enemy,
    scan_scale: f32,
) -> Option<f32> {
    let (right_d, up_d) = cannon_aim_basis(dir);
    let to_enemy = enemy.pos - origin;
    let proj = to_enemy.dot(dir);
    if proj <= 0.1 {
        return None;
    }
    let lx = to_enemy.dot(right_d).abs();
    let ly = to_enemy.dot(up_d).abs();
    let half_side = scan_pyramid_half_side(proj, scan_scale);
    let eff_half = half_side + enemy.radius;
    if lx <= eff_half && ly <= eff_half {
        Some(lx.max(ly) / eff_half.max(1e-4))
    } else {
        None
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
/// Verifica l'intercettazione nella sezione quadrata alla distanza `proj`, tenendo conto
/// del raggio fisico del bersaglio (aggancia appena il corpo entra nella zona),
/// escludendo opzionalmente un nemico già agganciato dall'altro cannone.
pub fn find_locked_enemy_with_score(
    origin: Vec3,
    dir: Vec3,
    enemies: &[Enemy],
    scan_scale: f32,
    exclude_id: Option<u64>,
) -> Option<(usize, f32)> {
    let (right_d, up_d) = cannon_aim_basis(dir);
    let mut best: Option<(usize, f32)> = None;
    for (i, enemy) in enemies.iter().enumerate() {
        if exclude_id == Some(enemy.id) {
            continue;
        }
        let to_enemy = enemy.pos - origin;
        let proj = to_enemy.dot(dir);
        if proj <= 0.1 {
            continue;
        }
        let lx = to_enemy.dot(right_d).abs();
        let ly = to_enemy.dot(up_d).abs();
        let half_side = scan_pyramid_half_side(proj, scan_scale);
        let eff_half = half_side + enemy.radius;
        if lx <= eff_half && ly <= eff_half {
            let score = lx.max(ly) / eff_half.max(1e-4);
            if best.is_none_or(|(_, best_score)| score < best_score) {
                best = Some((i, score));
            }
        }
    }
    best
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
/// Trova il nemico davanti al cannone angolarmente più vicino all'asse di mira (per la sezione B).
pub fn find_nearest_ahead_enemy(origin: Vec3, dir: Vec3, enemies: &[Enemy]) -> Option<usize> {
    let (right_d, up_d) = cannon_aim_basis(dir);
    let mut best: Option<(usize, f32)> = None;
    for (i, enemy) in enemies.iter().enumerate() {
        let to_enemy = enemy.pos - origin;
        let proj = to_enemy.dot(dir);
        if proj <= 0.1 {
            continue;
        }
        let lx = to_enemy.dot(right_d).abs();
        let ly = to_enemy.dot(up_d).abs();
        let ang_score = lx.max(ly) / proj;
        if best.is_none_or(|(_, best_score)| ang_score < best_score) {
            best = Some((i, ang_score));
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
