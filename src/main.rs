mod app_persist;
mod app_render;
mod app_update;
mod audio;
mod characters;
mod enemies;
mod geometry;
mod gpu;
mod haptics;
mod mesh_asset;
mod presets;
mod state;
mod trackpad;
mod ui;
mod window_overlay;

use window_overlay::macos_window;
use crate::trackpad::TrackpadMonitor;

use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use dualsense_mac::{DualSenseReader, DualSenseState};
use glam::{Mat4, Vec3};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, CustomCursor, Window, WindowId};

use crate::audio::{AudioEngine, SoundEffect};
use crate::characters::{
    character_kind_from_laser_owner, character_laser_owner, default_characters,
    is_character_laser_owner, update_characters_with_laser_speed, Character, CharacterKind,
    CharacterOptions, CharacterStats, MAX_CHARACTER_INSTANCES, PACHUL_LASER_OWNER,
};
use crate::enemies::{
    append_distant_enemy_glints, append_enemy_turret_lines, append_spawn_origin_markers,
    append_heavy_thrusters, append_striker_thrusters, enemy_front_nose_pos,
    heavy_holds_dome_slot, step_enemy_flight,
    EnemyOptions, EnemyStepOutcome, HeavyTrailsState, StrikerGunfireState, StrikerTrailsState,
    ToxicTrailsState,
    MAX_ENEMY_LINE_VERTICES, MAX_TOXIC_FILL_VERTICES, MAX_TOXIC_LINE_VERTICES,
    TOXIC_CARRIER_BASE_COLOR, TOXIC_CARRIER_CAPTURED_COLOR, TOXIC_CARRIER_MINIMAP_RGB,
    TOXIC_CARRIER_PRIMARY_COLOR,
};
use crate::geometry::{
    append_dome_scan_pyramid_square, append_enemy_dropline, append_scan_target_slice,
    append_scan_tunnel_frames, build_body_outlines, build_direction_arrow, filter_dome_wire_front,
    CameraUniform, CylinderInstance, DeepSkyInstance, LineVertex, SphereInstance, StarInstance,
};
use crate::gpu::GpuState;
use crate::haptics::{HapticsEngine, HapticsFrameContext, HapticsOptions};
use crate::state::{
    default_audio_music_volume_pct, default_audio_volume_pct, default_burst_count,
    default_camera_screen_offset,
    default_enemy_speed_mult,
    default_match_duration_secs,
    default_match_total_enemies, default_max_concurrent_enemies, default_multishot,
    default_p1_device, default_p1_shot_sound, default_p2_device, default_p2_shot_sound,
    default_scan_scale, default_sphere_alpha_pct, default_turret_scale, default_use_turret_mesh,
    default_yaw_detent_ms,
    enemy_lock_score,
    find_enemy_on_meridian,
    find_locked_enemy_with_score_ex,
    find_nearest_ahead_enemy, generate_universe_deepsky, generate_universe_stars,
    generate_visible_spawn_origin, has_centered_enemy_in_dome, has_manual_hit_enemy_in_dome,
    help_md_path, is_no_pyramid_mode, list_saved_match_names, manual_effective_hit_radius,
    named_state_json_path, ray_hit_dome,
    sanitize_save_name, segment_hits_sphere, smooth_axis,
    spawn_disintegration_burst, spawn_enemy_deep_space_with_kind, state_json_path,
    step_toward_delta, target_capture_radius,
    AzimuthDetent, BurstParticle, CameraState, ControlDevice, DomeHitDot, Enemy, EnemyKind,
    GameCursorMode, InputState, InterstellarAsteroid, LaserShot,
    dome_ellipsoid_norm,
    MatchPhase, PlayerState, SavedEnemy, SavedState, ShotSound, SimpleRng, UniverseDeepSky,
    UniverseStar, WindowRect, APP_VERSION,
    BARRIER_RADIUS, DOME_HEIGHT_Y, DOME_RADIUS_XZ, ENEMY_HIT_RADIUS, ENEMY_LOCK_TAN,
    FPS_MAX_PULLBACK_DIST,
    FRAME_DURATION, GRAVITY, JUMP_SPEED, LASER_SPEED, LASER_SPEED_MAX, LASER_SPEED_MIN,
    MAST_RADIUS, MAX_AIM_GUIDE_VERTICES,
    MAX_CYLINDER_INSTANCES, MAX_DOT_INSTANCES, MAX_ENEMY_INSTANCES, MAX_HEAVIES_IN_DOME,
    MAX_HEX_FILL_VERTICES,
    MAX_OUTLINE_VERTICES, MAX_UNIVERSE_DEEPSKY, MAX_UNIVERSE_STARS, MAX_ZOOM_DIST,
    MIN_NOSE_PITCH_RAD, MIN_ZOOM_DIST, RED_LOCK_FIRE_DELAY_MAX_MS, ROLLING_WINDOW,
    SCAN_SCALE_TARGET_MODE,
    SNIFFER_DENSITY_DEFAULT_COUNT, SNIFFER_DENSITY_MAX_COUNT, SNIFFER_DENSITY_MIN_COUNT,
    SNIFFER_DENSITY_RADIUS_DEFAULT, SNIFFER_DENSITY_RADIUS_MAX, SNIFFER_DENSITY_RADIUS_MIN,
    TARGET_FPS,
    UNIVERSE_BASE_RADIUS,
    UNIVERSE_GALAXY_COUNT, UNIVERSE_NEBULA_COUNT, UNIVERSE_STAR_COUNT,
};
use crate::ui::{
    draw_exit_confirm_modal, draw_fps_hud_overlay, draw_game_clock_overlay,
    draw_game_minimap_overlay, draw_game_scores_overlay, draw_hud_ui,
    draw_loaded_match_path_overlay, write_help_markdown, UiStateMut,
};

pub(crate) fn is_verbose() -> bool {
    static VERBOSE: OnceLock<bool> = OnceLock::new();
    *VERBOSE.get_or_init(|| {
        std::env::var("RUST_JOYSTICK_VERBOSE")
            .ok()
            .map(|v| {
                let v = v.trim();
                !v.is_empty()
                    && !v.eq_ignore_ascii_case("0")
                    && !v.eq_ignore_ascii_case("false")
                    && !v.eq_ignore_ascii_case("no")
                    && !v.eq_ignore_ascii_case("off")
            })
            .unwrap_or(false)
    })
}

struct App {
    gpu: Option<GpuState>,
    pad: DualSenseReader,
    trackpad: TrackpadMonitor,
    input: InputState,
    player: PlayerState,
    camera: CameraState,
    yaw_detent: AzimuthDetent,
    next_frame_deadline: Instant,
    last_frame: Instant,
    app_start_instant: Instant,
    app_start_label: String,
    frame_times_ms: VecDeque<f64>,
    calc_times_ms: VecDeque<f64>,
    fps: f64,
    avg_calc_ms: f64,
    prev_triangle: bool,
    prev_circle: bool,
    prev_cross: bool,
    prev_dpad_down: bool,
    prev_create: bool,
    prev_options: bool,
    lasers: Vec<LaserShot>,
    dome_hits: Vec<DomeHitDot>,
    rng: SimpleRng,
    enemies: Vec<Enemy>,
    next_enemy_id: u64,
    locked_enemy_id: [Option<u64>; 2],
    /// Bersaglio "appiccicoso" mantenuto in modalità `Target` (ricerca manuale + aggancio tenace).
    sticky_target_id: [Option<u64>; 2],
    sticky_release_cooldown: [f32; 2],
    enemy_spawn_timer: f32,
    radar_angle: f32,
    particles: Vec<BurstParticle>,
    dome_breaches: Vec<crate::state::DomeBreach>,
    enemies_shot_down: u32,
    enemies_barrier_destroyed: u32,
    enemies_retreated: u32,
    fire_cooldown: [f32; 2],
    cannon_recoil_timer: [f32; 2],
    auto_fire_delay: [f32; 2],
    auto_sniffer_mult: [f32; 2],
    auto_prev_locked: [bool; 2],
    auto_threat_timer: [f32; 2],
    auto_priority_id: [Option<u64>; 2],
    sniffer_density_timer: [f32; 2],
    sniffer_density_target_id: [Option<u64>; 2],
    sniffer_ignored_id: [Option<u64>; 2],
    sniffer_ignored_timer: [f32; 2],
    red_lock_hold_id: [Option<u64>; 2],
    red_lock_hold_secs: [f32; 2],
    close_threat_check_timer: f32,
    close_threat_present: bool,
    prealarm_threat_present: bool,
    burst_remaining: [u16; 2],
    burst_exhausted: [bool; 2],
    prev_fire_requested: [bool; 2],
    multishot_remaining: [u8; 2],
    multishot_target_id: [Option<u64>; 2],
    multishot_cone_origin: [Vec3; 2],
    multishot_cone_yaw: [f32; 2],
    multishot_cone_pitch: [f32; 2],
    multishot_shot_ids: [Vec<u64>; 2],
    world_turned_event: bool,
    player_enabled: [bool; 2],
    player_auto: [bool; 2],
    player_sniffer: [bool; 2],
    player_sniffer_density: [bool; 2],
    player_sniffer_density_radius: [f32; 2],
    player_sniffer_density_min: [u8; 2],
    player_auto_elevation: [bool; 2],
    player_fire_only_centered: [bool; 2],
    player_double_fire_rate: [bool; 2],
    player_red_lock_fire_delay_ms: [u16; 2],
    laser_instant_hit: bool,
    laser_speed: f32,
    player_devices: [ControlDevice; 2],
    player_sight_on: [bool; 2],
    player_burst_count: [u16; 2],
    player_scan_scale: [u8; 2],
    player_multishot: [u8; 2],
    player_scores: [u32; 2],
    player_kills: [u32; 2],
    player_shots_fired: [u32; 2],
    player_fire_requests: [u32; 2],
    player_hits: [u32; 2],
    player_misses: [u32; 2],
    match_phase: MatchPhase,
    match_ended_by_timeout: bool,
    match_end_enemies_remaining: u32,
    paused: bool,
    match_duration_secs: u32,
    continuous_mode: bool,
    match_time_left: f32,
    match_elapsed_secs: f32,
    match_total_enemies: u32,
    max_concurrent_enemies: u32,
    enemy_speed_mult: f32,
    enemies_spawned_total: u32,
    swap_sticks: bool,
    invert_cannon_y: bool,
    rotate_turret_with_world: bool,
    yaw_detent_ms: u32,
    gyro_aim: bool,
    show_joystick_widget: bool,
    show_trackpad_widget: bool,
    show_magic_mouse_widget: bool,
    show_grid: bool,
    show_compass: bool,
    show_minimap: bool,
    show_arrow: bool,
    show_outer_dome: bool,
    outer_dome_flicker_timer: f32,
    outer_dome_flicker_alpha: f32,
    show_dome_breaches: bool,
    show_alarm_rings: bool,
    alarm_priority_target: bool,
    block_fire_on_character: bool,
    sniffer_aim_line: bool,
    show_game_scores: bool,
    show_game_bottom_hud: bool,
    show_game_clock: bool,
    show_game_options_btn: bool,
    interstellar_travel: bool,
    interstellar_ship_align: bool,
    interstellar_speed: f32,
    interstellar_route_markers: bool,
    interstellar_route_ref_points: bool,
    interstellar_ref_ns_pct: f32,
    interstellar_ref_we_pct: f32,
    interstellar_road_color: String,
    interstellar_road_height: f32,
    interstellar_asteroids_enabled: bool,
    interstellar_geometric_asteroids: bool,
    interstellar_dest_yaw: f32,
    interstellar_dest_pitch: f32,
    interstellar_asteroids: Vec<InterstellarAsteroid>,
    interstellar_asteroid_spawn_timer: f32,
    show_barrier_dome: bool,
    show_universe: bool,
    bg_color_no_universe: [u8; 3],
    universe_twinkle: bool,
    universe_time: f32,
    universe_stars: Vec<UniverseStar>,
    universe_deepsky: Vec<UniverseDeepSky>,
    universe_seed: f32,
    universe_gpu_dirty: bool,
    last_universe_radius: f32,
    show_outer_wire: bool,
    show_barrier_wire: bool,
    cull_outer_wire_back: bool,
    cull_barrier_wire_back: bool,
    ground_terrain: u8,
    ground_glass_alpha_pct: f32,
    show_enemy_droplines: bool,
    show_aim_arc_guides: bool,
    character_options: [CharacterOptions; 3],
    character_stats: [CharacterStats; 3],
    pachul_camera_follow: bool,
    camera_follow_character: CharacterKind,
    characters: Vec<Character>,
    enemy_options: EnemyOptions,
    striker_gunfire: StrikerGunfireState,
    striker_trails: StrikerTrailsState,
    heavy_trails: HeavyTrailsState,
    toxic_trails: ToxicTrailsState,
    depth_lighting_fog: bool,
    hide_scan_on_lock: bool,
    show_scan_tunnel: bool,
    show_scan_target_slice: bool,
    audio: AudioEngine,
    audio_enabled: bool,
    audio_laser_enabled: bool,
    player_shot_sound: [ShotSound; 2],
    audio_hit_enabled: bool,
    audio_barrier_enabled: bool,
    audio_volume_pct: f32,
    audio_music_enabled: bool,
    audio_music_volume_pct: f32,
    audio_music_loop: bool,
    audio_music_track: String,
    audio_music_range_enabled: bool,
    audio_music_start_s: f32,
    audio_music_end_s: f32,
    audio_music_seek_s: f32,
    haptics: HapticsEngine,
    haptics_options: HapticsOptions,
    prev_joy_locked_id: Option<u64>,
    joy_lock_pulse_timer: f32,
    color_wheel_hsva: [f32; 4],
    color_wheel_hex: String,
    show_help: bool,
    move_speed_pct: f32,
    rot_speed_pct: f32,
    auto_yaw_enabled: bool,
    auto_yaw_deg_per_sec: f32,
    auto_yaw_paused: bool,
    mouse_sens_pct: f32,
    stick_sens_pct: f32,
    game_cursor_mode: GameCursorMode,
    mouse_lock_in_game: bool,
    game_cursor_inside: bool,
    game_cursor_hidden: bool,
    game_cursor_locked: bool,
    /// Posizione logica virtuale del cursore mentre è bloccato nella finestra di gioco (per bande bordo + rotazione).
    locked_cursor_logical: Option<egui::Pos2>,
    custom_game_cursor: Option<CustomCursor>,
    /// Ultima posizione mouse nota nella finestra di gioco (per ripristinarla al rientro con tasto N).
    saved_game_cursor_pos: Option<winit::dpi::PhysicalPosition<f64>>,
    /// Ultima posizione mouse nota nella finestra Opzioni/HUD (per ripristinarla al rientro con tasto N).
    saved_hud_cursor_pos: Option<winit::dpi::PhysicalPosition<f64>>,
    sphere_alpha_pct: f32,
    hud_alpha_pct: f32,
    hud_bg_pct: f32,
    nose_alpha_pct: f32,
    turret_scale: f32,
    use_turret_mesh: bool,
    turret_mesh_mh: bool,
    turret_dark_color: bool,
    game_window_rect: Option<WindowRect>,
    hud_window_rect: Option<WindowRect>,
    last_save_status: String,
    /// Percorso completo del file partita attualmente caricato/in esecuzione (mostrato in basso a destra).
    loaded_match_path: String,
    hud_on_top: bool,
    app_was_active: bool,
    show_exit_confirm: bool,
    show_first_launch_confirm: bool,
    first_launch_preset: usize,
    first_run: bool,
    show_save_dialog: bool,
    save_match_name: String,
    show_load_dialog: bool,
    saved_match_names: Vec<String>,
    should_exit: bool,
}

impl App {
    fn new() -> Self {
        let path = state_json_path();
        let loaded_saved = if path.exists() {
            std::fs::read_to_string(&path)
                .ok()
                .and_then(|raw| serde_json::from_str::<SavedState>(&raw).ok())
        } else {
            None
        };
        let first_run = loaded_saved.is_none();
        let (saved, last_save_status, loaded_match_path, default_first_launch_preset) =
            if let Some(s) = loaded_saved {
                if is_verbose() {
                    println!("Stato caricato da {}", path.display());
                }
                let preset_idx = if crate::state::has_custom_first_launch_json() {
                    crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX
                } else {
                    0
                };
                (
                    s,
                    format!("Caricato: {}", path.display()),
                    path.display().to_string(),
                    preset_idx,
                )
            } else {
                let (s, is_custom) = crate::presets::startup_first_launch_state();
                if is_custom {
                    let custom_path = crate::state::custom_first_launch_json_path();
                    (
                        s,
                        String::from("Caricato setup di primo avvio personalizzato"),
                        custom_path.display().to_string(),
                        crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX,
                    )
                } else {
                    (
                        s,
                        String::from("Stato iniziale di fabbrica (primo avvio)"),
                        format!("Preset incorporato: {}", crate::presets::PRESETS[0].0),
                        0,
                    )
                }
            };

        let now = Instant::now();
        let app_start_label = std::process::Command::new("/bin/date")
            .arg("+%d/%m/%Y %H:%M:%S")
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| String::from("--/--/---- --:--:--"));

        let mut app = Self {
            gpu: None,
            pad: DualSenseReader::spawn(),
            trackpad: TrackpadMonitor::new(),
            input: InputState::default(),
            player: PlayerState::default(),
            camera: CameraState::default(),
            yaw_detent: AzimuthDetent::default(),
            next_frame_deadline: now,
            last_frame: now,
            app_start_instant: now,
            app_start_label,
            frame_times_ms: VecDeque::with_capacity(ROLLING_WINDOW),
            calc_times_ms: VecDeque::with_capacity(ROLLING_WINDOW),
            fps: TARGET_FPS as f64,
            avg_calc_ms: 0.0,
            prev_triangle: false,
            prev_circle: false,
            prev_cross: false,
            prev_dpad_down: false,
            prev_create: false,
            prev_options: false,
            lasers: Vec::new(),
            dome_hits: Vec::new(),
            rng: SimpleRng::from_time(),
            enemies: Vec::new(),
            next_enemy_id: 1,
            locked_enemy_id: [None, None],
            sticky_target_id: [None, None],
            sticky_release_cooldown: [0.0, 0.0],
            enemy_spawn_timer: 0.6,
            radar_angle: 0.0,
            particles: Vec::new(),
            dome_breaches: Vec::new(),
            enemies_shot_down: 0,
            enemies_barrier_destroyed: 0,
            enemies_retreated: 0,
            fire_cooldown: [0.0, 0.0],
            cannon_recoil_timer: [0.0, 0.0],
            auto_fire_delay: [0.0, 0.0],
            auto_sniffer_mult: [0.25, 0.25],
            auto_prev_locked: [false, false],
            auto_threat_timer: [0.0, 0.0],
            auto_priority_id: [None, None],
            sniffer_density_timer: [0.0, 0.0],
            sniffer_density_target_id: [None, None],
            sniffer_ignored_id: [None, None],
            sniffer_ignored_timer: [0.0, 0.0],
            red_lock_hold_id: [None, None],
            red_lock_hold_secs: [0.0, 0.0],
            close_threat_check_timer: 0.0,
            close_threat_present: false,
            prealarm_threat_present: false,
            burst_remaining: [0, 0],
            burst_exhausted: [false, false],
            prev_fire_requested: [false, false],
            multishot_remaining: [0, 0],
            multishot_target_id: [None, None],
            multishot_cone_origin: [Vec3::ZERO, Vec3::ZERO],
            multishot_cone_yaw: [0.0, 0.0],
            multishot_cone_pitch: [0.0, 0.0],
            multishot_shot_ids: [Vec::new(), Vec::new()],
            world_turned_event: false,
            player_enabled: [true, false],
            player_auto: [false, false],
            player_sniffer: [false, false],
            player_sniffer_density: [false, false],
            player_sniffer_density_radius: [
                SNIFFER_DENSITY_RADIUS_DEFAULT,
                SNIFFER_DENSITY_RADIUS_DEFAULT,
            ],
            player_sniffer_density_min: [
                SNIFFER_DENSITY_DEFAULT_COUNT,
                SNIFFER_DENSITY_DEFAULT_COUNT,
            ],
            player_auto_elevation: [false, false],
            player_fire_only_centered: [false, false],
            player_double_fire_rate: [false, false],
            player_red_lock_fire_delay_ms: [0, 0],
            laser_instant_hit: true,
            laser_speed: LASER_SPEED,
            player_devices: [default_p1_device(), default_p2_device()],
            player_sight_on: [true, true],
            player_burst_count: [default_burst_count(), default_burst_count()],
            player_scan_scale: [default_scan_scale(), default_scan_scale()],
            player_multishot: [default_multishot(), default_multishot()],
            player_scores: [0, 0],
            player_kills: [0, 0],
            player_shots_fired: [0, 0],
            player_fire_requests: [0, 0],
            player_hits: [0, 0],
            player_misses: [0, 0],
            match_phase: MatchPhase::Idle,
            match_ended_by_timeout: false,
            match_end_enemies_remaining: 0,
            paused: false,
            match_duration_secs: default_match_duration_secs(),
            continuous_mode: false,
            match_time_left: default_match_duration_secs() as f32,
            match_elapsed_secs: 0.0,
            match_total_enemies: default_match_total_enemies(),
            max_concurrent_enemies: default_max_concurrent_enemies(),
            enemy_speed_mult: default_enemy_speed_mult(),
            enemies_spawned_total: 0,
            swap_sticks: false,
            invert_cannon_y: false,
            rotate_turret_with_world: false,
            yaw_detent_ms: default_yaw_detent_ms(),
            gyro_aim: false,
            show_joystick_widget: true,
            show_trackpad_widget: true,
            show_magic_mouse_widget: true,
            show_grid: false,
            show_compass: false,
            show_minimap: true,
            show_arrow: false,
            show_outer_dome: false,
            outer_dome_flicker_timer: 0.0,
            outer_dome_flicker_alpha: 14.0 / 255.0,
            show_dome_breaches: true,
            show_alarm_rings: true,
            alarm_priority_target: true,
            block_fire_on_character: true,
            sniffer_aim_line: false,
            show_game_scores: true,
            show_game_bottom_hud: true,
            show_game_clock: true,
            show_game_options_btn: true,
            interstellar_travel: false,
            interstellar_ship_align: true,
            interstellar_asteroids: Vec::new(),
            interstellar_asteroid_spawn_timer: 0.6,
            interstellar_speed: 35.0,
            interstellar_route_markers: true,
            interstellar_route_ref_points: false,
            interstellar_ref_ns_pct: 100.0,
            interstellar_ref_we_pct: 100.0,
            interstellar_road_color: "#383C4233".to_string(),
            interstellar_road_height: 15.0,
            interstellar_asteroids_enabled: true,
            interstellar_geometric_asteroids: false,
            interstellar_dest_yaw: 0.35,
            interstellar_dest_pitch: 0.18,
            show_barrier_dome: false,
            show_universe: true,
            bg_color_no_universe: crate::state::default_bg_color_no_universe(),
            universe_twinkle: true,
            universe_time: 0.0,
            universe_stars: Vec::new(),
            universe_deepsky: Vec::new(),
            universe_seed: 1.0,
            universe_gpu_dirty: true,
            last_universe_radius: 0.0,
            show_outer_wire: false,
            show_barrier_wire: false,
            cull_outer_wire_back: true,
            cull_barrier_wire_back: true,
            ground_terrain: 3,
            ground_glass_alpha_pct: 10.0,
            show_enemy_droplines: false,
            show_aim_arc_guides: true,
            character_options: [CharacterOptions::default(); 3],
            character_stats: [CharacterStats::default(); 3],
            pachul_camera_follow: false,
            camera_follow_character: CharacterKind::Pachul,
            characters: default_characters(),
            enemy_options: EnemyOptions::default(),
            striker_gunfire: StrikerGunfireState::new(),
            striker_trails: StrikerTrailsState::new(),
            heavy_trails: HeavyTrailsState::new(),
            toxic_trails: ToxicTrailsState::new(),
            depth_lighting_fog: true,
            hide_scan_on_lock: false,
            show_scan_tunnel: false,
            show_scan_target_slice: false,
            audio: AudioEngine::new(),
            audio_enabled: true,
            audio_laser_enabled: true,
            player_shot_sound: [default_p1_shot_sound(), default_p2_shot_sound()],
            audio_hit_enabled: true,
            audio_barrier_enabled: true,
            audio_volume_pct: default_audio_volume_pct(),
            audio_music_enabled: false,
            audio_music_volume_pct: default_audio_music_volume_pct(),
            audio_music_loop: true,
            audio_music_track: crate::state::default_audio_music_track(),
            audio_music_range_enabled: false,
            audio_music_start_s: 0.0,
            audio_music_end_s: 0.0,
            audio_music_seek_s: 0.0,
            haptics: HapticsEngine::new(),
            haptics_options: HapticsOptions::default(),
            prev_joy_locked_id: None,
            joy_lock_pulse_timer: 0.0,
            color_wheel_hsva: [240.0 / 360.0, 1.0, 112.0 / 255.0, 1.0],
            color_wheel_hex: String::from("#000070ff"),
            show_help: false,
            move_speed_pct: 100.0,
            rot_speed_pct: 100.0,
            auto_yaw_enabled: true,
            auto_yaw_deg_per_sec: crate::state::default_auto_yaw_deg_per_sec(),
            auto_yaw_paused: false,
            mouse_sens_pct: 100.0,
            stick_sens_pct: 100.0,
            game_cursor_mode: GameCursorMode::Default,
            mouse_lock_in_game: true,
            game_cursor_inside: false,
            game_cursor_hidden: false,
            game_cursor_locked: false,
            locked_cursor_logical: None,
            custom_game_cursor: None,
            saved_game_cursor_pos: None,
            saved_hud_cursor_pos: None,
            sphere_alpha_pct: default_sphere_alpha_pct(),
            hud_alpha_pct: 100.0,
            hud_bg_pct: 22.0,
            nose_alpha_pct: default_sphere_alpha_pct(),
            turret_scale: default_turret_scale(),
            use_turret_mesh: default_use_turret_mesh(),
            turret_mesh_mh: false,
            turret_dark_color: false,
            game_window_rect: None,
            hud_window_rect: None,
            last_save_status,
            loaded_match_path,
            hud_on_top: false,
            app_was_active: true,
            show_exit_confirm: false,
            show_first_launch_confirm: first_run,
            first_launch_preset: default_first_launch_preset,
            first_run,
            show_save_dialog: false,
            save_match_name: String::new(),
            show_load_dialog: false,
            saved_match_names: Vec::new(),
            should_exit: false,
        };
        app.apply_saved_state(saved, true);
        app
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
    /// Risolve gli agganci dei due cannoni garantendo l'esclusività del bersaglio:
    /// se un cannone ha già agganciato un nemico (ancora nella sua piramide), mantiene la
    /// Posizione effettiva della base del cannone `slot`: al centro nave normalmente,
    /// oppure arretrata solidale alla postazione giocatore quando in 1ª persona con pullback attivo.
    pub(crate) fn effective_cannon_base(&self, slot: usize) -> Vec3 {
        if self.camera.first_person && slot == self.camera.fps_slot() {
            self.camera.fps_cannon_base(&self.player)
        } else {
            self.player.cannon_base(slot)
        }
    }

    /// Posizione effettiva della volata (punta) del cannone `slot`.
    pub(crate) fn effective_cannon_tip(&self, slot: usize) -> Vec3 {
        if self.camera.first_person && slot == self.camera.fps_slot() {
            self.camera.fps_cannon_tip(&self.player)
        } else {
            self.player.cannon_tip(slot)
        }
    }

    /// precedenza e l'altro cannone esclude quel bersaglio per cercarne uno diverso.
    fn compute_exclusive_locks_for(
        player: &PlayerState,
        camera: &CameraState,
        enemies: &[Enemy],
        player_scan_scale: [u8; 2],
        player_auto: [bool; 2],
        prev_locked_id: [Option<u64>; 2],
        ignored_enemy_id: [Option<u64>; 2],
        active_slots: [bool; 2],
        sight_active: [bool; 2],
    ) -> [Option<usize>; 2] {
        let origins = [
            if camera.first_person && camera.fps_slot() == 0 {
                camera.fps_cannon_tip(player)
            } else {
                player.cannon_tip(0)
            },
            if camera.first_person && camera.fps_slot() == 1 {
                camera.fps_cannon_tip(player)
            } else {
                player.cannon_tip(1)
            },
        ];
        let dirs = [player.cannon_dir(0), player.cannon_dir(1)];
        let scales = [
            camera.effective_scan_scale(0, player_scan_scale[0]),
            camera.effective_scan_scale(1, player_scan_scale[1]),
        ];
        let can_lock = [
            active_slots[0] && sight_active[0] && !is_no_pyramid_mode(player_scan_scale[0]),
            active_slots[1] && sight_active[1] && !is_no_pyramid_mode(player_scan_scale[1]),
        ];

        // Verifica se ciascuno slot ha ancora nella piramide il bersaglio agganciato al frame precedente
        // (se il bersaglio è ancora nel cono rimane saldamente agganciato anche mentre si muove in modo sinuoso)
        let mut kept_idx: [Option<usize>; 2] = [None, None];
        for slot in 0..2 {
            if !can_lock[slot] {
                continue;
            }
            if let Some(prev_id) = prev_locked_id[slot] {
                if ignored_enemy_id[slot] == Some(prev_id) {
                    continue;
                }
                if let Some((idx, enemy)) = enemies.iter().enumerate().find(|(_, e)| e.id == prev_id)
                {
                    if enemy_lock_score(origins[slot], dirs[slot], enemy, scales[slot]).is_some() {
                        kept_idx[slot] = Some(idx);
                    }
                }
            }
        }
        if kept_idx[0].is_some() && kept_idx[0] == kept_idx[1] {
            kept_idx[1] = None;
        }

        let mut resolved: [Option<usize>; 2] = [None, None];
        match (kept_idx[0], kept_idx[1]) {
            (Some(i0), Some(i1)) => {
                resolved[0] = Some(i0);
                resolved[1] = Some(i1);
            }
            (Some(i0), None) => {
                resolved[0] = Some(i0);
                if can_lock[1] {
                    let taken0 = Some(enemies[i0].id);
                    resolved[1] = find_locked_enemy_with_score_ex(
                        origins[1],
                        dirs[1],
                        enemies,
                        scales[1],
                        taken0,
                        ignored_enemy_id[1],
                    )
                    .map(|(i, _)| i);
                }
            }
            (None, Some(i1)) => {
                resolved[1] = Some(i1);
                if can_lock[0] {
                    let taken1 = Some(enemies[i1].id);
                    resolved[0] = find_locked_enemy_with_score_ex(
                        origins[0],
                        dirs[0],
                        enemies,
                        scales[0],
                        taken1,
                        ignored_enemy_id[0],
                    )
                    .map(|(i, _)| i);
                }
            }
            (None, None) => {
                let c0 = if can_lock[0] {
                    find_locked_enemy_with_score_ex(
                        origins[0],
                        dirs[0],
                        enemies,
                        scales[0],
                        None,
                        ignored_enemy_id[0],
                    )
                } else {
                    None
                };
                let c1 = if can_lock[1] {
                    find_locked_enemy_with_score_ex(
                        origins[1],
                        dirs[1],
                        enemies,
                        scales[1],
                        None,
                        ignored_enemy_id[1],
                    )
                } else {
                    None
                };
                match (c0, c1) {
                    (Some((i0, s0)), Some((i1, s1))) if i0 == i1 => {
                        let winner = if !player_auto[0] && player_auto[1] {
                            0
                        } else if player_auto[0] && !player_auto[1] {
                            1
                        } else if s0 <= s1 {
                            0
                        } else {
                            1
                        };
                        let loser = 1 - winner;
                        resolved[winner] = Some(i0);
                        let taken_id = enemies[i0].id;
                        resolved[loser] = find_locked_enemy_with_score_ex(
                            origins[loser],
                            dirs[loser],
                            enemies,
                            scales[loser],
                            Some(taken_id),
                            ignored_enemy_id[loser],
                        )
                        .map(|(i, _)| i);
                    }
                    _ => {
                        resolved[0] = c0.map(|(i, _)| i);
                        resolved[1] = c1.map(|(i, _)| i);
                    }
                }
            }
        }
        resolved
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
    fn is_multishot_active(&self, slot: usize) -> bool {
        self.multishot_remaining[slot] > 0
            || (self.burst_remaining[slot] > 0 && self.multishot_target_id[slot].is_some())
    }

    fn cancel_multishot(&mut self, slot: usize) {
        self.multishot_remaining[slot] = 0;
        self.multishot_target_id[slot] = None;
        self.multishot_shot_ids[slot].clear();
        self.burst_remaining[slot] = 0;
        self.locked_enemy_id[slot] = None;
    }

    fn dir_from_yaw_pitch(yaw: f32, pitch: f32) -> Vec3 {
        Vec3::new(
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            -yaw.cos() * pitch.cos(),
        )
        .normalize_or_zero()
    }

    fn rotate_world_yaw(&mut self, delta: f32) {
        let now_secs = self.app_start_instant.elapsed().as_secs_f64();
        let applied = self
            .yaw_detent
            .step(self.camera.yaw, delta, now_secs, self.yaw_detent_ms);
        if applied.abs() < 1e-7 {
            return;
        }
        self.camera.yaw += applied;
        if self.camera.first_person {
            self.camera.fps_view_yaw += applied;
        }
        if self.rotate_turret_with_world {
            if !self.is_multishot_active(0) {
                self.player.facing_yaw += applied;
            }
            if !self.is_multishot_active(1) {
                self.player.cannon2_yaw += applied;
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
    fn reset_view(&mut self) {
        let def = CameraState::default();
        self.camera.yaw = def.yaw;
        self.yaw_detent.reset();
        self.camera.pitch = if self.camera.first_person {
            0.0
        } else {
            def.pitch
        };
        self.camera.roll = 0.0;
        self.camera.screen_offset = default_camera_screen_offset();
        self.player.nose_pitch = 0.0;
        self.player.cannon2_pitch = 0.0;
        if self.camera.first_person {
            if self.camera.fps_slot() == 0 {
                self.player.facing_yaw = def.yaw;
            } else {
                self.player.cannon2_yaw = def.yaw;
            }
            self.camera.sync_from_fps_cannon(&self.player);
        } else {
            self.camera.clamp_pitch();
        }
    }

    fn set_hud_on_top(&mut self, on_top: bool) {
        self.hud_on_top = on_top;
        if on_top {
            self.set_game_cursor_locked(false);
        }
        if let Some(gpu) = self.gpu.as_ref() {
            macos_window::set_hud_on_top(&gpu.hud_window, &gpu.game_window, on_top);
        }
    }

    /// Attiva o rilascia il blocco (grab) del cursore dentro la finestra di gioco.
    fn set_game_cursor_locked(&mut self, locked: bool) {
        let want = locked && self.mouse_lock_in_game && !self.paused && !self.has_modal_open();
        if self.game_cursor_locked == want {
            return;
        }
        if let Some(gpu) = self.gpu.as_ref() {
            if want {
                let grabbed = gpu
                    .game_window
                    .set_cursor_grab(CursorGrabMode::Locked)
                    .or_else(|_| gpu.game_window.set_cursor_grab(CursorGrabMode::Confined))
                    .is_ok();
                if grabbed {
                    gpu.game_window.set_cursor_visible(false);
                    self.game_cursor_locked = true;
                    self.game_cursor_hidden = true;
                    self.input.last_mouse_pos = None;
                    let scale = gpu.game_window.scale_factor().max(1.0) as f32;
                    let sz = gpu.game_window.inner_size();
                    let lw = (sz.width as f32 / scale).max(4.0);
                    let lh = (sz.height as f32 / scale).max(4.0);
                    let init_pos = self
                        .saved_game_cursor_pos
                        .map(|p| {
                            egui::pos2(
                                (p.x as f32 / scale).clamp(2.0, lw - 2.0),
                                (p.y as f32 / scale).clamp(2.0, lh - 2.0),
                            )
                        })
                        .unwrap_or_else(|| egui::pos2(lw * 0.5, lh * 0.5));
                    self.locked_cursor_logical = Some(init_pos);
                }
            } else {
                let _ = gpu.game_window.set_cursor_grab(CursorGrabMode::None);
                self.game_cursor_locked = false;
                if let Some(lp) = self.locked_cursor_logical.take() {
                    let scale = gpu.game_window.scale_factor().max(1.0);
                    let phys = winit::dpi::PhysicalPosition::new(
                        lp.x as f64 * scale,
                        lp.y as f64 * scale,
                    );
                    self.saved_game_cursor_pos = Some(phys);
                    if !self.hud_on_top {
                        let _ = gpu.game_window.set_cursor_position(phys);
                    }
                }
                self.input.mouse_edge_turn_x = 0.0;
                if self.game_cursor_hidden {
                    gpu.game_window.set_cursor_visible(true);
                    self.game_cursor_hidden = false;
                }
                self.input.last_mouse_pos = None;
            }
        } else {
            self.game_cursor_locked = false;
            self.locked_cursor_logical = None;
        }
    }

    /// Applica un delta relativo del mouse (sia da `CursorMoved` libero sia da `DeviceEvent::MouseMotion` bloccato).
    fn apply_relative_mouse_motion(&mut self, dx: f32, dy: f32, allow_fps_aim: bool) {
        let sens = self.mouse_sens_pct / 100.0;
        if (allow_fps_aim && self.camera.first_person) || self.input.mouse_right_down {
            self.input.mouse_aim_dx += dx;
            self.input.mouse_aim_dy += dy;
        }
        if self.input.mouse_middle_down {
            if self.input.control_down {
                if !self.camera.first_person {
                    let pan_sens = 0.002 * sens;
                    self.camera.screen_offset[0] =
                        (self.camera.screen_offset[0] + dx * pan_sens).clamp(-0.85, 0.85);
                    self.camera.screen_offset[1] =
                        (self.camera.screen_offset[1] - dy * pan_sens).clamp(-0.85, 0.85);
                }
            } else if !self.camera.first_person {
                if dx.abs() > 0.0 {
                    self.world_turned_event = true;
                    self.rotate_world_yaw(dx * 0.005 * sens);
                }
                if dy.abs() > 0.0 {
                    self.world_turned_event = true;
                    self.camera.pitch -= dy * 0.004 * sens;
                    self.camera.clamp_pitch();
                }
            }
        }
    }

    /// Commuta il focus tra la finestra del gioco e la finestra Opzioni (HUD)
    /// ripristinando la posizione del mouse salvata all'ultima uscita dalla finestra di destinazione.
    fn switch_active_window_preserving_cursor(&mut self, to_hud: bool) {
        self.set_game_cursor_locked(false);
        self.set_hud_on_top(to_hud);
        self.input.last_mouse_pos = None;
        if let Some(gpu) = self.gpu.as_ref() {
            if to_hud && self.game_cursor_hidden {
                gpu.game_window.set_cursor_visible(true);
                self.game_cursor_hidden = false;
            }
            let (target_win, saved_pos) = if to_hud {
                (&gpu.hud_window, self.saved_hud_cursor_pos)
            } else {
                (&gpu.game_window, self.saved_game_cursor_pos)
            };
            let size = target_win.inner_size();
            let w = (size.width as f64).max(2.0);
            let h = (size.height as f64).max(2.0);
            let pos = match saved_pos {
                Some(p) => winit::dpi::PhysicalPosition::new(
                    p.x.clamp(1.0, w - 1.0),
                    p.y.clamp(1.0, h - 1.0),
                ),
                None => winit::dpi::PhysicalPosition::new(w * 0.5, h * 0.5),
            };
            let _ = target_win.set_cursor_position(pos);
        }
        if !to_hud && self.mouse_lock_in_game {
            self.set_game_cursor_locked(true);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let hud_rect = self.hud_window_rect.unwrap_or(WindowRect {
                x: 30.0,
                y: 60.0,
                width: 395.0,
                height: 760.0,
            });
            let hud_attrs = Window::default_attributes()
                .with_title(format!(
                    "RUST-JOYSTICK {} — Controlli & Telemetria — versione sviluppata con aiuto di Antigravity",
                    APP_VERSION
                ))
                .with_transparent(true)
                .with_inner_size(LogicalSize::new(
                    hud_rect.width.clamp(280.0, 4096.0),
                    hud_rect.height.clamp(240.0, 2560.0),
                ))
                .with_position(LogicalPosition::new(
                    hud_rect.x.clamp(-3840.0, 5120.0),
                    hud_rect.y.clamp(-1440.0, 2560.0),
                ));
            let hud_window = Arc::new(
                event_loop
                    .create_window(hud_attrs)
                    .expect("Impossibile creare la finestra Controlli"),
            );
            macos_window::configure_hud_for_fullscreen_overlay(&hud_window);

            let game_rect = self.game_window_rect.unwrap_or(WindowRect {
                x: 440.0,
                y: 60.0,
                width: 960.0,
                height: 760.0,
            });
            let game_attrs = Window::default_attributes()
                .with_title(format!(
                    "RUST-JOYSTICK {} — Area Gioco 3D (25 FPS) — versione sviluppata con aiuto di Antigravity",
                    APP_VERSION
                ))
                .with_inner_size(LogicalSize::new(
                    game_rect.width.clamp(320.0, 4096.0),
                    game_rect.height.clamp(240.0, 2560.0),
                ))
                .with_position(LogicalPosition::new(
                    game_rect.x.clamp(-3840.0, 5120.0),
                    game_rect.y.clamp(-1440.0, 2560.0),
                ));
            let game_window = Arc::new(
                event_loop
                    .create_window(game_attrs)
                    .expect("Impossibile creare la finestra 3D"),
            );

            self.custom_game_cursor = build_custom_game_cursor(event_loop);
            self.gpu = Some(GpuState::new(game_window, hud_window));
            if let Some(ref gpu) = self.gpu {
                macos_window::set_hud_layer_transparent(&gpu.hud_window);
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
    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let (is_game, is_hud, game_ui_consumed) = if let Some(gpu) = self.gpu.as_mut() {
            let is_hud = window_id == gpu.hud_window.id();
            let is_game = window_id == gpu.game_window.id();
            if is_hud {
                let _ = gpu.egui_state.on_window_event(&gpu.hud_window, &event);
            }
            let mut game_ui_consumed = false;
            if is_game {
                let forward_to_game_ui = matches!(
                    event,
                    WindowEvent::CursorMoved { .. }
                        | WindowEvent::CursorLeft { .. }
                        | WindowEvent::CursorEntered { .. }
                        | WindowEvent::ScaleFactorChanged { .. }
                        | WindowEvent::Resized(_)
                        | WindowEvent::MouseInput {
                            button: MouseButton::Left,
                            ..
                        }
                );
                if forward_to_game_ui {
                    let resp = gpu
                        .game_egui_state
                        .on_window_event(&gpu.game_window, &event);
                    game_ui_consumed = resp.consumed
                        || gpu.game_egui_ctx.is_pointer_over_area()
                        || gpu.game_egui_ctx.wants_pointer_input();
                }
            }
            (is_game, is_hud, game_ui_consumed)
        } else {
            (false, false, false)
        };

        match event {
            WindowEvent::CloseRequested => {
                self.set_game_cursor_locked(false);
                self.show_exit_confirm = true;
                self.set_hud_on_top(true);
            }
            WindowEvent::Focused(focused) if is_game => {
                if !focused {
                    self.set_game_cursor_locked(false);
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
                self.capture_window_rects();
            }
            WindowEvent::Moved(_) => {
                self.capture_window_rects();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.input.sprint = mods.state().shift_key();
                self.input.control_down = mods.state().control_key();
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
                    if self.show_first_launch_confirm {
                        if pressed && !event.repeat {
                            match code {
                                KeyCode::KeyS => {
                                    self.show_first_launch_confirm = false;
                                    self.simulate_first_launch();
                                    self.last_frame = Instant::now();
                                }
                                KeyCode::KeyN | KeyCode::Escape => {
                                    self.show_first_launch_confirm = false;
                                    self.last_frame = Instant::now();
                                }
                                _ => {}
                            }
                        }
                        return;
                    }
                    if self.show_save_dialog {
                        if pressed && !event.repeat && code == KeyCode::Escape {
                            self.show_save_dialog = false;
                            self.last_frame = Instant::now();
                        }
                        return;
                    }
                    if self.show_load_dialog {
                        if pressed && !event.repeat && code == KeyCode::Escape {
                            self.show_load_dialog = false;
                            self.last_frame = Instant::now();
                        }
                        return;
                    }
                    if is_hud
                        && self
                            .gpu
                            .as_ref()
                            .is_some_and(|g| g.egui_ctx.wants_keyboard_input())
                    {
                        return;
                    }
                    match code {
                        KeyCode::KeyW | KeyCode::ArrowUp => self.input.forward = pressed,
                        KeyCode::KeyS | KeyCode::ArrowDown => self.input.backward = pressed,
                        KeyCode::KeyA | KeyCode::ArrowLeft => self.input.left = pressed,
                        KeyCode::KeyD | KeyCode::ArrowRight => self.input.right = pressed,
                        KeyCode::ShiftLeft | KeyCode::ShiftRight => self.input.sprint = pressed,
                        KeyCode::ControlLeft | KeyCode::ControlRight => {
                            self.input.control_down = pressed
                        }
                        KeyCode::KeyE => self.input.pitch_up = pressed,
                        KeyCode::KeyQ => self.input.pitch_down = pressed,
                        KeyCode::KeyF if pressed => self.input.fire_pressed = true,
                        KeyCode::Space => {
                            self.input.fire_held = pressed;
                            if pressed {
                                self.input.fire_pressed = true;
                            }
                        }
                        KeyCode::KeyV | KeyCode::KeyC if pressed && !event.repeat => {
                            if !self.camera.first_person {
                                let slot = self.camera.fps_slot();
                                self.player_enabled[slot] = true;
                            }
                            self.input.last_mouse_pos = None;
                            self.camera
                                .set_first_person(!self.camera.first_person, &self.player);
                        }
                        KeyCode::KeyM if pressed && !event.repeat => {
                            if self.camera.first_person {
                                let next_slot: u8 = if self.camera.fps_slot() == 0 { 1 } else { 0 };
                                self.camera.fps_cannon_slot = next_slot;
                                self.player_enabled[next_slot as usize] = true;
                                self.camera.sync_from_fps_cannon(&self.player);
                            }
                        }
                        KeyCode::KeyR if pressed && !event.repeat => {
                            self.player = PlayerState::default();
                            self.camera.roll = 0.0;
                            self.camera.sync_from_fps_cannon(&self.player);
                        }
                        KeyCode::KeyP if pressed && !event.repeat => {
                            if self.match_phase != MatchPhase::Finished {
                                self.paused = !self.paused;
                                if self.paused {
                                    self.set_game_cursor_locked(false);
                                } else {
                                    self.last_frame = Instant::now();
                                }
                            }
                        }
                        KeyCode::KeyH if pressed && !event.repeat => {
                            self.show_help = !self.show_help;
                            if self.show_help {
                                self.set_game_cursor_locked(false);
                                self.set_hud_on_top(true);
                                self.export_help_markdown();
                            }
                        }
                        KeyCode::KeyN if pressed && !event.repeat => {
                            self.switch_active_window_preserving_cursor(is_game);
                        }
                        KeyCode::Escape if pressed && !event.repeat => {
                            if self.game_cursor_locked {
                                // Primo ESC: libera il mouse dalla finestra di gioco senza aprire la modale di uscita
                                self.set_game_cursor_locked(false);
                            } else {
                                self.show_exit_confirm = !self.show_exit_confirm;
                                if self.show_exit_confirm {
                                    self.set_hud_on_top(true);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if is_game => {
                let pressed = state == ElementState::Pressed;
                if pressed && !game_ui_consumed && self.mouse_lock_in_game && !self.game_cursor_locked
                {
                    self.set_game_cursor_locked(true);
                }
                match button {
                    MouseButton::Left => {
                        if pressed && game_ui_consumed && !self.game_cursor_locked {
                            return;
                        }
                        if pressed && !self.input.mouse_left_down {
                            self.input.mouse_fire_pressed = true;
                        }
                        self.input.mouse_left_down = pressed;
                    }
                    MouseButton::Right => {
                        self.input.mouse_right_down = pressed;
                        if !self.camera.first_person
                            && !self.input.mouse_right_down
                            && !self.input.mouse_middle_down
                        {
                            self.input.last_mouse_pos = None;
                        }
                    }
                    MouseButton::Middle => {
                        self.input.mouse_middle_down = pressed;
                        if !self.camera.first_person
                            && !self.input.mouse_right_down
                            && !self.input.mouse_middle_down
                        {
                            self.input.last_mouse_pos = None;
                        }
                    }
                    _ => {}
                }
            }
            WindowEvent::CursorEntered { .. } if is_game => {
                self.game_cursor_inside = true;
            }
            WindowEvent::CursorLeft { .. } if is_game => {
                self.game_cursor_inside = false;
                self.input.last_mouse_pos = None;
                self.input.mouse_edge_turn_x = 0.0;
                if self.game_cursor_hidden {
                    if let Some(ref gpu) = self.gpu {
                        gpu.game_window.set_cursor_visible(true);
                    }
                    self.game_cursor_hidden = false;
                }
            }
            WindowEvent::CursorMoved { position, .. } if is_hud => {
                self.saved_hud_cursor_pos = Some(position);
            }
            WindowEvent::CursorMoved { position, .. } if is_game => {
                self.saved_game_cursor_pos = Some(position);
                self.game_cursor_inside = true;
                if self.game_cursor_locked {
                    // Quando il cursore è bloccato nella finestra di gioco, i delta arrivano da `DeviceEvent::MouseMotion`
                    return;
                }
                let fps_free_aim = self.camera.first_person;
                if !self.paused
                    && !self.has_modal_open()
                    && (fps_free_aim || self.input.mouse_right_down || self.input.mouse_middle_down)
                {
                    if let Some((lx, ly)) = self.input.last_mouse_pos {
                        let dx = (position.x - lx) as f32;
                        let dy = (position.y - ly) as f32;
                        self.apply_relative_mouse_motion(dx, dy, !game_ui_consumed);
                    }
                    self.input.last_mouse_pos = Some((position.x, position.y));
                } else {
                    self.input.last_mouse_pos = None;
                }
            }
            WindowEvent::MouseWheel { delta, .. } if is_game => {
                let (dx, dy) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x * 24.0, y * 24.0),
                    MouseScrollDelta::PixelDelta(p) => (p.x as f32, p.y as f32),
                };
                let snap = self.trackpad.snapshot();
                let mm_touching = !snap.magic_mouse_fingers.is_empty();
                let tp_touching = !snap.fingers.is_empty();
                let from_mm = mm_touching && !tp_touching;
                let from_tp = tp_touching && !mm_touching;

                if from_mm {
                    self.input.magic_mouse_scroll_vis_x = (dx / 24.0).clamp(-1.0, 1.0);
                    self.input.magic_mouse_scroll_vis_y = (dy / 24.0).clamp(-1.0, 1.0);
                } else if from_tp {
                    self.input.trackpad_scroll_vis_x = (dx / 24.0).clamp(-1.0, 1.0);
                    self.input.trackpad_scroll_vis_y = (dy / 24.0).clamp(-1.0, 1.0);
                } else {
                    self.input.trackpad_scroll_vis_x = (dx / 24.0).clamp(-1.0, 1.0);
                    self.input.trackpad_scroll_vis_y = (dy / 24.0).clamp(-1.0, 1.0);
                    self.input.magic_mouse_scroll_vis_x = (dx / 24.0).clamp(-1.0, 1.0);
                    self.input.magic_mouse_scroll_vis_y = (dy / 24.0).clamp(-1.0, 1.0);
                }

                let trackpad_active = (0..2).any(|s| {
                    self.player_enabled[s]
                        && !self.player_auto[s]
                        && self.player_devices[s] == ControlDevice::Trackpad
                });
                let magic_mouse_active = (0..2).any(|s| {
                    self.player_enabled[s]
                        && !self.player_auto[s]
                        && self.player_devices[s] == ControlDevice::MagicMouse
                });

                let route_to_mm = magic_mouse_active && (from_mm || !trackpad_active);
                let route_to_tp = trackpad_active && !route_to_mm;

                if self.camera.first_person {
                    if !self.paused && !self.has_modal_open() {
                        let scroll = dy / 40.0;
                        if self.camera.fps_pullback_enabled {
                            let step = (self.camera.fps_pullback_target * 0.18).max(4.5);
                            self.camera.fps_pullback_target = (self.camera.fps_pullback_target
                                - scroll * step)
                                .clamp(0.0, FPS_MAX_PULLBACK_DIST);
                        } else {
                            self.camera.fps_wheel_zoom =
                                (self.camera.fps_wheel_zoom + scroll * 0.18).clamp(0.0, 1.0);
                        }
                    }
                } else if route_to_mm || route_to_tp {
                    if !self.paused && !self.has_modal_open() {
                        if self.input.sprint {
                            let sens = self.mouse_sens_pct / 100.0;
                            if dx.abs() > 0.0 {
                                self.world_turned_event = true;
                                self.rotate_world_yaw(-dx * 0.004 * sens);
                            }
                            if dy.abs() > 0.0 {
                                self.world_turned_event = true;
                                self.camera.pitch += dy * 0.003 * sens;
                                self.camera.clamp_pitch();
                            }
                        } else if route_to_mm {
                            self.input.magic_mouse_aim_dx -= dx * 0.35;
                            self.input.magic_mouse_aim_dy -= dy * 0.35;
                        } else {
                            self.input.trackpad_aim_dx -= dx * 0.35;
                            self.input.trackpad_aim_dy -= dy * 0.35;
                        }
                    }
                } else {
                    let scroll = dy / 40.0;
                    if !self.camera.first_person {
                        let step = (self.camera.distance * 0.15).max(0.12);
                        self.camera.distance = (self.camera.distance - scroll * step)
                            .clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
                    }
                }
            }
            WindowEvent::PinchGesture { delta, .. } if is_game => {
                self.input.trackpad_pinch_vis = (delta as f32 * 4.0).clamp(-1.0, 1.0);
                if self.camera.first_person {
                    if !self.paused && !self.has_modal_open() {
                        if self.camera.fps_pullback_enabled {
                            let step = (self.camera.fps_pullback_target * 0.85).max(18.0);
                            self.camera.fps_pullback_target = (self.camera.fps_pullback_target
                                - delta as f32 * step)
                                .clamp(0.0, FPS_MAX_PULLBACK_DIST);
                        } else {
                            self.camera.fps_wheel_zoom =
                                (self.camera.fps_wheel_zoom + delta as f32 * 1.2).clamp(0.0, 1.0);
                        }
                    }
                } else {
                    self.camera.distance = (self.camera.distance * (1.0 - delta as f32 * 0.8))
                        .clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
                }
            }
            WindowEvent::RotationGesture { delta, .. } if is_game => {
                self.input.trackpad_rot_vis = (delta as f32 * 0.15).clamp(-1.0, 1.0);
                if !self.paused && !self.has_modal_open() && delta.abs() > 1e-4 {
                    self.world_turned_event = true;
                    let scope_sens = self.camera.fps_scope_move_sens();
                    self.rotate_world_yaw(-(delta as f32) * 0.025 * scope_sens);
                }
            }
            WindowEvent::TouchpadPressure {
                pressure, stage, ..
            } if is_game => {
                self.input.trackpad_pressure = pressure.clamp(0.0, 1.0);
                self.input.trackpad_stage = stage;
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
    fn device_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _device_id: DeviceId,
        event: DeviceEvent,
    ) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.game_cursor_locked && !self.paused && !self.has_modal_open() {
                if let Some(gpu) = self.gpu.as_ref() {
                    let scale = gpu.game_window.scale_factor().max(1.0) as f32;
                    let sz = gpu.game_window.inner_size();
                    let lw = (sz.width as f32 / scale).max(4.0);
                    let lh = (sz.height as f32 / scale).max(4.0);
                    let cur = self
                        .locked_cursor_logical
                        .unwrap_or_else(|| egui::pos2(lw * 0.5, lh * 0.5));
                    let next = egui::pos2(
                        (cur.x + dx as f32).clamp(1.0, lw - 1.0),
                        (cur.y + dy as f32).clamp(1.0, lh - 1.0),
                    );
                    self.locked_cursor_logical = Some(next);
                    self.saved_game_cursor_pos = Some(winit::dpi::PhysicalPosition::new(
                        next.x as f64 * scale as f64,
                        next.y as f64 * scale as f64,
                    ));
                }
                self.apply_relative_mouse_motion(dx as f32, dy as f32, true);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.should_exit {
            self.set_game_cursor_locked(false);
            self.haptics.stop_all(&self.pad);
            std::thread::sleep(std::time::Duration::from_millis(25));
            event_loop.exit();
            return;
        }
        if !self.mouse_lock_in_game || self.paused || self.has_modal_open() {
            self.set_game_cursor_locked(false);
        }
        let active = macos_window::app_is_active();
        if active != self.app_was_active {
            self.app_was_active = active;
            if !active {
                self.set_game_cursor_locked(false);
            }
            if let Some(gpu) = self.gpu.as_ref() {
                macos_window::sync_hud_level_with_app_state(
                    &gpu.hud_window,
                    self.hud_on_top,
                    active,
                );
            }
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
fn build_custom_game_cursor(event_loop: &ActiveEventLoop) -> Option<CustomCursor> {
    const SIZE: usize = 32;
    const CENTER: i32 = 16;
    let mut rgba = vec![0u8; SIZE * SIZE * 4];
    let set_px = |buf: &mut [u8], x: i32, y: i32, c: [u8; 4]| {
        if (0..SIZE as i32).contains(&x) && (0..SIZE as i32).contains(&y) {
            let idx = ((y as usize) * SIZE + (x as usize)) * 4;
            buf[idx..idx + 4].copy_from_slice(&c);
        }
    };
    let dark = [8, 12, 20, 220];
    let cyan = [80, 235, 255, 255];
    let white = [255, 255, 255, 255];

    // Contorno scuro per bracci della croce (distanza 5..=13) e anello
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let dx = x - CENTER;
            let dy = y - CENTER;
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if (dist - 9.0).abs() <= 1.15 && (dx.abs() >= 3 && dy.abs() >= 3) {
                set_px(&mut rgba, x, y, [8, 12, 20, 170]);
            }
        }
    }
    for d in 5..=13 {
        for off in -1..=1 {
            set_px(&mut rgba, CENTER + d, CENTER + off, dark);
            set_px(&mut rgba, CENTER - d, CENTER + off, dark);
            set_px(&mut rgba, CENTER + off, CENTER + d, dark);
            set_px(&mut rgba, CENTER + off, CENTER - d, dark);
        }
    }
    for off_y in -1..=1 {
        for off_x in -1..=1 {
            set_px(&mut rgba, CENTER + off_x, CENTER + off_y, dark);
        }
    }

    // Anello sottile ciano negli ottanti diagonali
    for y in 0..SIZE as i32 {
        for x in 0..SIZE as i32 {
            let dx = x - CENTER;
            let dy = y - CENTER;
            let dist = ((dx * dx + dy * dy) as f32).sqrt();
            if (dist - 9.0).abs() <= 0.55 && (dx.abs() >= 4 && dy.abs() >= 4) {
                set_px(&mut rgba, x, y, [80, 235, 255, 210]);
            }
        }
    }
    // Bracci ciano
    for d in 5..=12 {
        set_px(&mut rgba, CENTER + d, CENTER, cyan);
        set_px(&mut rgba, CENTER - d, CENTER, cyan);
        set_px(&mut rgba, CENTER, CENTER + d, cyan);
        set_px(&mut rgba, CENTER, CENTER - d, cyan);
    }
    // Punto centrale bianco
    set_px(&mut rgba, CENTER, CENTER, white);

    let source = CustomCursor::from_rgba(rgba, SIZE as u16, SIZE as u16, CENTER as u16, CENTER as u16).ok()?;
    Some(event_loop.create_custom_cursor(source))
}

fn main() {
    let event_loop = EventLoop::new().expect("Impossibile creare EventLoop");
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Errore nel loop app");
}
