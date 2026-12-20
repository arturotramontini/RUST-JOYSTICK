use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

use crate::enemies::EnemyOptions;
use crate::haptics::HapticsOptions;

/// Ampiezza in pixel logici delle 4 bande trasparenti sui bordi della finestra di gioco.
pub const MOUSE_EDGE_BAND_PX: f32 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GameCursorMode {
    #[default]
    #[serde(alias = "Hidden")]
    Default,
    CrosshairOs,
    CustomOs,
    InGame,
}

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
pub const TURRET_MOUNT_LOW_Y: f32 = 2.04; // alzato da 1.65: a 65° la culatta scende di -0.757 -> y=1.283 (sopra i pistoni a 1.235 senza intralciare il cannone superiore)
pub const TURRET_MOUNT_HIGH_Y: f32 = 4.35; // collare 360° superiore in torretta/object.json
pub const CANNON_MUZZLE_Z: f32 = 2.06; // distanza pivot -> volata in cannone/object.json
pub const MIN_ZOOM_DIST: f32 = 0.5;
pub const MAX_ZOOM_DIST: f32 = 500.0;
#[allow(dead_code)]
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
pub const LASER_SPEED_MIN: f32 = 40.0;
pub const LASER_SPEED_MAX: f32 = 600.0;
pub const ENEMY_SPEED: f32 = 0.38; // velocità base di riferimento
pub const MAX_ACTIVE_ENEMIES: usize = 3;
pub const BARRIER_RADIUS: f32 = 4.5;
pub const ENEMY_LOCK_TAN: f32 = 0.2475; // ~13.9° (base 2x) -> ~11 m di raggio diagonale quadrato/piramide sulla cupola
pub const ENEMY_LOCK_MIN_HALF_SIDE: f32 = 1.90; // Semi-lato minimo vicino alla cupola interna (base 2x)
pub const ENEMY_HIT_RADIUS: f32 = 0.95;
/// Moltiplicatore (2×) della zona efficace d'impatto e del cerchio/riquadro magenta
/// in modalità "Nessuna" o "Target" (ricerca manuale senza piramide).
pub const MANUAL_HIT_ZONE_MULT: f32 = 2.0;
/// Moltiplicatore (4×, ovvero doppio rispetto a `MANUAL_HIT_ZONE_MULT`) della cattura
/// del mirino magenta in modalità "Target".
pub const TARGET_CAPTURE_ZONE_MULT: f32 = MANUAL_HIT_ZONE_MULT * 2.0;
/// Valore di `player_scan_scale` per la modalità `Target` (ricerca totalmente manuale,
/// ma una volta che il mirino magenta aggancia il bersaglio lo mantiene in mira
/// fino al rilascio dello sparo o a una brusca variazione di direzione/rotazione).
pub const SCAN_SCALE_TARGET_MODE: u8 = 5;
/// Valore di `player_scan_scale` per la modalità piramide ampia `x10`.
pub const SCAN_SCALE_X10_MODE: u8 = 6;

/// Restituisce `true` se la modalità non usa la piramide di intercettazione (`Nessuna` o `Target`).
pub const fn is_no_pyramid_mode(scan_scale: u8) -> bool {
    scan_scale == 0 || scan_scale == SCAN_SCALE_TARGET_MODE
}

/// Raggio della zona efficace in cui un colpo abbatte/colpisce il bersaglio
/// in modalità senza piramide (`Nessuna` o `Target`).
pub fn manual_effective_hit_radius(enemy_radius: f32) -> f32 {
    (enemy_radius + 0.50).max(ENEMY_HIT_RADIUS) * MANUAL_HIT_ZONE_MULT
}

/// Raggio di cattura del mirino magenta in modalità `Target` (doppio rispetto a `manual_effective_hit_radius`).
pub fn target_capture_radius(enemy_radius: f32) -> f32 {
    (enemy_radius + 0.50).max(ENEMY_HIT_RADIUS) * TARGET_CAPTURE_ZONE_MULT
}

// Cupola esterna: diametro = 90% del lato del piano (90 m -> raggio 45 m), altezza 65% del raggio (~29.25 m)
pub const DOME_RADIUS_XZ: f32 = 50.0 * 0.90;
pub const DOME_HEIGHT_Y: f32 = DOME_RADIUS_XZ * 0.65;
/// Distanza massima di allontanamento in 1ª persona dal centro dell'astronave (4.5× raggio piano/cupola ≈ 202.5 m).
pub const FPS_MAX_PULLBACK_DIST: f32 = DOME_RADIUS_XZ * 4.5;
/// Moltiplicatore dell'angolo massimo di brandeggio cannone in arretramento FPS (1.0 = fino ai bordi laterali della cupola).
pub const FPS_PULLBACK_CONE_SCALE: f32 = 1.0;

// Sfera universo esterna: raggio base 1600 m per contenere comodamente l'avvicinamento/fuga
// degli avversari dallo spazio profondo (~10× il piano = 500..920 m, despawn ~1050 m)
pub const UNIVERSE_BASE_RADIUS: f32 = 1600.0;
pub const UNIVERSE_STAR_COUNT: usize = 280;
pub const MAX_UNIVERSE_STARS: usize = 512;
pub const UNIVERSE_GALAXY_COUNT: usize = 6;
pub const UNIVERSE_NEBULA_COUNT: usize = 5;
pub const MAX_UNIVERSE_DEEPSKY: usize = 32;

// Avvicinamento dallo spazio profondo (~10× il raggio del piano) e distanza di uscita/scomparsa
pub const DEEP_SPAWN_MIN_DIST: f32 = 500.0;
pub const DEEP_SPAWN_MAX_DIST: f32 = 920.0;
pub const DEEP_DESPAWN_DIST: f32 = 1050.0;
/// Raggio di sicurezza attorno all'isola/piano terreno (`±62 m`) per gli avvicinamenti da sotto il piano.
pub const GROUND_ISLAND_CLEAR_R: f32 = 66.5;
/// Numero massimo di Corazzate ammesse contemporaneamente dentro la cupola esterna.
pub const MAX_HEAVIES_IN_DOME: usize = 2;
/// Raggio di pattugliamento orbitale delle Corazzate in attesa (distanza doppia della cupola esterna = 90 m).
pub const HEAVY_ORBIT_RADIUS: f32 = DOME_RADIUS_XZ * 2.0;

pub const MIN_PITCH_RAD: f32 = -90.0 * std::f32::consts::PI / 180.0;
pub const MAX_PITCH_RAD: f32 = 90.0 * std::f32::consts::PI / 180.0;
pub const MIN_NOSE_PITCH_RAD: f32 = -20.0 * std::f32::consts::PI / 180.0;
pub const FPS_PULLBACK_MIN_PITCH_RAD: f32 = -72.0 * std::f32::consts::PI / 180.0;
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
    Trackpad,
    MagicMouse,
}

impl ControlDevice {
    pub const ALL: [ControlDevice; 7] = [
        ControlDevice::None,
        ControlDevice::Joystick1,
        ControlDevice::Joystick2,
        ControlDevice::Mouse,
        ControlDevice::Keyboard,
        ControlDevice::Trackpad,
        ControlDevice::MagicMouse,
    ];

    #[allow(dead_code)]
    pub fn label(self) -> &'static str {
        match self {
            ControlDevice::None => "Nessuno",
            ControlDevice::Joystick1 => "Joystick 1",
            ControlDevice::Joystick2 => "Joystick 2",
            ControlDevice::Mouse => "Mouse",
            ControlDevice::Keyboard => "Tastiera",
            ControlDevice::Trackpad => "Magic Trackpad",
            ControlDevice::MagicMouse => "Magic Mouse",
        }
    }
}

pub const NAMED_STATE_PREFIX: &str = "rust_joystick_state_";

pub fn state_json_dir() -> PathBuf {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("Downloads"))
        .unwrap_or_else(|_| PathBuf::from("."))
}

pub fn state_json_path() -> PathBuf {
    state_json_dir().join("rust_joystick_state.json")
}

/// Percorso `~/Downloads/rust_joystick_first_launch.json` per il setup di primo avvio
/// personalizzato dall'utente (indipendente dal "default di fabbrica" nel `.dmg`).
pub fn custom_first_launch_json_path() -> PathBuf {
    state_json_dir().join("rust_joystick_first_launch.json")
}

pub fn has_custom_first_launch_json() -> bool {
    custom_first_launch_json_path().is_file()
}

pub fn load_custom_first_launch_state() -> Option<SavedState> {
    let path = custom_first_launch_json_path();
    let content = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str::<SavedState>(&content).ok()
}

/// Percorso completo `~/Downloads/rust_joystick_help.md` per l'esportazione della guida Help.
pub fn help_md_path() -> PathBuf {
    state_json_dir().join("rust_joystick_help.md")
}

/// Ripulisce il nome partita per usarlo in sicurezza in un nome file JSON.
pub fn sanitize_save_name(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = true;
    for ch in raw.trim().chars() {
        if out.len() >= 48 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_sep = false;
        } else if (ch == ' ' || ch == '_' || ch == '-') && !prev_sep {
            out.push(if ch == '-' { '-' } else { '_' });
            prev_sep = true;
        }
    }
    while out.ends_with('_') || out.ends_with('-') {
        out.pop();
    }
    out
}

/// Restituisce `true` se `name` corrisponde al modello automatico `partita-AAAA-MM-GG-HH-MM-SS`.
pub fn is_timestamped_match_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("partita-") else {
        return false;
    };
    let parts: Vec<&str> = rest.split('-').collect();
    parts.len() == 6
        && parts[0].len() == 4
        && parts[1].len() == 2
        && parts[2].len() == 2
        && parts[3].len() == 2
        && parts[4].len() == 2
        && parts[5].len() == 2
        && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
}

/// Genera un nome partita automatico con data/ora locale: `partita-AAAA-MM-GG-HH-MM-SS`.
pub fn default_timestamped_match_name() -> String {
    if let Some(ts) = std::process::Command::new("/bin/date")
        .arg("+%Y-%m-%d-%H-%M-%S")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        return format!("partita-{ts}");
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let s = secs % 60;
    let m = (secs / 60) % 60;
    let h = (secs / 3600) % 24;
    format!("partita-1970-01-01-{h:02}-{m:02}-{s:02}")
}

/// Percorso completo in `~/Downloads/` per una partita salvata:
/// - modello automatico `partita-AAAA-MM-GG-HH-MM-SS` -> `~/Downloads/partita-AAAA-MM-GG-HH-MM-SS.json`
/// - nome personalizzato `<nome>` -> `~/Downloads/rust_joystick_state_<nome>.json`
pub fn named_state_json_path(raw_name: &str) -> Option<PathBuf> {
    let clean = sanitize_save_name(raw_name);
    if clean.is_empty() {
        None
    } else if is_timestamped_match_name(&clean) {
        Some(state_json_dir().join(format!("{clean}.json")))
    } else {
        Some(state_json_dir().join(format!("{NAMED_STATE_PREFIX}{clean}.json")))
    }
}

/// Elenca i nomi delle partite salvate (`rust_joystick_state_<nome>.json` e
/// `partita-AAAA-MM-GG-HH-MM-SS.json`) in `~/Downloads`, ordinate dalla più recente alla meno recente.
pub fn list_saved_match_names() -> Vec<String> {
    let dir = state_json_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut found: Vec<(std::time::SystemTime, String)> = Vec::new();
    for entry in entries.flatten() {
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        let extracted = file_name
            .strip_prefix(NAMED_STATE_PREFIX)
            .and_then(|s| s.strip_suffix(".json"))
            .filter(|s| !s.is_empty())
            .or_else(|| {
                file_name
                    .strip_suffix(".json")
                    .filter(|s| is_timestamped_match_name(s))
            });
        if let Some(rest) = extracted {
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            found.push((mtime, rest.to_string()));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, name)| name).collect()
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

fn default_fps_deadzone_pct() -> f32 {
    100.0
}

fn default_laser_speed() -> f32 {
    LASER_SPEED
}

pub fn default_bg_color_no_universe() -> [u8; 3] {
    [8, 16, 47] // #08102F (blu molto scuro di default senza sfera universo)
}

/// Converte un colore sRGB `[u8; 3]` in RGB lineare `[f32; 3]` per `wgpu::Color` / shader.
pub fn srgb_u8_to_linear_rgb(rgb: [u8; 3]) -> [f32; 3] {
    let conv = |c: u8| -> f32 {
        let s = c as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    [conv(rgb[0]), conv(rgb[1]), conv(rgb[2])]
}

fn default_interstellar_speed() -> f32 {
    35.0
}

fn default_character_scale() -> f32 {
    1.0
}

fn default_pachul_shot_interval_s() -> f32 {
    7.0
}

fn default_interstellar_road_color() -> String {
    "#383C4233".to_string()
}

fn default_interstellar_road_height() -> f32 {
    15.0
}

fn default_interstellar_ref_pct() -> f32 {
    100.0
}

fn default_ground_glass_alpha_pct() -> f32 {
    10.0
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
pub fn default_hud_alpha_pct() -> f32 {
    100.0
}

pub fn default_hud_bg_pct() -> f32 {
    22.0
}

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

pub fn default_audio_music_volume_pct() -> f32 {
    45.0
}

pub fn default_audio_music_track() -> String {
    "musica-gioco-1.mp3".to_string()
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

    #[allow(dead_code)]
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
pub fn default_auto_yaw_deg_per_sec() -> f32 {
    12.0
}

pub fn default_burst_count() -> u16 {
    1
}

pub fn sanitize_burst_count(v: u16) -> u16 {
    if v >= 1000 {
        1000
    } else {
        v.clamp(1, 6)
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

pub const SNIFFER_DENSITY_RADIUS_MIN: f32 = 6.0;
pub const SNIFFER_DENSITY_RADIUS_MAX: f32 = 30.0;
pub const SNIFFER_DENSITY_RADIUS_DEFAULT: f32 = 16.0;
pub const SNIFFER_DENSITY_MIN_COUNT: u8 = 2;
pub const SNIFFER_DENSITY_MAX_COUNT: u8 = 10;
pub const SNIFFER_DENSITY_DEFAULT_COUNT: u8 = 3;
pub const RED_LOCK_FIRE_DELAY_MAX_MS: u16 = 100;

pub fn default_sniffer_density_radius() -> f32 {
    SNIFFER_DENSITY_RADIUS_DEFAULT
}

pub fn default_sniffer_density_min() -> u8 {
    SNIFFER_DENSITY_DEFAULT_COUNT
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
    pub fps_cannon_slot: u8,
    #[serde(default)]
    pub fps_pullback_enabled: bool,
    #[serde(default)]
    pub fps_pullback: f32,
    #[serde(default)]
    pub fps_view_yaw: Option<f32>,
    #[serde(default)]
    pub fps_view_pitch: Option<f32>,
    #[serde(default = "default_true")]
    pub fps_scope_enabled: bool,
    #[serde(default = "default_true")]
    pub fps_deadzone_box_visible: bool,
    #[serde(default = "default_fps_deadzone_pct")]
    pub fps_deadzone_h_pct: f32,
    #[serde(default = "default_fps_deadzone_pct")]
    pub fps_deadzone_v_pct: f32,
    #[serde(default)]
    pub fps_deadzone_unlock_recenter: bool,
    #[serde(default)]
    pub swap_sticks: bool,
    #[serde(default)]
    pub invert_cannon_y: bool,
    #[serde(default)]
    pub rotate_turret_with_world: bool,
    #[serde(default = "default_true")]
    pub show_joystick_widget: bool,
    #[serde(default = "default_true")]
    pub show_trackpad_widget: bool,
    #[serde(default = "default_true")]
    pub show_magic_mouse_widget: bool,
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
    pub p1_sniffer_density: bool,
    #[serde(default)]
    pub p2_sniffer_density: bool,
    #[serde(default = "default_sniffer_density_radius")]
    pub p1_sniffer_density_radius: f32,
    #[serde(default = "default_sniffer_density_radius")]
    pub p2_sniffer_density_radius: f32,
    #[serde(default = "default_sniffer_density_min")]
    pub p1_sniffer_density_min: u8,
    #[serde(default = "default_sniffer_density_min")]
    pub p2_sniffer_density_min: u8,
    #[serde(default)]
    pub p1_auto_elevation: bool,
    #[serde(default)]
    pub p2_auto_elevation: bool,
    #[serde(default)]
    pub p1_fire_only_centered: bool,
    #[serde(default)]
    pub p2_fire_only_centered: bool,
    #[serde(default)]
    pub p1_double_fire_rate: bool,
    #[serde(default)]
    pub p2_double_fire_rate: bool,
    #[serde(default)]
    pub p1_red_lock_fire_delay_ms: u16,
    #[serde(default)]
    pub p2_red_lock_fire_delay_ms: u16,
    #[serde(default = "default_true")]
    pub laser_instant_hit: bool,
    #[serde(default = "default_laser_speed")]
    pub laser_speed: f32,
    #[serde(default = "default_true")]
    pub sight_laser_on: bool,
    #[serde(default = "default_true")]
    pub p2_sight_laser_on: bool,
    #[serde(default = "default_p1_device")]
    pub p1_device: ControlDevice,
    #[serde(default = "default_p2_device")]
    pub p2_device: ControlDevice,
    #[serde(default)]
    pub auto_yaw_enabled: bool,
    #[serde(default = "default_auto_yaw_deg_per_sec")]
    pub auto_yaw_deg_per_sec: f32,
    #[serde(default = "default_burst_count")]
    pub p1_burst_count: u16,
    #[serde(default = "default_burst_count")]
    pub p2_burst_count: u16,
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
    pub show_dome_breaches: bool,
    #[serde(default = "default_true")]
    pub show_alarm_rings: bool,
    #[serde(default = "default_true")]
    pub alarm_priority_target: bool,
    /// Se `true`, segnala e blocca/interrompe lo sparo di G1/G2 quando la traiettoria intercetta un personaggio visibile.
    #[serde(default = "default_true")]
    pub block_fire_on_character: bool,
    #[serde(default)]
    pub sniffer_aim_line: bool,
    #[serde(default = "default_true")]
    pub show_game_scores: bool,
    #[serde(default = "default_true")]
    pub show_game_bottom_hud: bool,
    #[serde(default = "default_true")]
    pub show_game_clock: bool,
    #[serde(default = "default_true")]
    pub show_game_options_btn: bool,
    #[serde(default)]
    pub interstellar_travel: bool,
    #[serde(default = "default_true")]
    pub interstellar_ship_align: bool,
    #[serde(default = "default_interstellar_speed")]
    pub interstellar_speed: f32,
    #[serde(default = "default_true")]
    pub interstellar_route_markers: bool,
    #[serde(default)]
    pub interstellar_route_ref_points: bool,
    #[serde(default = "default_interstellar_ref_pct")]
    pub interstellar_ref_ns_pct: f32,
    #[serde(default = "default_interstellar_ref_pct")]
    pub interstellar_ref_we_pct: f32,
    #[serde(default = "default_interstellar_road_color")]
    pub interstellar_road_color: String,
    #[serde(default = "default_interstellar_road_height")]
    pub interstellar_road_height: f32,
    #[serde(default = "default_true")]
    pub interstellar_asteroids_enabled: bool,
    #[serde(default)]
    pub interstellar_geometric_asteroids: bool,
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
    #[serde(default = "default_ground_glass_alpha_pct")]
    pub ground_glass_alpha_pct: f32,
    #[serde(default = "default_true")]
    pub show_enemy_droplines: bool,
    #[serde(default = "default_true")]
    pub show_aim_arc_guides: bool,
    #[serde(default = "default_true")]
    pub show_pachul: bool,
    #[serde(default = "default_true")]
    pub show_daryl: bool,
    #[serde(default = "default_true")]
    pub show_galatto: bool,
    #[serde(default)]
    pub pachul_camera_follow: bool,
    #[serde(default)]
    pub camera_follow_character: crate::characters::CharacterKind,
    #[serde(default = "default_character_scale")]
    pub character_scale: f32,
    #[serde(default = "default_true")]
    pub pachul_can_shoot: bool,
    #[serde(default = "default_true")]
    pub pachul_prefer_heavies: bool,
    #[serde(default = "default_pachul_shot_interval_s")]
    pub pachul_shot_interval_s: f32,
    #[serde(default)]
    pub character_options: Option<[crate::characters::CharacterOptions; 3]>,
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
    #[serde(default)]
    pub audio_music_enabled: bool,
    #[serde(default = "default_audio_music_volume_pct")]
    pub audio_music_volume_pct: f32,
    #[serde(default = "default_true")]
    pub audio_music_loop: bool,
    #[serde(default = "default_audio_music_track")]
    pub audio_music_track: String,
    #[serde(default)]
    pub audio_music_range_enabled: bool,
    #[serde(default)]
    pub audio_music_start_s: f32,
    #[serde(default)]
    pub audio_music_end_s: f32,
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
    #[serde(default = "default_speed_pct")]
    pub stick_sens_pct: f32,
    #[serde(default)]
    pub game_cursor_mode: GameCursorMode,
    #[serde(default = "default_true")]
    pub mouse_lock_in_game: bool,
    #[serde(default = "default_sphere_alpha_pct")]
    pub sphere_alpha_pct: f32,
    #[serde(default = "default_sphere_alpha_pct")]
    pub nose_alpha_pct: f32,
    #[serde(default = "default_hud_alpha_pct")]
    pub hud_alpha_pct: f32,
    #[serde(default = "default_hud_bg_pct")]
    pub hud_bg_pct: f32,
    #[serde(default = "default_turret_scale")]
    pub turret_scale: f32,
    #[serde(default = "default_use_turret_mesh")]
    pub use_turret_mesh: bool,
    #[serde(default)]
    pub turret_mesh_mh: bool,
    #[serde(default)]
    pub turret_dark_color: bool,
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
    #[serde(default = "default_bg_color_no_universe")]
    pub bg_color_no_universe: [u8; 3],
    #[serde(default = "default_true")]
    pub universe_twinkle: bool,
    #[serde(default)]
    pub universe_stars: Vec<UniverseStar>,
    #[serde(default)]
    pub universe_deepsky: Vec<UniverseDeepSky>,
    #[serde(default)]
    pub universe_seed: f32,
    #[serde(default = "default_camera_screen_offset")]
    pub camera_screen_offset: [f32; 2],
    #[serde(default = "default_yaw_detent_ms")]
    pub yaw_detent_ms: u32,
}

impl SavedState {
    /// Setup completo di default usato al primo avvio (nessun JSON presente)
    /// e dal pulsante "Simula primo avvio".
    pub fn first_launch_default() -> Self {
        Self {
            player_pos: [0.0, PLAYER_HALF_HEIGHT, 0.0],
            player_facing_yaw: -22.067696,
            player2_facing_yaw: 29.404394,
            camera_yaw: 12.476371,
            camera_pitch: 0.20559491,
            camera_distance: 74.20146,
            first_person: false,
            fps_cannon_slot: 0,
            fps_pullback_enabled: false,
            fps_pullback: 0.0,
            fps_view_yaw: None,
            fps_view_pitch: None,
            fps_scope_enabled: true,
            fps_deadzone_box_visible: true,
            fps_deadzone_h_pct: 100.0,
            fps_deadzone_v_pct: 100.0,
            fps_deadzone_unlock_recenter: false,
            swap_sticks: false,
            invert_cannon_y: false,
            rotate_turret_with_world: false,
            show_joystick_widget: true,
            show_trackpad_widget: true,
            show_magic_mouse_widget: true,
            show_grid: true,
            show_compass: false,
            show_minimap: false,
            show_arrow: false,
            p1_enabled: true,
            p2_enabled: true,
            p1_auto: true,
            p2_auto: true,
            p1_sniffer: true,
            p2_sniffer: true,
            p1_sniffer_density: false,
            p2_sniffer_density: false,
            p1_sniffer_density_radius: SNIFFER_DENSITY_RADIUS_DEFAULT,
            p2_sniffer_density_radius: SNIFFER_DENSITY_RADIUS_DEFAULT,
            p1_sniffer_density_min: SNIFFER_DENSITY_DEFAULT_COUNT,
            p2_sniffer_density_min: SNIFFER_DENSITY_DEFAULT_COUNT,
            p1_auto_elevation: true,
            p2_auto_elevation: true,
            p1_fire_only_centered: false,
            p2_fire_only_centered: true,
            p1_double_fire_rate: true,
            p2_double_fire_rate: true,
            p1_red_lock_fire_delay_ms: 0,
            p2_red_lock_fire_delay_ms: 0,
            laser_instant_hit: true,
            laser_speed: LASER_SPEED,
            sight_laser_on: true,
            p2_sight_laser_on: false,
            p1_device: ControlDevice::Joystick1,
            p2_device: ControlDevice::Keyboard,
            auto_yaw_enabled: false,
            auto_yaw_deg_per_sec: 0.0,
            p1_burst_count: 1000,
            p2_burst_count: 1000,
            p1_scan_scale: 4,
            p2_scan_scale: 4,
            p1_multishot: 20,
            p2_multishot: 5,
            show_outer_dome: false,
            show_dome_breaches: false,
            show_alarm_rings: false,
            alarm_priority_target: false,
            block_fire_on_character: true,
            sniffer_aim_line: false,
            show_game_scores: false,
            show_game_bottom_hud: true,
            show_game_clock: false,
            show_game_options_btn: true,
            interstellar_travel: true,
            interstellar_ship_align: false,
            interstellar_speed: 63.0,
            interstellar_route_markers: true,
            interstellar_route_ref_points: false,
            interstellar_ref_ns_pct: 100.0,
            interstellar_ref_we_pct: 100.0,
            interstellar_road_color: "#1d2570ff".to_string(),
            interstellar_road_height: 2.0,
            interstellar_asteroids_enabled: false,
            interstellar_geometric_asteroids: false,
            show_barrier_dome: false,
            show_outer_wire: false,
            show_barrier_wire: false,
            cull_outer_wire_back: true,
            cull_barrier_wire_back: true,
            ground_terrain: 4,
            ground_glass_alpha_pct: 5.0,
            show_enemy_droplines: false,
            show_aim_arc_guides: false,
            show_pachul: true,
            show_daryl: true,
            show_galatto: true,
            pachul_camera_follow: false,
            camera_follow_character: crate::characters::CharacterKind::Pachul,
            character_scale: 2.5,
            pachul_can_shoot: true,
            pachul_prefer_heavies: true,
            pachul_shot_interval_s: 7.0,
            character_options: None,
            depth_lighting_fog: true,
            hide_scan_on_lock: true,
            show_scan_tunnel: false,
            show_scan_target_slice: false,
            audio_enabled: true,
            audio_laser_enabled: true,
            p1_shot_sound: ShotSound::Laser,
            p2_shot_sound: ShotSound::Laser,
            audio_hit_enabled: true,
            audio_barrier_enabled: false,
            audio_volume_pct: 50.0,
            audio_music_enabled: true,
            audio_music_volume_pct: 85.0,
            audio_music_loop: true,
            audio_music_track: "horrible-music-played-by-an-incompetent-pianist.ogg".to_string(),
            audio_music_range_enabled: true,
            audio_music_start_s: 190.0,
            audio_music_end_s: 3600.0,
            match_duration_secs: 800,
            continuous_mode: true,
            match_total_enemies: 500,
            max_concurrent_enemies: 100,
            enemy_speed_mult: 3.0,
            move_speed_pct: 150.0,
            rot_speed_pct: 150.0,
            mouse_sens_pct: 100.0,
            stick_sens_pct: 100.0,
            game_cursor_mode: GameCursorMode::Default,
            mouse_lock_in_game: true,
            sphere_alpha_pct: 100.0,
            nose_alpha_pct: 100.0,
            hud_alpha_pct: 91.0,
            hud_bg_pct: 90.0,
            turret_scale: 10.0,
            use_turret_mesh: true,
            turret_mesh_mh: true,
            turret_dark_color: false,
            gyro_aim: false,
            game_window_rect: None,
            hud_window_rect: None,
            saved_enemies: Vec::new(),
            enemies_spawned_total: 0,
            paused: false,
            enemy_options: EnemyOptions {
                show_turret_lines: false,
                show_outside_dome: false,
                show_scout_trajectory: false,
                show_striker_trajectory: false,
                show_heavy_trajectory: false,
                use_spawn_origins: false,
                spawn_origins: vec![[106.564896, 175.51254, -354.6385]],
                toxic_trails_enabled: true,
                toxic_trails_max_emitters: 4,
                striker_trails_enabled: false,
                striker_trails_max_emitters: 3,
                striker_gunfire_enabled: false,
                scout_enabled: true,
                use_scout_mesh: true,
                scout_mesh_mh: true,
                scout_mesh_scale: 3.0,
                scout_dome_trajectory_pct: 100,
                scout_dome_random_spline: false,
                striker_enabled: true,
                use_striker_mesh: true,
                striker_mesh_mh: true,
                striker_mesh_scale: 3.0,
                striker_dome_trajectory_pct: 71,
                striker_dome_random_spline: false,
                heavy_enabled: true,
                use_heavy_mesh: true,
                heavy_mesh_mh: true,
                heavy_mesh_scale: 3.0,
                heavy_dome_trajectory_pct: 23,
                heavy_dome_random_spline: false,
            },
            haptics_options: HapticsOptions {
                enabled: false,
                bluetooth_enabled: true,
                intensity_pct: 75.0,
                rumble_enabled: true,
                rumble_laser: false,
                rumble_hit: true,
                rumble_barrier: false,
                rumble_lock: false,
                lightbar_enabled: true,
                r2_fire_enabled: false,
            },
            show_universe: true,
            bg_color_no_universe: default_bg_color_no_universe(),
            universe_twinkle: true,
            universe_stars: Vec::new(),
            universe_deepsky: Vec::new(),
            universe_seed: 0.0,
            camera_screen_offset: [-0.0038116788, -0.14608756],
            yaw_detent_ms: 400,
        }
    }
}

pub fn default_camera_screen_offset() -> [f32; 2] {
    [0.0, 0.18]
}

pub fn default_yaw_detent_ms() -> u32 {
    150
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

/// Tipo di oggetto del cielo profondo (galassia o nebulosa) ancorato alla sfera universo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeepSkyKind {
    /// Galassia a spirale inclinata con nucleo caldo e bracci sfumati.
    SpiralGalaxy,
    /// Galassia ellittica / lenticolare soffusa.
    EllipticalGalaxy,
    /// Nebulosa a emissione / riflessione con filamenti morbidi.
    Nebula,
}

impl DeepSkyKind {
    pub fn shader_code(self) -> f32 {
        match self {
            DeepSkyKind::SpiralGalaxy => 0.0,
            DeepSkyKind::EllipticalGalaxy => 1.0,
            DeepSkyKind::Nebula => 2.0,
        }
    }
}

/// Galassia o nebulosa ancorata alla sfera universo in coordinate mondo.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniverseDeepSky {
    pub kind: DeepSkyKind,
    pub dir: [f32; 3],
    pub color_core: [f32; 3],
    pub color_outer: [f32; 3],
    /// Semi-ampiezza angolare del billboard sulla sfera celeste (rad).
    pub size: f32,
    /// Opacità / intensità complessiva (tenue per non disturbare i bersagli).
    pub opacity: f32,
    /// Rotazione nel piano tangente (rad).
    pub roll: f32,
    /// Schiacciamento prospettico (0.28 = molto di taglio, 1.0 = di fronte).
    pub aspect: f32,
    /// Seme/avvolgimento per bracci a spirale o forma dei filamenti nebulari.
    pub seed: f32,
}

/// Genera galassie (a spirale ed ellittiche) e nebulose distribuite bene sulla sfera celeste
/// evitando sovrapposizioni ravvicinate e preferendo posizioni visibili sopra l'orizzonte
/// (con qualcuna anche nell'emisfero inferiore per quando si inclina la camera dal basso).
pub fn generate_universe_deepsky(
    rng: &mut SimpleRng,
    galaxies: usize,
    nebulae: usize,
) -> Vec<UniverseDeepSky> {
    let total = (galaxies + nebulae).min(MAX_UNIVERSE_DEEPSKY);
    let mut items: Vec<UniverseDeepSky> = Vec::with_capacity(total);
    let mut dirs: Vec<Vec3> = Vec::with_capacity(total);

    let mut pick_dir = |rng: &mut SimpleRng, prefer_upper: bool, min_sep_cos: f32| -> Vec3 {
        let mut best = Vec3::Y;
        let mut best_max_dot = f32::INFINITY;
        for _ in 0..24 {
            let y = if prefer_upper && rng.next_f32() < 0.78 {
                rng.range_f32(0.10, 0.94)
            } else {
                rng.range_f32(-0.85, 0.94)
            };
            let theta = rng.range_f32(0.0, std::f32::consts::TAU);
            let r_xz = (1.0 - y * y).max(0.0).sqrt();
            let cand = Vec3::new(r_xz * theta.cos(), y, r_xz * theta.sin()).normalize_or_zero();
            let max_dot = dirs
                .iter()
                .map(|d| d.dot(cand))
                .fold(-1.0_f32, f32::max);
            if max_dot < min_sep_cos {
                dirs.push(cand);
                return cand;
            }
            if max_dot < best_max_dot {
                best_max_dot = max_dot;
                best = cand;
            }
        }
        dirs.push(best);
        best
    };

    // 1. Nebulose (disegnate prima, più ampie e morbide)
    let nebula_palettes: [([f32; 3], [f32; 3]); 5] = [
        // Viola-magenta / blu profondo (stile Orione / Laguna)
        ([0.78, 0.24, 0.62], [0.16, 0.30, 0.78]),
        // Ciano-turchese / indaco (riflessione)
        ([0.22, 0.74, 0.88], [0.14, 0.22, 0.62]),
        // Rosso-ambra caldo / magenta scuro (emissione H-alpha)
        ([0.86, 0.30, 0.20], [0.46, 0.12, 0.42]),
        // Blu elettrico / lavanda
        ([0.42, 0.56, 0.96], [0.34, 0.14, 0.58]),
        // Verde-acqua tenue / oro caldo (stile Carina / Velo)
        ([0.24, 0.68, 0.64], [0.70, 0.36, 0.22]),
    ];

    for i in 0..nebulae.min(MAX_UNIVERSE_DEEPSKY) {
        let dir = pick_dir(rng, true, 0.74);
        let (core, outer) = nebula_palettes[(i + (rng.next_u64() as usize % 3)) % nebula_palettes.len()];
        items.push(UniverseDeepSky {
            kind: DeepSkyKind::Nebula,
            dir: dir.to_array(),
            color_core: core,
            color_outer: outer,
            size: rng.range_f32(0.18, 0.34),
            opacity: rng.range_f32(0.18, 0.29),
            roll: rng.range_f32(0.0, std::f32::consts::TAU),
            aspect: rng.range_f32(0.55, 0.95),
            seed: rng.range_f32(1.0, 99.0),
        });
    }

    // 2. Galassie (4..5 a spirale + 1..2 ellittiche)
    for i in 0..galaxies {
        if items.len() >= MAX_UNIVERSE_DEEPSKY {
            break;
        }
        let dir = pick_dir(rng, true, 0.86);
        let is_spiral = i == 0 || rng.next_f32() < 0.76;
        let kind = if is_spiral {
            DeepSkyKind::SpiralGalaxy
        } else {
            DeepSkyKind::EllipticalGalaxy
        };
        let (color_core, color_outer, size, aspect, opacity) = if is_spiral {
            let cool_arms = match (rng.next_u64() % 3) as u8 {
                0 => [0.42, 0.64, 1.00], // bracci azzurro-bianco (stile Andromeda/Whirlpool)
                1 => [0.68, 0.54, 0.96], // bracci lavanda-indaco
                _ => [0.56, 0.78, 0.96], // bracci ciano-ghiaccio
            };
            let warm_core = [1.0, rng.range_f32(0.84, 0.94), rng.range_f32(0.62, 0.78)];
            (
                warm_core,
                cool_arms,
                rng.range_f32(0.055, 0.115),
                rng.range_f32(0.30, 0.78),
                rng.range_f32(0.42, 0.64),
            )
        } else {
            let warm_core = [1.0, rng.range_f32(0.86, 0.95), rng.range_f32(0.68, 0.82)];
            let halo = [0.85, 0.70, 0.52];
            (
                warm_core,
                halo,
                rng.range_f32(0.040, 0.080),
                rng.range_f32(0.45, 0.82),
                rng.range_f32(0.36, 0.54),
            )
        };
        let handed = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        items.push(UniverseDeepSky {
            kind,
            dir: dir.to_array(),
            color_core,
            color_outer,
            size,
            opacity,
            roll: rng.range_f32(0.0, std::f32::consts::TAU),
            aspect,
            seed: handed * rng.range_f32(2.4, 4.2),
        });
    }

    items
}

/// Tipo di traiettoria casuale scelta per l'avvicinamento dallo spazio profondo fino alla cupola esterna.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ApproachStyle {
    /// Elica 3D che si stringe dolcemente verso il punto d'ingresso sulla cupola esterna.
    Spiral,
    /// Ampia curva spline 3D nello spazio profondo con deviazioni casuali.
    Spline,
    /// Avvicinamento teso / leggermente arcuato in forte accelerazione.
    #[default]
    Direct,
}

/// Fase di volo corrente di un avversario.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum EnemyFlightPhase {
    /// Arrivo dallo spazio profondo (~500..920 m) verso la cupola esterna in accelerazione e poi decelerazione.
    DeepApproach,
    /// Ricognizione a spirale in avvicinamento attorno alla cupola esterna (1–2+ giri) per scegliere
    /// punto e momento migliori prima di decidere se entrare oppure desistere e dileguarsi.
    ReconSpiral,
    /// Pattugliamento orbitale attorno alla cupola a distanza doppia (~90 m), usato dalle Corazzate
    /// in attesa quando ci sono già 2 Corazzate dentro la cupola.
    Orbiting,
    /// Combattimento dentro la cupola esterna (ingaggiabile da mirini, armi e radar).
    #[default]
    InsideDome,
    /// Disimpegno casuale: virata morbida verso lo spazio aperto, accelerazione e scomparsa.
    Retreating,
}

/// Eventuale momento pianificato in cui l'avversario decide casualmente di allontanarsi e sparire.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum RetreatPlan {
    #[default]
    None,
    /// Si disimpegna mentre è ancora lontano (`approach_progress >= trigger`).
    FarApproach(f32),
    /// Si disimpegna nei pressi della cupola esterna (`approach_progress >= trigger`).
    NearDome(f32),
    /// Si disimpegna al termine dei giri di ricognizione a spirale attorno alla cupola (decide di non entrare).
    AfterRecon,
    /// Si disimpegna dopo essere entrato dentro la cupola (sotto `dist <= trigger`).
    InsideDome(f32),
}

/// Norma ellissoidale rispetto alla cupola esterna (`<= 1.0` dentro, `> 1.0` fuori).
#[inline]
pub fn dome_ellipsoid_norm(pos: Vec3) -> f32 {
    ((pos.x / DOME_RADIUS_XZ).powi(2)
        + (pos.y.max(0.0) / DOME_HEIGHT_Y).powi(2)
        + (pos.z / DOME_RADIUS_XZ).powi(2))
    .sqrt()
}

fn default_approach_duration() -> f32 {
    8.0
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
    #[serde(default)]
    pub flight_phase: EnemyFlightPhase,
    #[serde(default)]
    pub approach_style: ApproachStyle,
    #[serde(default)]
    pub approach_progress: f32,
    #[serde(default = "default_approach_duration")]
    pub approach_duration: f32,
    #[serde(default)]
    pub approach_start: [f32; 3],
    #[serde(default)]
    pub approach_entry: [f32; 3],
    #[serde(default)]
    pub approach_ctrl1: [f32; 3],
    #[serde(default)]
    pub approach_ctrl2: [f32; 3],
    #[serde(default)]
    pub approach_spiral_turns: f32,
    #[serde(default)]
    pub approach_spiral_radius: f32,
    #[serde(default)]
    pub retreat_plan: RetreatPlan,
    #[serde(default)]
    pub retreat_dir: [f32; 3],
    #[serde(default)]
    pub retreat_time: f32,
    #[serde(default)]
    pub recon_turns_total: f32,
    #[serde(default)]
    pub recon_angle_accum: f32,
    #[serde(default)]
    pub recon_start_radius: f32,
    #[serde(default)]
    pub recon_dir_sign: f32,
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
            flight_phase: e.flight_phase,
            approach_style: e.approach_style,
            approach_progress: e.approach_progress,
            approach_duration: e.approach_duration,
            approach_start: e.approach_start.to_array(),
            approach_entry: e.approach_entry.to_array(),
            approach_ctrl1: e.approach_ctrl1.to_array(),
            approach_ctrl2: e.approach_ctrl2.to_array(),
            approach_spiral_turns: e.approach_spiral_turns,
            approach_spiral_radius: e.approach_spiral_radius,
            retreat_plan: e.retreat_plan,
            retreat_dir: e.retreat_dir.to_array(),
            retreat_time: e.retreat_time,
            recon_turns_total: e.recon_turns_total,
            recon_angle_accum: e.recon_angle_accum,
            recon_start_radius: e.recon_start_radius,
            recon_dir_sign: e.recon_dir_sign,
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
        let vel = Vec3::from_array(self.vel);
        let heading = if vel.length_squared() > 1e-6 {
            vel.normalize()
        } else {
            (-pos).normalize_or_zero().max(Vec3::NEG_INFINITY)
        };
        let heading = if heading.length_squared() > 1e-4 {
            heading
        } else {
            Vec3::NEG_Z
        };
        let retreat_dir_raw = Vec3::from_array(self.retreat_dir);
        let retreat_dir = if retreat_dir_raw.length_squared() > 1e-4 {
            retreat_dir_raw.normalize()
        } else {
            Vec3::new(0.0, 0.5, -0.866)
        };
        Enemy {
            id: self.id,
            kind: self.kind,
            pos,
            vel,
            heading,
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
            thruster_on: false,
            thruster_timer: 1.2 + ((self.id % 7) as f32) * 0.35,
            thruster_intensity: 0.0,
            thruster_phase: ((self.id % 31) as f32) * 0.21,
            flight_phase: self.flight_phase,
            approach_style: self.approach_style,
            approach_progress: self.approach_progress.clamp(0.0, 1.0),
            approach_duration: self.approach_duration.max(2.0),
            approach_start: Vec3::from_array(self.approach_start),
            approach_entry: Vec3::from_array(self.approach_entry),
            approach_ctrl1: Vec3::from_array(self.approach_ctrl1),
            approach_ctrl2: Vec3::from_array(self.approach_ctrl2),
            approach_spiral_turns: self.approach_spiral_turns,
            approach_spiral_radius: self.approach_spiral_radius,
            retreat_plan: self.retreat_plan,
            retreat_dir,
            retreat_time: self.retreat_time.max(0.0),
            recon_turns_total: self.recon_turns_total.max(0.0),
            recon_angle_accum: self.recon_angle_accum.max(0.0),
            recon_start_radius: if self.recon_start_radius > 1.0 {
                self.recon_start_radius
            } else {
                95.0
            },
            recon_dir_sign: if self.recon_dir_sign < 0.0 { -1.0 } else { 1.0 },
            dome_random_spline: None,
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
    pub control_down: bool,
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
    /// Rotazione continua laterale (-1.0..=1.0) attivata quando il mouse è sulle bande laterali della finestra gioco.
    pub mouse_edge_turn_x: f32,
    pub trackpad_aim_dx: f32,
    pub trackpad_aim_dy: f32,
    pub trackpad_pressure: f32,
    pub trackpad_stage: i64,
    pub trackpad_scroll_vis_x: f32,
    pub trackpad_scroll_vis_y: f32,
    pub trackpad_pinch_vis: f32,
    pub trackpad_rot_vis: f32,
    pub magic_mouse_aim_dx: f32,
    pub magic_mouse_aim_dy: f32,
    pub magic_mouse_scroll_vis_x: f32,
    pub magic_mouse_scroll_vis_y: f32,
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
    pub target_id: Option<u64>,
    pub pos: Vec3,
    pub dir: Vec3,
    pub speed: f32,
    pub length: f32,
    pub ttl: f32,
    /// True se il colpo laser è partito dall'esterno della cupola (es. 1ª persona arretrata).
    pub from_outside_dome: bool,
    /// True se il colpo va risolto istantaneamente (hitscan, 0 ms) lungo la linea di tiro.
    pub instant_hit: bool,
    /// True per il breve fascio luminoso puramente visivo generato dopo un colpo istantaneo.
    pub visual_only: bool,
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

    /// Verifica se un raggio `(ray_origin, ray_dir)` (`t >= 0`) interseca l'ingombro 3D del
    /// cannone superiore (slot 1), tenendo conto di orientamento, scala e modalità mesh/primitiva.
    /// Restituisce la distanza `t >= 0` in metri del primo impatto, oppure `None` se la linea di tiro è libera.
    pub fn ray_hits_upper_cannon(
        &self,
        ray_origin: Vec3,
        ray_dir: Vec3,
        upper_enabled: bool,
    ) -> Option<f32> {
        if !upper_enabled {
            return None;
        }
        let upper_base = self.cannon_base(1);
        let upper_yaw = self.cannon_yaw(1);
        let upper_pitch = self.cannon_pitch(1);
        let (sy, cy) = upper_yaw.sin_cos();
        let (sp, cp) = upper_pitch.sin_cos();
        // Base ortonormale identica a `vs_textured_mesh` (con +fwd verso la volata)
        let right = Vec3::new(cy, 0.0, sy);
        let up = Vec3::new(-sy * sp, cp, cy * sp);
        let fwd = Vec3::new(sy * cp, sp, -cy * cp);

        let ray_aabb_hit = |orig: Vec3, dir: Vec3, bmin: Vec3, bmax: Vec3| -> Option<f32> {
            let mut t_enter = 0.0_f32;
            let mut t_exit = f32::INFINITY;
            for axis in 0..3 {
                let o = orig[axis];
                let d = dir[axis];
                let lo = bmin[axis];
                let hi = bmax[axis];
                if d.abs() < 1e-6 {
                    if o < lo || o > hi {
                        return None;
                    }
                } else {
                    let inv = 1.0 / d;
                    let mut t0 = (lo - o) * inv;
                    let mut t1 = (hi - o) * inv;
                    if t0 > t1 {
                        std::mem::swap(&mut t0, &mut t1);
                    }
                    t_enter = t_enter.max(t0);
                    t_exit = t_exit.min(t1);
                    if t_exit < t_enter {
                        return None;
                    }
                }
            }
            Some(t_enter.max(0.0))
        };

        if self.use_turret_mesh {
            let s = self.turret_mesh_scale().max(1e-4);
            let rel = (ray_origin - upper_base) / s;
            let lo = Vec3::new(rel.dot(right), rel.dot(up), rel.dot(fwd));
            let ld = Vec3::new(ray_dir.dot(right), ray_dir.dot(up), ray_dir.dot(fwd));
            // 3 volumi aderenti a `cannone_MH` / `cannone` (culatta, tratto medio, volata) + margine raggio laser
            const BOXES: [(Vec3, Vec3); 3] = [
                (Vec3::new(-0.48, -0.39, -0.85), Vec3::new(0.48, 0.44, 0.56)),
                (Vec3::new(-0.36, -0.29, 0.48), Vec3::new(0.36, 0.28, 1.34)),
                (Vec3::new(-0.25, -0.24, 1.25), Vec3::new(0.25, 0.26, 2.14)),
            ];
            let mut best: Option<f32> = None;
            for (bmin, bmax) in BOXES {
                if let Some(t) = ray_aabb_hit(lo, ld, bmin, bmax) {
                    best = Some(best.map_or(t, |cur| cur.min(t)));
                }
            }
            best.map(|t| t * s)
        } else {
            let rel = ray_origin - upper_base;
            let lo = Vec3::new(rel.dot(right), rel.dot(up), rel.dot(fwd));
            let ld = Vec3::new(ray_dir.dot(right), ray_dir.dot(up), ray_dir.dot(fwd));
            let r = self.nose_radius() + 0.06 * self.scale;
            let rear = self.radius() + 0.10 * self.scale;
            let front = self.nose_front_len() + 0.06 * self.scale;
            ray_aabb_hit(lo, ld, Vec3::new(-r, -r, -rear), Vec3::new(r, r, front))
        }
    }

    /// Verifica se lo sparo del cannone inferiore (slot 0) colpirebbe il cannone superiore (slot 1).
    pub fn lower_fire_upper_cannon_hit(&self, upper_enabled: bool) -> Option<f32> {
        self.ray_hits_upper_cannon(self.cannon_tip(0), self.cannon_dir(0), upper_enabled)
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
        self.apply_cannon_aim_with_limits(
            slot,
            target_yaw,
            target_pitch,
            MIN_NOSE_PITCH_RAD,
            Self::max_pitch_for(slot),
            other_enabled,
        );
    }

    /// Come `apply_cannon_aim`, ma con limiti espliciti `(min_pitch, max_pitch)` (es. `-72°` in 1ª persona arretrata).
    pub fn apply_cannon_aim_with_limits(
        &mut self,
        slot: usize,
        target_yaw: f32,
        target_pitch: f32,
        min_pitch: f32,
        max_pitch: f32,
        other_enabled: bool,
    ) {
        let clamped_pitch = target_pitch.clamp(min_pitch, max_pitch);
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

/// Gestisce una brevissima pausa ("scatto" tattile) durante le rotazioni di azimut del mondo
/// quando l'angolo entra nelle strette vicinanze di un multiplo di 45° (0°, 45°, 90°, ...).
#[derive(Clone, Copy, Debug, Default)]
pub struct AzimuthDetent {
    hold_until_secs: Option<f64>,
}

impl AzimuthDetent {
    pub const STEP_RAD: f32 = std::f32::consts::FRAC_PI_4; // 45°
    pub const SNAP_TOL_RAD: f32 = 0.6_f32 * std::f32::consts::PI / 180.0; // ±0.6°

    pub fn reset(&mut self) {
        self.hold_until_secs = None;
    }

    /// Dato l'azimut corrente `current_yaw`, lo spostamento richiesto `delta`, il tempo `now_secs`
    /// e la durata configurata della pausa `hold_ms` (0 = disattivata), restituisce il delta
    /// effettivo da applicare (agganciando esattamente il multiplo di 45° e sospendendo la
    /// rotazione per `hold_ms` millisecondi all'arrivo sullo scatto).
    pub fn step(&mut self, current_yaw: f32, delta: f32, now_secs: f64, hold_ms: u32) -> f32 {
        if hold_ms == 0 {
            self.hold_until_secs = None;
            return delta;
        }
        if delta.abs() < 1e-7 {
            return 0.0;
        }
        if let Some(until) = self.hold_until_secs {
            if now_secs < until {
                return 0.0;
            }
            self.hold_until_secs = None;
        }

        let hold_secs = (hold_ms as f64) * 0.001;
        let step = Self::STEP_RAD;
        let eps = 1e-4_f32;
        let target_yaw = current_yaw + delta;

        if delta > 0.0 {
            let next_k = (current_yaw / step + eps).floor() as i32 + 1;
            let snap_yaw = next_k as f32 * step;
            if target_yaw >= snap_yaw - Self::SNAP_TOL_RAD {
                self.hold_until_secs = Some(now_secs + hold_secs);
                return snap_yaw - current_yaw;
            }
        } else {
            let next_k = (current_yaw / step - eps).ceil() as i32 - 1;
            let snap_yaw = next_k as f32 * step;
            if target_yaw <= snap_yaw + Self::SNAP_TOL_RAD {
                self.hold_until_secs = Some(now_secs + hold_secs);
                return snap_yaw - current_yaw;
            }
        }

        delta
    }
}

pub struct CameraState {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub distance: f32,
    pub first_person: bool,
    /// Cannone usato in 1ª persona: `0` = Cannone 1 (G1, inferiore), `1` = Cannone 2 (G2, superiore).
    pub fps_cannon_slot: u8,
    /// Se `true`, in 1ª persona la rotella mouse/pinch arretra la postazione fino a `FPS_MAX_PULLBACK_DIST`
    /// permettendo di sparare anche da fuori cupola; se `false`, resta fisso al centro astronave (zoom ottico classico).
    pub fps_pullback_enabled: bool,
    /// Se `true`, quando il cannone è arretrato in 1ª persona mostra il riquadro rettangolare
    /// del cannocchiale ottico in basso (a circa 1/4 della larghezza finestra dal bordo sinistro).
    pub fps_scope_enabled: bool,
    /// Se `true`, in 1ª persona arretrata mostra il riquadro sobrio e trasparente dei 4 limiti
    /// oltre i quali il puntatore trascina la rotazione del mondo.
    pub fps_deadzone_box_visible: bool,
    /// Ampiezza orizzontale (SX/DX) in % della zona morta di rotazione mondo in 1ª persona arretrata (`20..=150`).
    pub fps_deadzone_h_pct: f32,
    /// Ampiezza verticale (SU/GIÙ) in % della zona morta di rotazione mondo in 1ª persona arretrata (`20..=150`).
    pub fps_deadzone_v_pct: f32,
    /// Se `true`, in 1ª persona arretrata un aggancio che trascina il cannone vicino ai limiti del riquadro
    /// viene sganciato automaticamente e il cannone ritorna al centro senza ruotare la visuale.
    pub fps_deadzone_unlock_recenter: bool,
    /// Offset del centro scena in coordinate schermo NDC (`[x, y]` in `-0.85..=0.85`),
    /// regolabile col joystick tenendo premuto Quadrato + Stick SX.
    pub screen_offset: [f32; 2],
    /// Zoom ottico FPS (0.0 = normale 60°, 1.0 = zoom L2 / Rotella / Shift 32°), non persistito.
    pub fps_zoom: f32,
    /// Target zoom ottico FPS regolato da rotellina mouse / pinch (0.0..=1.0), non persistito.
    pub fps_wheel_zoom: f32,
    /// Distanza di allontanamento corrente in 1ª persona dal centro dell'astronave (0.0..=FPS_MAX_PULLBACK_DIST m), persistita.
    pub fps_pullback: f32,
    /// Target distanza di allontanamento in 1ª persona (regolato con rotella mouse / pinch), persistito via `fps_pullback`.
    pub fps_pullback_target: f32,
    /// Orientamento azimutale della visuale mondo/astronave in 1ª persona quando arretrati.
    pub fps_view_yaw: f32,
    /// Orientamento elevazione della visuale mondo/astronave in 1ª persona quando arretrati.
    pub fps_view_pitch: f32,
    /// Micro-rinculo verticale della camera allo sparo in FPS (0.0..=1.0), non persistito.
    pub fps_recoil_kick: f32,
    /// Pitch 3ª persona salvato prima di entrare in FPS, per un rientro pulito.
    pub saved_third_person_pitch: Option<f32>,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            yaw: -0.7988736,
            pitch: 0.8601597,
            roll: 0.0,
            distance: 90.47695,
            first_person: false,
            fps_cannon_slot: 0,
            fps_pullback_enabled: false,
            fps_scope_enabled: true,
            fps_deadzone_box_visible: true,
            fps_deadzone_h_pct: 100.0,
            fps_deadzone_v_pct: 100.0,
            fps_deadzone_unlock_recenter: false,
            screen_offset: default_camera_screen_offset(),
            fps_zoom: 0.0,
            fps_wheel_zoom: 0.0,
            fps_pullback: 0.0,
            fps_pullback_target: 0.0,
            fps_view_yaw: 0.0,
            fps_view_pitch: 0.0,
            fps_recoil_kick: 0.0,
            saved_third_person_pitch: None,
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

    /// Indice del cannone selezionato per la 1ª persona (`0` = G1, `1` = G2).
    pub fn fps_slot(&self) -> usize {
        (self.fps_cannon_slot as usize).min(1)
    }

    /// Passa tra 3ª persona e 1ª persona (Gunner FPS sul cannone selezionato) preservando il pitch 3ª persona.
    pub fn set_first_person(&mut self, enabled: bool, player: &PlayerState) {
        if self.first_person == enabled {
            return;
        }
        self.first_person = enabled;
        self.fps_zoom = 0.0;
        self.fps_wheel_zoom = 0.0;
        self.fps_pullback = 0.0;
        self.fps_pullback_target = 0.0;
        self.fps_recoil_kick = 0.0;
        if enabled {
            self.saved_third_person_pitch = Some(self.pitch);
            let slot = self.fps_slot();
            self.fps_view_yaw = player.cannon_yaw(slot);
            self.fps_view_pitch = player.cannon_pitch(slot);
            self.sync_from_fps_cannon(player);
        } else {
            self.pitch = self
                .saved_third_person_pitch
                .take()
                .unwrap_or_else(|| CameraState::default().pitch);
            self.clamp_pitch();
        }
    }

    /// True quando siamo in 1ª persona e arretrati rispetto al centro dell'astronave.
    pub fn fps_is_pulled_back(&self) -> bool {
        self.fps_pullback_enabled && self.first_person && self.fps_pullback > 0.05
    }

    /// Pitch minimo consentito per il cannone `slot`:
    /// `-72°` quando il cannone FPS è arretrato (per mirare dall'alto verso la cupola), altrimenti `MIN_NOSE_PITCH_RAD` (`-20°`).
    pub fn effective_min_pitch(&self, slot: usize) -> f32 {
        if self.fps_is_pulled_back() && slot == self.fps_slot() {
            FPS_PULLBACK_MIN_PITCH_RAD
        } else {
            MIN_NOSE_PITCH_RAD
        }
    }

    /// Pitch massimo consentito per il cannone `slot` (`80°` per G1 in 1ª persona, altrimenti `PlayerState::max_pitch_for`).
    pub fn effective_max_pitch(&self, slot: usize) -> f32 {
        if self.first_person && slot == self.fps_slot() && slot == 0 {
            80.0_f32.to_radians()
        } else {
            PlayerState::max_pitch_for(slot)
        }
    }

    /// True quando il riquadro cannocchiale ottico 1ª persona deve essere mostrato
    /// (opzione attiva e cannone effettivamente arretrato).
    pub fn fps_scope_visible(&self) -> bool {
        self.fps_scope_enabled && self.fps_is_pulled_back()
    }

    /// Fattore di restringimento telescopico del cono di aggancio quando il cannone è arretrato
    /// in 1ª persona: compensa `fps_pullback` mantenendo la sezione di intercettazione nella cupola
    /// stretta e selettiva tra bersagli vicini (come mirando in un cannocchiale).
    pub fn fps_scope_lock_scale_factor(&self, slot: usize) -> f32 {
        if self.fps_is_pulled_back() && slot == self.fps_slot() {
            const REF_DIST: f32 = 22.0;
            (REF_DIST / (REF_DIST + self.fps_pullback)).clamp(0.08, 1.0)
        } else {
            1.0
        }
    }

    /// Scala effettiva della piramide di aggancio per lo slot, inclusa la compensazione
    /// telescopica quando il cannone in 1ª persona è arretrato.
    pub fn effective_scan_scale(&self, slot: usize, raw_scan_scale: u8) -> f32 {
        if is_no_pyramid_mode(raw_scan_scale) {
            0.0
        } else {
            let base = if raw_scan_scale == SCAN_SCALE_X10_MODE {
                10.0
            } else {
                raw_scan_scale.min(4) as f32
            };
            base * self.fps_scope_lock_scale_factor(slot)
        }
    }

    /// FOV verticale (in gradi) della telecamera cannocchiale da arretrati:
    /// cresce l'ingrandimento con l'arretramento (~5.0× vicino alla cupola fino a ~19.0× a 4.5×R).
    pub fn fps_scope_fov_deg(&self) -> f32 {
        let mag = (1.8 + self.fps_pullback / 28.0).clamp(2.5, 9.5) * 2.0;
        (60.0 / mag).clamp(3.0, 12.0)
    }

    /// Ingrandimento ottico nominale del cannocchiale rispetto al FOV base 60°.
    pub fn fps_scope_magnification(&self) -> f32 {
        60.0 / self.fps_scope_fov_deg().max(1.0)
    }

    /// Moltiplicatore di sensibilità movimenti quando il riquadro cannocchiale 1ª persona è attivo:
    /// riduce la sensibilità di tutti i movimenti (stick, mouse, tastiera) proporzionalmente all'ingrandimento.
    pub fn fps_scope_move_sens(&self) -> f32 {
        if self.fps_scope_visible() {
            (1.0 / self.fps_scope_magnification()).clamp(0.18, 0.42)
        } else {
            1.0
        }
    }

    /// Posizione e base ortonormale `(eye, fwd, up)` del cannocchiale coassiale al cannone attivo.
    pub fn fps_scope_eye_and_basis(&self, player: &PlayerState) -> (Vec3, Vec3, Vec3) {
        let slot = self.fps_slot();
        let eye = self.fps_cannon_tip(player);
        let fwd = player.cannon_dir(slot).normalize_or_zero();
        let (_, up) = cannon_aim_basis(fwd);
        (eye, fwd, up)
    }

    /// Limiti angolari `(max_yaw_off, max_pitch_up, max_pitch_down)` del brandeggio parziale
    /// dello strumento di sparo quando siamo arretrati in 1ª persona:
    /// coprono i bordi laterali e l'altezza della cupola visti dalla distanza corrente.
    pub fn fps_pullback_cone_limits(&self) -> (f32, f32, f32) {
        let d = self.fps_pullback;
        if d <= 0.05 {
            return (0.0, 0.0, 0.0);
        }
        let ramp = (d / (DOME_RADIUS_XZ * 0.45)).clamp(0.0, 1.0);
        let h_scale = (self.fps_deadzone_h_pct / 100.0).clamp(0.20, 1.50);
        let v_scale = (self.fps_deadzone_v_pct / 100.0).clamp(0.20, 1.50);
        let dome_half_yaw =
            (DOME_RADIUS_XZ / d.max(1.0)).atan() * FPS_PULLBACK_CONE_SCALE * h_scale;
        let max_yaw = dome_half_yaw.min(40.0_f32.to_radians()) * ramp;
        let dome_pitch_up =
            (DOME_HEIGHT_Y / d.max(1.0)).atan() * FPS_PULLBACK_CONE_SCALE * v_scale;
        let max_pitch_up = dome_pitch_up.min(48.0_f32.to_radians()) * ramp;
        let dome_pitch_down =
            (DOME_HEIGHT_Y * 0.55 / d.max(1.0)).atan() * FPS_PULLBACK_CONE_SCALE * v_scale;
        let max_pitch_down = dome_pitch_down.min(28.0_f32.to_radians()) * ramp;
        (max_yaw, max_pitch_up, max_pitch_down)
    }

    /// Posizione della base del cannone attivo in 1ª persona (al centro nave se `fps_pullback == 0`,
    /// oppure spostata indietro solidale alla postazione del giocatore se arretrati).
    pub fn fps_cannon_base(&self, player: &PlayerState) -> Vec3 {
        let slot = self.fps_slot();
        let ship_base = player.cannon_base(slot);
        if !self.fps_pullback_enabled || !self.first_person || self.fps_pullback <= 0.01 {
            return ship_base;
        }
        let (sy, cy) = self.fps_view_yaw.sin_cos();
        let (sp, cp) = self.fps_view_pitch.sin_cos();
        let view_fwd = Vec3::new(sy * cp, sp, -cy * cp).normalize();
        let mut pos = ship_base - view_fwd * self.fps_pullback;
        // Mantiene sempre la postazione arretrata sopra il piano dell'astronave (evita spari da sotto il terreno)
        pos.y = pos.y.max(ship_base.y.max(1.2));
        pos
    }

    /// Posizione della punta (volata) del cannone attivo in 1ª persona.
    pub fn fps_cannon_tip(&self, player: &PlayerState) -> Vec3 {
        let slot = self.fps_slot();
        self.fps_cannon_base(player) + player.cannon_dir(slot) * player.nose_front_len()
    }

    /// Posizione effettiva della base del cannone `slot` (arretrata se FPS attivo sullo slot).
    pub fn effective_cannon_base(&self, player: &PlayerState, slot: usize) -> Vec3 {
        if self.first_person && slot == self.fps_slot() {
            self.fps_cannon_base(player)
        } else {
            player.cannon_base(slot)
        }
    }

    /// Posizione effettiva della punta del cannone `slot` (arretrata se FPS attivo sullo slot).
    pub fn effective_cannon_tip(&self, player: &PlayerState, slot: usize) -> Vec3 {
        if self.first_person && slot == self.fps_slot() {
            self.fps_cannon_tip(player)
        } else {
            player.cannon_tip(slot)
        }
    }

    /// Mantiene camera e cannone FPS selezionato allineati in modalità FPS:
    /// - a distanza 0 m: 1:1 tra camera e cannone;
    /// - da arretrati: il cannone ruota liberamente entro il cono della cupola, mentre
    ///   oltre i bordi trascina la rotazione mondo/astronave (`fps_view_yaw`, `fps_view_pitch`).
    pub fn sync_from_fps_cannon(&mut self, player: &PlayerState) {
        if !self.first_person {
            return;
        }
        let slot = self.fps_slot();
        let c_yaw = player.cannon_yaw(slot);
        let c_pitch = player.cannon_pitch(slot);
        if !self.fps_pullback_enabled || self.fps_pullback <= 0.05 {
            self.fps_view_yaw = c_yaw;
            self.fps_view_pitch = c_pitch;
        } else {
            let (max_yaw, max_pitch_up, max_pitch_down) = self.fps_pullback_cone_limits();
            let dyaw = (c_yaw - self.fps_view_yaw + std::f32::consts::PI)
                .rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            if dyaw > max_yaw {
                self.fps_view_yaw += dyaw - max_yaw;
            } else if dyaw < -max_yaw {
                self.fps_view_yaw += dyaw + max_yaw;
            }
            let dpitch = c_pitch - self.fps_view_pitch;
            if dpitch > max_pitch_up {
                self.fps_view_pitch += dpitch - max_pitch_up;
            } else if dpitch < -max_pitch_down {
                self.fps_view_pitch += dpitch + max_pitch_down;
            }
            // Da arretrati mantiene la visuale sempre un po' sopra il piano astronave (pitch <= -3°)
            self.fps_view_pitch = self
                .fps_view_pitch
                .clamp(-65.0_f32.to_radians(), -3.0_f32.to_radians());
        }
        self.yaw = self.fps_view_yaw;
        self.pitch = -self.fps_view_pitch;
        self.clamp_pitch();
    }

    /// FOV verticale in gradi: in 3ª persona fisso 60°, in FPS varia con lo zoom ottico L2 (60° -> 32°).
    pub fn fov_deg(&self) -> f32 {
        if self.first_person {
            60.0 - 28.0 * self.fps_zoom.clamp(0.0, 1.0)
        } else {
            60.0
        }
    }

    /// Calcola posizione occhio e vettore `up` locale della postazione gunner in 1ª persona
    /// per il cannone selezionato (`fps_slot()`).
    pub fn fps_eye_and_basis(&self, player: &PlayerState) -> (Vec3, Vec3, Vec3) {
        let slot = self.fps_slot();
        let pulled_back = self.fps_is_pulled_back();
        let (yaw, max_pitch, raw_pitch) = if pulled_back {
            (
                self.fps_view_yaw,
                85.0_f32.to_radians(),
                self.fps_view_pitch,
            )
        } else {
            (
                player.cannon_yaw(slot),
                if slot == 0 {
                    85.0_f32.to_radians()
                } else {
                    89.0_f32.to_radians()
                },
                player.cannon_pitch(slot),
            )
        };
        let pitch = raw_pitch.clamp(-85.0_f32.to_radians(), max_pitch);
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let fwd = Vec3::new(sy * cp, sp, -cy * cp).normalize();
        let local_up = Vec3::new(-sy * sp, cp, cy * sp).normalize();
        let base = self.fps_cannon_base(player);
        // Scala la distanza relativa dell'occhio rispetto alla canna in modo continuo lungo lo slider
        // "Torretta e cannone" (1x..10x): a 1x l'occhio arretra e si alza leggermente in proporzione
        // così il cannone appare più piccolo ma resta SEMPRE visibile nell'inquadratura (anche con
        // zoom o arretramento); a 3.6x mantiene l'inquadratura di default; a 10x si avvicina per
        // mostrarlo più grande garantendo margine di sicurezza sopra la canna.
        let ref_scale = default_turret_scale();
        let sc = player.scale.clamp(1.0, 10.0);
        let lerp_scale = |v_min: f32, v_ref: f32, v_max: f32| -> f32 {
            if sc <= ref_scale {
                let t = ((sc - 1.0) / (ref_scale - 1.0).max(1e-4)).clamp(0.0, 1.0);
                v_min + (v_ref - v_min) * t
            } else {
                let t = ((sc - ref_scale) / (10.0 - ref_scale).max(1e-4)).clamp(0.0, 1.0);
                v_ref + (v_max - v_ref) * t
            }
        };
        let (eye_up, eye_fwd) = if player.use_turret_mesh {
            let s = player.turret_mesh_scale();
            let front = player.nose_front_len();
            // A 1x l'occhio arretra e sale in proporzione così il cannone appare molto più piccolo
            // (< metà rispetto alla versione precedente) restando sempre visibile (~21°..25° < 30°).
            let up_k = lerp_scale(6.00, 0.56, if pulled_back { 0.44 } else { 0.41 });
            let fwd_k = lerp_scale(-6.50, 0.12, if pulled_back { 0.10 } else { 0.26 });
            let eye_up = (up_k * s).max(0.335 * s + 0.08);
            let eye_fwd = fwd_k * front;
            (eye_up, eye_fwd)
        } else {
            let nr = player.nose_radius();
            let front = player.nose_front_len();
            let up_k = lerp_scale(30.0, 1.75, if pulled_back { 1.38 } else { 1.28 });
            let fwd_k = lerp_scale(-6.20, 0.10, if pulled_back { 0.08 } else { 0.24 });
            let eye_up = (up_k * nr).max(nr + 0.07);
            let eye_fwd = fwd_k * front;
            (eye_up, eye_fwd)
        };
        let eye = base + local_up * eye_up + fwd * eye_fwd;
        // Convergenza (boresight) dell'asse ottico FPS sulla linea di tiro reale del cannone
        // al centro della zona di ingaggio (24 m, o distanza nave quando arretrati).
        let boresight_dist = self.fps_pullback.max(24.0);
        let conv_target = base + fwd * boresight_dist;
        let cam_fwd = (conv_target - eye).normalize_or_zero();
        let cam_fwd = if cam_fwd.length_squared() > 0.5 {
            cam_fwd
        } else {
            fwd
        };
        let cam_right = cam_fwd.cross(local_up).normalize_or_zero();
        let cam_up = if cam_right.length_squared() > 0.5 {
            cam_right.cross(cam_fwd).normalize()
        } else {
            local_up
        };
        (eye, cam_fwd, cam_up)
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
    //blk
    //--------------------------------------
    pub fn eye_and_target(&self, player: &PlayerState) -> (Vec3, Vec3) {
        if self.first_person {
            let (eye, fwd, _) = self.fps_eye_and_basis(player);
            (eye, eye + fwd)
        } else {
            let forward = Vec3::new(
                self.yaw.sin() * self.pitch.cos(),
                -self.pitch.sin(),
                -self.yaw.cos() * self.pitch.cos(),
            )
            .normalize();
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
    #[allow(dead_code)]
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

    /// Elenco completo di tutti i tipi di avversario disponibili (usato per filtraggio e campionamento pesato).
    pub const ALL: [EnemyKind; 3] = [EnemyKind::Scout, EnemyKind::Striker, EnemyKind::Heavy];

    /// Peso relativo di generazione per ciascuna categoria di avversario.
    pub fn spawn_weight(self) -> u32 {
        match self {
            EnemyKind::Scout => 64,
            EnemyKind::Striker => 33,
            EnemyKind::Heavy => 3,
        }
    }

    /// Estrazione casuale pesata (Corazzate molto più rare):
    /// - Sonde (`Scout`): 64%
    /// - Caccia (`Striker`): 33%
    /// - Corazzate (`Heavy`): 3%
    #[cfg(test)]
    pub fn sample_weighted(rng: &mut SimpleRng) -> Self {
        match (rng.next_u64() >> 32) % 100 {
            0..=63 => EnemyKind::Scout,
            64..=96 => EnemyKind::Striker,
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

/// Stato di una tratta su spline cubica casuale dentro la cupola
/// (`p0` = posizione di partenza, `p1..p3` = 3 punti 3D casuali nella cupola).
#[derive(Debug, Clone, Copy)]
pub struct DomeRandomSpline {
    pub p0: Vec3,
    pub p1: Vec3,
    pub p2: Vec3,
    pub p3: Vec3,
    pub s: f32,
    pub v_start: f32,
    pub v_mid: f32,
    pub v_end: f32,
}

pub struct Enemy {
    pub id: u64,
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub vel: Vec3,
    /// Direzione longitudinale (muso) smussata allineata alla traiettoria di volo.
    pub heading: Vec3,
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
    /// Stato dei reattori posteriori (usato solo dai Caccia / `EnemyKind::Striker`).
    pub thruster_on: bool,
    pub thruster_timer: f32,
    pub thruster_intensity: f32,
    pub thruster_phase: f32,
    /// Fase di volo (arrivo da lontano, combattimento in cupola, fuga/disimpegno).
    pub flight_phase: EnemyFlightPhase,
    pub approach_style: ApproachStyle,
    /// Progresso normalizzato `[0, 1]` lungo la traiettoria di avvicinamento da lontano.
    pub approach_progress: f32,
    /// Durata complessiva (s) della tratta dallo spazio profondo alla cupola esterna.
    pub approach_duration: f32,
    pub approach_start: Vec3,
    pub approach_entry: Vec3,
    pub approach_ctrl1: Vec3,
    pub approach_ctrl2: Vec3,
    pub approach_spiral_turns: f32,
    pub approach_spiral_radius: f32,
    /// Eventuale decisione casuale di disimpegno (lontano, vicino o dentro cupola).
    pub retreat_plan: RetreatPlan,
    /// Direzione di fuga verso lo spazio aperto quando `flight_phase == Retreating`.
    pub retreat_dir: Vec3,
    /// Tempo trascorso in fase di fuga (per accelerazione progressiva).
    pub retreat_time: f32,
    /// Giri a spirale di ricognizione attorno alla cupola esterna prima di decidere se entrare (`0` = ingresso diretto).
    pub recon_turns_total: f32,
    /// Angolo cumulato (radianti) percorso durante la spirale di ricognizione.
    pub recon_angle_accum: f32,
    /// Raggio iniziale (m) al momento dell'ingresso nella spirale di ricognizione.
    pub recon_start_radius: f32,
    /// Verso di rotazione della spirale di ricognizione (`+1.0` o `-1.0`).
    pub recon_dir_sign: f32,
    /// Tratta spline cubica 3D casuale attiva dentro la cupola (modalità prioritaria opzionale).
    pub dome_random_spline: Option<DomeRandomSpline>,
}

impl Enemy {
    /// Restituisce `true` se l'avversario si trova fisicamente all'interno della cupola esterna
    /// (con una piccola tolleranza di bordo `1.03` per aggancio e radar coerenti all'ingresso).
    #[inline]
    pub fn is_inside_dome(&self) -> bool {
        self.pos.y >= -0.5 && dome_ellipsoid_norm(self.pos) <= 1.03
    }

    /// Avvia una virata fluida di disimpegno verso lo spazio aperto sopra l'orizzonte.
    pub fn begin_retreat(&mut self, turret_center: Vec3, rng: &mut SimpleRng) {
        let out_raw = self.pos - turret_center;
        let out_horiz = Vec3::new(out_raw.x, 0.0, out_raw.z).normalize_or_zero();
        let vel_horiz = Vec3::new(self.vel.x, 0.0, self.vel.z).normalize_or_zero();
        let base_horiz = if out_horiz.length_squared() > 1e-4 {
            out_horiz
        } else if vel_horiz.length_squared() > 1e-4 {
            vel_horiz
        } else {
            Vec3::NEG_Z
        };
        let side = Vec3::new(-base_horiz.z, 0.0, base_horiz.x);
        let sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        let yaw_offset = sign * rng.range_f32(25.0_f32.to_radians(), 78.0_f32.to_radians());
        let horiz = (base_horiz * yaw_offset.cos() + side * yaw_offset.sin()).normalize_or_zero();
        let r_xz = (self.pos.x * self.pos.x + self.pos.z * self.pos.z).sqrt();
        // Se si trova già sotto il piano e lontano dall'isola, può dileguarsi anche verso lo spazio inferiore
        let climb = if self.pos.y < -10.0 && r_xz > GROUND_ISLAND_CLEAR_R + 20.0 {
            rng.range_f32(-0.55, 0.18)
        } else {
            rng.range_f32(0.24, 0.68)
        };
        let dir = (horiz * (1.0 - climb * climb).max(0.1).sqrt() + Vec3::Y * climb).normalize_or_zero();
        self.retreat_dir = if dir.length_squared() > 1e-4 {
            dir
        } else {
            Vec3::new(0.0, 0.5, -0.866)
        };
        self.flight_phase = EnemyFlightPhase::Retreating;
        self.retreat_plan = RetreatPlan::None;
        self.retreat_time = 0.0;
        if self.kind == EnemyKind::Striker {
            self.thruster_on = true;
            self.thruster_timer = 4.0;
        }
    }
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

    /// Aggiorna dolcemente l'asse longitudinale (`heading`) per seguire la traiettoria `self.vel`.
    pub fn update_heading(&mut self, dt: f32) {
        let desired = self.vel.normalize_or_zero();
        if desired.length_squared() < 1e-4 {
            return;
        }
        if self.heading.length_squared() < 1e-4 {
            self.heading = desired;
            return;
        }
        let turn_rate = match self.kind {
            EnemyKind::Scout => 9.5,
            EnemyKind::Striker => 8.0,
            EnemyKind::Heavy => 2.1,
        };
        let t = 1.0 - (-turn_rate * dt.max(0.0)).exp();
        let blended = self.heading.lerp(desired, t);
        if blended.length_squared() > 1e-6 {
            self.heading = blended.normalize();
        } else {
            // Caso limite di inversione quasi a 180°: ruota passando per un asse laterale
            let side = self
                .heading
                .cross(Vec3::Y)
                .normalize_or_zero();
            let fallback = if side.length_squared() > 1e-4 { side } else { Vec3::X };
            self.heading = (self.heading + fallback * 0.25).normalize();
        }
    }

    /// Restituisce `(yaw, pitch)` coerenti con la convenzione shader (`-Z` = prua, pitch su X poi yaw su Y).
    pub fn yaw_pitch(&self) -> (f32, f32) {
        let dir = if self.heading.length_squared() > 1e-4 {
            self.heading.normalize()
        } else if self.vel.length_squared() > 1e-4 {
            self.vel.normalize()
        } else {
            Vec3::NEG_Z
        };
        let yaw = dir.x.atan2(-dir.z);
        let pitch = dir.y.clamp(-1.0, 1.0).asin();
        (yaw, pitch)
    }

    /// Base locale `(right, up, forward)` in coordinate mondo coerente con `vs_textured_mesh`.
    pub fn local_basis(&self) -> (Vec3, Vec3, Vec3) {
        let (yaw, pitch) = self.yaw_pitch();
        let (c, s) = (yaw.cos(), yaw.sin());
        let (cp, sp) = (pitch.cos(), pitch.sin());
        let right = Vec3::new(c, 0.0, s);
        let up = Vec3::new(-sp * s, cp, sp * c);
        let forward = Vec3::new(cp * s, sp, -cp * c);
        (right, up, forward)
    }

    /// Aggiorna i reattori posteriori del Caccia e lo scarico continuo degli ugelli della Corazzata.
    pub fn update_thruster(&mut self, dt: f32, enemy_speed_mult: f32, rng: &mut SimpleRng) {
        if self.kind == EnemyKind::Heavy {
            let dt = dt.clamp(0.0, 0.1);
            self.thruster_phase = (self.thruster_phase + dt * 18.0) % std::f32::consts::TAU;
            let speed_factor =
                (self.vel.length() / (self.speed * enemy_speed_mult).max(0.05)).clamp(0.0, 1.0);
            let target = 0.52 + speed_factor * 0.18;
            let k = 1.0 - (-3.5 * dt).exp();
            self.thruster_intensity += (target - self.thruster_intensity) * k;
            self.thruster_on = true;
            return;
        }
        if self.kind != EnemyKind::Striker {
            self.thruster_on = false;
            self.thruster_intensity = 0.0;
            return;
        }
        let dt = dt.clamp(0.0, 0.1);
        self.thruster_phase = (self.thruster_phase + dt * 34.0) % std::f32::consts::TAU;
        self.thruster_timer -= dt;
        if self.thruster_timer <= 0.0 {
            self.thruster_on = !self.thruster_on;
            self.thruster_timer = if self.thruster_on {
                rng.range_f32(0.85, 2.35)
            } else {
                rng.range_f32(1.60, 4.40)
            };
        }
        // Durante uno scatto evasivo rapido (`Dart`), l'accelerazione dallo spazio profondo o la fuga
        // i reattori posteriori del Caccia si accendono con piena spinta
        let base_speed = (self.speed * enemy_speed_mult).max(0.05);
        let speed_ratio = self.vel.length() / base_speed;
        let dash_boost = ((speed_ratio - 2.45) / 1.25).clamp(0.0, 1.0);
        let deep_burn = match self.flight_phase {
            EnemyFlightPhase::DeepApproach => ((self.vel.length() - 16.0) / 38.0).clamp(0.0, 1.0),
            EnemyFlightPhase::ReconSpiral => 0.28,
            EnemyFlightPhase::Retreating => (0.55 + self.retreat_time * 0.25).clamp(0.55, 1.0),
            EnemyFlightPhase::Orbiting | EnemyFlightPhase::InsideDome => 0.0,
        };
        let target = if self.thruster_on {
            (0.82 + 0.18 * dash_boost.max(deep_burn)).clamp(0.0, 1.0)
        } else {
            (dash_boost * 0.85).max(deep_burn * 0.92)
        };
        let rate = if target > self.thruster_intensity { 9.5 } else { 5.2 };
        let k = 1.0 - (-rate * dt).exp();
        self.thruster_intensity += (target - self.thruster_intensity) * k;
        if self.thruster_intensity < 0.01 && target <= 0.01 {
            self.thruster_intensity = 0.0;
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
    /// `0` = scintilla standard, `1` = nube fiamma volumetrica FBM, `2` = nube fumo volumetrica FBM.
    pub kind: u8,
    /// Seme casuale per differenziare la turbolenza FBM di ciascuna nuvoletta.
    pub seed: f32,
}

#[derive(Debug, Clone)]
pub struct InterstellarAsteroid {
    /// Posizione nello spazio locale della scena (cupola centrata nell'origine).
    pub pos: Vec3,
    pub vel: Vec3,
    pub radius: f32,
    pub color: [f32; 4],
    pub rot_angle: f32,
    pub rot_speed: f32,
    pub shape_kind: u8,
    /// Predisposizione per collisione con la cupola esterna (effetti futuri).
    pub collided_dome: bool,
    pub dome_hit_pos: Option<Vec3>,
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
#[cfg(test)]
pub fn spawn_enemy_on_dome(rng: &mut SimpleRng, target_pos: Vec3, id: u64) -> Enemy {
    let kind = EnemyKind::sample_weighted(rng);
    spawn_enemy_on_dome_with_kind(rng, target_pos, id, kind)
}

pub fn spawn_enemy_on_dome_with_kind(
    rng: &mut SimpleRng,
    target_pos: Vec3,
    id: u64,
    kind: EnemyKind,
) -> Enemy {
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
        // Corazzato: deriva ampissima e lentissima, da nave capitale pesante (nessun zig-zag stretto)
        EnemyKind::Heavy => (rng.range_f32(0.06, 0.13), rng.range_f32(0.04, 0.08)),
    };
    let weave_amp_v = if kind == EnemyKind::Heavy {
        weave_amp_h * rng.range_f32(0.20, 0.38)
    } else {
        weave_amp_h * rng.range_f32(0.35, 0.55)
    };
    let weave_freq_v = weave_freq_h * rng.range_f32(0.72, 1.28);
    let dir = (target_pos - pos).normalize_or_zero();
    let heading = if dir.length_squared() > 1e-4 { dir } else { Vec3::NEG_Z };
    let thruster_on = kind == EnemyKind::Striker && rng.next_f32() < 0.35;
    let thruster_timer = if thruster_on {
        rng.range_f32(0.8, 2.0)
    } else {
        rng.range_f32(1.0, 3.6)
    };
    Enemy {
        id,
        kind,
        pos,
        vel: dir * speed,
        heading,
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
        thruster_on,
        thruster_timer,
        thruster_intensity: if thruster_on { 0.8 } else { 0.0 },
        thruster_phase: rng.range_f32(0.0, std::f32::consts::TAU),
        flight_phase: EnemyFlightPhase::InsideDome,
        approach_style: ApproachStyle::Direct,
        approach_progress: 1.0,
        approach_duration: 8.0,
        approach_start: pos,
        approach_entry: pos,
        approach_ctrl1: pos,
        approach_ctrl2: pos,
        approach_spiral_turns: 0.0,
        approach_spiral_radius: 0.0,
        retreat_plan: RetreatPlan::None,
        retreat_dir: Vec3::new(0.0, 0.5, -0.866),
        retreat_time: 0.0,
        recon_turns_total: 0.0,
        recon_angle_accum: 0.0,
        recon_start_radius: 95.0,
        recon_dir_sign: 1.0,
        dome_random_spline: None,
    }
}

/// Genera **una sola** origine di partenza casuale nello spazio profondo, garantita visibile
/// dentro la finestra GPU alla massima ampiezza di visione (`MAX_ZOOM_DIST`), evitando
/// gli angoli occupati da punteggi/minimappa e la zona centrale occupata dall'isola.
pub fn generate_visible_spawn_origin(
    rng: &mut SimpleRng,
    camera: &CameraState,
    player: &PlayerState,
    aspect: f32,
) -> Vec<[f32; 3]> {
    let aspect = aspect.clamp(0.5, 4.0);
    let wide_cam = CameraState {
        yaw: camera.yaw,
        pitch: camera.pitch,
        roll: camera.roll,
        distance: MAX_ZOOM_DIST,
        first_person: false,
        screen_offset: camera.screen_offset,
        ..CameraState::default()
    };
    let (eye, target) = wide_cam.eye_and_target(player);
    let forward_dir = (target - eye).normalize_or_zero();
    let up = if forward_dir.y.abs() > 0.99 {
        Vec3::new(wide_cam.yaw.sin(), 0.0, -wide_cam.yaw.cos())
    } else {
        Vec3::Y
    };
    let mut view = Mat4::look_at_rh(eye, target, up);
    if wide_cam.roll.abs() > 1e-5 {
        view = Mat4::from_axis_angle(Vec3::Z, wide_cam.roll) * view;
    }
    let mut proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.05, 4500.0);
    proj = Mat4::from_translation(Vec3::new(
        wide_cam.screen_offset[0],
        wide_cam.screen_offset[1],
        0.0,
    )) * proj;
    let inv_vp = (proj * view).inverse();

    let right_dir = forward_dir.cross(up).normalize_or_zero();
    let mut fallback = eye + forward_dir * 620.0 + right_dir * 260.0 + Vec3::Y * 140.0;
    for _ in 0..48 {
        let ndc_x = rng.range_f32(-0.82, 0.82);
        let ndc_y = rng.range_f32(-0.68, 0.78);
        // Evita overlay punteggi (alto SX), minimappa (basso DX) e centro isola
        if (ndc_x < -0.52 && ndc_y > 0.56) || (ndc_x > 0.48 && ndc_y < -0.34) {
            continue;
        }
        if (ndc_x - wide_cam.screen_offset[0]).abs() < 0.28
            && (ndc_y - wide_cam.screen_offset[1]).abs() < 0.24
        {
            continue;
        }

        let p_near = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, 0.1));
        let p_far = inv_vp.project_point3(Vec3::new(ndc_x, ndc_y, 0.9));
        let ray = (p_far - p_near).normalize_or_zero();
        if ray.length_squared() < 0.5 {
            continue;
        }
        let d_eye = rng.range_f32(520.0, 820.0);
        let cand = eye + ray * d_eye;
        fallback = cand;
        if cand.length() >= 320.0 && cand.y.abs() >= 28.0 {
            return vec![cand.to_array()];
        }
    }
    vec![fallback.to_array()]
}

/// Genera un avversario nello spazio profondo (~10× il piano = `500..920 m`) con una traiettoria
/// di avvicinamento casuale (`Spiral`, `Spline` o `Direct`) verso un punto d'ingresso sulla cupola esterna
/// e con eventuale decisione casuale di disimpegnarsi (da lontano, vicino o dentro la cupola).
#[cfg(test)]
pub fn spawn_enemy_deep_space(rng: &mut SimpleRng, target_pos: Vec3, id: u64) -> Enemy {
    spawn_enemy_deep_space_from_origin(rng, target_pos, id, None)
}

/// Come `spawn_enemy_deep_space`, ma se `forced_origin` è `Some(pos)` fa partire l'avversario
/// nei pressi di quel punto fisso nello spazio profondo scegliendo un ingresso sulla cupola
/// superiore rivolto verso quella direzione. Gli avversari possono partire sia sopra sia sotto
/// il piano: se arrivano da sotto, aggirano sempre l'isola/terreno dall'esterno prima di
/// risalire ed entrare nella cupola esterna superiore.
#[cfg(test)]
pub fn spawn_enemy_deep_space_from_origin(
    rng: &mut SimpleRng,
    target_pos: Vec3,
    id: u64,
    forced_origin: Option<Vec3>,
) -> Enemy {
    let kind = EnemyKind::sample_weighted(rng);
    spawn_enemy_deep_space_with_kind(rng, target_pos, id, forced_origin, kind)
}

pub fn spawn_enemy_deep_space_with_kind(
    rng: &mut SimpleRng,
    target_pos: Vec3,
    id: u64,
    forced_origin: Option<Vec3>,
    kind: EnemyKind,
) -> Enemy {
    let mut enemy = spawn_enemy_on_dome_with_kind(rng, target_pos, id, kind);
    let (start_pos, entry_pos, sweep_under_plane, steep_under_plane) =
        if let Some(origin) = forced_origin {
            let jitter = Vec3::new(
                rng.range_f32(-14.0, 14.0),
                rng.range_f32(-10.0, 10.0),
                rng.range_f32(-14.0, 14.0),
            );
            let s_pos = origin + jitter;
            // Anche quando l'origine fissa sta sopra il piano, ~45% degli avversari scende
            // dolcemente sotto il piano per poi risalire attorno al bordo dell'isola verso la cupola!
            let under = s_pos.y < 10.0 || rng.next_f32() < 0.45;
            let steep_under = under && rng.next_f32() < 0.40;

            let orig_horiz = Vec3::new(origin.x, 0.0, origin.z).normalize_or_zero();
            let orig_yaw = if orig_horiz.length_squared() > 1e-4 {
                orig_horiz.x.atan2(-orig_horiz.z)
            } else {
                rng.range_f32(0.0, std::f32::consts::TAU)
            };
            let entry_yaw = orig_yaw + rng.range_f32(-42.0_f32.to_radians(), 42.0_f32.to_radians());
            let (min_phi, max_phi) = if under {
                (18.0_f32, 56.0_f32)
            } else {
                (12.0_f32, 62.0_f32)
            };
            let entry_phi = rng.range_f32(min_phi.to_radians(), max_phi.to_radians());
            let e_pos = Vec3::new(
                DOME_RADIUS_XZ * entry_phi.cos() * entry_yaw.sin(),
                (DOME_HEIGHT_Y * entry_phi.sin()).max(3.0),
                -DOME_RADIUS_XZ * entry_phi.cos() * entry_yaw.cos(),
            );
            (s_pos, e_pos, under, steep_under)
        } else {
            let below_plane = rng.next_f32() < 0.48;
            // Una parte (~45%) degli arrivi da sotto risale quasi perpendicolarmente dal basso (-88°..-66°)
            let steep_under = below_plane && rng.next_f32() < 0.45;
            let (min_phi, max_phi) = if below_plane {
                (18.0_f32, 56.0_f32)
            } else {
                (12.0_f32, 62.0_f32)
            };
            let entry_theta = rng.range_f32(0.0, std::f32::consts::TAU);
            let entry_phi = rng.range_f32(min_phi.to_radians(), max_phi.to_radians());
            let e_pos = Vec3::new(
                DOME_RADIUS_XZ * entry_phi.cos() * entry_theta.sin(),
                (DOME_HEIGHT_Y * entry_phi.sin()).max(3.0),
                -DOME_RADIUS_XZ * entry_phi.cos() * entry_theta.cos(),
            );
            let entry_yaw = e_pos.x.atan2(-e_pos.z);
            let spawn_yaw = entry_yaw + rng.range_f32(-38.0_f32.to_radians(), 38.0_f32.to_radians());
            let spawn_dist = rng.range_f32(DEEP_SPAWN_MIN_DIST, DEEP_SPAWN_MAX_DIST);
            let s_pos = if steep_under {
                // Arrivo quasi perpendicolare centrato sotto la torretta (r_xz <= 38 m, y = -500..-920 m)
                let center_r = rng.range_f32(0.0, 38.0);
                let center_ang = rng.range_f32(0.0, std::f32::consts::TAU);
                Vec3::new(
                    target_pos.x + center_r * center_ang.sin(),
                    -spawn_dist,
                    target_pos.z - center_r * center_ang.cos(),
                )
            } else {
                let spawn_elev = if below_plane {
                    rng.range_f32(-52.0_f32.to_radians(), -14.0_f32.to_radians())
                } else {
                    rng.range_f32(10.0_f32.to_radians(), 66.0_f32.to_radians())
                };
                Vec3::new(
                    spawn_dist * spawn_elev.cos() * spawn_yaw.sin(),
                    spawn_dist * spawn_elev.sin(),
                    -spawn_dist * spawn_elev.cos() * spawn_yaw.cos(),
                )
            };
            (s_pos, e_pos, below_plane, steep_under)
        };

    // Scelta casuale del tipo di moto in avvicinamento:
    // per i Corazzati privilegia archi dolci e maestosi (niente spirali strette)
    let style_roll = rng.next_f32();
    let style = if enemy.kind == EnemyKind::Heavy {
        if style_roll < 0.18 {
            ApproachStyle::Spiral
        } else if style_roll < 0.62 {
            ApproachStyle::Spline
        } else {
            ApproachStyle::Direct
        }
    } else if style_roll < 0.35 {
        ApproachStyle::Spiral
    } else if style_roll < 0.73 {
        ApproachStyle::Spline
    } else {
        ApproachStyle::Direct
    };

    let seg = entry_pos - start_pos;
    let seg_len = seg.length().max(1.0);
    let seg_dir = seg / seg_len;
    let up_ref = if seg_dir.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
    let right_ax = seg_dir.cross(up_ref).normalize_or_zero();
    let up_ax = right_ax.cross(seg_dir).normalize_or_zero();
    let diving_from_above = sweep_under_plane && start_pos.y >= 10.0;

    // Direzione radiale sul piano XZ attorno al bordo esterno dell'isola dal lato dell'ingresso
    let rim_dir_xz = {
        let d = Vec3::new(entry_pos.x, 0.0, entry_pos.z).normalize_or_zero();
        if d.length_squared() > 1e-4 {
            d
        } else {
            let s = Vec3::new(start_pos.x, 0.0, start_pos.z).normalize_or_zero();
            if s.length_squared() > 1e-4 { s } else { Vec3::NEG_Z }
        }
    };
    let rim_side_xz = Vec3::new(-rim_dir_xz.z, 0.0, rim_dir_xz.x);

    let (ctrl1, ctrl2, mut spiral_turns, mut spiral_radius) = if steep_under_plane {
        // Risalita quasi perpendicolare centrata sotto la torretta:
        // - ctrl1 mantiene la salita dritta sotto il centro torretta (r_xz vicino a 0)
        // - ctrl2 apre poi dolcemente verso l'esterno oltre il bordo del terreno (r_xz = 152..178 m)
        //   così l'avversario sale quasi in verticale puntando il centro sotto il piano, poi
        //   devia con un arco fluido attorno al bordo senza mai sbatterci ed entra in cupola!
        let side_sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        let c1_y = if diving_from_above {
            rng.range_f32(-215.0, -155.0)
        } else {
            rng.range_f32(-105.0, -52.0)
        };
        let c1_r = rng.range_f32(-24.0, 8.0);
        let rim_r = rng.range_f32(152.0, 178.0);
        let c2_y = rng.range_f32(6.0, 16.0);
        let turret_xz = Vec3::new(target_pos.x, 0.0, target_pos.z);
        match style {
            ApproachStyle::Spiral => {
                let turns = side_sign * rng.range_f32(0.70, 1.15);
                let radius = rng.range_f32(14.0, 30.0);
                let c1 = turret_xz
                    + rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(4.0, 16.0))
                    + Vec3::Y * c1_y;
                let c2 = turret_xz
                    + rim_dir_xz * rim_r
                    + rim_side_xz * (side_sign * rng.range_f32(8.0, 24.0))
                    + Vec3::Y * c2_y;
                (c1, c2, turns, radius)
            }
            ApproachStyle::Spline => {
                let s2 = if rng.next_f32() < 0.60 { -side_sign } else { side_sign };
                let c1 = turret_xz
                    + rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(6.0, 22.0))
                    + Vec3::Y * c1_y;
                let c2 = turret_xz
                    + rim_dir_xz * rim_r
                    + rim_side_xz * (s2 * rng.range_f32(12.0, 30.0))
                    + Vec3::Y * c2_y;
                (c1, c2, 0.0, 0.0)
            }
            ApproachStyle::Direct => {
                let c1 = turret_xz
                    + rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(2.0, 12.0))
                    + Vec3::Y * c1_y;
                let c2 = turret_xz
                    + rim_dir_xz * rim_r
                    + rim_side_xz * (side_sign * rng.range_f32(4.0, 16.0))
                    + Vec3::Y * c2_y;
                (c1, c2, 0.0, 0.0)
            }
        }
    } else if sweep_under_plane {
        // Avvicinamento con passaggio prolungato e ben visibile sotto il piano:
        // - ctrl1 porta (o mantiene) l'avversario bene nello spazio inferiore esterno all'isola
        // - ctrl2 resta vicino al bordo esterno del terreno (r_xz = 98..118 m, y = -10..+6 m)
        //   così l'avversario rimane sotto il piano fino a ridosso dell'isola (~75..85 m) per poi
        //   risalire con un arco dolce ed entrare nella cupola esterna superiore senza mai bucare il piano!
        let side_sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        let c1_y = if diving_from_above {
            rng.range_f32(-165.0, -110.0)
        } else {
            rng.range_f32(-145.0, -78.0)
        };
        let c1_r = rng.range_f32(185.0, 248.0);
        match style {
            ApproachStyle::Spiral => {
                let turns = side_sign * rng.range_f32(0.80, 1.35);
                let radius = rng.range_f32(22.0, 44.0);
                let c1 = rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(24.0, 58.0))
                    + Vec3::Y * c1_y;
                let rim_r = rng.range_f32(100.0, 120.0);
                let c2 = rim_dir_xz * rim_r
                    + rim_side_xz * (side_sign * rng.range_f32(12.0, 34.0))
                    + Vec3::Y * rng.range_f32(-6.0, 8.0);
                (c1, c2, turns, radius)
            }
            ApproachStyle::Spline => {
                let s2 = if rng.next_f32() < 0.62 { -side_sign } else { side_sign };
                let c1 = rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(42.0, 95.0))
                    + Vec3::Y * c1_y;
                let rim_r = rng.range_f32(98.0, 118.0);
                let c2 = rim_dir_xz * rim_r
                    + rim_side_xz * (s2 * rng.range_f32(16.0, 42.0))
                    + Vec3::Y * rng.range_f32(-10.0, 4.0);
                (c1, c2, 0.0, 0.0)
            }
            ApproachStyle::Direct => {
                let c1 = rim_dir_xz * c1_r
                    + rim_side_xz * (side_sign * rng.range_f32(12.0, 36.0))
                    + Vec3::Y * c1_y;
                let rim_r = rng.range_f32(98.0, 116.0);
                let c2 = rim_dir_xz * rim_r
                    + rim_side_xz * (side_sign * rng.range_f32(8.0, 24.0))
                    + Vec3::Y * rng.range_f32(-10.0, 4.0);
                (c1, c2, 0.0, 0.0)
            }
        }
    } else {
        match style {
            ApproachStyle::Spiral => {
                let sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
                let turns = sign * rng.range_f32(0.85, 1.50);
                let radius = rng.range_f32(30.0, 68.0);
                (
                    start_pos.lerp(entry_pos, 0.33),
                    start_pos.lerp(entry_pos, 0.67),
                    turns,
                    radius,
                )
            }
            ApproachStyle::Spline => {
                let s1 = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
                let s2 = if rng.next_f32() < 0.68 { -s1 } else { s1 };
                let lat1 = s1 * rng.range_f32(48.0, 120.0);
                let vert1 = rng.range_f32(-14.0, 72.0);
                let lat2 = s2 * rng.range_f32(32.0, 82.0);
                let vert2 = rng.range_f32(8.0, 52.0);
                let mut c1 = start_pos.lerp(entry_pos, 0.34) + right_ax * lat1 + up_ax * vert1;
                let mut c2 = start_pos.lerp(entry_pos, 0.72) + right_ax * lat2 + up_ax * vert2;
                c1.y = c1.y.max(24.0);
                c2.y = c2.y.max(14.0);
                (c1, c2, 0.0, 0.0)
            }
            ApproachStyle::Direct => {
                let s1 = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
                let mut c1 = start_pos.lerp(entry_pos, 0.35)
                    + right_ax * (s1 * rng.range_f32(6.0, 24.0))
                    + up_ax * rng.range_f32(-6.0, 22.0);
                let mut c2 = start_pos.lerp(entry_pos, 0.72)
                    + right_ax * (s1 * rng.range_f32(3.0, 14.0))
                    + up_ax * rng.range_f32(0.0, 14.0);
                c1.y = c1.y.max(16.0);
                c2.y = c2.y.max(10.0);
                (c1, c2, 0.0, 0.0)
            }
        }
    };

    // I Corazzati usano un arco largo e solenne (al più mezzo giro dolce invece di avvitamenti stretti)
    if enemy.kind == EnemyKind::Heavy && style == ApproachStyle::Spiral {
        spiral_turns = spiral_turns.signum() * rng.range_f32(0.32, 0.62);
        spiral_radius *= 0.72;
    }

    // Durata della tratta profonda in base alla categoria (Sonda più scattante, Corazzato più maestoso);
    // leggermente più distesa per i passaggi sotto il piano così la risalita attorno al bordo è ben leggibile.
    let duration_base = match enemy.kind {
        EnemyKind::Scout => rng.range_f32(5.8, 8.8),
        EnemyKind::Striker => rng.range_f32(6.8, 10.2),
        EnemyKind::Heavy => rng.range_f32(8.5, 12.5),
    };
    let duration = if sweep_under_plane {
        duration_base * 1.12
    } else {
        duration_base
    };

    // Decisione casuale: una parte significativa (~45%) sceglie di fare 1..2.3 giri a spirale
    // attorno alla cupola esterna per valutare punto e momento d'ingresso, poi entra oppure desiste
    let recon_prob = match enemy.kind {
        EnemyKind::Scout => 0.48,
        EnemyKind::Striker => 0.45,
        EnemyKind::Heavy => 0.38,
    };
    let recon_turns_total = if rng.next_f32() < recon_prob {
        if enemy.kind == EnemyKind::Heavy {
            rng.range_f32(0.85, 1.45)
        } else {
            rng.range_f32(0.95, 2.25)
        }
    } else {
        0.0
    };

    // Decisione casuale se questo avversario si allontanerà per conto suo (lontano, dopo ricognizione, vicino o dentro la cupola)
    let retreat_prob = match enemy.kind {
        EnemyKind::Scout => 0.27,
        EnemyKind::Striker => 0.25,
        EnemyKind::Heavy => 0.16,
    };
    let mut retreat_plan = if rng.next_f32() < retreat_prob {
        let zone_roll = rng.next_f32();
        if zone_roll < 0.34 {
            RetreatPlan::FarApproach(rng.range_f32(0.32, 0.68))
        } else if zone_roll < 0.67 {
            RetreatPlan::NearDome(rng.range_f32(0.76, 0.95))
        } else {
            RetreatPlan::InsideDome(rng.range_f32(13.0, 35.0))
        }
    } else {
        RetreatPlan::None
    };
    if recon_turns_total > 0.0
        && !matches!(retreat_plan, RetreatPlan::FarApproach(_))
        && rng.next_f32() < 0.28
    {
        retreat_plan = RetreatPlan::AfterRecon;
    }

    let init_dir = (ctrl1 - start_pos)
        .normalize_or_zero();
    let init_dir = if init_dir.length_squared() > 1e-4 {
        init_dir
    } else {
        seg_dir
    };

    enemy.pos = start_pos;
    enemy.vel = init_dir * 18.0;
    enemy.heading = init_dir;
    enemy.radar_blip_pos = start_pos;
    enemy.flight_phase = EnemyFlightPhase::DeepApproach;
    enemy.approach_style = style;
    enemy.approach_progress = 0.0;
    enemy.approach_duration = duration;
    enemy.approach_start = start_pos;
    enemy.approach_entry = entry_pos;
    enemy.approach_ctrl1 = ctrl1;
    enemy.approach_ctrl2 = ctrl2;
    enemy.approach_spiral_turns = spiral_turns;
    enemy.approach_spiral_radius = spiral_radius;
    enemy.retreat_plan = retreat_plan;
    enemy.recon_turns_total = recon_turns_total;
    enemy.recon_angle_accum = 0.0;
    enemy.recon_start_radius = 105.0;
    enemy.recon_dir_sign = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
    enemy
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
/// Verifica se almeno un avversario dentro la cupola esterna rientra nella zona efficace
/// allargata (`manual_effective_hit_radius`, 2×) usata in modalità "Nessuna" area di intercettazione.
pub fn has_manual_hit_enemy_in_dome(origin: Vec3, dir: Vec3, enemies: &[Enemy]) -> bool {
    enemies.iter().any(|e| {
        if !e.is_inside_dome() {
            return false;
        }
        let to_e = e.pos - origin;
        let proj = to_e.dot(dir);
        if proj <= 0.1 {
            return false;
        }
        let hit_r = manual_effective_hit_radius(e.radius);
        let perp_sq = (to_e - dir * proj).length_squared();
        perp_sq <= hit_r * hit_r
    })
}

/// Verifica se almeno un avversario dentro la cupola esterna è centrato lungo il raggio `(origin, dir)`
/// (stesso criterio del cerchio rosso `#FF0000FF` del laser-mirino: `proj > 0.1` e distanza perpendicolare `<= enemy.radius`).
pub fn has_centered_enemy_in_dome(origin: Vec3, dir: Vec3, enemies: &[Enemy]) -> bool {
    enemies.iter().any(|e| {
        if !e.is_inside_dome() {
            return false;
        }
        let to_e = e.pos - origin;
        let proj = to_e.dot(dir);
        if proj <= 0.1 {
            return false;
        }
        let perp_sq = (to_e - dir * proj).length_squared();
        perp_sq <= e.radius * e.radius
    })
}

/// Cerca istantaneamente un bersaglio nella fetta meridiana verticale (da orizzontale
/// fino a `max_pitch`) allineata all'azimut/longitudine corrente `yaw` del cannone,
/// usando la stessa semilarghezza laterale dell'area di intercettazione (`scan_scale`).
pub fn find_enemy_on_meridian(
    cannon_base: Vec3,
    yaw: f32,
    min_pitch: f32,
    max_pitch: f32,
    enemies: &[Enemy],
    scan_scale: f32,
    exclude_idx: Option<usize>,
) -> Option<usize> {
    if scan_scale <= 0.0 {
        return None;
    }
    let horiz_fwd = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
    let horiz_right = Vec3::new(yaw.cos(), 0.0, yaw.sin());
    let mut best: Option<(usize, f32)> = None;

    for (idx, enemy) in enemies.iter().enumerate() {
        if Some(idx) == exclude_idx || !enemy.is_inside_dome() {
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
        if pitch < min_pitch || pitch > max_pitch {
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
    if scan_scale <= 0.0 || !enemy.is_inside_dome() {
        return None;
    }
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
#[cfg(test)]
pub fn find_locked_enemy_with_score(
    origin: Vec3,
    dir: Vec3,
    enemies: &[Enemy],
    scan_scale: f32,
    exclude_id: Option<u64>,
) -> Option<(usize, f32)> {
    find_locked_enemy_with_score_ex(origin, dir, enemies, scan_scale, exclude_id, None)
}

pub fn find_locked_enemy_with_score_ex(
    origin: Vec3,
    dir: Vec3,
    enemies: &[Enemy],
    scan_scale: f32,
    exclude_a: Option<u64>,
    exclude_b: Option<u64>,
) -> Option<(usize, f32)> {
    if scan_scale <= 0.0 {
        return None;
    }
    let (right_d, up_d) = cannon_aim_basis(dir);
    let mut best: Option<(usize, f32)> = None;
    for (i, enemy) in enemies.iter().enumerate() {
        if exclude_a == Some(enemy.id)
            || exclude_b == Some(enemy.id)
            || !enemy.is_inside_dome()
        {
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
        if !enemy.is_inside_dome() {
            continue;
        }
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
            kind: 0,
            seed: 0.0,
        });
    }
    out
}

/// Genera particelle di esplosione per l'impatto di un asteroide sulla cupola esterna
/// (frammenti rocciosi, vampata di calore e scintille dello scudo che resiste).
pub fn spawn_asteroid_dome_explosion(
    rng: &mut SimpleRng,
    hit_pos: Vec3,
    normal: Vec3,
    asteroid_radius: f32,
) -> Vec<BurstParticle> {
    let n = normal.normalize_or_zero();
    let n = if n.length_squared() > 0.0 { n } else { Vec3::Y };
    let up_ref = if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let tangent_u = n.cross(up_ref).normalize_or_zero();
    let tangent_v = n.cross(tangent_u).normalize_or_zero();

    let count = (18.0 + asteroid_radius * 5.0).round().clamp(20.0, 48.0) as usize;
    let size_scale = (asteroid_radius / 3.0).clamp(0.7, 1.8);
    let mut out = Vec::with_capacity(count);

    for i in 0..count {
        let theta = rng.range_f32(0.0, std::f32::consts::TAU);
        let tangent_dir = tangent_u * theta.cos() + tangent_v * theta.sin();

        let (dir, color, speed, radius, ttl) = match i % 4 {
            // Scintille energetiche della cupola esterna che devia l'impatto lungo la superficie
            0 => {
                let d = (tangent_dir * rng.range_f32(0.85, 1.35) + n * rng.range_f32(0.08, 0.35))
                    .normalize_or_zero();
                (
                    d,
                    [0.32, 0.90, 1.0],
                    rng.range_f32(7.0, 16.0) * size_scale.sqrt(),
                    rng.range_f32(0.16, 0.32) * size_scale.sqrt(),
                    rng.range_f32(0.45, 0.85),
                )
            }
            // Vampata di fuoco / plasma dell'esplosione
            1 => {
                let d = (tangent_dir * rng.range_f32(0.45, 1.0) + n * rng.range_f32(0.35, 1.0))
                    .normalize_or_zero();
                let col = if rng.range_f32(0.0, 1.0) < 0.5 {
                    [1.0, 0.84, 0.28]
                } else {
                    [1.0, 0.42, 0.12]
                };
                (
                    d,
                    col,
                    rng.range_f32(4.0, 11.5) * size_scale.sqrt(),
                    rng.range_f32(0.24, 0.48) * size_scale.sqrt(),
                    rng.range_f32(0.55, 1.05),
                )
            }
            // Detriti rocciosi dell'asteroide rimbalzati all'esterno
            _ => {
                let d = (tangent_dir * rng.range_f32(0.25, 0.85) + n * rng.range_f32(0.55, 1.25))
                    .normalize_or_zero();
                let col = if rng.range_f32(0.0, 1.0) < 0.5 {
                    [0.58, 0.54, 0.50]
                } else {
                    [0.36, 0.33, 0.31]
                };
                (
                    d,
                    col,
                    rng.range_f32(5.5, 14.0) * size_scale.sqrt(),
                    rng.range_f32(0.18, 0.38) * size_scale.sqrt(),
                    rng.range_f32(0.65, 1.20),
                )
            }
        };

        let spawn_jitter = tangent_dir * rng.range_f32(0.0, asteroid_radius * 0.35) + n * 0.25;
        out.push(BurstParticle {
            pos: hit_pos + spawn_jitter,
            vel: dir * speed,
            color,
            radius,
            ttl,
            max_ttl: ttl,
            kind: 0,
            seed: 0.0,
        });
    }
    out
}

#[derive(Clone, Debug)]
pub struct DomeBreach {
    pub pos: Vec3,
    pub normal: Vec3,
    pub max_radius: f32,
    pub age: f32,
    pub duration: f32,
    pub seed: u32,
    pub spark_accum: f32,
}

/// Proietta una posizione 3D sulla superficie dell'ellissoide della cupola esterna
/// restituendo `(punto_sulla_cupola, normale_esterna)`.
pub fn project_pos_onto_dome(pos: Vec3) -> (Vec3, Vec3) {
    let sx = pos.x / DOME_RADIUS_XZ;
    let sy = pos.y.max(0.0) / DOME_HEIGHT_Y;
    let sz = pos.z / DOME_RADIUS_XZ;
    let norm = (sx * sx + sy * sy + sz * sz).sqrt();
    let hit = if norm > 1e-5 {
        Vec3::new(
            (sx / norm) * DOME_RADIUS_XZ,
            ((sy / norm) * DOME_HEIGHT_Y).max(0.4),
            (sz / norm) * DOME_RADIUS_XZ,
        )
    } else {
        Vec3::new(DOME_RADIUS_XZ, 0.4, 0.0)
    };
    let normal = Vec3::new(
        hit.x / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
        hit.y / (DOME_HEIGHT_Y * DOME_HEIGHT_Y),
        hit.z / (DOME_RADIUS_XZ * DOME_RADIUS_XZ),
    )
    .normalize_or_zero();
    (hit, if normal.length_squared() > 0.0 { normal } else { Vec3::Y })
}

/// Genera un breve effetto particellare di vampata/fuoco e sbuffo di fumo alla bocca del cannone
/// al momento dello sparo (G1/G2, visibile sia in 1ª che in 3ª persona).
pub fn spawn_muzzle_flash_and_smoke(
    rng: &mut SimpleRng,
    muzzle_pos: Vec3,
    cannon_dir: Vec3,
    turret_scale: f32,
) -> Vec<BurstParticle> {
    let fwd = cannon_dir.normalize_or_zero();
    let fwd = if fwd.length_squared() > 0.0 {
        fwd
    } else {
        Vec3::NEG_Z
    };
    let up_ref = if fwd.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let right = fwd.cross(up_ref).normalize_or_zero();
    let up = right.cross(fwd).normalize_or_zero();
    let s = (turret_scale / 3.6).clamp(0.45, 2.2);

    let mut out = Vec::with_capacity(10);

    // 6 nuvolette volumetriche di fiammata compatta (~1/3 del volume precedente)
    // con gradiente cinematografico: bluette vicino alla bocca -> giallino intermedio -> rossiccio esterno
    for i in 0..6 {
        let theta = rng.range_f32(0.0, std::f32::consts::TAU);
        let radial = right * theta.cos() + up * theta.sin();
        let (color, fwd_off, rad_off, spread, speed, radius, ttl) = match i {
            // Vicino alla bocca: bluette / azzurro plasma caldo
            0 | 1 => (
                [0.30, 0.72, 1.0],
                rng.range_f32(0.005, 0.032) * s,
                rng.range_f32(0.0, 0.012) * s,
                rng.range_f32(0.02, 0.09),
                rng.range_f32(1.1, 2.2) * s.sqrt(),
                rng.range_f32(0.034, 0.058) * s,
                rng.range_f32(0.05, 0.085),
            ),
            // Zona intermedia: giallino luminoso
            2 | 3 => (
                [1.0, 0.88, 0.36],
                rng.range_f32(0.030, 0.068) * s,
                rng.range_f32(0.005, 0.020) * s,
                rng.range_f32(0.05, 0.14),
                rng.range_f32(1.8, 3.2) * s.sqrt(),
                rng.range_f32(0.038, 0.066) * s,
                rng.range_f32(0.06, 0.105),
            ),
            // Esterno / punta della fiammata: rossiccio / arancio-rosso
            _ => (
                [0.98, 0.28, 0.07],
                rng.range_f32(0.058, 0.110) * s,
                rng.range_f32(0.012, 0.032) * s,
                rng.range_f32(0.09, 0.20),
                rng.range_f32(2.2, 3.8) * s.sqrt(),
                rng.range_f32(0.036, 0.064) * s,
                rng.range_f32(0.07, 0.125),
            ),
        };
        let dir = (fwd + radial * spread).normalize_or_zero();
        let pos = muzzle_pos + fwd * fwd_off + radial * rad_off;
        out.push(BurstParticle {
            pos,
            vel: dir * speed,
            color,
            radius,
            ttl,
            max_ttl: ttl,
            kind: 1,
            seed: rng.range_f32(0.0, 15.0),
        });
    }

    // 4 piccole volute di fumo FBM compatte (~1/3 del volume precedente)
    for _ in 0..4 {
        let theta = rng.range_f32(0.0, std::f32::consts::TAU);
        let spread = rng.range_f32(0.14, 0.42);
        let radial = right * theta.cos() + up * theta.sin();
        let dir = (fwd * 0.78 + radial * spread + Vec3::Y * rng.range_f32(0.12, 0.36))
            .normalize_or_zero();
        let speed = rng.range_f32(0.6, 1.5) * s.sqrt();
        let ttl = rng.range_f32(0.20, 0.36);
        let shade = rng.range_f32(0.46, 0.66);
        let pos = muzzle_pos
            + fwd * rng.range_f32(0.04, 0.12) * s
            + radial * rng.range_f32(0.005, 0.035) * s;
        out.push(BurstParticle {
            pos,
            vel: dir * speed,
            color: [shade * 1.05, shade, shade * 0.94],
            radius: rng.range_f32(0.048, 0.088) * s,
            ttl,
            max_ttl: ttl,
            kind: 2,
            seed: rng.range_f32(0.0, 15.0),
        });
    }

    out
}
