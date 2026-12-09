mod audio;
mod enemies;
mod geometry;
mod gpu;
mod haptics;
mod mesh_asset;
mod state;
mod ui;

use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use dualsense_mac::{DualSenseReader, DualSenseState};
use glam::{Mat4, Vec3};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::audio::{AudioEngine, SoundEffect};
use crate::enemies::{
    append_distant_enemy_glints, append_enemy_turret_lines, append_spawn_origin_markers,
    append_striker_thrusters, enemy_front_nose_pos, heavy_holds_dome_slot, step_enemy_flight,
    EnemyOptions, EnemyStepOutcome, HeavyTrailsState, StrikerTrailsState, ToxicTrailsState,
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
    default_audio_volume_pct, default_burst_count, default_camera_screen_offset,
    default_enemy_speed_mult,
    default_match_duration_secs,
    default_match_total_enemies, default_max_concurrent_enemies, default_multishot,
    default_p1_device, default_p1_shot_sound, default_p2_device, default_p2_shot_sound,
    default_scan_scale, default_sphere_alpha_pct, default_turret_scale, default_use_turret_mesh,
    default_yaw_detent_ms,
    enemy_lock_score,
    find_enemy_on_meridian,
    find_locked_enemy_with_score,
    find_nearest_ahead_enemy, generate_universe_deepsky, generate_universe_stars,
    generate_visible_spawn_origin, has_centered_enemy_in_dome, help_md_path,
    list_saved_match_names, named_state_json_path, ray_hit_dome,
    sanitize_save_name, segment_hits_sphere, smooth_axis,
    spawn_disintegration_burst, spawn_enemy_deep_space_with_kind, state_json_path,
    step_toward_delta,
    AzimuthDetent, BurstParticle, CameraState, ControlDevice, DomeHitDot, Enemy, EnemyKind, InputState, LaserShot,
    MatchPhase, PlayerState, SavedEnemy, SavedState, ShotSound, SimpleRng, UniverseDeepSky,
    UniverseStar, WindowRect, APP_VERSION,
    BARRIER_RADIUS, DOME_HEIGHT_Y, DOME_RADIUS_XZ, ENEMY_HIT_RADIUS, ENEMY_LOCK_TAN,
    FRAME_DURATION, GRAVITY, JUMP_SPEED, LASER_SPEED, MAST_RADIUS, MAX_AIM_GUIDE_VERTICES,
    MAX_CYLINDER_INSTANCES, MAX_DOT_INSTANCES, MAX_ENEMY_INSTANCES, MAX_HEAVIES_IN_DOME,
    MAX_HEX_FILL_VERTICES,
    MAX_OUTLINE_VERTICES, MAX_UNIVERSE_DEEPSKY, MAX_UNIVERSE_STARS, MAX_ZOOM_DIST,
    MIN_NOSE_PITCH_RAD, MIN_ZOOM_DIST, ROLLING_WINDOW, TARGET_FPS, UNIVERSE_BASE_RADIUS,
    UNIVERSE_GALAXY_COUNT, UNIVERSE_NEBULA_COUNT, UNIVERSE_STAR_COUNT,
};
use crate::ui::{
    draw_exit_confirm_modal, draw_game_clock_overlay, draw_game_minimap_overlay,
    draw_game_scores_overlay, draw_hud_ui, write_help_markdown, UiStateMut,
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

#[cfg(target_os = "macos")]
mod macos_window {
    use std::ffi::{c_char, c_void};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::{Window, WindowLevel};

    extern "C" {
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    const NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_SPACES: usize = 1 << 0;
    const NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE: usize = 1 << 1;
    const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY: usize = 1 << 7;
    const NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY: usize = 1 << 8;
    const NS_WINDOW_BELOW: isize = -1;

    unsafe fn ns_window_from(window: &Window) -> Option<*mut c_void> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return None;
        };
        let ns_view = appkit.ns_view.as_ptr();
        if ns_view.is_null() {
            return None;
        }
        let sel_window = sel_registerName(b"window\0".as_ptr().cast::<c_char>());
        let msg_send: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const c_void);
        let ns_win = msg_send(ns_view, sel_window);
        if ns_win.is_null() {
            None
        } else {
            Some(ns_win)
        }
    }

    /// Configura la finestra Opzioni macOS come ausiliaria così che possa flottare
    /// anche sopra la finestra GPU in Full Screen nativo senza cambiare Space.
    pub fn configure_hud_for_fullscreen_overlay(hud_window: &Window) {
        unsafe {
            let Some(ns_win) = ns_window_from(hud_window) else {
                return;
            };
            let sel_get = sel_registerName(b"collectionBehavior\0".as_ptr().cast::<c_char>());
            let sel_set = sel_registerName(b"setCollectionBehavior:\0".as_ptr().cast::<c_char>());
            let get_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> usize =
                std::mem::transmute(objc_msgSend as *const c_void);
            let set_fn: unsafe extern "C" fn(*mut c_void, *const c_void, usize) =
                std::mem::transmute(objc_msgSend as *const c_void);
            let current = get_fn(ns_win, sel_get);
            let desired = (current
                & !NS_WINDOW_COLLECTION_BEHAVIOR_MOVE_TO_ACTIVE_SPACE
                & !NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_PRIMARY)
                | NS_WINDOW_COLLECTION_BEHAVIOR_CAN_JOIN_ALL_SPACES
                | NS_WINDOW_COLLECTION_BEHAVIOR_FULL_SCREEN_AUXILIARY;
            set_fn(ns_win, sel_set, desired);

            // Assicura trasparenza reale della finestra HUD su macOS
            let sel_set_opaque = sel_registerName(b"setOpaque:\0".as_ptr().cast::<c_char>());
            let set_bool: unsafe extern "C" fn(*mut c_void, *const c_void, bool) =
                std::mem::transmute(objc_msgSend as *const c_void);
            set_bool(ns_win, sel_set_opaque, false);

            let cls_nscolor = objc_getClass(b"NSColor\0".as_ptr().cast::<c_char>());
            if !cls_nscolor.is_null() {
                let sel_clear = sel_registerName(b"clearColor\0".as_ptr().cast::<c_char>());
                let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
                    std::mem::transmute(objc_msgSend as *const c_void);
                let clear_col = get_obj(cls_nscolor, sel_clear);
                let sel_set_bg = sel_registerName(b"setBackgroundColor:\0".as_ptr().cast::<c_char>());
                let set_obj: unsafe extern "C" fn(*mut c_void, *const c_void, *mut c_void) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                set_obj(ns_win, sel_set_bg, clear_col);
            }
        }
    }

    pub fn set_hud_layer_transparent(hud_window: &Window) {
        unsafe {
            let Ok(handle) = hud_window.window_handle() else {
                return;
            };
            let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
                return;
            };
            let ns_view = appkit.ns_view.as_ptr();
            if ns_view.is_null() {
                return;
            }
            let sel_layer = sel_registerName(b"layer\0".as_ptr().cast::<c_char>());
            let get_obj: unsafe extern "C" fn(*mut c_void, *const c_void) -> *mut c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let layer = get_obj(ns_view, sel_layer);
            if !layer.is_null() {
                let sel_set_opaque = sel_registerName(b"setOpaque:\0".as_ptr().cast::<c_char>());
                let set_bool: unsafe extern "C" fn(*mut c_void, *const c_void, bool) =
                    std::mem::transmute(objc_msgSend as *const c_void);
                set_bool(layer, sel_set_opaque, false);
            }
        }
    }

    /// Porta la finestra Opzioni in primo piano (anche sopra Full Screen) o la manda dietro la finestra GPU.
    pub fn set_hud_on_top(hud_window: &Window, game_window: &Window, on_top: bool) {
        configure_hud_for_fullscreen_overlay(hud_window);
        set_hud_layer_transparent(hud_window);
        if on_top {
            hud_window.set_window_level(WindowLevel::AlwaysOnTop);
            hud_window.set_minimized(false);
            hud_window.set_visible(true);
            unsafe {
                if let Some(ns_hud) = ns_window_from(hud_window) {
                    let sel_front =
                        sel_registerName(b"orderFrontRegardless\0".as_ptr().cast::<c_char>());
                    let front_fn: unsafe extern "C" fn(*mut c_void, *const c_void) =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    front_fn(ns_hud, sel_front);
                }
            }
            hud_window.focus_window();
        } else {
            hud_window.set_window_level(WindowLevel::Normal);
            unsafe {
                if let (Some(ns_hud), Some(ns_game)) =
                    (ns_window_from(hud_window), ns_window_from(game_window))
                {
                    let sel_win_num = sel_registerName(b"windowNumber\0".as_ptr().cast::<c_char>());
                    let win_num_fn: unsafe extern "C" fn(*mut c_void, *const c_void) -> isize =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    let game_num = win_num_fn(ns_game, sel_win_num);

                    let sel_order =
                        sel_registerName(b"orderWindow:relativeTo:\0".as_ptr().cast::<c_char>());
                    let order_fn: unsafe extern "C" fn(*mut c_void, *const c_void, isize, isize) =
                        std::mem::transmute(objc_msgSend as *const c_void);
                    order_fn(ns_hud, sel_order, NS_WINDOW_BELOW, game_num);
                }
            }
            game_window.focus_window();
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod macos_window {
    use winit::window::{Window, WindowLevel};

    pub fn configure_hud_for_fullscreen_overlay(_hud_window: &Window) {}

    pub fn set_hud_layer_transparent(_hud_window: &Window) {}

    pub fn set_hud_on_top(hud_window: &Window, game_window: &Window, on_top: bool) {
        if on_top {
            hud_window.set_window_level(WindowLevel::AlwaysOnTop);
            hud_window.set_minimized(false);
            hud_window.focus_window();
        } else {
            hud_window.set_window_level(WindowLevel::Normal);
            game_window.focus_window();
        }
    }
}

struct App {
    gpu: Option<GpuState>,
    pad: DualSenseReader,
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
    close_threat_check_timer: f32,
    close_threat_present: bool,
    prealarm_threat_present: bool,
    burst_remaining: [u8; 2],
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
    player_auto_elevation: [bool; 2],
    player_fire_only_centered: [bool; 2],
    player_devices: [ControlDevice; 2],
    player_sight_on: [bool; 2],
    player_burst_count: [u8; 2],
    player_scan_scale: [u8; 2],
    player_multishot: [u8; 2],
    player_scores: [u32; 2],
    player_kills: [u32; 2],
    player_shots_fired: [u32; 2],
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
    show_grid: bool,
    show_compass: bool,
    show_minimap: bool,
    show_arrow: bool,
    show_outer_dome: bool,
    show_barrier_dome: bool,
    show_universe: bool,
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
    show_enemy_droplines: bool,
    show_aim_arc_guides: bool,
    enemy_options: EnemyOptions,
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
    haptics: HapticsEngine,
    haptics_options: HapticsOptions,
    prev_joy_locked_id: Option<u64>,
    color_wheel_hsva: [f32; 4],
    color_wheel_hex: String,
    show_help: bool,
    move_speed_pct: f32,
    rot_speed_pct: f32,
    auto_yaw_enabled: bool,
    auto_yaw_deg_per_sec: f32,
    mouse_sens_pct: f32,
    sphere_alpha_pct: f32,
    nose_alpha_pct: f32,
    turret_scale: f32,
    use_turret_mesh: bool,
    turret_mesh_mh: bool,
    turret_dark_color: bool,
    game_window_rect: Option<WindowRect>,
    hud_window_rect: Option<WindowRect>,
    last_save_status: String,
    hud_on_top: bool,
    show_exit_confirm: bool,
    show_first_launch_confirm: bool,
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
        let (saved, last_save_status) = if let Some(s) = loaded_saved {
            if is_verbose() {
                println!("Stato caricato da {}", path.display());
            }
            (s, format!("Caricato: {}", path.display()))
        } else {
            (
                SavedState::first_launch_default(),
                String::from("Stato iniziale di default (primo avvio)"),
            )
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
            close_threat_check_timer: 0.0,
            close_threat_present: false,
            prealarm_threat_present: false,
            burst_remaining: [0, 0],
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
            player_auto_elevation: [false, false],
            player_fire_only_centered: [false, false],
            player_devices: [default_p1_device(), default_p2_device()],
            player_sight_on: [true, true],
            player_burst_count: [default_burst_count(), default_burst_count()],
            player_scan_scale: [default_scan_scale(), default_scan_scale()],
            player_multishot: [default_multishot(), default_multishot()],
            player_scores: [0, 0],
            player_kills: [0, 0],
            player_shots_fired: [0, 0],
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
            show_grid: false,
            show_compass: false,
            show_minimap: true,
            show_arrow: false,
            show_outer_dome: false,
            show_barrier_dome: false,
            show_universe: true,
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
            show_enemy_droplines: false,
            show_aim_arc_guides: true,
            enemy_options: EnemyOptions::default(),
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
            haptics: HapticsEngine::new(),
            haptics_options: HapticsOptions::default(),
            prev_joy_locked_id: None,
            color_wheel_hsva: [240.0 / 360.0, 1.0, 112.0 / 255.0, 1.0],
            color_wheel_hex: String::from("#000070ff"),
            show_help: false,
            move_speed_pct: 100.0,
            rot_speed_pct: 100.0,
            auto_yaw_enabled: true,
            auto_yaw_deg_per_sec: crate::state::default_auto_yaw_deg_per_sec(),
            mouse_sens_pct: 100.0,
            sphere_alpha_pct: default_sphere_alpha_pct(),
            nose_alpha_pct: default_sphere_alpha_pct(),
            turret_scale: default_turret_scale(),
            use_turret_mesh: default_use_turret_mesh(),
            turret_mesh_mh: false,
            turret_dark_color: false,
            game_window_rect: None,
            hud_window_rect: None,
            last_save_status,
            hud_on_top: false,
            show_exit_confirm: false,
            show_first_launch_confirm: false,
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
    fn apply_saved_state(&mut self, saved: SavedState, apply_window_rects: bool) {
        self.turret_scale = saved.turret_scale.clamp(1.0, 10.0);
        self.use_turret_mesh = saved.use_turret_mesh;
        self.turret_mesh_mh = saved.turret_mesh_mh;
        self.turret_dark_color = saved.turret_dark_color;
        self.player = PlayerState::default();
        self.player.scale = self.turret_scale;
        self.player.use_turret_mesh = self.use_turret_mesh;
        self.player.pos = Vec3::new(0.0, self.player.half_height(), 0.0);
        self.player.facing_yaw = saved.player_facing_yaw;
        self.player.cannon2_yaw = saved.player2_facing_yaw;

        self.camera.yaw = saved.camera_yaw;
        self.camera.pitch = saved.camera_pitch;
        self.camera.roll = 0.0;
        self.camera.distance = saved.camera_distance.clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
        self.camera.first_person = saved.first_person;
        self.camera.screen_offset = [
            saved.camera_screen_offset[0].clamp(-0.85, 0.85),
            saved.camera_screen_offset[1].clamp(-0.85, 0.85),
        ];
        self.camera.clamp_pitch();

        self.swap_sticks = saved.swap_sticks;
        self.invert_cannon_y = saved.invert_cannon_y;
        self.rotate_turret_with_world = saved.rotate_turret_with_world;
        self.yaw_detent_ms = saved.yaw_detent_ms.min(1000);
        self.gyro_aim = saved.gyro_aim;
        self.show_joystick_widget = saved.show_joystick_widget;
        self.show_grid = saved.show_grid;
        self.show_compass = saved.show_compass;
        self.show_minimap = saved.show_minimap;
        self.show_arrow = saved.show_arrow;

        self.player_enabled = [saved.p1_enabled, saved.p2_enabled];
        self.player_auto = [saved.p1_auto, saved.p2_auto];
        self.player_sniffer = [saved.p1_sniffer, saved.p2_sniffer];
        self.player_auto_elevation = [saved.p1_auto_elevation, saved.p2_auto_elevation];
        self.player_fire_only_centered = [saved.p1_fire_only_centered, saved.p2_fire_only_centered];
        self.player_devices = [saved.p1_device, saved.p2_device];
        if self.player_devices[0] != ControlDevice::None
            && self.player_devices[0] == self.player_devices[1]
        {
            self.player_devices[1] = ControlDevice::None;
        }
        self.player_sight_on = [saved.sight_laser_on, saved.p2_sight_laser_on];
        self.player_burst_count = [
            saved.p1_burst_count.clamp(1, 6),
            saved.p2_burst_count.clamp(1, 6),
        ];
        self.player_scan_scale = [
            saved.p1_scan_scale.clamp(1, 4),
            saved.p2_scan_scale.clamp(1, 4),
        ];
        self.player_multishot = [saved.p1_multishot.min(100), saved.p2_multishot.min(100)];

        self.show_outer_dome = saved.show_outer_dome;
        self.show_barrier_dome = saved.show_barrier_dome;
        self.show_universe = saved.show_universe;
        self.universe_twinkle = saved.universe_twinkle;
        if saved.universe_stars.is_empty() {
            self.universe_stars = generate_universe_stars(&mut self.rng, UNIVERSE_STAR_COUNT);
        } else {
            self.universe_stars = saved
                .universe_stars
                .into_iter()
                .take(MAX_UNIVERSE_STARS)
                .enumerate()
                .map(|(i, mut s)| {
                    let d = Vec3::from(s.dir).normalize_or_zero();
                    s.dir = if d.length_squared() > 0.5 {
                        d.to_array()
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    s.size = s.size.clamp(0.0006, 0.008);
                    s.brightness = s.brightness.clamp(0.15, 1.0);
                    // Retrocompatibilità con JSON salvati prima di pallini/stelline/baluginio
                    if s.twinkle_speed <= 0.01 {
                        let h = ((i as u32).wrapping_mul(2654435761) ^ 0x9E37_79B9) as f32
                            / (u32::MAX as f32);
                        s.is_star_shape = h < 0.42;
                        s.twinkle_phase = (h * 61.3) % std::f32::consts::TAU;
                        s.twinkle_speed = 1.1 + ((h * 17.7) % 1.0) * 2.5;
                        s.spike_angle = ((h * 37.1) % 1.0) * std::f32::consts::FRAC_PI_2;
                    }
                    s
                })
                .collect();
        }
        if saved.universe_deepsky.is_empty() {
            self.universe_deepsky = generate_universe_deepsky(
                &mut self.rng,
                UNIVERSE_GALAXY_COUNT,
                UNIVERSE_NEBULA_COUNT,
            );
        } else {
            self.universe_deepsky = saved
                .universe_deepsky
                .into_iter()
                .take(MAX_UNIVERSE_DEEPSKY)
                .map(|mut obj| {
                    let d = Vec3::from(obj.dir).normalize_or_zero();
                    obj.dir = if d.length_squared() > 0.5 {
                        d.to_array()
                    } else {
                        [0.0, 1.0, 0.0]
                    };
                    obj.size = obj.size.clamp(0.02, 0.45);
                    obj.opacity = obj.opacity.clamp(0.05, 0.85);
                    obj.aspect = obj.aspect.clamp(0.25, 1.0);
                    obj
                })
                .collect();
        }
        self.universe_seed = if saved.universe_seed.is_finite() && saved.universe_seed != 0.0 {
            saved.universe_seed
        } else {
            self.rng.range_f32(1.0, 999.0)
        };
        self.universe_gpu_dirty = true;
        self.last_universe_radius = 0.0;
        self.show_outer_wire = saved.show_outer_wire;
        self.show_barrier_wire = saved.show_barrier_wire;
        self.cull_outer_wire_back = saved.cull_outer_wire_back;
        self.cull_barrier_wire_back = saved.cull_barrier_wire_back;
        self.ground_terrain = saved.ground_terrain.min(3);
        self.show_enemy_droplines = saved.show_enemy_droplines;
        self.show_aim_arc_guides = saved.show_aim_arc_guides;

        self.enemy_options = saved.enemy_options;
        self.enemy_options.toxic_trails_max_emitters =
            self.enemy_options.toxic_trails_max_emitters.clamp(1, 5);
        self.enemy_options.striker_trails_max_emitters =
            self.enemy_options.striker_trails_max_emitters.clamp(1, 5);
        self.enemy_options.scout_mesh_scale =
            self.enemy_options.scout_mesh_scale.clamp(0.25, 3.0);
        self.enemy_options.striker_mesh_scale =
            self.enemy_options.striker_mesh_scale.clamp(0.25, 3.0);
        self.enemy_options.heavy_mesh_scale =
            self.enemy_options.heavy_mesh_scale.clamp(0.25, 3.0);
        self.enemy_options.spawn_origins.truncate(1);

        self.depth_lighting_fog = saved.depth_lighting_fog;
        self.hide_scan_on_lock = saved.hide_scan_on_lock;
        self.show_scan_tunnel = saved.show_scan_tunnel;
        self.show_scan_target_slice = saved.show_scan_target_slice;

        self.audio_enabled = saved.audio_enabled;
        self.audio_laser_enabled = saved.audio_laser_enabled;
        self.player_shot_sound = [saved.p1_shot_sound, saved.p2_shot_sound];
        self.audio_hit_enabled = saved.audio_hit_enabled;
        self.audio_barrier_enabled = saved.audio_barrier_enabled;
        self.audio_volume_pct = saved.audio_volume_pct.clamp(0.0, 100.0);

        self.haptics_options = saved.haptics_options;
        self.haptics_options.intensity_pct = self.haptics_options.intensity_pct.clamp(0.0, 100.0);

        self.match_duration_secs = saved.match_duration_secs.clamp(10, 20000);
        self.match_time_left = self.match_duration_secs as f32;
        self.continuous_mode = saved.continuous_mode;
        self.match_total_enemies = saved.match_total_enemies.clamp(1, 5000);
        self.max_concurrent_enemies = saved.max_concurrent_enemies.clamp(1, 100);
        self.enemy_speed_mult = saved.enemy_speed_mult.clamp(0.5, 3.0);

        self.move_speed_pct = saved.move_speed_pct.clamp(10.0, 150.0);
        self.rot_speed_pct = saved.rot_speed_pct.clamp(10.0, 150.0);
        self.auto_yaw_enabled = saved.auto_yaw_enabled;
        self.auto_yaw_deg_per_sec = saved.auto_yaw_deg_per_sec.clamp(-180.0, 180.0);
        self.mouse_sens_pct = saved.mouse_sens_pct.clamp(10.0, 200.0);
        self.sphere_alpha_pct = saved.sphere_alpha_pct.clamp(0.0, 100.0);
        self.nose_alpha_pct = saved.nose_alpha_pct.clamp(10.0, 100.0);

        if apply_window_rects {
            self.game_window_rect = saved.game_window_rect;
            self.hud_window_rect = saved.hud_window_rect;
        }

        self.enemies = saved
            .saved_enemies
            .into_iter()
            .map(SavedEnemy::into_enemy)
            .collect();
        self.next_enemy_id = self
            .enemies
            .iter()
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .max(1);
        self.enemies_spawned_total = saved
            .enemies_spawned_total
            .max(self.enemies.len() as u32);
        self.paused = saved.paused;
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
    /// Simula un primo avvio pulito: elimina il file JSON salvato, ripristina tutti i settings
    /// di default e azzera lo stato live della partita.
    fn simulate_first_launch(&mut self) {
        let path = state_json_path();
        if path.exists() {
            if let Err(err) = std::fs::remove_file(&path) {
                eprintln!("Avviso rimozione {}: {err}", path.display());
            }
        }

        self.apply_saved_state(SavedState::first_launch_default(), false);

        self.lasers.clear();
        self.dome_hits.clear();
        self.particles.clear();
        self.dome_breaches.clear();
        self.striker_trails.clear();
        self.heavy_trails.clear();
        self.toxic_trails.clear();
        self.locked_enemy_id = [None, None];
        self.enemy_spawn_timer = 0.6;
        self.radar_angle = 0.0;
        self.enemies_shot_down = 0;
        self.enemies_barrier_destroyed = 0;
        self.enemies_retreated = 0;
        self.fire_cooldown = [0.0, 0.0];
        self.cannon_recoil_timer = [0.0, 0.0];
        self.auto_fire_delay = [0.0, 0.0];
        self.auto_sniffer_mult = [0.25, 0.25];
        self.auto_prev_locked = [false, false];
        self.auto_threat_timer = [0.0, 0.0];
        self.auto_priority_id = [None, None];
        self.close_threat_check_timer = 0.0;
        self.close_threat_present = false;
        self.prealarm_threat_present = false;
        self.burst_remaining = [0, 0];
        self.prev_fire_requested = [false, false];
        self.multishot_remaining = [0, 0];
        self.multishot_target_id = [None, None];
        self.multishot_shot_ids = [Vec::new(), Vec::new()];
        self.player_scores = [0, 0];
        self.player_kills = [0, 0];
        self.player_shots_fired = [0, 0];
        self.player_misses = [0, 0];
        self.match_phase = MatchPhase::Idle;
        self.match_ended_by_timeout = false;
        self.match_end_enemies_remaining = 0;
        self.match_elapsed_secs = 0.0;
        self.last_save_status =
            String::from("Simulato primo avvio (JSON rimosso, default ripristinati)");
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
    fn capture_window_rects(&mut self) {
        let Some(gpu) = self.gpu.as_ref() else {
            return;
        };
        let read_rect = |w: &Window| -> Option<WindowRect> {
            let sf = w.scale_factor().max(1.0);
            let pos = w.outer_position().ok()?;
            let size = w.inner_size();
            let lw = size.width as f64 / sf;
            let lh = size.height as f64 / sf;
            if lw < 200.0 || lh < 180.0 {
                return None;
            }
            Some(WindowRect {
                x: pos.x as f64 / sf,
                y: pos.y as f64 / sf,
                width: lw,
                height: lh,
            })
        };
        if let Some(r) = read_rect(&gpu.game_window) {
            self.game_window_rect = Some(r);
        }
        if let Some(r) = read_rect(&gpu.hud_window) {
            self.hud_window_rect = Some(r);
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
    fn has_modal_open(&self) -> bool {
        self.show_exit_confirm
            || self.show_first_launch_confirm
            || self.show_save_dialog
            || self.show_load_dialog
    }

    fn save_state(&mut self) {
        self.save_state_with_optional_name(None);
    }

    fn save_state_with_optional_name(&mut self, match_name: Option<&str>) {
        self.capture_window_rects();
        let path = state_json_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let saved = SavedState {
            player_pos: self.player.pos.to_array(),
            player_facing_yaw: self.player.facing_yaw,
            player2_facing_yaw: self.player.cannon2_yaw,
            camera_yaw: self.camera.yaw,
            camera_pitch: self.camera.pitch,
            camera_distance: self.camera.distance,
            first_person: self.camera.first_person,
            swap_sticks: self.swap_sticks,
            invert_cannon_y: self.invert_cannon_y,
            rotate_turret_with_world: self.rotate_turret_with_world,
            show_joystick_widget: self.show_joystick_widget,
            show_grid: self.show_grid,
            show_compass: self.show_compass,
            show_minimap: self.show_minimap,
            show_arrow: self.show_arrow,
            p1_enabled: self.player_enabled[0],
            p2_enabled: self.player_enabled[1],
            p1_auto: self.player_auto[0],
            p2_auto: self.player_auto[1],
            p1_sniffer: self.player_sniffer[0],
            p2_sniffer: self.player_sniffer[1],
            p1_auto_elevation: self.player_auto_elevation[0],
            p2_auto_elevation: self.player_auto_elevation[1],
            p1_fire_only_centered: self.player_fire_only_centered[0],
            p2_fire_only_centered: self.player_fire_only_centered[1],
            sight_laser_on: self.player_sight_on[0],
            p2_sight_laser_on: self.player_sight_on[1],
            p1_device: self.player_devices[0],
            p2_device: self.player_devices[1],
            p1_burst_count: self.player_burst_count[0],
            p2_burst_count: self.player_burst_count[1],
            p1_scan_scale: self.player_scan_scale[0],
            p2_scan_scale: self.player_scan_scale[1],
            p1_multishot: self.player_multishot[0].min(100),
            p2_multishot: self.player_multishot[1].min(100),
            show_outer_dome: self.show_outer_dome,
            show_barrier_dome: self.show_barrier_dome,
            show_outer_wire: self.show_outer_wire,
            show_barrier_wire: self.show_barrier_wire,
            cull_outer_wire_back: self.cull_outer_wire_back,
            cull_barrier_wire_back: self.cull_barrier_wire_back,
            ground_terrain: self.ground_terrain.min(3),
            show_enemy_droplines: self.show_enemy_droplines,
            show_aim_arc_guides: self.show_aim_arc_guides,
            depth_lighting_fog: self.depth_lighting_fog,
            hide_scan_on_lock: self.hide_scan_on_lock,
            show_scan_tunnel: self.show_scan_tunnel,
            show_scan_target_slice: self.show_scan_target_slice,
            audio_enabled: self.audio_enabled,
            audio_laser_enabled: self.audio_laser_enabled,
            p1_shot_sound: self.player_shot_sound[0],
            p2_shot_sound: self.player_shot_sound[1],
            audio_hit_enabled: self.audio_hit_enabled,
            audio_barrier_enabled: self.audio_barrier_enabled,
            audio_volume_pct: self.audio_volume_pct,
            match_duration_secs: self.match_duration_secs,
            continuous_mode: self.continuous_mode,
            match_total_enemies: self.match_total_enemies,
            max_concurrent_enemies: self.max_concurrent_enemies,
            enemy_speed_mult: self.enemy_speed_mult.clamp(0.5, 3.0),
            move_speed_pct: self.move_speed_pct,
            rot_speed_pct: self.rot_speed_pct,
            auto_yaw_enabled: self.auto_yaw_enabled,
            auto_yaw_deg_per_sec: self.auto_yaw_deg_per_sec,
            mouse_sens_pct: self.mouse_sens_pct,
            sphere_alpha_pct: self.sphere_alpha_pct,
            nose_alpha_pct: self.nose_alpha_pct,
            turret_scale: self.turret_scale,
            use_turret_mesh: self.use_turret_mesh,
            turret_mesh_mh: self.turret_mesh_mh,
            turret_dark_color: self.turret_dark_color,
            gyro_aim: self.gyro_aim,
            game_window_rect: self.game_window_rect,
            hud_window_rect: self.hud_window_rect,
            saved_enemies: self.enemies.iter().map(SavedEnemy::from_enemy).collect(),
            enemies_spawned_total: self.enemies_spawned_total,
            paused: self.paused,
            enemy_options: {
                let mut eo = self.enemy_options.clone();
                eo.toxic_trails_max_emitters = eo.toxic_trails_max_emitters.clamp(1, 5);
                eo.striker_trails_max_emitters = eo.striker_trails_max_emitters.clamp(1, 5);
                eo.scout_mesh_scale = eo.scout_mesh_scale.clamp(0.25, 3.0);
                eo.striker_mesh_scale = eo.striker_mesh_scale.clamp(0.25, 3.0);
                eo.heavy_mesh_scale = eo.heavy_mesh_scale.clamp(0.25, 3.0);
                eo.spawn_origins.truncate(1);
                eo
            },
            haptics_options: {
                let mut ho = self.haptics_options.clone();
                ho.intensity_pct = ho.intensity_pct.clamp(0.0, 100.0);
                ho
            },
            show_universe: self.show_universe,
            universe_twinkle: self.universe_twinkle,
            universe_stars: self.universe_stars.clone(),
            universe_deepsky: self.universe_deepsky.clone(),
            universe_seed: self.universe_seed,
            camera_screen_offset: self.camera.screen_offset,
            yaw_detent_ms: self.yaw_detent_ms.min(1000),
        };
        match serde_json::to_string_pretty(&saved) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&path, &json) {
                    self.last_save_status = format!("Errore salvataggio: {err}");
                    eprintln!("Errore salvataggio stato JSON: {err}");
                } else if let Some(raw_name) = match_name {
                    let clean = sanitize_save_name(raw_name);
                    if let Some(named_path) = named_state_json_path(&clean) {
                        if let Err(err) = std::fs::write(&named_path, &json) {
                            self.last_save_status =
                                format!("Default salvato, errore partita '{clean}': {err}");
                            eprintln!("Errore salvataggio partita JSON: {err}");
                        } else {
                            self.last_save_status =
                                format!("Salvato default + partita '{clean}'");
                            self.saved_match_names = list_saved_match_names();
                        }
                    } else {
                        self.last_save_status = format!("Salvato: {}", path.display());
                    }
                } else {
                    self.last_save_status = format!("Salvato: {}", path.display());
                    if is_verbose() {
                        println!("Stato salvato in {}", path.display());
                    }
                }
            }
            Err(err) => {
                self.last_save_status = format!("Errore serializzazione: {err}");
                eprintln!("Errore serializzazione JSON: {err}");
            }
        }
    }

    fn export_help_markdown(&mut self) {
        let path = help_md_path();
        match write_help_markdown(&path) {
            Ok(()) => {
                self.last_save_status = format!("Help salvato: {}", path.display());
                if is_verbose() {
                    println!("Help esportato in {}", path.display());
                }
            }
            Err(err) => {
                self.last_save_status = format!("Errore salvataggio Help: {err}");
                eprintln!("Errore salvataggio Help Markdown: {err}");
            }
        }
    }

    fn load_state_from_path(&mut self, path: &std::path::Path, label: &str) {
        let raw = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(err) => {
                self.last_save_status = format!("Errore lettura '{label}': {err}");
                return;
            }
        };
        let parsed: SavedState = match serde_json::from_str(&raw) {
            Ok(s) => s,
            Err(err) => {
                self.last_save_status = format!("JSON non valido '{label}': {err}");
                return;
            }
        };
        self.apply_saved_state(parsed, false);
        self.lasers.clear();
        self.dome_hits.clear();
        self.particles.clear();
        self.dome_breaches.clear();
        self.striker_trails.clear();
        self.heavy_trails.clear();
        self.toxic_trails.clear();
        self.locked_enemy_id = [None, None];
        self.burst_remaining = [0, 0];
        self.multishot_remaining = [0, 0];
        self.multishot_target_id = [None, None];
        self.multishot_shot_ids = [Vec::new(), Vec::new()];
        self.auto_threat_timer = [0.0, 0.0];
        self.auto_priority_id = [None, None];
        self.close_threat_check_timer = 0.0;
        self.close_threat_present = false;
        self.prealarm_threat_present = false;
        self.match_ended_by_timeout = false;
        self.match_end_enemies_remaining = 0;
        self.last_frame = Instant::now();
        self.last_save_status = format!("Caricato: {label}");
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
    /// precedenza e l'altro cannone esclude quel bersaglio per cercarne uno diverso.
    fn compute_exclusive_locks_for(
        player: &PlayerState,
        enemies: &[Enemy],
        player_scan_scale: [u8; 2],
        player_auto: [bool; 2],
        prev_locked_id: [Option<u64>; 2],
        active_slots: [bool; 2],
        sight_active: [bool; 2],
    ) -> [Option<usize>; 2] {
        let origins = [player.cannon_tip(0), player.cannon_tip(1)];
        let dirs = [player.cannon_dir(0), player.cannon_dir(1)];
        let scales = [
            player_scan_scale[0].clamp(1, 4) as f32,
            player_scan_scale[1].clamp(1, 4) as f32,
        ];
        let can_lock = [
            active_slots[0] && sight_active[0],
            active_slots[1] && sight_active[1],
        ];

        // Verifica se ciascuno slot ha ancora nella piramide il bersaglio agganciato al frame precedente
        // (se il bersaglio è ancora nel cono rimane saldamente agganciato anche mentre si muove in modo sinuoso)
        let mut kept_idx: [Option<usize>; 2] = [None, None];
        for slot in 0..2 {
            if !can_lock[slot] {
                continue;
            }
            if let Some(prev_id) = prev_locked_id[slot] {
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
                    resolved[1] = find_locked_enemy_with_score(
                        origins[1],
                        dirs[1],
                        enemies,
                        scales[1],
                        taken0,
                    )
                    .map(|(i, _)| i);
                }
            }
            (None, Some(i1)) => {
                resolved[1] = Some(i1);
                if can_lock[0] {
                    let taken1 = Some(enemies[i1].id);
                    resolved[0] = find_locked_enemy_with_score(
                        origins[0],
                        dirs[0],
                        enemies,
                        scales[0],
                        taken1,
                    )
                    .map(|(i, _)| i);
                }
            }
            (None, None) => {
                let c0 = if can_lock[0] {
                    find_locked_enemy_with_score(origins[0], dirs[0], enemies, scales[0], None)
                } else {
                    None
                };
                let c1 = if can_lock[1] {
                    find_locked_enemy_with_score(origins[1], dirs[1], enemies, scales[1], None)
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
                        resolved[loser] = find_locked_enemy_with_score(
                            origins[loser],
                            dirs[loser],
                            enemies,
                            scales[loser],
                            Some(taken_id),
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
    fn update(&mut self, dt: f32) -> (bool, (f32, f32), (f32, f32)) {
        let mut lx = 0.0f32;
        let mut ly = 0.0f32;
        let mut rx = 0.0f32;
        let mut ry = 0.0f32;
        let mut pad_r1 = false;
        let mut pad_square = false;
        let mut jump = self.input.jump_pressed;
        let kb_fire = self.input.fire_pressed || self.input.fire_held;
        let mouse_fire = self.input.mouse_left_down || self.input.mouse_fire_pressed;
        let mouse_dx = self.input.mouse_aim_dx;
        let mouse_dy = self.input.mouse_aim_dy;
        self.input.jump_pressed = false;
        self.input.fire_pressed = false;
        self.input.mouse_fire_pressed = false;
        self.input.mouse_aim_dx = 0.0;
        self.input.mouse_aim_dy = 0.0;

        let pad_connected = self.pad.is_connected();
        let mut resumed_this_frame = false;
        if pad_connected {
            let st = self.pad.state();
            if st.options_button && !self.prev_options && self.match_phase != MatchPhase::Finished {
                let was_paused = self.paused;
                self.paused = !self.paused;
                if was_paused && !self.paused {
                    resumed_this_frame = true;
                    self.last_frame = Instant::now();
                }
            }
            self.prev_options = st.options_button;

            if st.cross && !self.prev_cross && !self.has_modal_open() {
                self.player_devices.swap(0, 1);
            }
            self.prev_cross = st.cross;
        }

        if self.paused || self.has_modal_open() {
            return (pad_connected, (0.0, 0.0), (0.0, 0.0));
        }
        let dt = if resumed_this_frame { 0.0 } else { dt };

        for cd in &mut self.fire_cooldown {
            *cd = (*cd - dt).max(0.0);
        }
        for rt in &mut self.cannon_recoil_timer {
            *rt = (*rt - dt).max(0.0);
        }
        for d in &mut self.auto_fire_delay {
            *d = (*d - dt).max(0.0);
        }

        // Aggiornamento tempo trascorso e countdown partita
        if self.continuous_mode && self.match_phase == MatchPhase::Finished {
            self.match_phase = MatchPhase::Running;
            self.match_ended_by_timeout = false;
            self.match_end_enemies_remaining = 0;
        }
        if self.match_phase != MatchPhase::Finished {
            self.match_elapsed_secs += dt;
        }
        if !self.continuous_mode && self.match_phase == MatchPhase::Running {
            self.match_time_left = (self.match_time_left - dt).max(0.0);
            if self.match_time_left <= 0.0 {
                self.match_phase = MatchPhase::Finished;
                self.match_ended_by_timeout = true;
                self.match_end_enemies_remaining = self
                    .match_total_enemies
                    .saturating_sub(self.enemies_spawned_total)
                    + self.enemies.len() as u32;
                self.paused = false;
            }
        }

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

            let pad_r2_fire =
                self.haptics_options.r2_fire_enabled && (st.r2 || st.r2_analog > 0.45);
            pad_r1 = st.r1 || pad_r2_fire;
            pad_square = st.square;
            if st.dpad_down && !self.prev_dpad_down {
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
                let zoom_in = if self.haptics_options.r2_fire_enabled {
                    0.0
                } else {
                    st.r2_analog
                };
                let dpad_zoom = if self.haptics_options.r2_fire_enabled {
                    -(st.dpad_up as i8) as f32 * 0.65
                } else {
                    0.0
                };
                self.camera.distance = (self.camera.distance
                    + (st.l2_analog - zoom_in + dpad_zoom) * zoom_step * dt)
                    .clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
            }

            self.prev_dpad_down = st.dpad_down;
            self.prev_triangle = st.triangle;
            self.prev_circle = st.circle;
            if st.create_button && !self.prev_create {
                self.reset_view();
            }
            self.prev_create = st.create_button;
        }

        let rot_mult = self.rot_speed_pct / 100.0;
        if self.auto_yaw_enabled && self.auto_yaw_deg_per_sec.abs() > 1e-4 {
            self.camera.yaw = (self.camera.yaw + self.auto_yaw_deg_per_sec.to_radians() * dt)
                .rem_euclid(std::f32::consts::TAU);
        }
        let mouse_sens = self.mouse_sens_pct / 100.0;

        let kb_target_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_target_y = ((self.input.forward as i32 - self.input.backward as i32)
            + (self.input.pitch_up as i32 - self.input.pitch_down as i32))
            .clamp(-1, 1) as f32;
        self.input.kb_smooth_x = smooth_axis(self.input.kb_smooth_x, kb_target_x, dt);
        self.input.kb_smooth_y = smooth_axis(self.input.kb_smooth_y, kb_target_y, dt);

        // Rileva subito lo stato del tasto sparo per ciascuno slot
        let mut fire_requested = [false; 2];
        for slot in 0..2 {
            if !self.player_enabled[slot] {
                continue;
            }
            fire_requested[slot] = match self.player_devices[slot] {
                ControlDevice::Joystick1 => pad_r1,
                ControlDevice::Mouse => mouse_fire,
                ControlDevice::Keyboard => kb_fire,
                ControlDevice::None | ControlDevice::Joystick2 => false,
            };
        }

        // Se il tasto sparo è rilasciato e giro il mondo, termina la sequenza multisparo e ricalcola i bersagli
        let stick_rotates_world = !pad_square;
        let world_turned = self.world_turned_event
            || (stick_rotates_world && (lx.abs() > 1e-4 || ly.abs() > 1e-4))
            || (self.input.sprint
                && (self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4));
        self.world_turned_event = false;
        if world_turned {
            for slot in 0..2 {
                if self.is_multishot_active(slot) && !fire_requested[slot] {
                    self.cancel_multishot(slot);
                }
            }
        }

        // Controlli vista mondo condivisi (Stick SX: con Quadrato sposta il centro scena nella finestra GPU,
        // altrimenti ruota/inclina il mondo; Shift+Frecce/WASD ruota/inclina)
        let mut world_turned_turret = self.rotate_turret_with_world && self.input.mouse_middle_down;
        if pad_square {
            if !self.camera.first_person && (lx.abs() > 1e-4 || ly.abs() > 1e-4) {
                let pan_speed = 0.85 * rot_mult;
                self.camera.screen_offset[0] =
                    (self.camera.screen_offset[0] + lx * pan_speed * dt).clamp(-0.85, 0.85);
                self.camera.screen_offset[1] =
                    (self.camera.screen_offset[1] - ly * pan_speed * dt).clamp(-0.85, 0.85);
            }
        } else {
            if lx.abs() > 1e-4 {
                self.rotate_world_yaw(lx * 2.4 * rot_mult * dt);
                if self.rotate_turret_with_world {
                    world_turned_turret = true;
                }
            }
            if ly.abs() > 1e-4 {
                self.camera.pitch -= ly * 1.6 * rot_mult * dt;
                self.camera.clamp_pitch();
            }
        }
        if self.input.sprint
            && (self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4)
        {
            self.rotate_world_yaw(self.input.kb_smooth_x * 2.4 * rot_mult * dt);
            if self.rotate_turret_with_world && self.input.kb_smooth_x.abs() > 1e-4 {
                world_turned_turret = true;
            }
            self.camera.pitch += self.input.kb_smooth_y * 1.6 * rot_mult * dt;
            self.camera.clamp_pitch();
        }

        // Routing controlli separati per Giocatore 1 (slot 0, cannone sotto) e Giocatore 2 (slot 1, cannone sopra)
        self.lasers
            .retain(|l| self.player_enabled[l.owner as usize]);
        let mut manual_aim_active = [world_turned_turret; 2];
        let mut manual_pitch_active = [false; 2];
        for slot in 0..2 {
            if !self.player_enabled[slot] {
                self.burst_remaining[slot] = 0;
                continue;
            }
            let turret_turned = match self.player_devices[slot] {
                ControlDevice::Joystick1 => rx.abs() > 0.0 || ry.abs() > 0.0,
                ControlDevice::Mouse => mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0,
                ControlDevice::Keyboard => {
                    !self.input.sprint
                        && (self.input.kb_smooth_x.abs() > 1e-4
                            || self.input.kb_smooth_y.abs() > 1e-4)
                }
                ControlDevice::None | ControlDevice::Joystick2 => false,
            };
            // Se il tasto sparo è rilasciato e giro la torretta, termina il multisparo e ricalcola i bersagli
            if self.is_multishot_active(slot) && !fire_requested[slot] && turret_turned {
                self.cancel_multishot(slot);
            }
            let slot_ms_active = self.is_multishot_active(slot);
            let max_pitch = PlayerState::max_pitch_for(slot);
            let mut next_yaw = self.player.cannon_yaw(slot);
            let mut next_pitch = self.player.cannon_pitch(slot);
            match self.player_devices[slot] {
                ControlDevice::None | ControlDevice::Joystick2 => {}
                ControlDevice::Joystick1 => {
                    if !slot_ms_active && (rx.abs() > 0.0 || ry.abs() > 0.0) {
                        let cannon_ry = if self.invert_cannon_y { -ry } else { ry };
                        next_yaw += rx * 2.4 * rot_mult * dt;
                        next_pitch = (next_pitch - cannon_ry * 1.8 * rot_mult * dt)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if ry.abs() > 0.0 {
                            manual_pitch_active[slot] = true;
                        }
                    }
                }
                ControlDevice::Mouse => {
                    if !slot_ms_active && (mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0) {
                        next_yaw += mouse_dx * 0.003 * mouse_sens;
                        next_pitch = (next_pitch - mouse_dy * 0.006 * mouse_sens)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if mouse_dy.abs() > 0.0 {
                            manual_pitch_active[slot] = true;
                        }
                    }
                }
                ControlDevice::Keyboard => {
                    if !slot_ms_active
                        && !self.input.sprint
                        && (self.input.kb_smooth_x.abs() > 1e-4
                            || self.input.kb_smooth_y.abs() > 1e-4)
                    {
                        next_yaw += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
                        next_pitch = (next_pitch + self.input.kb_smooth_y * 1.8 * rot_mult * dt)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if self.input.kb_smooth_y.abs() > 1e-4 {
                            manual_pitch_active[slot] = true;
                        }
                    }
                }
            }
            if !slot_ms_active {
                self.player
                    .apply_cannon_aim(slot, next_yaw, next_pitch, self.player_enabled[1 - slot]);
            }
        }
        let manual_fire_just_pressed = [
            fire_requested[0] && !self.prev_fire_requested[0],
            fire_requested[1] && !self.prev_fire_requested[1],
        ];
        self.prev_fire_requested = fire_requested;

        // Personaggio sempre al centro (X=0, Z=0) e scala/modalità mesh sincronizzate con la UI
        self.player.scale = self.turret_scale.clamp(1.0, 10.0);
        self.player.use_turret_mesh = self.use_turret_mesh;
        self.player.pos.x = 0.0;
        self.player.pos.z = 0.0;
        self.player.move_accel_mult = 1.0;

        if jump && self.player.on_ground {
            self.player.vel_y = JUMP_SPEED;
            self.player.on_ground = false;
            self.haptics.trigger_jump(&self.haptics_options);
        }
        let ground_y = self.player.half_height();
        if self.player.on_ground {
            self.player.pos.y = ground_y;
        } else {
            self.player.vel_y -= GRAVITY * dt;
            self.player.pos.y += self.player.vel_y * dt;
            if self.player.pos.y <= ground_y {
                self.player.pos.y = ground_y;
                self.player.vel_y = 0.0;
                self.player.on_ground = true;
            }
        }

        // Spawn ondate nemici sulla cupola esterna rispettando il totale partita e il massimo simultaneo.
        // Rimuove immediatamente eventuali avversari appartenenti a categorie impostate su "Nessuno"
        // (non vengono considerati, visualizzati né conteggiati).
        self.enemies
            .retain(|e| self.enemy_options.is_kind_enabled(e.kind));
        for locked in &mut self.locked_enemy_id {
            if let Some(lid) = *locked {
                if !self.enemies.iter().any(|e| e.id == lid) {
                    *locked = None;
                }
            }
        }

        // Se la partita è finita per tempo scaduto, eventuali nemici residui continuano a scendere e
        // operare come "screensaver" live (senza alterare i punteggi finali della partita).
        let allow_activity = self.continuous_mode
            || self.match_phase != MatchPhase::Finished
            || self.match_ended_by_timeout;
        let max_conc = (self.max_concurrent_enemies as usize).clamp(1, 100);
        let remaining_to_spawn = if self.continuous_mode {
            max_conc.saturating_sub(self.enemies.len())
        } else {
            self.match_total_enemies
                .saturating_sub(self.enemies_spawned_total) as usize
        };
        if allow_activity
            && self.enemy_options.any_kind_enabled()
            && self.enemies.len() < max_conc
            && remaining_to_spawn > 0
        {
            self.enemy_spawn_timer -= dt;
            if self.enemy_spawn_timer <= 0.0 {
                let target_pos = self.player.pos + Vec3::Y * 0.15;
                // Ondata casuale da 1 a 8 nemici per volta (nel rispetto di max simultanei e totale partita)
                let batch = (self.rng.next_u64() % 8) as usize + 1;
                let slots = (max_conc - self.enemies.len()).min(remaining_to_spawn);
                for _ in 0..batch.min(slots) {
                    let Some(kind) = self.enemy_options.sample_enabled_kind(&mut self.rng) else {
                        break;
                    };
                    let id = self.next_enemy_id;
                    self.next_enemy_id = self.next_enemy_id.wrapping_add(1).max(1);
                    let forced_origin = if self.enemy_options.use_spawn_origins {
                        self.enemy_options
                            .spawn_origins
                            .first()
                            .copied()
                            .map(Vec3::from_array)
                    } else {
                        None
                    };
                    let enemy = spawn_enemy_deep_space_with_kind(
                        &mut self.rng,
                        target_pos,
                        id,
                        forced_origin,
                        kind,
                    );
                    self.enemies.push(enemy);
                    if !self.continuous_mode {
                        self.enemies_spawned_total = self.enemies_spawned_total.saturating_add(1);
                    }
                }
                self.enemy_spawn_timer = self.rng.range_f32(1.0, 2.8);
            }
        }

        // Aggancio mirino esclusivo (se un cannone ha già lockato un bersaglio, l'altro lo evita
        // e si sposta fuori per cercarne un altro, evitando di sparare due volte allo stesso bersaglio)
        let active_slots = [
            self.player_enabled[0]
                && (self.player_auto[0] || self.player_devices[0] != ControlDevice::None),
            self.player_enabled[1]
                && (self.player_auto[1] || self.player_devices[1] != ControlDevice::None),
        ];
        let sight_active = [
            self.player_sight_on[0] || self.player_auto[0],
            self.player_sight_on[1] || self.player_auto[1],
        ];
        // Controllo periodico (~0.2 s) degli obiettivi nelle 2 zone attorno alla cupola interna:
        // - ALLARME (cerchio rosso #FF0000FF): raggio = 2 * BARRIER_RADIUS (9 m)
        // - PRE-ALLARME (cerchio arancione #FF8800FF): raggio = 4 * BARRIER_RADIUS (18 m)
        // I cerchi sul piano/minimappa sono sempre attivi come avviso visivo; lo spostamento
        // prioritario sul bersaglio più vicino alla torretta avviene quando Sniffer è attivo
        // (in Automatico lo è sempre).
        const AUTO_THREAT_CHECK_SECS: f32 = 0.2;
        let red_radius_sq = (BARRIER_RADIUS * 2.0) * (BARRIER_RADIUS * 2.0);
        let orange_radius_sq = (BARRIER_RADIUS * 4.0) * (BARRIER_RADIUS * 4.0);
        let turret_pos = self.player.pos;
        let planar_dist_sq = |pos: Vec3| -> f32 {
            let dx = pos.x - turret_pos.x;
            let dz = pos.z - turret_pos.z;
            dx * dx + dz * dz
        };
        self.close_threat_check_timer -= dt;
        if self.close_threat_check_timer <= 0.0 {
            self.close_threat_check_timer = AUTO_THREAT_CHECK_SECS;
            self.close_threat_present = self
                .enemies
                .iter()
                .any(|e| e.is_inside_dome() && planar_dist_sq(e.pos) <= red_radius_sq);
            self.prealarm_threat_present = self
                .enemies
                .iter()
                .any(|e| e.is_inside_dome() && planar_dist_sq(e.pos) <= orange_radius_sq);
        } else {
            if self.close_threat_present
                && !self
                    .enemies
                    .iter()
                    .any(|e| e.is_inside_dome() && planar_dist_sq(e.pos) <= red_radius_sq)
            {
                self.close_threat_present = false;
            }
            if self.prealarm_threat_present
                && !self
                    .enemies
                    .iter()
                    .any(|e| e.is_inside_dome() && planar_dist_sq(e.pos) <= orange_radius_sq)
            {
                self.prealarm_threat_present = false;
            }
        }
        for slot in 0..2 {
            let sniffer_on = self.player_sniffer[slot] || self.player_auto[slot];
            if !active_slots[slot] || !sniffer_on || !allow_activity {
                self.auto_priority_id[slot] = None;
                self.auto_threat_timer[slot] = 0.0;
                continue;
            }
            if manual_aim_active[slot] {
                self.auto_priority_id[slot] = None;
            }
            if let Some(pid) = self.auto_priority_id[slot] {
                if !self
                    .enemies
                    .iter()
                    .any(|e| e.id == pid && e.is_inside_dome())
                {
                    self.auto_priority_id[slot] = None;
                }
            }
            self.auto_threat_timer[slot] -= dt;
            if self.auto_threat_timer[slot] <= 0.0 {
                self.auto_threat_timer[slot] = AUTO_THREAT_CHECK_SECS;
                let base = self.player.cannon_base(slot);
                let max_pitch = PlayerState::max_pitch_for(slot);
                let other_prio = self.auto_priority_id[1 - slot];
                // Cerca il bersaglio raggiungibile con proiezione al piano più vicina alla torretta entro 4x cupola interna
                // (dando automaticamente priorità a quelli nella zona rossa 2x essendo più vicini)
                let pick_threat = |exclude_other: bool| -> Option<u64> {
                    self.enemies
                        .iter()
                        .filter(|e| e.is_inside_dome() && (!exclude_other || Some(e.id) != other_prio))
                        .filter_map(|e| {
                            let d2 = planar_dist_sq(e.pos);
                            if d2 > orange_radius_sq {
                                return None;
                            }
                            let v = (e.pos - base).normalize_or_zero();
                            let pitch = v.y.clamp(-1.0, 1.0).asin();
                            (pitch >= MIN_NOSE_PITCH_RAD - 0.02 && pitch <= max_pitch + 0.04)
                                .then_some((e.id, d2))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(id, _)| id)
                };
                let nearest_threat = pick_threat(true).or_else(|| pick_threat(false));
                if let Some(tid) = nearest_threat {
                    let already_on_threat = self.auto_priority_id[slot] == Some(tid)
                        || self.multishot_target_id[slot] == Some(tid)
                        || (!self.is_multishot_active(slot) && self.locked_enemy_id[slot] == Some(tid));
                    if !already_on_threat {
                        self.cancel_multishot(slot);
                        self.auto_priority_id[slot] = Some(tid);
                        self.locked_enemy_id[slot] = Some(tid);
                        self.auto_fire_delay[slot] = 0.0;
                    }
                }
            }
            if let Some(pid) = self.auto_priority_id[slot] {
                self.locked_enemy_id[slot] = Some(pid);
            }
        }

        let resolved_locked = Self::compute_exclusive_locks_for(
            &self.player,
            &self.enemies,
            self.player_scan_scale,
            self.player_auto,
            self.locked_enemy_id,
            active_slots,
            active_slots,
        );
        self.locked_enemy_id = resolved_locked.map(|opt| opt.map(|i| self.enemies[i].id));
        let joy_slot = (0..2).find(|&s| {
            self.player_enabled[s] && self.player_devices[s] == ControlDevice::Joystick1
        });
        let cur_joy_lock = joy_slot.and_then(|s| self.locked_enemy_id[s]);
        if cur_joy_lock.is_some() && cur_joy_lock != self.prev_joy_locked_id {
            self.haptics.trigger_lock_acquired(&self.haptics_options);
        }
        self.prev_joy_locked_id = cur_joy_lock;

        // Aggancio mirino, sniffer/automatico AI, inseguimento, multisparo e sparo per ciascuno dei 2 cannoni
        for slot in 0..2 {
            if !active_slots[slot] {
                self.burst_remaining[slot] = 0;
                self.multishot_remaining[slot] = 0;
                self.multishot_target_id[slot] = None;
                self.multishot_shot_ids[slot].clear();
                continue;
            }
            let max_pitch = PlayerState::max_pitch_for(slot);
            let aim_dir = self.player.cannon_dir(slot);
            let aim_origin = self.player.cannon_tip(slot);
            let scan_scale = self.player_scan_scale[slot].clamp(1, 4) as f32;
            let locked_idx = resolved_locked[slot];
            let other_locked_idx = resolved_locked[1 - slot];
            let multishot_busy = self.is_multishot_active(slot);
            if locked_idx.is_none() && self.player_auto[slot] && self.auto_prev_locked[slot] {
                // In modalità Automatico ricalcola volta per volta (0.1x..0.4x) la velocità sniffer al nuovo bersaglio
                self.auto_sniffer_mult[slot] = self.rng.range_f32(0.10, 0.40);
            }
            self.auto_prev_locked[slot] = locked_idx.is_some();

            let use_sniffer = self.player_sniffer[slot] || self.player_auto[slot];
            let use_auto_elev = !self.player_auto[slot] && self.player_auto_elevation[slot];
            let meridian_target_idx = if use_auto_elev && !multishot_busy {
                find_enemy_on_meridian(
                    self.player.cannon_base(slot),
                    self.player.cannon_yaw(slot),
                    max_pitch,
                    &self.enemies,
                    scan_scale,
                    other_locked_idx,
                )
            } else {
                None
            };
            let prio_idx = self.auto_priority_id[slot]
                .and_then(|pid| self.enemies.iter().position(|e| e.id == pid));
            let auto_target_idx = if multishot_busy {
                None
            } else if let Some(p_idx) = prio_idx {
                // Minaccia ravvicinata entro 2x cupola interna: priorità assoluta verso il più vicino
                Some(p_idx)
            } else if let Some(idx) = locked_idx {
                // Bersaglio intercettato: continua sempre l'allineamento fino al centro del bersaglio
                Some(idx)
            } else if let Some(m_idx) = meridian_target_idx {
                // Alzo automatico (solo manuale): bersaglio rilevato istantaneamente lungo il meridiano verticale
                Some(m_idx)
            } else if use_sniffer && sight_active[slot] {
                // Modalità Sniffer / Automatico: punta il nemico più vicino dentro la cupola escludendo quello già lockato dall'altro cannone
                let base = self.player.cannon_base(slot);
                self.enemies
                    .iter()
                    .enumerate()
                    .filter(|(i, e)| e.is_inside_dome() && Some(*i) != other_locked_idx)
                    .filter_map(|(i, e)| {
                        let v = e.pos - base;
                        let dist_sq = v.length_squared();
                        let pitch = v.normalize_or_zero().y.clamp(-1.0, 1.0).asin();
                        (pitch <= max_pitch + 0.02).then_some((i, dist_sq))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
                    .or_else(|| {
                        self.enemies
                            .iter()
                            .enumerate()
                            .filter(|(i, e)| e.is_inside_dome() && Some(*i) != other_locked_idx)
                            .min_by(|(_, a), (_, b)| {
                                (a.pos - base)
                                    .length_squared()
                                    .total_cmp(&(b.pos - base).length_squared())
                            })
                            .map(|(i, _)| i)
                    })
            } else {
                None
            };

            if let Some(idx) = auto_target_idx {
                if !manual_aim_active[slot] {
                    let to_enemy =
                        (self.enemies[idx].pos - self.player.cannon_base(slot)).normalize_or_zero();
                    let desired_yaw = to_enemy.x.atan2(-to_enemy.z);
                    let desired_pitch = to_enemy
                        .y
                        .clamp(-1.0, 1.0)
                        .asin()
                        .clamp(MIN_NOSE_PITCH_RAD, max_pitch);

                    let cur_yaw = self.player.cannon_yaw(slot);
                    let cur_pitch = self.player.cannon_pitch(slot);
                    let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    let mut pitch_err = desired_pitch - cur_pitch;

                    let (yaw_speed, pitch_speed, gain) = if locked_idx.is_none() && prio_idx.is_none() {
                        if self.player_auto[slot] {
                            // Automatico (AI): sniffer variabile 0.1x..0.4x della velocità normale;
                            // se sta liberando un bersaglio già lockato dall'altro cannone, si sposta via più prontamente
                            let escaping_other_lock = other_locked_idx.is_some_and(|oi| {
                                enemy_lock_score(aim_origin, aim_dir, &self.enemies[oi], scan_scale)
                                    .is_some()
                            });
                            let base_m = self.auto_sniffer_mult[slot].clamp(0.10, 0.40);
                            let m = if escaping_other_lock {
                                base_m.max(0.35)
                            } else {
                                base_m
                            };
                            (3.2 * m * rot_mult, 2.4 * m * rot_mult, 6.0)
                        } else if meridian_target_idx == Some(idx) {
                            // Alzo automatico manuale: porta prontamente il mirino sul bersaglio del meridiano (senza sparare)
                            ((4.8 * rot_mult).max(1.8), (7.2 * rot_mult).max(3.5), 12.0)
                        } else {
                            // Sniffer manuale: velocità 3× rispetto alla centratura normale
                            (9.6 * rot_mult, 7.2 * rot_mult, 12.0)
                        }
                    } else if prio_idx.is_some() && !self.player_auto[slot] {
                        // Sniffer manuale su emergenza nel cerchio rosso: spostamento pronto
                        ((9.6 * rot_mult).max(1.8), (7.2 * rot_mult).max(1.4), 12.0)
                    } else {
                        // Inseguimento del bersaglio agganciato: garantisce una velocità minima sufficiente
                        // a mantenerlo sempre centrato anche mentre si muove con traiettoria sinuosa
                        ((3.2 * rot_mult).max(0.95), (2.4 * rot_mult).max(0.75), 9.0)
                    };
                    let next_yaw = cur_yaw + step_toward_delta(&mut yaw_err, yaw_speed, gain, dt);
                    let next_pitch = (cur_pitch
                        + step_toward_delta(&mut pitch_err, pitch_speed, gain, dt))
                    .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                    self.player.apply_cannon_aim(
                        slot,
                        next_yaw,
                        next_pitch,
                        self.player_enabled[1 - slot],
                    );
                } else if use_auto_elev && !manual_pitch_active[slot] {
                    // Mentre il giocatore ruota solo in orizzontale (longitudine/azimut), adegua al volo
                    // l'alzo sul bersaglio rilevato nella fetta meridiana senza interferire con lo yaw manuale
                    if let Some(m_idx) = meridian_target_idx {
                        let to_enemy = (self.enemies[m_idx].pos - self.player.cannon_base(slot))
                            .normalize_or_zero();
                        let desired_pitch = to_enemy
                            .y
                            .clamp(-1.0, 1.0)
                            .asin()
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let mut pitch_err = desired_pitch - cur_pitch;
                        let pitch_speed = (7.2 * rot_mult).max(3.5);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, pitch_speed, 14.0, dt))
                        .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        self.player.apply_cannon_aim(
                            slot,
                            cur_yaw,
                            next_pitch,
                            self.player_enabled[1 - slot],
                        );
                    }
                }
            } else if !multishot_busy && !manual_aim_active[slot] && sight_active[slot] {
                // Nessun altro bersaglio libero: se questo cannone sta ancora puntando il nemico
                // già agganciato dall'altro cannone, si sposta fuori dalla sua area di intercettazione
                if let Some(other_idx) = other_locked_idx {
                    let other_enemy = &self.enemies[other_idx];
                    if enemy_lock_score(aim_origin, aim_dir, other_enemy, scan_scale * 1.15)
                        .is_some()
                    {
                        let to_other =
                            (other_enemy.pos - self.player.cannon_base(slot)).normalize_or_zero();
                        let other_yaw = to_other.x.atan2(-to_other.z);
                        let other_pitch = to_other.y.clamp(-1.0, 1.0).asin();
                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let yaw_diff = (cur_yaw - other_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let side = if yaw_diff.abs() > 0.04 {
                            yaw_diff.signum()
                        } else if slot == 0 {
                            -1.0
                        } else {
                            1.0
                        };
                        let escape_offset =
                            ((ENEMY_LOCK_TAN * scan_scale).atan() + 0.25).clamp(0.55, 1.25);
                        let desired_yaw = other_yaw + side * escape_offset;
                        let desired_pitch = if other_pitch > 0.75 {
                            0.30_f32.clamp(MIN_NOSE_PITCH_RAD, max_pitch)
                        } else {
                            cur_pitch.clamp(0.10_f32.max(MIN_NOSE_PITCH_RAD), max_pitch.min(0.65))
                        };
                        let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut pitch_err = desired_pitch - cur_pitch;
                        let next_yaw =
                            cur_yaw + step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt))
                        .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        self.player.apply_cannon_aim(
                            slot,
                            next_yaw,
                            next_pitch,
                            self.player_enabled[1 - slot],
                        );
                    }
                }
            }

            // Sicurezza linea di tiro: sospende lo sparo del cannone inferiore (slot 0)
            // se il raggio laser in uscita colpirebbe il cannone superiore (slot 1).
            let lower_fire_blocked = slot == 0
                && self
                    .player
                    .lower_fire_upper_cannon_hit(self.player_enabled[1])
                    .is_some();

            // Giocatore Automatico (AI): quando agganciato e centrato sul bersaglio, spara
            // (continua ad operare anche in modalità screensaver post-timeout)
            let mut ai_fired = false;
            if self.player_auto[slot] && allow_activity && !multishot_busy && !lower_fire_blocked {
                let ai_fire_idx = if let Some(p_idx) = prio_idx {
                    (locked_idx == Some(p_idx)).then_some(p_idx)
                } else {
                    locked_idx
                };
                if let Some(idx) = ai_fire_idx {
                    let cur_origin = self.player.cannon_tip(slot);
                    let cur_dir = self.player.cannon_dir(slot);
                    let enemy = &self.enemies[idx];
                    let to_e = enemy.pos - cur_origin;
                    let proj = to_e.dot(cur_dir);
                    let perp = (to_e - cur_dir * proj).length();
                    let aim_tol = if self.player_fire_only_centered[slot] {
                        enemy.radius
                    } else {
                        (enemy.radius + 0.35).max(ENEMY_HIT_RADIUS * 0.85)
                    };
                    if proj > 0.1
                        && perp <= aim_tol
                        && self.burst_remaining[slot] == 0
                        && self.fire_cooldown[slot] <= 0.0
                        && self.auto_fire_delay[slot] <= 0.0
                    {
                        fire_requested[slot] = true;
                        ai_fired = true;
                        let travel_s = (proj / LASER_SPEED).clamp(0.08, 0.34);
                        self.auto_fire_delay[slot] = travel_s + 0.06;
                    }
                }
            }

            // Multisparo sequenziale dentro il cono bloccato:
            // alla singola pressione del tasto sparo il cono/piramide resta fermo fino a fine sequenza,
            // mentre il cannone e il laser-mirino si muovono fluidamente (modo normale) dentro il cono fermo
            // centrando e sparando fino a `N` obiettivi dal più vicino alla cupola interna al più lontano.
            let multishot_count = self.player_multishot[slot].min(100);
            let trigger_multishot = multishot_count > 0
                && (manual_fire_just_pressed[slot] || ai_fired)
                && !multishot_busy
                && self.burst_remaining[slot] == 0;
            if trigger_multishot {
                let cone_origin = self.player.cannon_tip(slot);
                let cone_dir = self.player.cannon_dir(slot);
                let base = self.player.cannon_base(slot);
                let has_in_cone = self.enemies.iter().any(|e| {
                    if enemy_lock_score(cone_origin, cone_dir, e, scan_scale).is_none() {
                        return false;
                    }
                    let v = (e.pos - base).normalize_or_zero();
                    let pitch = v.y.clamp(-1.0, 1.0).asin();
                    if pitch < MIN_NOSE_PITCH_RAD - 0.02 || pitch > max_pitch + 0.04 {
                        return false;
                    }
                    if slot == 0 && self.player_enabled[1] {
                        let tip_est = base + v * self.player.nose_front_len();
                        if self
                            .player
                            .ray_hits_upper_cannon(tip_est, v, true)
                            .is_some()
                        {
                            return false;
                        }
                    }
                    true
                });
                if has_in_cone {
                    self.multishot_remaining[slot] = multishot_count;
                    self.multishot_target_id[slot] = None;
                    self.multishot_shot_ids[slot].clear();
                    self.multishot_cone_origin[slot] = cone_origin;
                    self.multishot_cone_yaw[slot] = self.player.cannon_yaw(slot);
                    self.multishot_cone_pitch[slot] = self.player.cannon_pitch(slot);
                    self.fire_cooldown[slot] = 0.0;
                }
            }

            let in_multishot = self.is_multishot_active(slot);
            if in_multishot {
                let cone_origin = self.multishot_cone_origin[slot];
                let cone_dir = Self::dir_from_yaw_pitch(
                    self.multishot_cone_yaw[slot],
                    self.multishot_cone_pitch[slot],
                );
                let base = self.player.cannon_base(slot);
                if self.burst_remaining[slot] > 0 {
                    // Durante l'eventuale raffica mantiene il cannone centrato sul bersaglio corrente
                    if let Some(cur_id) = self.multishot_target_id[slot] {
                        if let Some(enemy) = self.enemies.iter().find(|e| e.id == cur_id) {
                            let to_e = enemy.pos - base;
                            let lead_t = (to_e.length() / LASER_SPEED).clamp(0.0, 0.35);
                            let aim_v = (enemy.pos + enemy.vel * lead_t - base).normalize_or_zero();
                            let desired_yaw = aim_v.x.atan2(-aim_v.z);
                            let desired_pitch = aim_v
                                .y
                                .clamp(-1.0, 1.0)
                                .asin()
                                .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                            let cur_yaw = self.player.cannon_yaw(slot);
                            let cur_pitch = self.player.cannon_pitch(slot);
                            let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                                .rem_euclid(std::f32::consts::TAU)
                                - std::f32::consts::PI;
                            let mut pitch_err = desired_pitch - cur_pitch;
                            let next_yaw =
                                cur_yaw + step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                            let next_pitch = (cur_pitch
                                + step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt))
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                            self.player.apply_cannon_aim(
                                slot,
                                next_yaw,
                                next_pitch,
                                self.player_enabled[1 - slot],
                            );
                        }
                    }
                } else if self.multishot_remaining[slot] > 0 {
                    // Verifica se il bersaglio corrente è ancora valido (vivo, non ancora sparato, nel cono fermo e raggiungibile)
                    let valid_current = self.multishot_target_id[slot].and_then(|cid| {
                        if self.multishot_shot_ids[slot].contains(&cid) {
                            return None;
                        }
                        self.enemies
                            .iter()
                            .enumerate()
                            .find(|(_, e)| {
                                if e.id != cid
                                    || enemy_lock_score(cone_origin, cone_dir, e, scan_scale)
                                        .is_none()
                                {
                                    return false;
                                }
                                let v = (e.pos - base).normalize_or_zero();
                                let pitch = v.y.clamp(-1.0, 1.0).asin();
                                if pitch < MIN_NOSE_PITCH_RAD - 0.02 || pitch > max_pitch + 0.04 {
                                    return false;
                                }
                                if slot == 0 && self.player_enabled[1] {
                                    let tip_est = base + v * self.player.nose_front_len();
                                    if self
                                        .player
                                        .ray_hits_upper_cannon(tip_est, v, true)
                                        .is_some()
                                    {
                                        return false;
                                    }
                                }
                                true
                            })
                            .map(|(i, _)| i)
                    });

                    let target_idx = if let Some(i) = valid_current {
                        Some(i)
                    } else {
                        // Sceglie il prossimo obiettivo dentro il cono fermo, dal più vicino alla cupola interna al più lontano
                        let inner_center = self.player.pos;
                        let other_busy = self.is_multishot_active(1 - slot);
                        let picked = self
                            .enemies
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| !self.multishot_shot_ids[slot].contains(&e.id))
                            .filter(|(_, e)| {
                                !other_busy || !self.multishot_shot_ids[1 - slot].contains(&e.id)
                            })
                            .filter(|(_, e)| {
                                if enemy_lock_score(cone_origin, cone_dir, e, scan_scale).is_none() {
                                    return false;
                                }
                                let v = (e.pos - base).normalize_or_zero();
                                let pitch = v.y.clamp(-1.0, 1.0).asin();
                                if pitch < MIN_NOSE_PITCH_RAD - 0.02 || pitch > max_pitch + 0.04 {
                                    return false;
                                }
                                if slot == 0 && self.player_enabled[1] {
                                    let tip_est = base + v * self.player.nose_front_len();
                                    if self
                                        .player
                                        .ray_hits_upper_cannon(tip_est, v, true)
                                        .is_some()
                                    {
                                        return false;
                                    }
                                }
                                true
                            })
                            .min_by(|(_, a), (_, b)| {
                                (a.pos - inner_center)
                                    .length_squared()
                                    .total_cmp(&(b.pos - inner_center).length_squared())
                            })
                            .map(|(i, _)| i);
                        self.multishot_target_id[slot] = picked.map(|i| self.enemies[i].id);
                        picked
                    };

                    if let Some(t_idx) = target_idx {
                        let enemy = &self.enemies[t_idx];
                        let to_e = enemy.pos - base;
                        let lead_t = (to_e.length() / LASER_SPEED).clamp(0.0, 0.35);
                        let target_pos = enemy.pos + enemy.vel * lead_t;
                        let aim_v = (target_pos - base).normalize_or_zero();
                        let desired_yaw = aim_v.x.atan2(-aim_v.z);
                        let desired_pitch = aim_v
                            .y
                            .clamp(-1.0, 1.0)
                            .asin()
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut pitch_err = desired_pitch - cur_pitch;
                        // Movimento fluido normale del cannone (e del laser-mirino) dentro il cono fermo
                        let next_yaw =
                            cur_yaw + step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt))
                        .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        self.player.apply_cannon_aim(
                            slot,
                            next_yaw,
                            next_pitch,
                            self.player_enabled[1 - slot],
                        );

                        let cur_origin = self.player.cannon_tip(slot);
                        let cur_dir = self.player.cannon_dir(slot);
                        let to_target = target_pos - cur_origin;
                        let proj = to_target.dot(cur_dir);
                        let perp = (to_target - cur_dir * proj).length();
                        let aim_tol = (enemy.radius * 0.75).max(0.32);
                        let cur_blocked = slot == 0
                            && self
                                .player
                                .lower_fire_upper_cannon_hit(self.player_enabled[1])
                                .is_some();
                        if proj > 0.1 && perp <= aim_tol && !cur_blocked {
                            self.locked_enemy_id[slot] = Some(enemy.id);
                            self.multishot_shot_ids[slot].push(enemy.id);
                            self.multishot_remaining[slot] -= 1;
                            self.burst_remaining[slot] = self.player_burst_count[slot].clamp(1, 6);
                            self.fire_cooldown[slot] = 0.0;
                            if self.multishot_remaining[slot] == 0 && self.player_auto[slot] {
                                let travel_s = (proj / LASER_SPEED).clamp(0.08, 0.34);
                                self.auto_fire_delay[slot] = travel_s + 0.06;
                            }
                        }
                    } else {
                        // Nessun altro bersaglio dentro il cono: chiude subito la sequenza e sblocca il cono
                        self.multishot_remaining[slot] = 0;
                        self.multishot_target_id[slot] = None;
                        self.multishot_shot_ids[slot].clear();
                    }
                }
            } else {
                self.multishot_target_id[slot] = None;
                self.multishot_shot_ids[slot].clear();
                let centered_ok = !self.player_fire_only_centered[slot]
                    || has_centered_enemy_in_dome(
                        self.player.cannon_tip(slot),
                        self.player.cannon_dir(slot),
                        &self.enemies,
                    );
                if fire_requested[slot]
                    && centered_ok
                    && self.burst_remaining[slot] == 0
                    && self.fire_cooldown[slot] <= 0.0
                    && (multishot_count == 0 || manual_fire_just_pressed[slot])
                {
                    self.burst_remaining[slot] = self.player_burst_count[slot].clamp(1, 6);
                }
            }

            // Rivaluta il vincolo di sicurezza dopo l'eventuale aggiornamento della mira
            let fire_blocked = (slot == 0
                && self
                    .player
                    .lower_fire_upper_cannon_hit(self.player_enabled[1])
                    .is_some())
                || (!in_multishot
                    && self.player_fire_only_centered[slot]
                    && !has_centered_enemy_in_dome(
                        self.player.cannon_tip(slot),
                        self.player.cannon_dir(slot),
                        &self.enemies,
                    ));
            if fire_blocked {
                self.burst_remaining[slot] = 0;
            }

            if !fire_blocked
                && self.burst_remaining[slot] > 0
                && self.fire_cooldown[slot] <= 0.0
                && self.lasers.len() < MAX_CYLINDER_INSTANCES - 8
            {
                let spawn_origin = self.player.cannon_tip(slot);
                let spawn_dir = self.player.cannon_dir(slot);
                // Il raggio laser esce sempre dritto lungo l'asse del cannone (non curva nel vuoto)
                self.lasers.push(LaserShot {
                    owner: slot as u8,
                    pos: spawn_origin,
                    dir: spawn_dir,
                    speed: LASER_SPEED,
                    length: 1.35,
                    ttl: 4.5,
                });
                // Mostra brevemente la mesh `cannone_rinculo` (canna arretrata + fiamma laser)
                self.cannon_recoil_timer[slot] = 0.065;
                if self.match_phase != MatchPhase::Finished {
                    self.player_shots_fired[slot] += 1;
                }
                self.audio.play(
                    SoundEffect::LaserBurst {
                        sound: self.player_shot_sound[slot],
                        owner: slot as u8,
                    },
                    self.audio_enabled && self.audio_laser_enabled,
                    self.audio_volume_pct,
                );
                if self.player_devices[slot] == ControlDevice::Joystick1 {
                    self.haptics
                        .trigger_laser(&self.haptics_options, self.player_shot_sound[slot]);
                }
                self.burst_remaining[slot] -= 1;
                if self.burst_remaining[slot] == 0 && self.multishot_remaining[slot] == 0 {
                    self.multishot_target_id[slot] = None;
                    self.multishot_shot_ids[slot].clear();
                }
                self.fire_cooldown[slot] = if self.burst_remaining[slot] > 0 {
                    0.085
                } else if self.player_burst_count[slot] > 1 {
                    0.24
                } else {
                    0.14
                };
            }
        }

        // Avanzamento dei raggi laser + collisione con nemici e con la mezza cupola
        let mut surviving_lasers = Vec::with_capacity(self.lasers.len());
        for mut laser in self.lasers.drain(..) {
            let prev_pos = laser.pos;
            let step = laser.speed * dt;
            let next_pos = prev_pos + laser.dir * step;
            let seg_end = next_pos + laser.dir * (laser.length * 0.35);
            laser.ttl -= dt;

            // 1. Impatto sul nemico (solo per bersagli entrati dentro la cupola esterna)
            let mut hit_enemy_idx = None;
            for (idx, enemy) in self.enemies.iter().enumerate() {
                if !enemy.is_inside_dome() {
                    continue;
                }
                let hit_r = (enemy.radius + 0.50).max(ENEMY_HIT_RADIUS);
                if segment_hits_sphere(prev_pos, seg_end, enemy.pos, hit_r) {
                    hit_enemy_idx = Some(idx);
                    break;
                }
            }
            if let Some(idx) = hit_enemy_idx {
                let dist_from_turret = (self.enemies[idx].pos - self.player.pos).length();
                let far_t = ((dist_from_turret - BARRIER_RADIUS)
                    / (DOME_RADIUS_XZ - BARRIER_RADIUS))
                    .clamp(0.0, 1.0);
                let dist_gain = 0.22 + 0.78 * (1.0 - far_t).powf(1.6);

                self.enemies[idx].hp = self.enemies[idx].hp.saturating_sub(1);
                if self.enemies[idx].hp > 0 {
                    // Colpo a segno ma bersaglio non ancora abbattuto (Caccia: 2 colpi, Corazzato: 4 colpi)
                    self.enemies[idx].hit_flash = 0.14;
                    let hit_pos = self.enemies[idx].pos;
                    let hit_kind = self.enemies[idx].kind;
                    self.audio.play(
                        SoundEffect::EnemyShotDown(hit_kind),
                        self.audio_enabled && self.audio_hit_enabled,
                        self.audio_volume_pct * dist_gain * 0.45,
                    );
                    let owner_slot = (laser.owner as usize).min(1);
                    let hit_scale = if self.player_devices[owner_slot] == ControlDevice::Joystick1 {
                        1.0
                    } else {
                        0.45
                    };
                    self.haptics.trigger_enemy_hit(
                        &self.haptics_options,
                        hit_kind,
                        false,
                        dist_gain * hit_scale,
                    );
                    let sparks =
                        spawn_disintegration_burst(&mut self.rng, hit_pos, [1.0, 0.86, 0.35], 5);
                    self.particles.extend(sparks);
                } else {
                    // Ultimo colpo: bersaglio abbattuto e aggiornamento conteggi/punteggi
                    let enemy = self.enemies.remove(idx);
                    if self.match_phase != MatchPhase::Finished {
                        self.enemies_shot_down += 1;
                        let owner = (laser.owner as usize).min(1);
                        self.player_scores[owner] += enemy.value;
                        self.player_kills[owner] += 1;
                    }
                    // Modula il volume dell'abbattimento in funzione della distanza dalla torretta:
                    // 100% vicino alla cupola interna (4.5 m) -> ~22% sul bordo esterno (45 m)
                    self.audio.play(
                        SoundEffect::EnemyShotDown(enemy.kind),
                        self.audio_enabled && self.audio_hit_enabled,
                        self.audio_volume_pct * dist_gain,
                    );
                    let owner_slot = (laser.owner as usize).min(1);
                    let kill_scale =
                        if self.player_devices[owner_slot] == ControlDevice::Joystick1 {
                            1.0
                        } else {
                            0.55
                        };
                    self.haptics.trigger_enemy_hit(
                        &self.haptics_options,
                        enemy.kind,
                        true,
                        dist_gain * kill_scale,
                    );
                    let burst = spawn_disintegration_burst(
                        &mut self.rng,
                        enemy.pos,
                        enemy.kind.explosion_rgb(),
                        14,
                    );
                    self.particles.extend(burst);
                }
                let owner_slot = (laser.owner as usize).min(1);
                if self.burst_remaining[owner_slot] > 0 {
                    self.burst_remaining[owner_slot] = 0;
                    if self.multishot_remaining[owner_slot] == 0 {
                        self.multishot_target_id[owner_slot] = None;
                        self.multishot_shot_ids[owner_slot].clear();
                    }
                }
                continue;
            }

            // 2. Impatto sulla mezza cupola esterna (colpo a vuoto)
            let hit_dome =
                ray_hit_dome(prev_pos, laser.dir).filter(|(t, _)| *t <= step + 0.08);
            if let Some((_, hit_pos)) = hit_dome {
                if self.match_phase != MatchPhase::Finished {
                    let owner = (laser.owner as usize).min(1);
                    self.player_misses[owner] += 1;
                }
                if self.dome_hits.len() >= MAX_DOT_INSTANCES / 2 {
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
            } else if self.match_phase != MatchPhase::Finished {
                let owner = (laser.owner as usize).min(1);
                self.player_misses[owner] += 1;
            }
        }
        self.lasers = surviving_lasers;

        // Avanzamento lancetta radar: velocità standard radar navale (24 RPM = 0.4 giri/sec, 1 giro ogni 2.5 s)
        let prev_radar = self.radar_angle;
        let delta_radar = 0.4 * std::f32::consts::TAU * dt;
        self.radar_angle = (self.radar_angle + delta_radar).rem_euclid(std::f32::consts::TAU);

        // Avanzamento nemici (arrivo da lontano / orbita 2x Corazzati / combattimento in cupola / disimpegno)
        let player_center = self.player.pos + Vec3::Y * 0.15;
        let enemy_speed_mult = self.enemy_speed_mult.clamp(0.5, 3.0);
        let mut heavies_holding_slot = self
            .enemies
            .iter()
            .filter(|e| heavy_holds_dome_slot(e))
            .count();
        let mut surviving_enemies = Vec::with_capacity(self.enemies.len());
        for mut enemy in self.enemies.drain(..) {
            enemy.hit_flash = (enemy.hit_flash - dt).max(0.0);
            let held_before = heavy_holds_dome_slot(&enemy);
            let was_inside_dome = enemy.is_inside_dome();
            let allow_heavy_entry = held_before || heavies_holding_slot < MAX_HEAVIES_IN_DOME;
            let front_extent = self
                .enemy_options
                .enemy_front_extent(enemy.kind, enemy.radius);
            match step_enemy_flight(
                &mut enemy,
                player_center,
                enemy_speed_mult,
                dt,
                allow_heavy_entry,
                front_extent,
                &mut self.rng,
            ) {
                EnemyStepOutcome::ReachedBarrier => {
                    if held_before {
                        heavies_holding_slot = heavies_holding_slot.saturating_sub(1);
                    }
                    if self.match_phase != MatchPhase::Finished {
                        self.enemies_barrier_destroyed += 1;
                    }
                    self.audio.play(
                        SoundEffect::BarrierDisintegrate,
                        self.audio_enabled && self.audio_barrier_enabled,
                        self.audio_volume_pct,
                    );
                    self.haptics.trigger_barrier_impact(&self.haptics_options);
                    let impact_pos = enemy_front_nose_pos(&enemy, player_center, front_extent);
                    let burst = spawn_disintegration_burst(
                        &mut self.rng,
                        impact_pos,
                        [0.30, 0.90, 1.0],
                        14,
                    );
                    self.particles.extend(burst);
                    continue;
                }
                EnemyStepOutcome::RetreatedOut => {
                    if held_before {
                        heavies_holding_slot = heavies_holding_slot.saturating_sub(1);
                    }
                    if self.match_phase != MatchPhase::Finished {
                        self.enemies_retreated += 1;
                    }
                    continue;
                }
                EnemyStepOutcome::Active => {
                    if !was_inside_dome && enemy.is_inside_dome() {
                        let (hit_pos, normal) = crate::state::project_pos_onto_dome(enemy.pos);
                        let max_radius = match enemy.kind {
                            EnemyKind::Heavy => 6.2,
                            EnemyKind::Striker => 4.2,
                            EnemyKind::Scout => 3.2,
                        };
                        self.dome_breaches.push(crate::state::DomeBreach {
                            pos: hit_pos,
                            normal,
                            max_radius,
                            age: 0.0,
                            duration: 3.4,
                            seed: (enemy.id as u32).wrapping_mul(2654435761) ^ 0x9e37_79b9,
                            spark_accum: 0.0,
                        });
                        let burst = spawn_disintegration_burst(
                            &mut self.rng,
                            hit_pos,
                            [1.0, 0.72, 0.24],
                            16,
                        );
                        self.particles.extend(burst);
                    }
                    let held_after = heavy_holds_dome_slot(&enemy);
                    if !held_before && held_after {
                        heavies_holding_slot += 1;
                    } else if held_before && !held_after {
                        heavies_holding_slot = heavies_holding_slot.saturating_sub(1);
                    }
                }
            }
            enemy.update_heading(dt);
            enemy.update_thruster(dt, enemy_speed_mult, &mut self.rng);
            enemy.spin_yaw += enemy.kind.spin_speed() * dt;

            // Controllo intercettazione da parte della lancetta radar (solo per nemici dentro la cupola esterna)
            if enemy.is_inside_dome() {
                let enemy_angle = enemy.pos.x.atan2(-enemy.pos.z).rem_euclid(std::f32::consts::TAU);
                let sweep_diff = (enemy_angle - prev_radar).rem_euclid(std::f32::consts::TAU);
                if sweep_diff <= delta_radar + 0.02 {
                    enemy.radar_blip_alpha = 1.0;
                    enemy.radar_blip_pos = enemy.pos;
                } else {
                    // Persistenza fosforo ~2.2 s (si attenua dolcemente fino al passaggio successivo)
                    enemy.radar_blip_alpha = (enemy.radar_blip_alpha - dt * 0.45).max(0.0);
                }
            } else {
                enemy.radar_blip_alpha = (enemy.radar_blip_alpha - dt * 1.8).max(0.0);
            }
            surviving_enemies.push(enemy);
        }
        self.enemies = surviving_enemies;
        self.striker_trails.update(
            dt,
            &self.enemies,
            player_center,
            &self.enemy_options,
            &mut self.rng,
        );
        self.heavy_trails.update(&self.enemies, &self.enemy_options);
        self.toxic_trails.update(
            dt,
            &self.enemies,
            &self.enemy_options,
            self.enemy_speed_mult,
            &mut self.rng,
        );

        let enemies_remaining = self
            .match_total_enemies
            .saturating_sub(self.enemies_spawned_total)
            + self.enemies.len() as u32;
        if !self.continuous_mode && self.match_phase != MatchPhase::Finished && enemies_remaining == 0 {
            self.match_phase = MatchPhase::Finished;
            self.match_ended_by_timeout = false;
            self.match_end_enemies_remaining = 0;
            self.paused = false;
        }

        // Avanzamento particelle di esplosione / disintegrazione
        for breach in &mut self.dome_breaches {
            breach.age += dt;
            if breach.age < breach.duration * 0.85 {
                breach.spark_accum += dt;
                if breach.spark_accum >= 0.11 {
                    breach.spark_accum -= 0.11;
                    let spark_col = if breach.age < 0.45 {
                        [1.0, 0.78, 0.28]
                    } else {
                        [0.35, 0.92, 1.0]
                    };
                    let sparks = spawn_disintegration_burst(&mut self.rng, breach.pos, spark_col, 2);
                    self.particles.extend(sparks);
                }
            }
        }
        self.dome_breaches.retain(|b| b.age < b.duration);

        for p in &mut self.particles {
            p.pos += p.vel * dt;
            p.vel *= (1.0 - 2.2 * dt).max(0.0);
            p.ttl -= dt;
        }
        self.particles.retain(|p| p.ttl > 0.0 && p.pos.y >= 0.02);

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
        if self.show_universe && self.universe_twinkle {
            self.universe_time = (self.universe_time + dt) % 10_000.0;
        }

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

        let (pad_connected, sticks_l, sticks_r) = self.update(dt);
        let raw_pad_state = if pad_connected {
            self.pad.state()
        } else {
            DualSenseState::default()
        };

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
        let eye_dist = eye.length();
        // Sfera universo: raggio base 100 m (diametro 200 m = 2x piano 100×100 m), si allarga automaticamente con lo zoom
        let universe_radius = UNIVERSE_BASE_RADIUS.max(eye_dist + 45.0);
        let far_plane = (universe_radius * 2.6 + 100.0).max(500.0);
        let mut proj = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.05, far_plane);
        if !self.camera.first_person {
            // Sposta il centro scena (torretta, griglia, terreni) nella finestra GPU (default [0.0, 0.18], regolabile con □ + Stick SX)
            proj = Mat4::from_translation(Vec3::new(
                self.camera.screen_offset[0],
                self.camera.screen_offset[1],
                0.0,
            )) * proj;
        }
        let view_proj = proj * view;

        let cam_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [
                eye.x,
                eye.y,
                eye.z,
                if self.depth_lighting_fog { 1.0 } else { 0.0 },
            ],
            sky_params: [
                self.universe_time,
                if self.universe_twinkle { 1.0 } else { 0.0 },
                self.universe_seed,
                0.0,
            ],
        };
        gpu.queue
            .write_buffer(&gpu.camera_buffer, 0, bytemuck::cast_slice(&[cam_uniform]));

        if self.show_universe
            && (self.universe_gpu_dirty || (universe_radius - self.last_universe_radius).abs() > 0.05)
        {
            let uni_inst = SphereInstance {
                pos_and_radius: [0.0, 0.0, 0.0, universe_radius],
                color: [0.0, 0.0, 0.0, 1.0],
                yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
            };
            gpu.queue.write_buffer(
                &gpu.universe_sphere_instance_buffer,
                0,
                bytemuck::cast_slice(&[uni_inst]),
            );
            let deepsky_r = universe_radius * 0.996;
            let deepsky_instances: Vec<DeepSkyInstance> = self
                .universe_deepsky
                .iter()
                .take(MAX_UNIVERSE_DEEPSKY)
                .map(|o| DeepSkyInstance {
                    pos_and_size: [
                        o.dir[0] * deepsky_r,
                        o.dir[1] * deepsky_r,
                        o.dir[2] * deepsky_r,
                        o.size,
                    ],
                    color_core: [o.color_core[0], o.color_core[1], o.color_core[2], o.opacity],
                    color_outer_and_kind: [
                        o.color_outer[0],
                        o.color_outer[1],
                        o.color_outer[2],
                        o.kind.shader_code(),
                    ],
                    params: [o.roll, o.aspect, o.seed, 0.0],
                })
                .collect();
            if !deepsky_instances.is_empty() {
                gpu.queue.write_buffer(
                    &gpu.universe_deepsky_instance_buffer,
                    0,
                    bytemuck::cast_slice(&deepsky_instances),
                );
            }
            let star_r = universe_radius * 0.992;
            let star_instances: Vec<StarInstance> = self
                .universe_stars
                .iter()
                .take(MAX_UNIVERSE_STARS)
                .map(|s| StarInstance {
                    pos_and_size: [s.dir[0] * star_r, s.dir[1] * star_r, s.dir[2] * star_r, s.size],
                    color: [s.color[0], s.color[1], s.color[2], s.brightness],
                    style: [
                        if s.is_star_shape { 1.0 } else { 0.0 },
                        s.twinkle_phase,
                        s.twinkle_speed,
                        s.spike_angle,
                    ],
                })
                .collect();
            if !star_instances.is_empty() {
                gpu.queue.write_buffer(
                    &gpu.universe_star_instance_buffer,
                    0,
                    bytemuck::cast_slice(&star_instances),
                );
            }
            self.last_universe_radius = universe_radius;
            self.universe_gpu_dirty = false;
        }

        let mut instances = vec![SphereInstance {
            pos_and_radius: [0.0, 0.03, 0.0, 0.06],
            color: [0.95, 0.78, 0.25, 1.0],
            yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
        }];
        let mut turret_mesh_instances: Vec<SphereInstance> = Vec::with_capacity(2);
        let mut cannon_mesh_instances: Vec<SphereInstance> = Vec::with_capacity(4);
        let mut cannon_recoil_mesh_instances: Vec<SphereInstance> = Vec::with_capacity(4);
        let mut cyl_instances = Vec::new();
        let active_slots = [
            self.player_enabled[0]
                && (self.player_auto[0] || self.player_devices[0] != ControlDevice::None),
            self.player_enabled[1]
                && (self.player_auto[1] || self.player_devices[1] != ControlDevice::None),
        ];
        let mut open_cyl_count: usize = 0;
        let mut arrow_verts = Vec::new();
        let mut outline_verts = Vec::new();
        if !self.camera.first_person {
            let nose_alpha = (self.nose_alpha_pct / 100.0).clamp(0.1, 1.0);
            if self.use_turret_mesh {
                let mesh_scale = self.player.turret_mesh_scale();
                let ground_origin = self.player.turret_ground_origin();
                let (turret_rgb, turret_shade) = if self.turret_dark_color {
                    ([0.32, 0.35, 0.40], 1.0_f32)
                } else {
                    ([1.0, 1.0, 1.0], 2.0_f32)
                };
                turret_mesh_instances.push(SphereInstance {
                    pos_and_radius: [ground_origin.x, ground_origin.y, ground_origin.z, mesh_scale],
                    color: [turret_rgb[0], turret_rgb[1], turret_rgb[2], 1.0],
                    yaw_and_pad: [0.0, 0.0, turret_shade, 0.0],
                });
                for slot in 0..2 {
                    if !self.player_enabled[slot] {
                        continue;
                    }
                    let base = self.player.cannon_base(slot);
                    let is_recoiling = self.cannon_recoil_timer[slot] > 0.0;
                    let cannon_rgb = if self.turret_dark_color {
                        if is_recoiling {
                            [0.52, 0.50, 0.52]
                        } else {
                            turret_rgb
                        }
                    } else {
                        [1.0, 1.0, 1.0]
                    };
                    let inst = SphereInstance {
                        pos_and_radius: [base.x, base.y, base.z, mesh_scale],
                        color: [cannon_rgb[0], cannon_rgb[1], cannon_rgb[2], nose_alpha],
                        yaw_and_pad: [
                            self.player.cannon_yaw(slot),
                            0.0,
                            if is_recoiling { 3.0 } else { turret_shade },
                            self.player.cannon_pitch(slot),
                        ],
                    };
                    if is_recoiling {
                        cannon_recoil_mesh_instances.push(inst);
                    } else {
                        cannon_mesh_instances.push(inst);
                    }
                }
            } else {
                let sphere_alpha = (self.sphere_alpha_pct / 100.0).clamp(0.0, 1.0);
                if sphere_alpha > 0.001 {
                    let hull_rgb = if self.turret_dark_color {
                        [0.06, 0.28, 0.34]
                    } else {
                        [0.15, 0.85, 0.95]
                    };
                    instances.push(SphereInstance {
                        pos_and_radius: [
                            self.player.pos.x,
                            self.player.pos.y,
                            self.player.pos.z,
                            self.player.radius(),
                        ],
                        color: [hull_rgb[0], hull_rgb[1], hull_rgb[2], sphere_alpha],
                        yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
                    });
                }
                let nose_radius = self.player.nose_radius();
                let front_len = self.player.nose_front_len();
                let rear_overhang = 0.04_f32 * self.player.scale;
                let cone_len = front_len * 0.2;

                let mut cannon_geoms: Vec<(Vec3, Vec3, Vec3)> = Vec::with_capacity(2);
                let mut slot_geoms: [Option<(Vec3, Vec3, Vec3)>; 2] = [None, None];
                for (slot, geom_slot) in slot_geoms.iter_mut().enumerate() {
                    if !self.player_enabled[slot] {
                        continue;
                    }
                    let dir = self.player.cannon_dir(slot);
                    let base = self.player.cannon_base(slot);
                    let start = base - dir * (self.player.radius() + rear_overhang);
                    let body_end = base + dir * (front_len - cone_len);
                    let tip = base + dir * front_len;
                    *geom_slot = Some((start, body_end, tip));
                    cannon_geoms.push((start, body_end, tip));
                }

                // Corpi aperti dei soli cannoni abilitati
                if let Some((s0, b0, _)) = slot_geoms[0] {
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [s0.x, s0.y, s0.z, nose_radius],
                        end_and_pad: [b0.x, b0.y, b0.z, nose_radius],
                        color: [1.0, 0.45, 0.15, nose_alpha],
                    });
                }
                if let Some((s1, b1, _)) = slot_geoms[1] {
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [s1.x, s1.y, s1.z, -nose_radius],
                        end_and_pad: [b1.x, b1.y, b1.z, nose_radius],
                        color: [0.16, 0.72, 0.94, nose_alpha],
                    });
                }
                open_cyl_count = cyl_instances.len();

                // Punte chiuse dei soli cannoni abilitati + tubo verticale fino al cannone più alto attivo
                if let Some((_, b0, t0)) = slot_geoms[0] {
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [b0.x, b0.y, b0.z, nose_radius],
                        end_and_pad: [t0.x, t0.y, t0.z, nose_radius * 0.45],
                        color: [0.18, 0.20, 0.24, nose_alpha],
                    });
                }
                if let Some((_, b1, t1)) = slot_geoms[1] {
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [b1.x, b1.y, b1.z, -nose_radius],
                        end_and_pad: [t1.x, t1.y, t1.z, nose_radius * 0.45],
                        color: [0.16, 0.24, 0.34, nose_alpha],
                    });
                }
                if self.player_enabled[0] || self.player_enabled[1] {
                    let mast_r = MAST_RADIUS * self.player.scale;
                    let mast_bot = self.player.pos;
                    let top_slot = if self.player_enabled[1] { 1 } else { 0 };
                    let mast_top = self.player.mast_top_for(top_slot);
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [mast_bot.x, mast_bot.y, mast_bot.z, -mast_r],
                        end_and_pad: [mast_top.x, mast_top.y, mast_top.z, mast_r],
                        color: [0.46, 0.52, 0.60, 1.0],
                    });
                }
                outline_verts = build_body_outlines(&self.player, &cannon_geoms, nose_radius);
            }

            arrow_verts = build_direction_arrow(
                &self.player,
                self.show_arrow,
                self.show_compass,
                active_slots,
            );
            if !arrow_verts.is_empty() {
                gpu.queue.write_buffer(
                    &gpu.arrow_vertex_buffer,
                    0,
                    bytemuck::cast_slice(&arrow_verts),
                );
            }
        }
        let draw_turret_mh = self.turret_mesh_mh;
        let active_turret_mesh = gpu.active_turret_mesh(draw_turret_mh);
        let active_cannon_mesh = gpu.active_cannon_mesh(draw_turret_mh);
        let active_cannon_recoil_mesh = gpu.active_cannon_recoil_mesh(draw_turret_mh);
        if !turret_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_turret_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&turret_mesh_instances),
            );
        }
        if !cannon_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_cannon_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&cannon_mesh_instances),
            );
        }
        if !cannon_recoil_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_cannon_recoil_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&cannon_recoil_mesh_instances),
            );
        }

        let mut aim_guide_verts: Vec<LineVertex> = Vec::with_capacity(MAX_AIM_GUIDE_VERTICES);
        if self.show_aim_arc_guides {
            // Colore del giocatore con trasparenza al 50% (G1 verde, G2 ciano)
            let guide_colors = [
                [0.0, 240.0 / 255.0, 0.0, 0.5],
                [0.16, 0.92, 1.0, 0.5],
            ];
            let turret_plane_center = Vec3::new(self.player.pos.x, 0.0, self.player.pos.z);
            for slot in 0..2 {
                if !active_slots[slot] {
                    continue;
                }
                let guide_col = guide_colors[slot];
                let yaw = self.player.cannon_yaw(slot);
                let horiz_dir = Vec3::new(yaw.sin(), 0.0, -yaw.cos());
                let p_plane_hit = ray_hit_dome(turret_plane_center, horiz_dir)
                    .map(|(_, p)| Vec3::new(p.x, 0.0, p.z))
                    .unwrap_or_else(|| turret_plane_center + horiz_dir * DOME_RADIUS_XZ);

                // 1) Riga sul piano: centro torretta -> bordo cupola esterna
                aim_guide_verts.push(LineVertex {
                    world_pos: turret_plane_center.to_array(),
                    color: guide_col,
                });
                aim_guide_verts.push(LineVertex {
                    world_pos: p_plane_hit.to_array(),
                    color: guide_col,
                });

                // 2) Riga uscente dal cannone fino alla cupola esterna
                let cannon_tip = self.player.cannon_tip(slot);
                let cannon_dir = self.player.cannon_dir(slot);
                if let Some((_, p_dome_hit)) = ray_hit_dome(cannon_tip, cannon_dir) {
                    aim_guide_verts.push(LineVertex {
                        world_pos: cannon_tip.to_array(),
                        color: guide_col,
                    });
                    aim_guide_verts.push(LineVertex {
                        world_pos: p_dome_hit.to_array(),
                        color: guide_col,
                    });

                    // 3) Arco sulla cupola esterna tra le due intersezioni (piano e cannone)
                    let u0 = Vec3::new(
                        p_plane_hit.x / DOME_RADIUS_XZ,
                        p_plane_hit.y / DOME_HEIGHT_Y,
                        p_plane_hit.z / DOME_RADIUS_XZ,
                    )
                    .normalize_or_zero();
                    let u1 = Vec3::new(
                        p_dome_hit.x / DOME_RADIUS_XZ,
                        p_dome_hit.y / DOME_HEIGHT_Y,
                        p_dome_hit.z / DOME_RADIUS_XZ,
                    )
                    .normalize_or_zero();
                    let cos_a = u0.dot(u1).clamp(-1.0, 1.0);
                    let angle = cos_a.acos();
                    if angle > 1e-4 {
                        const ARC_SEGMENTS: usize = 48;
                        let sin_a = angle.sin();
                        let mut prev_pt = p_plane_hit;
                        for i in 1..=ARC_SEGMENTS {
                            let pt = if i == ARC_SEGMENTS {
                                p_dome_hit
                            } else {
                                let t = i as f32 / ARC_SEGMENTS as f32;
                                let u = if sin_a > 1e-4 {
                                    (u0 * ((1.0 - t) * angle).sin() + u1 * (t * angle).sin())
                                        / sin_a
                                } else {
                                    u0.lerp(u1, t).normalize_or_zero()
                                };
                                Vec3::new(
                                    u.x * DOME_RADIUS_XZ,
                                    (u.y * DOME_HEIGHT_Y).max(0.0),
                                    u.z * DOME_RADIUS_XZ,
                                )
                            };
                            aim_guide_verts.push(LineVertex {
                                world_pos: prev_pt.to_array(),
                                color: guide_col,
                            });
                            aim_guide_verts.push(LineVertex {
                                world_pos: pt.to_array(),
                                color: guide_col,
                            });
                            prev_pt = pt;
                        }
                    }
                } else if cannon_dir.y < -1e-4 {
                    let t_ground = (-cannon_tip.y / cannon_dir.y).clamp(0.0, DOME_RADIUS_XZ);
                    let p_ground = cannon_tip + cannon_dir * t_ground;
                    aim_guide_verts.push(LineVertex {
                        world_pos: cannon_tip.to_array(),
                        color: guide_col,
                    });
                    aim_guide_verts.push(LineVertex {
                        world_pos: p_ground.to_array(),
                        color: guide_col,
                    });
                }
            }
        }
        aim_guide_verts.truncate(MAX_AIM_GUIDE_VERTICES);
        if !aim_guide_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.aim_guide_vertex_buffer,
                0,
                bytemuck::cast_slice(&aim_guide_verts),
            );
        }

        let mut dot_instances: Vec<SphereInstance> = Vec::with_capacity(MAX_DOT_INSTANCES);
        let mut hex_fill_verts: Vec<LineVertex> = Vec::with_capacity(MAX_HEX_FILL_VERTICES);

        // Mirino a 2 fasi per Giocatore 1 (verde) e Giocatore 2 (ciano):
        // Fase 1 (esplorazione): nessun laser-mirino, solo quadrato + piramide traslucida sulla cupola
        // Fase 2 (intercettazione/allineamento): cerchi di aggancio + laser-mirino dritto dal cannone
        let sight_colors = [
            [0.0, 240.0 / 255.0, 0.0, 1.0], // G1: #00F000FF
            [0.16, 0.92, 1.0, 1.0],          // G2: ciano brillante
        ];
        let sight_active = [
            self.player_sight_on[0] || self.player_auto[0],
            self.player_sight_on[1] || self.player_auto[1],
        ];
        let multishot_active = [
            self.multishot_remaining[0] > 0
                || (self.burst_remaining[0] > 0 && self.multishot_target_id[0].is_some()),
            self.multishot_remaining[1] > 0
                || (self.burst_remaining[1] > 0 && self.multishot_target_id[1].is_some()),
        ];
        // Calcola sempre i bersagli intercettati nel cono per ogni giocatore attivo (anche senza sparo né Raggio mirino)
        let mut locked_idx = Self::compute_exclusive_locks_for(
            &self.player,
            &self.enemies,
            self.player_scan_scale,
            self.player_auto,
            self.locked_enemy_id,
            active_slots,
            active_slots,
        );
        for slot in 0..2 {
            if multishot_active[slot] {
                if let Some(tid) = self.multishot_target_id[slot] {
                    if let Some(t_idx) = self.enemies.iter().position(|e| e.id == tid) {
                        locked_idx[slot] = Some(t_idx);
                    }
                }
            }
        }
        // Bitmask per ogni nemico: bit 0 = dentro piramide G1, bit 1 = dentro piramide G2
        // (sempre calcolata per ogni giocatore attivo; durante il multisparo usa il cono bloccato fermo)
        let mut in_pyramid_mask: Vec<u8> = vec![0; self.enemies.len()];
        for slot in 0..2 {
            if !active_slots[slot] {
                continue;
            }
            let (cone_origin, cone_dir) = if multishot_active[slot] {
                (
                    self.multishot_cone_origin[slot],
                    Self::dir_from_yaw_pitch(
                        self.multishot_cone_yaw[slot],
                        self.multishot_cone_pitch[slot],
                    ),
                )
            } else {
                (self.player.cannon_tip(slot), self.player.cannon_dir(slot))
            };
            let scan_scale = self.player_scan_scale[slot].clamp(1, 4) as f32;
            let bit = 1_u8 << slot;
            for (idx, enemy) in self.enemies.iter().enumerate() {
                if enemy_lock_score(cone_origin, cone_dir, enemy, scan_scale).is_some() {
                    in_pyramid_mask[idx] |= bit;
                }
            }
        }
        // Bitmask dei bersagli possibili nel cono (sempre visibili: fino a N del multisparo, o tutti nel cono se multisparo=0)
        let mut multishot_cand_mask: Vec<u8> = vec![0; self.enemies.len()];
        let inner_center = self.player.pos;
        for slot in 0..2 {
            if !active_slots[slot] {
                continue;
            }
            let quota = if multishot_active[slot] {
                let cur_unfired = self.multishot_target_id[slot]
                    .is_some_and(|tid| !self.multishot_shot_ids[slot].contains(&tid));
                (self.multishot_remaining[slot] as usize).saturating_sub(usize::from(cur_unfired))
            } else if self.player_multishot[slot] > 0 {
                self.player_multishot[slot].min(100) as usize
            } else {
                self.enemies.len()
            };
            if quota == 0 {
                continue;
            }
            let bit = 1_u8 << slot;
            let base = self.player.cannon_base(slot);
            let max_pitch = PlayerState::max_pitch_for(slot);
            let mut cands: Vec<(usize, f32)> = self
                .enemies
                .iter()
                .enumerate()
                .filter(|(idx, e)| {
                    if (in_pyramid_mask[*idx] & bit) == 0 {
                        return false;
                    }
                    if multishot_active[slot]
                        && (self.multishot_shot_ids[slot].contains(&e.id)
                            || self.multishot_target_id[slot] == Some(e.id))
                    {
                        return false;
                    }
                    if self.player_multishot[slot] > 0 {
                        let v = (e.pos - base).normalize_or_zero();
                        let pitch = v.y.clamp(-1.0, 1.0).asin();
                        pitch >= MIN_NOSE_PITCH_RAD - 0.02 && pitch <= max_pitch + 0.04
                    } else {
                        true
                    }
                })
                .map(|(idx, e)| (idx, (e.pos - inner_center).length_squared()))
                .collect();
            cands.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (idx, _) in cands.into_iter().take(quota) {
                multishot_cand_mask[idx] |= bit;
            }
        }
        let mut centered_idx: [Option<usize>; 2] = [None, None];
        let mut crosshair_world_pos: [Option<Vec3>; 2] = [None, None];

        for slot in 0..2 {
            if !active_slots[slot] {
                continue;
            }
            let sight_start = self.player.cannon_tip(slot);
            let beam_dir = self.player.cannon_dir(slot);
            let (cone_origin, cone_dir) = if multishot_active[slot] {
                (
                    self.multishot_cone_origin[slot],
                    Self::dir_from_yaw_pitch(
                        self.multishot_cone_yaw[slot],
                        self.multishot_cone_pitch[slot],
                    ),
                )
            } else {
                (sight_start, beam_dir)
            };
            let s_col = sight_colors[slot];
            let scan_scale = self.player_scan_scale[slot].clamp(1, 4) as f32;
            let slot_locked = locked_idx[slot];
            let dome_hit = ray_hit_dome(cone_origin, cone_dir);
            let beam_dome_hit = if multishot_active[slot] {
                ray_hit_dome(sight_start, beam_dir)
            } else {
                dome_hit
            };
            crosshair_world_pos[slot] = beam_dome_hit.map(|(_, hp)| hp);

            // Visibilità del cono/piramide controllata direttamente da "Nascondi piramide" (si/no),
            // con luminosità modulata in base alla distanza del bersaglio più vicino nel cono
            if !self.hide_scan_on_lock {
                let bit = 1_u8 << slot;
                let nearest_dist = self
                    .enemies
                    .iter()
                    .enumerate()
                    .filter(|(idx, _)| (in_pyramid_mask[*idx] & bit) != 0)
                    .map(|(_, e)| (e.pos - inner_center).length())
                    .min_by(|a, b| a.total_cmp(b))
                    .or_else(|| slot_locked.map(|i| (self.enemies[i].pos - inner_center).length()));
                let cone_proximity = if let Some(dist) = nearest_dist {
                    let far_t = ((dist - BARRIER_RADIUS) / (DOME_RADIUS_XZ - BARRIER_RADIUS))
                        .clamp(0.0, 1.0);
                    (1.0 - far_t).powf(1.35)
                } else {
                    0.0
                };
                append_dome_scan_pyramid_square(
                    cone_origin,
                    cone_dir,
                    s_col,
                    scan_scale,
                    cone_proximity,
                    &mut hex_fill_verts,
                    &mut outline_verts,
                );
                if self.show_scan_tunnel {
                    let tunnel_max_dist = dome_hit.map(|(t, _)| t).unwrap_or(45.0);
                    append_scan_tunnel_frames(
                        cone_origin,
                        cone_dir,
                        tunnel_max_dist,
                        s_col,
                        scan_scale,
                        &mut outline_verts,
                    );
                }
            }
            if sight_active[slot] && self.show_scan_target_slice {
                let slice_idx =
                    slot_locked.or_else(|| find_nearest_ahead_enemy(cone_origin, cone_dir, &self.enemies));
                if let Some(s_idx) = slice_idx {
                    append_scan_target_slice(
                        cone_origin,
                        cone_dir,
                        self.enemies[s_idx].pos,
                        slot_locked == Some(s_idx),
                        s_col,
                        scan_scale,
                        &mut outline_verts,
                    );
                }
            }

            if let Some(idx) = slot_locked {
                // Verifica se il laser-mirino sta centrando effettivamente il bersaglio -> cerchio rosso #FF0000FF
                let enemy = &self.enemies[idx];
                let to_e = enemy.pos - sight_start;
                let proj = to_e.dot(beam_dir);
                let perp = (to_e - beam_dir * proj).length();
                let enemy_vis_r = enemy.radius;
                let is_centered = proj > 0.1 && perp <= enemy_vis_r;
                if is_centered {
                    centered_idx[slot] = Some(idx);
                }

                // Fase 2: doppio cerchio concentrico + 4 tacche mirino sul bersaglio primario
                let e_pos = enemy.pos;
                let to_cam = (eye - e_pos).normalize_or_zero();
                let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
                let right_v = to_cam.cross(up_ref).normalize_or_zero();
                let up_v = right_v.cross(to_cam).normalize_or_zero();
                let dist = (e_pos - eye).length();
                let r = (dist * 0.036).clamp(0.75, 1.95);
                let ring_col = if is_centered {
                    [1.0, 0.0, 0.0, 1.0] // #FF0000FF quando centrato dal laser-mirino
                } else {
                    s_col
                };
                const CIRCLE_SEGMENTS: usize = 24;
                for ring_r in [r, r * 1.15] {
                    for i in 0..CIRCLE_SEGMENTS {
                        let a0 = (i as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                        let a1 = ((i + 1) as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                        let p0 = e_pos + (right_v * a0.cos() + up_v * a0.sin()) * ring_r;
                        let p1 = e_pos + (right_v * a1.cos() + up_v * a1.sin()) * ring_r;
                        outline_verts.push(LineVertex {
                            world_pos: p0.to_array(),
                            color: ring_col,
                        });
                        outline_verts.push(LineVertex {
                            world_pos: p1.to_array(),
                            color: ring_col,
                        });
                    }
                }
                let tick_col = if is_centered {
                    [1.0, 0.0, 0.0, 1.0]
                } else if slot == 0 {
                    [0.82, 1.0, 0.82, 1.0]
                } else {
                    [0.82, 0.98, 1.0, 1.0]
                };
                for dir_v in [right_v, -right_v, up_v, -up_v] {
                    let p0 = e_pos + dir_v * (r * 0.82);
                    let p1 = e_pos + dir_v * (r * 1.48);
                    outline_verts.push(LineVertex {
                        world_pos: p0.to_array(),
                        color: tick_col,
                    });
                    outline_verts.push(LineVertex {
                        world_pos: p1.to_array(),
                        color: tick_col,
                    });
                }
            }

            if (slot_locked.is_some() && sight_active[slot]) || multishot_active[slot] {
                // Fase 2: laser-mirino attivo lungo l'asse del cannone (attivo con Raggio mirino/Auto o durante Multisparo)
                if cyl_instances.len() < MAX_CYLINDER_INSTANCES {
                    let upper_block_t = if slot == 0 {
                        self.player
                            .lower_fire_upper_cannon_hit(self.player_enabled[1])
                    } else {
                        None
                    };
                    let max_len = if let Some((t_dome, _)) = beam_dome_hit {
                        t_dome
                    } else if beam_dir.y < -1e-4 {
                        (-sight_start.y / beam_dir.y).clamp(0.2, 160.0)
                    } else {
                        160.0
                    };
                    let (sight_end, beam_col) = if let Some(t_block) = upper_block_t {
                        (
                            sight_start + beam_dir * t_block.clamp(0.05, max_len),
                            [1.0, 0.65, 0.10, 1.0],
                        )
                    } else if let Some(idx) = slot_locked {
                        let enemy = &self.enemies[idx];
                        let to_e = enemy.pos - sight_start;
                        let proj = to_e.dot(beam_dir);
                        let perp = (to_e - beam_dir * proj).length();
                        let enemy_vis_r = enemy.radius;
                        let end = if proj > 0.1 && proj < max_len && perp <= enemy_vis_r {
                            let half_chord = (enemy_vis_r * enemy_vis_r - perp * perp).max(0.0).sqrt();
                            let t_hit = (proj - half_chord).max(0.1);
                            sight_start + beam_dir * t_hit
                        } else {
                            sight_start + beam_dir * max_len
                        };
                        (end, s_col)
                    } else {
                        (sight_start + beam_dir * max_len, s_col)
                    };
                    crosshair_world_pos[slot] = Some(sight_end);
                    let sight_r = 0.0045_f32 * self.player.scale.sqrt();
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [sight_start.x, sight_start.y, sight_start.z, sight_r],
                        end_and_pad: [sight_end.x, sight_end.y, sight_end.z, -sight_r],
                        color: beam_col,
                    });
                    if dot_instances.len() < MAX_DOT_INSTANCES {
                        dot_instances.push(SphereInstance {
                            pos_and_radius: [sight_end.x, sight_end.y, sight_end.z, 0.24],
                            color: beam_col,
                            yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                        });
                    }
                }
            } else {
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
                            color: s_col,
                        });
                        outline_verts.push(LineVertex {
                            world_pos: b.to_array(),
                            color: s_col,
                        });
                    }
                }
            }
        }
        // Circonferenze di riferimento (#40404040 se cupola interna ON) e di pre-allarme/allarme
        // (arancione #FF8800FF a 4x cupola interna, rosso #FF0000FF a 2x cupola interna) sul piano
        let ref_ring_col = [64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0, 64.0 / 255.0]; // #40404040
        let cx = self.player.pos.x;
        let cz = self.player.pos.z;
        if self.prealarm_threat_present || self.show_barrier_dome {
            const PREALARM_RING_SEGS: usize = 96;
            let ring_r = BARRIER_RADIUS * 4.0;
            let ring_y = 0.042_f32;
            let col = if self.prealarm_threat_present {
                [1.0, 136.0 / 255.0, 0.0, 0.30] // Pre-allarme arancione-giallo semitrasparente
            } else {
                ref_ring_col
            };
            for i in 0..PREALARM_RING_SEGS {
                let a0 = (i as f32 / PREALARM_RING_SEGS as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / PREALARM_RING_SEGS as f32) * std::f32::consts::TAU;
                outline_verts.push(LineVertex {
                    world_pos: [cx + a0.cos() * ring_r, ring_y, cz + a0.sin() * ring_r],
                    color: col,
                });
                outline_verts.push(LineVertex {
                    world_pos: [cx + a1.cos() * ring_r, ring_y, cz + a1.sin() * ring_r],
                    color: col,
                });
            }
        }
        if self.close_threat_present || self.show_barrier_dome {
            const THREAT_RING_SEGS: usize = 72;
            let ring_r = BARRIER_RADIUS * 2.0;
            let ring_y = 0.045_f32;
            let col = if self.close_threat_present {
                [1.0, 0.0, 0.0, 0.38] // Allarme rosso semitrasparente
            } else {
                ref_ring_col
            };
            for i in 0..THREAT_RING_SEGS {
                let a0 = (i as f32 / THREAT_RING_SEGS as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / THREAT_RING_SEGS as f32) * std::f32::consts::TAU;
                outline_verts.push(LineVertex {
                    world_pos: [cx + a0.cos() * ring_r, ring_y, cz + a0.sin() * ring_r],
                    color: col,
                });
                outline_verts.push(LineVertex {
                    world_pos: [cx + a1.cos() * ring_r, ring_y, cz + a1.sin() * ring_r],
                    color: col,
                });
            }
        }

        // Nemici attivi (3 categorie: mesh 3D Sonda/Caccia/Corazzato o forme geometriche classiche)
        let mut scout_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut striker_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut heavy_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut enemy_frustum_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut enemy_octa_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut enemy_cube_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let turret_center = self.player.pos + Vec3::Y * 0.15;
        let mut enemy_line_verts: Vec<LineVertex> = Vec::with_capacity(MAX_ENEMY_LINE_VERTICES);
        append_enemy_turret_lines(
            &self.enemies,
            turret_center,
            &self.enemy_options,
            &mut enemy_line_verts,
        );
        if !enemy_line_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.enemy_line_vertex_buffer,
                0,
                bytemuck::cast_slice(&enemy_line_verts),
            );
        }
        let mut toxic_fill_verts: Vec<LineVertex> = Vec::with_capacity(MAX_TOXIC_FILL_VERTICES);
        let mut toxic_line_verts: Vec<LineVertex> = Vec::with_capacity(MAX_TOXIC_LINE_VERTICES);
        self.striker_trails.append_geometry(
            eye,
            &self.enemy_options,
            &mut toxic_fill_verts,
            &mut toxic_line_verts,
        );
        self.heavy_trails
            .append_geometry(&self.enemy_options, &mut toxic_line_verts);
        append_striker_thrusters(&self.enemies, &self.enemy_options, &mut toxic_fill_verts);
        append_distant_enemy_glints(&self.enemies, eye, &mut toxic_fill_verts);
        append_spawn_origin_markers(
            &self.enemy_options,
            eye,
            self.app_start_instant.elapsed().as_secs_f32(),
            &mut toxic_fill_verts,
            &mut toxic_line_verts,
        );
        self.toxic_trails.append_geometry(
            eye,
            &self.enemy_options,
            &mut toxic_fill_verts,
            &mut toxic_line_verts,
        );
        if !toxic_fill_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.toxic_fill_vertex_buffer,
                0,
                bytemuck::cast_slice(&toxic_fill_verts),
            );
        }
        if !toxic_line_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.toxic_line_vertex_buffer,
                0,
                bytemuck::cast_slice(&toxic_line_verts),
            );
        }
        let mut toxic_carrier_mask: Vec<bool> = Vec::with_capacity(self.enemies.len());
        for (idx, enemy) in self.enemies.iter().enumerate() {
            let is_carrier = self.enemy_options.toxic_trails_enabled
                && self.toxic_trails.is_toxic_carrier(enemy.id);
            toxic_carrier_mask.push(is_carrier);
            let is_primary = locked_idx[0] == Some(idx) || locked_idx[1] == Some(idx);
            let is_centered = centered_idx[0] == Some(idx) || centered_idx[1] == Some(idx);
            let mask = in_pyramid_mask[idx];
            let cand_mask = multishot_cand_mask[idx];
            // Colore fisso nella colorazione normale della categoria (o giallo-verde acido se Corazzata portatrice di scia);
            // filo a piombo + cerchio alla base seguono esattamente il colore della circonferenza attorno al bersaglio
            let (col, r, fixed_mode, dropline_hl) = if is_primary {
                let c = if is_carrier {
                    TOXIC_CARRIER_PRIMARY_COLOR
                } else {
                    enemy.kind.primary_color()
                };
                let ring_rgb = if is_centered {
                    [1.0, 0.0, 0.0] // #FF0000FF
                } else if locked_idx[0] == Some(idx) {
                    [sight_colors[0][0], sight_colors[0][1], sight_colors[0][2]]
                } else {
                    [sight_colors[1][0], sight_colors[1][1], sight_colors[1][2]]
                };
                (c, enemy.radius, 3.0_f32, Some((ring_rgb, true)))
            } else if mask != 0 {
                let c = if is_carrier {
                    TOXIC_CARRIER_CAPTURED_COLOR
                } else {
                    enemy.kind.captured_color()
                };
                let cand_hl = if cand_mask != 0 {
                    // Singolo cerchio attorno ai potenziali obiettivi del multisparo
                    let e_pos = enemy.pos;
                    let to_cam = (eye - e_pos).normalize_or_zero();
                    let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
                    let right_v = to_cam.cross(up_ref).normalize_or_zero();
                    let up_v = right_v.cross(to_cam).normalize_or_zero();
                    let dist = (e_pos - eye).length();
                    let base_ring_r = (dist * 0.032).clamp(0.68, 1.75);
                    const CAND_CIRCLE_SEGMENTS: usize = 24;
                    for slot in 0..2 {
                        if (cand_mask & (1_u8 << slot)) == 0 {
                            continue;
                        }
                        let ring_r = if cand_mask == 3 && slot == 1 {
                            base_ring_r * 1.12
                        } else {
                            base_ring_r
                        };
                        let sc = sight_colors[slot];
                        let cand_ring_col = [sc[0], sc[1], sc[2], 0.85];
                        for i in 0..CAND_CIRCLE_SEGMENTS {
                            let a0 = (i as f32 / CAND_CIRCLE_SEGMENTS as f32)
                                * std::f32::consts::TAU;
                            let a1 = ((i + 1) as f32 / CAND_CIRCLE_SEGMENTS as f32)
                                * std::f32::consts::TAU;
                            let p0 = e_pos + (right_v * a0.cos() + up_v * a0.sin()) * ring_r;
                            let p1 = e_pos + (right_v * a1.cos() + up_v * a1.sin()) * ring_r;
                            outline_verts.push(LineVertex {
                                world_pos: p0.to_array(),
                                color: cand_ring_col,
                            });
                            outline_verts.push(LineVertex {
                                world_pos: p1.to_array(),
                                color: cand_ring_col,
                            });
                        }
                    }
                    let sc = sight_colors[if (cand_mask & 1) != 0 { 0 } else { 1 }];
                    Some(([sc[0], sc[1], sc[2]], false))
                } else {
                    None
                };
                (c, enemy.radius, 2.0_f32, cand_hl)
            } else {
                let c = if is_carrier {
                    TOXIC_CARRIER_BASE_COLOR
                } else {
                    enemy.kind.base_color()
                };
                (c, enemy.radius, 1.0_f32, None)
            };
            if self.show_enemy_droplines && enemy.is_inside_dome() {
                let (mr, mg, mb) = if is_carrier {
                    TOXIC_CARRIER_MINIMAP_RGB
                } else {
                    enemy.kind.minimap_rgb()
                };
                append_enemy_dropline(
                    enemy.pos,
                    r,
                    [mr as f32 / 255.0, mg as f32 / 255.0, mb as f32 / 255.0],
                    dropline_hl,
                    &mut hex_fill_verts,
                    &mut outline_verts,
                );
            }
            let flash_t = (enemy.hit_flash / 0.14).clamp(0.0, 1.0);
            let scorch_enc = -(enemy.scorch_factor() * (1.0 - flash_t * 0.65));
            let apply_flash = |base: [f32; 4]| -> [f32; 4] {
                if flash_t <= 0.001 {
                    base
                } else {
                    [
                        base[0] + (2.3 - base[0]) * flash_t,
                        base[1] + (1.9 - base[1]) * flash_t,
                        base[2] + (1.2 - base[2]) * flash_t,
                        base[3],
                    ]
                }
            };
            let (enemy_yaw, enemy_pitch) = enemy.yaw_pitch();
            match enemy.kind {
                EnemyKind::Scout => {
                    // Sonda con l'asse longitudinale allineato alla traiettoria di volo
                    if self.enemy_options.use_scout_mesh {
                        if scout_mesh_instances.len() < MAX_ENEMY_INSTANCES {
                            let scale = r * self.enemy_options.scout_mesh_scale.clamp(0.25, 3.0);
                            scout_mesh_instances.push(SphereInstance {
                                pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, scale],
                                color: apply_flash([1.0, 1.0, 1.0, 1.0]),
                                yaw_and_pad: [enemy_yaw, scorch_enc, fixed_mode, enemy_pitch],
                            });
                        }
                    } else if enemy_frustum_instances.len() < MAX_ENEMY_INSTANCES {
                        enemy_frustum_instances.push(SphereInstance {
                            pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, r],
                            color: apply_flash(col),
                            yaw_and_pad: [enemy_yaw, scorch_enc, fixed_mode, enemy_pitch],
                        });
                    }
                }
                EnemyKind::Striker => {
                    if self.enemy_options.use_striker_mesh {
                        if striker_mesh_instances.len() < MAX_ENEMY_INSTANCES {
                            // Caccia alieno con il muso allineato alla traiettoria di volo
                            let scale = r * self.enemy_options.striker_mesh_scale.clamp(0.25, 3.0);
                            striker_mesh_instances.push(SphereInstance {
                                pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, scale],
                                color: apply_flash([1.0, 1.0, 1.0, 1.0]),
                                yaw_and_pad: [enemy_yaw, scorch_enc, fixed_mode, enemy_pitch],
                            });
                        }
                    } else if enemy_octa_instances.len() < MAX_ENEMY_INSTANCES {
                        enemy_octa_instances.push(SphereInstance {
                            pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, r],
                            color: apply_flash(col),
                            yaw_and_pad: [enemy.spin_yaw, scorch_enc, fixed_mode, 0.0],
                        });
                    }
                }
                EnemyKind::Heavy => {
                    if self.enemy_options.use_heavy_mesh {
                        if heavy_mesh_instances.len() < MAX_ENEMY_INSTANCES {
                            // Corazzato alieno con l'asse longitudinale allineato alla traiettoria di volo
                            let scale = r * self.enemy_options.heavy_mesh_scale.clamp(0.25, 3.0);
                            let tint = if is_carrier {
                                [1.15, 1.45, 0.45, 1.0]
                            } else {
                                [1.0, 1.0, 1.0, 1.0]
                            };
                            heavy_mesh_instances.push(SphereInstance {
                                pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, scale],
                                color: apply_flash(tint),
                                yaw_and_pad: [enemy_yaw, scorch_enc, fixed_mode, enemy_pitch],
                            });
                        }
                    } else if enemy_cube_instances.len() < MAX_ENEMY_INSTANCES {
                        enemy_cube_instances.push(SphereInstance {
                            pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, r],
                            color: apply_flash(col),
                            yaw_and_pad: [enemy.spin_yaw, scorch_enc, fixed_mode, 0.0],
                        });
                    }
                }
            }
        }
        for breach in &self.dome_breaches {
            crate::geometry::append_dome_breach_crack(
                breach,
                &mut hex_fill_verts,
                &mut outline_verts,
            );
        }

        outline_verts.truncate(MAX_OUTLINE_VERTICES);
        if !outline_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.outline_vertex_buffer,
                0,
                bytemuck::cast_slice(&outline_verts),
            );
        }
        hex_fill_verts.truncate(MAX_HEX_FILL_VERTICES);
        if !hex_fill_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.hex_fill_vertex_buffer,
                0,
                bytemuck::cast_slice(&hex_fill_verts),
            );
        }
        let draw_scout_mh = self.enemy_options.scout_mesh_mh;
        let draw_striker_mh = self.enemy_options.striker_mesh_mh;
        let draw_heavy_mh = self.enemy_options.heavy_mesh_mh;
        let active_scout_mesh = gpu.active_scout_mesh(draw_scout_mh);
        let active_striker_mesh = gpu.active_striker_mesh(draw_striker_mh);
        let active_heavy_mesh = gpu.active_heavy_mesh(draw_heavy_mh);
        if !scout_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_scout_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&scout_mesh_instances),
            );
        }
        if !striker_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_striker_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&striker_mesh_instances),
            );
        }
        if !heavy_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &active_heavy_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&heavy_mesh_instances),
            );
        }
        if !enemy_frustum_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.enemy_frustum_instance_buffer,
                0,
                bytemuck::cast_slice(&enemy_frustum_instances),
            );
        }
        if !enemy_octa_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.enemy_octa_instance_buffer,
                0,
                bytemuck::cast_slice(&enemy_octa_instances),
            );
        }
        if !enemy_cube_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.enemy_cube_instance_buffer,
                0,
                bytemuck::cast_slice(&enemy_cube_instances),
            );
        }

        // Scintille di esplosione / disintegrazione sulla barriera
        for p in &self.particles {
            if dot_instances.len() >= MAX_DOT_INSTANCES {
                break;
            }
            let fade = (p.ttl / p.max_ttl).clamp(0.0, 1.0);
            dot_instances.push(SphereInstance {
                pos_and_radius: [
                    p.pos.x,
                    p.pos.y,
                    p.pos.z,
                    p.radius * (0.4 + 0.6 * fade),
                ],
                color: [p.color[0], p.color[1], p.color[2], fade],
                yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
            });
        }

        // Punti rossi di impatto sulla cupola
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

        // Raggi laser emissivi (G1 rosso, G2 ciano): spessore e lunghezza adattivi alla distanza camera
        for laser in &self.lasers {
            if cyl_instances.len() >= MAX_CYLINDER_INSTANCES {
                break;
            }
            let tail = laser.pos;
            let dist_cam = (tail - eye).length();
            let laser_r = (dist_cam * 0.0026).max(0.013);
            let vis_len = laser.length.max(dist_cam * 0.045);
            let head = tail + laser.dir * vis_len;
            let col = if laser.owner == 0 {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 0.85, 1.0, 1.0]
            };
            cyl_instances.push(CylinderInstance {
                start_and_radius: [tail.x, tail.y, tail.z, laser_r],
                end_and_pad: [head.x, head.y, head.z, -laser_r],
                color: col,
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

        let barrier_wire_draw_count: u32 = if self.show_barrier_dome && self.show_barrier_wire {
            if self.cull_barrier_wire_back {
                let front = filter_dome_wire_front(
                    &gpu.barrier_wire_all,
                    eye,
                    BARRIER_RADIUS,
                    BARRIER_RADIUS,
                );
                if !front.is_empty() {
                    gpu.queue.write_buffer(
                        &gpu.barrier_wire_vertex_buffer,
                        0,
                        bytemuck::cast_slice(&front),
                    );
                }
                front.len() as u32
            } else {
                gpu.queue.write_buffer(
                    &gpu.barrier_wire_vertex_buffer,
                    0,
                    bytemuck::cast_slice(&gpu.barrier_wire_all),
                );
                gpu.barrier_wire_all.len() as u32
            }
        } else {
            0
        };
        let dome_wire_draw_count: u32 = if self.show_outer_dome && self.show_outer_wire {
            if self.cull_outer_wire_back {
                let front = filter_dome_wire_front(
                    &gpu.dome_wire_all,
                    eye,
                    DOME_RADIUS_XZ,
                    DOME_HEIGHT_Y,
                );
                if !front.is_empty() {
                    gpu.queue.write_buffer(
                        &gpu.dome_wire_vertex_buffer,
                        0,
                        bytemuck::cast_slice(&front),
                    );
                }
                front.len() as u32
            } else {
                gpu.queue.write_buffer(
                    &gpu.dome_wire_vertex_buffer,
                    0,
                    bytemuck::cast_slice(&gpu.dome_wire_all),
                );
                gpu.dome_wire_all.len() as u32
            }
        } else {
            0
        };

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
        let mut ui_actions = Default::default();

        let enemies_remaining = self
            .match_total_enemies
            .saturating_sub(self.enemies_spawned_total)
            + self.enemies.len() as u32;
        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            let mut ui_state = UiStateMut {
                fps: self.fps,
                avg_calc_ms: self.avg_calc_ms,
                budget_ms,
                pad_connected,
                pad_usb_connected: self.pad.is_usb_connected(),
                pad_bt_connected: self.pad.is_bluetooth_connected(),
                pad_output_io_return: self.pad.last_output_io_return(),
                pad_output_sent_count: self.pad.output_sent_count(),
                raw_pad_state: &raw_pad_state,
                sticks: (sticks_l, sticks_r),
                player: &self.player,
                camera: &self.camera,
                active_lasers: self.lasers.len(),
                enemies: &self.enemies,
                player_enabled: &mut self.player_enabled,
                player_auto: &mut self.player_auto,
                player_sniffer: &mut self.player_sniffer,
                player_auto_elevation: &mut self.player_auto_elevation,
                player_fire_only_centered: &mut self.player_fire_only_centered,
                player_devices: &mut self.player_devices,
                player_sight_on: &mut self.player_sight_on,
                player_burst_count: &mut self.player_burst_count,
                player_scan_scale: &mut self.player_scan_scale,
                player_multishot: &mut self.player_multishot,
                locked_enemy_idx: locked_idx,
                player_scores: self.player_scores,
                player_kills: self.player_kills,
                player_shots_fired: self.player_shots_fired,
                player_misses: self.player_misses,
                match_phase: self.match_phase,
                paused: self.paused,
                match_duration_secs: &mut self.match_duration_secs,
                continuous_mode: &mut self.continuous_mode,
                match_time_left: self.match_time_left,
                match_elapsed_secs: self.match_elapsed_secs,
                match_total_enemies: &mut self.match_total_enemies,
                max_concurrent_enemies: &mut self.max_concurrent_enemies,
                enemy_speed_mult: &mut self.enemy_speed_mult,
                enemies_remaining,
                enemies_shot_down: self.enemies_shot_down,
                enemies_barrier_destroyed: self.enemies_barrier_destroyed,
                enemies_retreated: self.enemies_retreated,
                swap_sticks: &mut self.swap_sticks,
                invert_cannon_y: &mut self.invert_cannon_y,
                rotate_turret_with_world: &mut self.rotate_turret_with_world,
                yaw_detent_ms: &mut self.yaw_detent_ms,
                show_joystick_widget: &mut self.show_joystick_widget,
                show_grid: &mut self.show_grid,
                show_compass: &mut self.show_compass,
                show_minimap: &mut self.show_minimap,
                show_arrow: &mut self.show_arrow,
                show_outer_dome: &mut self.show_outer_dome,
                show_barrier_dome: &mut self.show_barrier_dome,
                show_universe: &mut self.show_universe,
                universe_twinkle: &mut self.universe_twinkle,
                show_outer_wire: &mut self.show_outer_wire,
                show_barrier_wire: &mut self.show_barrier_wire,
                cull_outer_wire_back: &mut self.cull_outer_wire_back,
                cull_barrier_wire_back: &mut self.cull_barrier_wire_back,
                ground_terrain: &mut self.ground_terrain,
                show_enemy_droplines: &mut self.show_enemy_droplines,
                show_aim_arc_guides: &mut self.show_aim_arc_guides,
                enemy_options: &mut self.enemy_options,
                active_striker_trails_count: self.striker_trails.active_count(),
                active_toxic_trails_count: self.toxic_trails.active_count(),
                armed_toxic_carriers_count: self.toxic_trails.armed_count(),
                depth_lighting_fog: &mut self.depth_lighting_fog,
                hide_scan_on_lock: &mut self.hide_scan_on_lock,
                show_scan_tunnel: &mut self.show_scan_tunnel,
                show_scan_target_slice: &mut self.show_scan_target_slice,
                audio_available: self.audio.is_available(),
                audio_enabled: &mut self.audio_enabled,
                audio_laser_enabled: &mut self.audio_laser_enabled,
                player_shot_sound: &mut self.player_shot_sound,
                audio_hit_enabled: &mut self.audio_hit_enabled,
                audio_barrier_enabled: &mut self.audio_barrier_enabled,
                audio_volume_pct: &mut self.audio_volume_pct,
                haptics_options: &mut self.haptics_options,
                color_wheel_hsva: &mut self.color_wheel_hsva,
                color_wheel_hex: &mut self.color_wheel_hex,
                show_help: &mut self.show_help,
                show_exit_confirm: self.show_exit_confirm,
                show_first_launch_confirm: self.show_first_launch_confirm,
                show_save_dialog: self.show_save_dialog,
                save_match_name: &mut self.save_match_name,
                show_load_dialog: self.show_load_dialog,
                saved_match_names: &self.saved_match_names,
                move_speed_pct: &mut self.move_speed_pct,
                rot_speed_pct: &mut self.rot_speed_pct,
                auto_yaw_enabled: &mut self.auto_yaw_enabled,
                auto_yaw_deg_per_sec: &mut self.auto_yaw_deg_per_sec,
                mouse_sens_pct: &mut self.mouse_sens_pct,
                sphere_alpha_pct: &mut self.sphere_alpha_pct,
                nose_alpha_pct: &mut self.nose_alpha_pct,
                turret_scale: &mut self.turret_scale,
                use_turret_mesh: &mut self.use_turret_mesh,
                turret_mesh_mh: &mut self.turret_mesh_mh,
                turret_dark_color: &mut self.turret_dark_color,
                last_save_status: &self.last_save_status,
            };
            let prev_continuous = *ui_state.continuous_mode;
            ui_actions = draw_hud_ui(ctx, &mut ui_state);
            drop(ui_state);
            if !prev_continuous && self.continuous_mode {
                if self.match_phase == MatchPhase::Finished {
                    self.match_phase = MatchPhase::Running;
                    self.match_ended_by_timeout = false;
                    self.match_end_enemies_remaining = 0;
                }
            } else if prev_continuous && !self.continuous_mode {
                // Ripristina la modalità a tempo/nemici con le impostazioni salvate intatte
                self.match_time_left = self.match_duration_secs as f32;
                self.enemies_spawned_total =
                    (self.enemies.len() as u32).min(self.match_total_enemies.saturating_sub(1));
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

        let mut toggle_hud_clicked = false;
        let mut game_exit_action: Option<bool> = None;
        let mut game_cancel_exit = false;
        let game_overlay = {
            let game_raw_input = gpu.game_egui_state.take_egui_input(&gpu.game_window);
            let game_full_output = gpu.game_egui_ctx.run(game_raw_input, |ctx| {
                let lower_fire_blocked = self.player_enabled[0]
                    && self
                        .player
                        .lower_fire_upper_cannon_hit(self.player_enabled[1])
                        .is_some();
                draw_game_scores_overlay(
                    ctx,
                    self.player_enabled,
                    self.player_auto,
                    self.player_devices,
                    self.player_scores,
                    self.player_kills,
                    self.player_shots_fired,
                    self.player_misses,
                    locked_idx,
                    lower_fire_blocked,
                    self.enemies_barrier_destroyed,
                    self.enemies_retreated,
                    self.match_phase,
                    self.continuous_mode,
                    self.match_ended_by_timeout,
                    self.paused,
                    self.match_time_left,
                    self.match_elapsed_secs,
                    self.match_total_enemies,
                    enemies_remaining,
                    self.match_end_enemies_remaining,
                    self.enemies.iter().filter(|e| e.is_inside_dome()).count(),
                );
                if draw_game_clock_overlay(
                    ctx,
                    &self.app_start_label,
                    self.app_start_instant.elapsed().as_secs(),
                    self.hud_on_top,
                ) {
                    toggle_hud_clicked = true;
                }
                if self.show_minimap {
                    let active_origins: &[[f32; 3]] = if self.enemy_options.use_spawn_origins {
                        &self.enemy_options.spawn_origins
                    } else {
                        &[]
                    };
                    draw_game_minimap_overlay(
                        ctx,
                        &self.player,
                        self.camera.yaw,
                        self.radar_angle,
                        &self.enemies,
                        &self.lasers,
                        active_slots,
                        locked_idx,
                        centered_idx,
                        &in_pyramid_mask,
                        &multishot_cand_mask,
                        &toxic_carrier_mask,
                        self.close_threat_present,
                        self.prealarm_threat_present,
                        self.show_barrier_dome,
                        crosshair_world_pos,
                        active_origins,
                    );
                }
                if self.show_exit_confirm {
                    let (act, cancel) = draw_exit_confirm_modal(ctx, true);
                    if act.is_some() {
                        game_exit_action = act;
                    }
                    if cancel {
                        game_cancel_exit = true;
                    }
                }
            });
            gpu.game_egui_state
                .handle_platform_output(&gpu.game_window, game_full_output.platform_output);
            let game_paint_jobs = gpu.game_egui_ctx.tessellate(
                game_full_output.shapes,
                game_full_output.pixels_per_point,
            );
            let game_screen_desc = egui_wgpu::ScreenDescriptor {
                size_in_pixels: [gpu.game_config.width, gpu.game_config.height],
                pixels_per_point: game_full_output.pixels_per_point,
            };
            Some((
                game_paint_jobs,
                game_screen_desc,
                game_full_output.textures_delta,
            ))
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

        if let Some((ref game_paint_jobs, ref game_screen_desc, ref game_textures_delta)) =
            game_overlay
        {
            for (id, delta) in &game_textures_delta.set {
                gpu.game_egui_renderer
                    .update_texture(&gpu.device, &gpu.queue, *id, delta);
            }
            gpu.game_egui_renderer.update_buffers(
                &gpu.device,
                &gpu.queue,
                &mut encoder,
                game_paint_jobs,
                game_screen_desc,
            );
        }

        // Pass 1: Scena 3D pulita sulla finestra Gioco 3D
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu.msaa_view,
                    resolve_target: Some(&game_color_view),
                    ops: wgpu::Operations {
                        // Blu molto scuro (~#08102F in sRGB) quando la sfera universo è disattiva
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.0025,
                            g: 0.006,
                            b: 0.028,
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

            // -1. Sfera universo esterna (nera, vista dall'interno) + stelle puntiformi ancorate al Nord del piano
            if self.show_universe {
                pass.set_pipeline(&gpu.universe_sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.universe_sphere_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.universe_sphere_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.universe_sphere_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..gpu.universe_sphere_index_count, 0, 0..1);

                let deepsky_count = self.universe_deepsky.len().min(MAX_UNIVERSE_DEEPSKY) as u32;
                if deepsky_count > 0 {
                    pass.set_pipeline(&gpu.universe_deepsky_pipeline);
                    pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, gpu.universe_star_vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, gpu.universe_deepsky_instance_buffer.slice(..));
                    pass.set_index_buffer(
                        gpu.universe_star_index_buffer.slice(..),
                        wgpu::IndexFormat::Uint16,
                    );
                    pass.draw_indexed(0..6, 0, 0..deepsky_count);
                }

                let star_count = self.universe_stars.len().min(MAX_UNIVERSE_STARS) as u32;
                if star_count > 0 {
                    pass.set_pipeline(&gpu.universe_star_pipeline);
                    pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, gpu.universe_star_vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, gpu.universe_star_instance_buffer.slice(..));
                    pass.set_index_buffer(
                        gpu.universe_star_index_buffer.slice(..),
                        wgpu::IndexFormat::Uint16,
                    );
                    pass.draw_indexed(0..6, 0, 0..star_count);
                }
            }

            // 0. Piano terreno texturizzato 128×128 (0: nessuno, 1: erba, 2: sabbia, 3: terriccio)
            if self.ground_terrain >= 1 && self.ground_terrain <= 3 {
                let bg = &gpu.ground_bind_groups[(self.ground_terrain - 1) as usize];
                pass.set_pipeline(&gpu.ground_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, bg, &[]);
                pass.set_vertex_buffer(0, gpu.ground_vertex_buffer.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 0b. Linee guida alzo e arco cupola esterna (#808000F0, priorità minima nel disegno)
            if !aim_guide_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.aim_guide_vertex_buffer.slice(..));
                pass.draw(0..aim_guide_verts.len() as u32, 0..1);
            }

            // 0c. Linee gestione avversari (es. avversario -> torretta #80808080)
            if !enemy_line_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.enemy_line_vertex_buffer.slice(..));
                pass.draw(0..enemy_line_verts.len() as u32, 0..1);
            }

            // 1. Griglia 3D (tondo irregolare con bordi sfumati coerente coi terreni)
            if self.show_grid {
                pass.set_pipeline(&gpu.grid_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.grid_vertex_buffer.slice(..));
                pass.draw(0..gpu.grid_vertex_count, 0..1);
            }

            // 2. Freccia direzionale e bussola 3D
            if !arrow_verts.is_empty() {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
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
                if open_cyl_count > 0 {
                    pass.draw_indexed(
                        0..gpu.cylinder_open_index_count,
                        0,
                        0..open_cyl_count as u32,
                    );
                }
                if cyl_instances.len() > open_cyl_count {
                    pass.draw_indexed(
                        0..gpu.cylinder_index_count,
                        0,
                        open_cyl_count as u32..cyl_instances.len() as u32,
                    );
                }
            }

            // 3b. Torretta e cannoni 3D texturizzati (RUST-TEXTURE, Basso o Medio-Alto _MH)
            if !turret_mesh_instances.is_empty() {
                let m = gpu.active_turret_mesh(draw_turret_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..turret_mesh_instances.len() as u32);
            }
            if !cannon_mesh_instances.is_empty() {
                let m = gpu.active_cannon_mesh(draw_turret_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..cannon_mesh_instances.len() as u32);
            }
            if !cannon_recoil_mesh_instances.is_empty() {
                let m = gpu.active_cannon_recoil_mesh(draw_turret_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(
                    0..m.index_count,
                    0,
                    0..cannon_recoil_mesh_instances.len() as u32,
                );
            }

            // 4. Scafo cubo (con alpha blending) e marker origine
            pass.set_pipeline(&gpu.sphere_pipeline);
            pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.sphere_vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gpu.sphere_instance_buffer.slice(..));
            pass.set_index_buffer(gpu.sphere_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.sphere_index_count, 0, 0..instances.len() as u32);

            // 5. Contorni spigoli + crocetta verde sulla cupola
            if !outline_verts.is_empty() {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.outline_vertex_buffer.slice(..));
                pass.draw(0..outline_verts.len() as u32, 0..1);
            }

            // 6. Cupola di protezione interna (opzionale, rosa chiarissimo trasparente) + cupola esterna
            if self.show_barrier_dome {
                if barrier_wire_draw_count > 0 {
                    pass.set_pipeline(&gpu.line_pipeline);
                    pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, gpu.barrier_wire_vertex_buffer.slice(..));
                    pass.draw(0..barrier_wire_draw_count, 0..1);
                }

                pass.set_pipeline(&gpu.barrier_dome_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.barrier_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.barrier_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.barrier_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..gpu.barrier_index_count, 0, 0..1);
            }

            if self.show_outer_dome {
                if dome_wire_draw_count > 0 {
                    pass.set_pipeline(&gpu.line_pipeline);
                    pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, gpu.dome_wire_vertex_buffer.slice(..));
                    pass.draw(0..dome_wire_draw_count, 0..1);
                }

                pass.set_pipeline(&gpu.dome_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.dome_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dome_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dome_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dome_index_count, 0, 0..1);
            }

            if !hex_fill_verts.is_empty() {
                pass.set_pipeline(&gpu.hex_fill_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.hex_fill_vertex_buffer.slice(..));
                pass.draw(0..hex_fill_verts.len() as u32, 0..1);
            }

            // 7. Puntini/sfere (scintille, impatti cupola) + nemici Sonda (tronco di piramide), Caccia (ottaedro) e Corazzato (cubo)
            if !dot_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.dot_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dot_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dot_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dot_index_count, 0, 0..dot_instances.len() as u32);
            }
            if !scout_mesh_instances.is_empty() {
                let m = gpu.active_scout_mesh(draw_scout_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..scout_mesh_instances.len() as u32);
            }
            if !striker_mesh_instances.is_empty() {
                let m = gpu.active_striker_mesh(draw_striker_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..striker_mesh_instances.len() as u32);
            }
            if !heavy_mesh_instances.is_empty() {
                let m = gpu.active_heavy_mesh(draw_heavy_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..heavy_mesh_instances.len() as u32);
            }
            if !enemy_frustum_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.enemy_frustum_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.enemy_frustum_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.enemy_frustum_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(
                    0..gpu.enemy_frustum_index_count,
                    0,
                    0..enemy_frustum_instances.len() as u32,
                );
            }
            if !enemy_octa_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.enemy_octa_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.enemy_octa_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.enemy_octa_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(
                    0..gpu.enemy_octa_index_count,
                    0,
                    0..enemy_octa_instances.len() as u32,
                );
            }
            if !enemy_cube_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.enemy_cube_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.enemy_cube_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.enemy_cube_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(
                    0..gpu.enemy_cube_index_count,
                    0,
                    0..enemy_cube_instances.len() as u32,
                );
            }

            // 8. Scie chimiche tossiche (nubi morbide + ragnatele/spore) dei Corazzati
            if !toxic_fill_verts.is_empty() {
                pass.set_pipeline(&gpu.hex_fill_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.toxic_fill_vertex_buffer.slice(..));
                pass.draw(0..toxic_fill_verts.len() as u32, 0..1);
            }
            if !toxic_line_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.toxic_line_vertex_buffer.slice(..));
                pass.draw(0..toxic_line_verts.len() as u32, 0..1);
            }
        }

        // Pass 1b: Minimappa 2D radar in overlay sulla finestra GPU 3D
        if let Some((ref game_paint_jobs, ref game_screen_desc, _)) = game_overlay {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("game_minimap_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &game_color_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            let mut pass = pass.forget_lifetime();
            gpu.game_egui_renderer
                .render(&mut pass, game_paint_jobs, game_screen_desc);
        }

        // Pass 2: Pannello egui + joystick sulla finestra Controlli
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
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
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
        if let Some((_, _, ref game_textures_delta)) = game_overlay {
            for id in &game_textures_delta.free {
                gpu.game_egui_renderer.free_texture(id);
            }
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

        if ui_actions.open_save_dialog_clicked {
            self.show_save_dialog = true;
            self.show_load_dialog = false;
            self.show_first_launch_confirm = false;
            self.set_hud_on_top(true);
        }
        if ui_actions.save_default_only_clicked {
            self.save_state_with_optional_name(None);
            self.show_save_dialog = false;
            self.last_frame = Instant::now();
        }
        if ui_actions.save_with_name_clicked {
            let name = self.save_match_name.clone();
            self.save_state_with_optional_name(Some(&name));
            self.show_save_dialog = false;
            self.last_frame = Instant::now();
        }
        if ui_actions.cancel_save_dialog {
            self.show_save_dialog = false;
            self.last_frame = Instant::now();
        }
        if ui_actions.open_load_dialog_clicked {
            self.saved_match_names = list_saved_match_names();
            self.show_load_dialog = true;
            self.show_save_dialog = false;
            self.show_first_launch_confirm = false;
            self.set_hud_on_top(true);
        }
        if ui_actions.refresh_load_list_clicked {
            self.saved_match_names = list_saved_match_names();
        }
        if ui_actions.load_default_clicked {
            let path = state_json_path();
            self.load_state_from_path(&path, "default (rust_joystick_state.json)");
            self.show_load_dialog = false;
        }
        if let Some(name) = ui_actions.load_named_match {
            if let Some(path) = named_state_json_path(&name) {
                self.load_state_from_path(&path, &format!("partita '{name}'"));
            }
            self.show_load_dialog = false;
        }
        if let Some(name) = ui_actions.delete_named_match {
            if let Some(path) = named_state_json_path(&name) {
                match std::fs::remove_file(&path) {
                    Ok(()) => {
                        self.last_save_status = format!("Eliminata partita '{name}'");
                    }
                    Err(err) => {
                        self.last_save_status = format!("Errore eliminazione '{name}': {err}");
                    }
                }
            }
            self.saved_match_names = list_saved_match_names();
        }
        if ui_actions.cancel_load_dialog {
            self.show_load_dialog = false;
            self.last_frame = Instant::now();
        }
        if ui_actions.reset_clicked {
            self.player = PlayerState::default();
            self.camera.roll = 0.0;
        }
        if ui_actions.reset_view_clicked {
            self.reset_view();
        }
        if ui_actions.open_first_launch_confirm_clicked {
            self.show_first_launch_confirm = true;
            self.show_save_dialog = false;
            self.show_load_dialog = false;
            self.set_hud_on_top(true);
        }
        if ui_actions.confirm_first_launch {
            self.show_first_launch_confirm = false;
            self.simulate_first_launch();
            self.last_frame = Instant::now();
        }
        if ui_actions.cancel_first_launch {
            self.show_first_launch_confirm = false;
            self.last_frame = Instant::now();
        }
        if ui_actions.reset_scores_clicked {
            self.player_scores = [0, 0];
            self.player_kills = [0, 0];
            self.player_shots_fired = [0, 0];
            self.player_misses = [0, 0];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.enemies_retreated = 0;
            self.enemies.clear();
            self.striker_trails.clear();
            self.heavy_trails.clear();
        self.toxic_trails.clear();
            self.locked_enemy_id = [None, None];
            self.burst_remaining = [0, 0];
            self.multishot_remaining = [0, 0];
            self.multishot_target_id = [None, None];
            self.multishot_shot_ids = [Vec::new(), Vec::new()];
            self.auto_threat_timer = [0.0, 0.0];
            self.auto_priority_id = [None, None];
            self.close_threat_check_timer = 0.0;
            self.close_threat_present = false;
            self.prealarm_threat_present = false;
            self.enemies_spawned_total = 0;
            self.enemy_spawn_timer = 0.4;
            self.match_time_left = self.match_duration_secs as f32;
            self.match_elapsed_secs = 0.0;
            self.match_ended_by_timeout = false;
            self.match_end_enemies_remaining = 0;
            self.paused = false;
            self.auto_sniffer_mult = [
                self.rng.range_f32(0.10, 0.40),
                self.rng.range_f32(0.10, 0.40),
            ];
            if self.match_phase == MatchPhase::Finished {
                self.match_phase = MatchPhase::Running;
            }
        }
        if ui_actions.start_match_clicked {
            self.player_scores = [0, 0];
            self.player_kills = [0, 0];
            self.player_shots_fired = [0, 0];
            self.player_misses = [0, 0];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.enemies_retreated = 0;
            self.enemies.clear();
            self.striker_trails.clear();
            self.heavy_trails.clear();
        self.toxic_trails.clear();
            self.locked_enemy_id = [None, None];
            self.burst_remaining = [0, 0];
            self.multishot_remaining = [0, 0];
            self.multishot_target_id = [None, None];
            self.multishot_shot_ids = [Vec::new(), Vec::new()];
            self.auto_threat_timer = [0.0, 0.0];
            self.auto_priority_id = [None, None];
            self.close_threat_check_timer = 0.0;
            self.close_threat_present = false;
            self.prealarm_threat_present = false;
            self.enemies_spawned_total = 0;
            self.enemy_spawn_timer = 0.4;
            self.match_time_left = self.match_duration_secs as f32;
            self.match_elapsed_secs = 0.0;
            self.match_ended_by_timeout = false;
            self.match_end_enemies_remaining = 0;
            self.paused = false;
            self.auto_sniffer_mult = [
                self.rng.range_f32(0.10, 0.40),
                self.rng.range_f32(0.10, 0.40),
            ];
            self.match_phase = MatchPhase::Running;
        }
        if ui_actions.regenerate_spawn_origins_clicked
            || (self.enemy_options.use_spawn_origins && self.enemy_options.spawn_origins.is_empty())
        {
            self.enemy_options.spawn_origins = generate_visible_spawn_origin(
                &mut self.rng,
                &self.camera,
                &self.player,
                aspect,
            );
            self.enemy_options.use_spawn_origins = true;
        }
        if ui_actions.change_universe_clicked {
            self.universe_stars = generate_universe_stars(&mut self.rng, UNIVERSE_STAR_COUNT);
            self.universe_deepsky = generate_universe_deepsky(
                &mut self.rng,
                UNIVERSE_GALAXY_COUNT,
                UNIVERSE_NEBULA_COUNT,
            );
            self.universe_seed = self.rng.range_f32(1.0, 999.0);
            self.universe_gpu_dirty = true;
        }
        if ui_actions.toggle_pause_clicked && self.match_phase != MatchPhase::Finished {
            self.paused = !self.paused;
            if !self.paused {
                self.last_frame = Instant::now();
            }
        }
        if ui_actions.stop_match_clicked {
            self.match_phase = MatchPhase::Idle;
            self.match_ended_by_timeout = false;
            self.match_end_enemies_remaining = 0;
            self.paused = false;
            self.match_time_left = self.match_duration_secs as f32;
            self.match_elapsed_secs = 0.0;
        }
        if let Some(kind) = ui_actions.test_shot_sound {
            self.audio.play(
                SoundEffect::EnemyShotDown(kind),
                self.audio_enabled,
                self.audio_volume_pct,
            );
        }
        if ui_actions.test_barrier_sound {
            self.audio.play(
                SoundEffect::BarrierDisintegrate,
                self.audio_enabled,
                self.audio_volume_pct,
            );
        }
        if let Some(slot) = ui_actions.test_laser_sound {
            self.audio.play(
                SoundEffect::LaserBurst {
                    sound: self.player_shot_sound[slot],
                    owner: slot as u8,
                },
                self.audio_enabled,
                self.audio_volume_pct,
            );
        }
        if toggle_hud_clicked {
            self.set_hud_on_top(!self.hud_on_top);
        }
        if let Some(test_act) = ui_actions.test_haptics {
            self.haptics.trigger_test(test_act);
        }
        if ui_actions.cancel_exit || game_cancel_exit {
            self.show_exit_confirm = false;
        }
        if let Some(save_before_exit) = ui_actions.exit_action.or(game_exit_action) {
            if save_before_exit {
                self.save_state();
            }
            self.show_exit_confirm = false;
            self.should_exit = true;
        }

        // Aggiorna e trasmette lo stato di feedback DualSense (USB e Bluetooth opzionale)
        let joy_slot = (0..2).find(|&s| {
            self.player_enabled[s] && self.player_devices[s] == ControlDevice::Joystick1
        });
        let joy_locked = joy_slot.is_some_and(|s| self.locked_enemy_id[s].is_some());
        let haptics_ctx = HapticsFrameContext {
            options: &self.haptics_options,
            paused: self.paused,
            match_phase: self.match_phase,
            close_threat: self.close_threat_present,
            prealarm_threat: self.prealarm_threat_present,
            joy_slot,
            joy_locked,
        };
        self.haptics.update_and_send(dt, &self.pad, &haptics_ctx);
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
        self.camera.clamp_pitch();
    }

    fn set_hud_on_top(&mut self, on_top: bool) {
        self.hud_on_top = on_top;
        if let Some(gpu) = self.gpu.as_ref() {
            macos_window::set_hud_on_top(&gpu.hud_window, &gpu.game_window, on_top);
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
                .with_title(format!("RUST-JOYSTICK {} — Controlli & Telemetria", APP_VERSION))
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
                .with_title(format!("RUST-JOYSTICK {} — Area Gioco 3D (25 FPS)", APP_VERSION))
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
                self.show_exit_confirm = true;
                self.set_hud_on_top(true);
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
                            self.camera.first_person = !self.camera.first_person;
                            self.camera.clamp_pitch();
                        }
                        KeyCode::KeyR if pressed && !event.repeat => {
                            self.player = PlayerState::default();
                            self.camera.roll = 0.0;
                        }
                        KeyCode::KeyP if pressed && !event.repeat => {
                            if self.match_phase != MatchPhase::Finished {
                                self.paused = !self.paused;
                                if !self.paused {
                                    self.last_frame = Instant::now();
                                }
                            }
                        }
                        KeyCode::KeyH if pressed && !event.repeat => {
                            self.show_help = !self.show_help;
                            if self.show_help {
                                self.set_hud_on_top(true);
                                self.export_help_markdown();
                            }
                        }
                        KeyCode::Escape if pressed && !event.repeat => {
                            self.show_exit_confirm = !self.show_exit_confirm;
                            if self.show_exit_confirm {
                                self.set_hud_on_top(true);
                            }
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } if is_game => match button {
                MouseButton::Left => {
                    let pressed = state == ElementState::Pressed;
                    if pressed && game_ui_consumed {
                        return;
                    }
                    if pressed && !self.input.mouse_left_down {
                        self.input.mouse_fire_pressed = true;
                    }
                    self.input.mouse_left_down = pressed;
                }
                MouseButton::Right => {
                    self.input.mouse_right_down = state == ElementState::Pressed;
                    if !self.input.mouse_right_down && !self.input.mouse_middle_down {
                        self.input.last_mouse_pos = None;
                    }
                }
                MouseButton::Middle => {
                    self.input.mouse_middle_down = state == ElementState::Pressed;
                    if !self.input.mouse_right_down && !self.input.mouse_middle_down {
                        self.input.last_mouse_pos = None;
                    }
                }
                _ => {}
            },
            WindowEvent::CursorMoved { position, .. } if is_game => {
                if !self.paused && (self.input.mouse_right_down || self.input.mouse_middle_down) {
                    if let Some((lx, ly)) = self.input.last_mouse_pos {
                        let dx = (position.x - lx) as f32;
                        let dy = (position.y - ly) as f32;
                        let sens = self.mouse_sens_pct / 100.0;
                        if self.input.mouse_right_down {
                            self.input.mouse_aim_dx += dx;
                            self.input.mouse_aim_dy += dy;
                        }
                        if self.input.mouse_middle_down && dx.abs() > 0.0 {
                            self.world_turned_event = true;
                            self.rotate_world_yaw(dx * 0.005 * sens);
                        }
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
            self.haptics.stop_all(&self.pad);
            std::thread::sleep(std::time::Duration::from_millis(25));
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
