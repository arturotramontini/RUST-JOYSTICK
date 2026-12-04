mod audio;
mod geometry;
mod gpu;
mod state;
mod ui;

use std::collections::VecDeque;
use std::sync::Arc;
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
use crate::geometry::{
    build_body_outlines, build_direction_arrow, CameraUniform, CylinderInstance, LineVertex,
    SphereInstance,
};
use crate::gpu::GpuState;
use crate::state::{
    default_audio_volume_pct, default_match_duration_secs, default_p1_device, default_p2_device,
    default_sphere_alpha_pct, default_turret_scale, find_locked_enemy, ray_hit_dome,
    segment_hits_sphere, smooth_axis, spawn_disintegration_burst, spawn_enemy_on_dome,
    state_json_path, step_toward_delta, BurstParticle, CameraState, ControlDevice, DomeHitDot,
    Enemy, EnemyKind, InputState, LaserShot, MatchPhase, PlayerState, SavedState, SimpleRng,
    APP_VERSION, BARRIER_RADIUS, DOME_HEIGHT_Y, DOME_RADIUS_XZ, ENEMY_HIT_RADIUS, FRAME_DURATION, GRAVITY,
    JUMP_SPEED, LASER_SPEED, MAST_RADIUS, MAX_ACTIVE_ENEMIES, MAX_CYLINDER_INSTANCES,
    MAX_DOT_INSTANCES, MAX_ZOOM_DIST, MIN_NOSE_PITCH_RAD, MIN_ZOOM_DIST, ROLLING_WINDOW,
    TARGET_FPS,
};
use crate::ui::{
    draw_game_minimap_overlay, draw_game_scores_overlay, draw_hud_ui, UiStateMut,
};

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
    rng: SimpleRng,
    enemies: Vec<Enemy>,
    enemy_spawn_timer: f32,
    particles: Vec<BurstParticle>,
    enemies_shot_down: u32,
    enemies_barrier_destroyed: u32,
    fire_cooldown: [f32; 2],
    player_devices: [ControlDevice; 2],
    player_sight_on: [bool; 2],
    player_scores: [u32; 2],
    player_kills: [u32; 2],
    match_phase: MatchPhase,
    match_duration_secs: u32,
    match_time_left: f32,
    swap_sticks: bool,
    invert_cannon_y: bool,
    gyro_aim: bool,
    show_joystick_widget: bool,
    show_grid: bool,
    show_compass: bool,
    show_arrow: bool,
    show_barrier_dome: bool,
    audio: AudioEngine,
    audio_enabled: bool,
    audio_volume_pct: f32,
    show_help: bool,
    move_speed_pct: f32,
    rot_speed_pct: f32,
    mouse_sens_pct: f32,
    sphere_alpha_pct: f32,
    nose_alpha_pct: f32,
    turret_scale: f32,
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
        let mut invert_cannon_y = false;
        let mut gyro_aim = false;
        let mut show_joystick_widget = true;
        let mut show_grid = true;
        let mut show_compass = true;
        let mut show_arrow = true;
        let mut player_devices = [default_p1_device(), default_p2_device()];
        let mut player_sight_on = [true, true];
        let mut show_barrier_dome = true;
        let mut audio_enabled = true;
        let mut audio_volume_pct = default_audio_volume_pct();
        let mut match_duration_secs = default_match_duration_secs();
        let mut move_speed_pct = 100.0_f32;
        let mut rot_speed_pct = 100.0_f32;
        let mut mouse_sens_pct = 100.0_f32;
        let mut sphere_alpha_pct = default_sphere_alpha_pct();
        let mut nose_alpha_pct = default_sphere_alpha_pct();
        let mut turret_scale = default_turret_scale();

        if path.exists() {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(saved) = serde_json::from_str::<SavedState>(&raw) {
                    // Personaggio sempre al centro del piano
                    turret_scale = saved.turret_scale.clamp(1.0, 5.0);
                    player.scale = turret_scale;
                    player.pos = Vec3::new(0.0, player.half_height(), 0.0);
                    player.facing_yaw = saved.player_facing_yaw;
                    player.cannon2_yaw = saved.player2_facing_yaw;
                    camera.yaw = saved.camera_yaw;
                    camera.pitch = saved.camera_pitch;
                    camera.distance = saved.camera_distance.clamp(MIN_ZOOM_DIST, MAX_ZOOM_DIST);
                    camera.first_person = saved.first_person;
                    camera.clamp_pitch();
                    swap_sticks = saved.swap_sticks;
                    invert_cannon_y = saved.invert_cannon_y;
                    gyro_aim = saved.gyro_aim;
                    show_joystick_widget = saved.show_joystick_widget;
                    show_grid = saved.show_grid;
                    show_compass = saved.show_compass;
                    show_arrow = saved.show_arrow;
                    player_devices = [saved.p1_device, saved.p2_device];
                    if player_devices[0] != ControlDevice::None
                        && player_devices[0] == player_devices[1]
                    {
                        player_devices[1] = ControlDevice::None;
                    }
                    player_sight_on = [saved.sight_laser_on, saved.p2_sight_laser_on];
                    show_barrier_dome = saved.show_barrier_dome;
                    audio_enabled = saved.audio_enabled;
                    audio_volume_pct = saved.audio_volume_pct.clamp(0.0, 100.0);
                    match_duration_secs = saved.match_duration_secs.clamp(10, 300);
                    move_speed_pct = saved.move_speed_pct.clamp(10.0, 150.0);
                    rot_speed_pct = saved.rot_speed_pct.clamp(10.0, 150.0);
                    mouse_sens_pct = saved.mouse_sens_pct.clamp(10.0, 200.0);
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
            rng: SimpleRng::from_time(),
            enemies: Vec::new(),
            enemy_spawn_timer: 0.6,
            particles: Vec::new(),
            enemies_shot_down: 0,
            enemies_barrier_destroyed: 0,
            fire_cooldown: [0.0, 0.0],
            player_devices,
            player_sight_on,
            player_scores: [0, 0],
            player_kills: [0, 0],
            match_phase: MatchPhase::Idle,
            match_duration_secs,
            match_time_left: match_duration_secs as f32,
            swap_sticks,
            invert_cannon_y,
            gyro_aim,
            show_joystick_widget,
            show_grid,
            show_compass,
            show_arrow,
            show_barrier_dome,
            audio: AudioEngine::new(),
            audio_enabled,
            audio_volume_pct,
            show_help: false,
            move_speed_pct,
            rot_speed_pct,
            mouse_sens_pct,
            sphere_alpha_pct,
            nose_alpha_pct,
            turret_scale,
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
            player2_facing_yaw: self.player.cannon2_yaw,
            camera_yaw: self.camera.yaw,
            camera_pitch: self.camera.pitch,
            camera_distance: self.camera.distance,
            first_person: self.camera.first_person,
            swap_sticks: self.swap_sticks,
            invert_cannon_y: self.invert_cannon_y,
            show_joystick_widget: self.show_joystick_widget,
            show_grid: self.show_grid,
            show_compass: self.show_compass,
            show_arrow: self.show_arrow,
            sight_laser_on: self.player_sight_on[0],
            p2_sight_laser_on: self.player_sight_on[1],
            p1_device: self.player_devices[0],
            p2_device: self.player_devices[1],
            show_barrier_dome: self.show_barrier_dome,
            audio_enabled: self.audio_enabled,
            audio_volume_pct: self.audio_volume_pct,
            match_duration_secs: self.match_duration_secs,
            move_speed_pct: self.move_speed_pct,
            rot_speed_pct: self.rot_speed_pct,
            mouse_sens_pct: self.mouse_sens_pct,
            sphere_alpha_pct: self.sphere_alpha_pct,
            nose_alpha_pct: self.nose_alpha_pct,
            turret_scale: self.turret_scale,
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
        let mut pad_r1 = false;
        let mut jump = self.input.jump_pressed;
        let kb_fire = self.input.fire_pressed || self.input.fire_held;
        let mouse_fire = self.input.mouse_left_down;
        let mouse_dx = self.input.mouse_aim_dx;
        let mouse_dy = self.input.mouse_aim_dy;
        self.input.jump_pressed = false;
        self.input.fire_pressed = false;
        self.input.mouse_aim_dx = 0.0;
        self.input.mouse_aim_dy = 0.0;
        for cd in &mut self.fire_cooldown {
            *cd = (*cd - dt).max(0.0);
        }

        // Aggiornamento countdown partita
        if self.match_phase == MatchPhase::Running {
            self.match_time_left = (self.match_time_left - dt).max(0.0);
            if self.match_time_left <= 0.0 {
                self.match_phase = MatchPhase::Finished;
            }
        }

        let pad_connected = self.pad.is_connected();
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

            pad_r1 = st.r1;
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

        let rot_mult = self.rot_speed_pct / 100.0;
        let mouse_sens = self.mouse_sens_pct / 100.0;

        // Controlli vista mondo condivisi (Stick SX e Shift+Frecce/WASD)
        if lx.abs() > 1e-4 {
            self.camera.yaw += lx * 2.4 * rot_mult * dt;
        }
        let kb_target_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_target_y = ((self.input.forward as i32 - self.input.backward as i32)
            + (self.input.pitch_up as i32 - self.input.pitch_down as i32))
            .clamp(-1, 1) as f32;
        self.input.kb_smooth_x = smooth_axis(self.input.kb_smooth_x, kb_target_x, dt);
        self.input.kb_smooth_y = smooth_axis(self.input.kb_smooth_y, kb_target_y, dt);
        if self.input.sprint
            && (self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4)
        {
            self.camera.yaw += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
            self.camera.pitch += self.input.kb_smooth_y * 1.6 * rot_mult * dt;
            self.camera.clamp_pitch();
        }

        // Routing controlli separati per Giocatore 1 (slot 0, cannone sotto) e Giocatore 2 (slot 1, cannone sopra)
        let mut manual_aim_active = [false; 2];
        let mut fire_requested = [false; 2];
        for slot in 0..2 {
            let max_pitch = PlayerState::max_pitch_for(slot);
            let (yaw_ref, pitch_ref) = if slot == 0 {
                (&mut self.player.facing_yaw, &mut self.player.nose_pitch)
            } else {
                (&mut self.player.cannon2_yaw, &mut self.player.cannon2_pitch)
            };
            match self.player_devices[slot] {
                ControlDevice::None | ControlDevice::Joystick2 => {}
                ControlDevice::Joystick1 => {
                    if rx.abs() > 0.0 || ry.abs() > 0.0 {
                        let cannon_ry = if self.invert_cannon_y { -ry } else { ry };
                        *yaw_ref += rx * 2.4 * rot_mult * dt;
                        *pitch_ref = (*pitch_ref - cannon_ry * 1.8 * rot_mult * dt)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                    }
                    fire_requested[slot] = pad_r1;
                }
                ControlDevice::Mouse => {
                    if mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0 {
                        *yaw_ref += mouse_dx * 0.003 * mouse_sens;
                        *pitch_ref = (*pitch_ref - mouse_dy * 0.006 * mouse_sens)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                    }
                    fire_requested[slot] = mouse_fire;
                }
                ControlDevice::Keyboard => {
                    if !self.input.sprint
                        && (self.input.kb_smooth_x.abs() > 1e-4
                            || self.input.kb_smooth_y.abs() > 1e-4)
                    {
                        *yaw_ref += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
                        *pitch_ref = (*pitch_ref + self.input.kb_smooth_y * 1.8 * rot_mult * dt)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                    }
                    fire_requested[slot] = kb_fire;
                }
            }
            *pitch_ref = pitch_ref.clamp(MIN_NOSE_PITCH_RAD, max_pitch);
        }

        // Personaggio sempre al centro (X=0, Z=0) e scala sincronizzata con lo slider
        self.player.scale = self.turret_scale.clamp(1.0, 5.0);
        self.player.pos.x = 0.0;
        self.player.pos.z = 0.0;
        self.player.move_accel_mult = 1.0;

        if jump && self.player.on_ground {
            self.player.vel_y = JUMP_SPEED;
            self.player.on_ground = false;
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

        // Spawn ondate nemici sulla cupola esterna: fino a 6 attivi, 1–3 alla volta a intervalli variabili
        if self.enemies.len() < MAX_ACTIVE_ENEMIES {
            self.enemy_spawn_timer -= dt;
            if self.enemy_spawn_timer <= 0.0 {
                let target_pos = self.player.pos + Vec3::Y * 0.15;
                let roll = self.rng.next_f32();
                let batch = if roll < 0.55 {
                    1
                } else if roll < 0.85 {
                    2
                } else {
                    3
                };
                let slots = MAX_ACTIVE_ENEMIES - self.enemies.len();
                for _ in 0..batch.min(slots) {
                    let enemy = spawn_enemy_on_dome(&mut self.rng, target_pos);
                    self.enemies.push(enemy);
                }
                self.enemy_spawn_timer = self.rng.range_f32(1.4, 3.8);
            }
        }

        // Aggancio mirino, inseguimento automatico e sparo per ciascuno dei 2 cannoni
        for slot in 0..2 {
            if self.player_devices[slot] == ControlDevice::None {
                continue;
            }
            let max_pitch = PlayerState::max_pitch_for(slot);
            let aim_dir = self.player.cannon_dir(slot);
            let aim_origin = self.player.cannon_tip(slot);
            let locked_idx = if self.player_sight_on[slot] {
                find_locked_enemy(aim_origin, aim_dir, &self.enemies)
            } else {
                None
            };

            if let Some(idx) = locked_idx {
                if !manual_aim_active[slot] {
                    let to_enemy =
                        (self.enemies[idx].pos - self.player.cannon_base(slot)).normalize_or_zero();
                    let desired_yaw = to_enemy.x.atan2(-to_enemy.z);
                    let desired_pitch = to_enemy
                        .y
                        .clamp(-1.0, 1.0)
                        .asin()
                        .clamp(MIN_NOSE_PITCH_RAD, max_pitch);

                    let (yaw_ref, pitch_ref) = if slot == 0 {
                        (&mut self.player.facing_yaw, &mut self.player.nose_pitch)
                    } else {
                        (&mut self.player.cannon2_yaw, &mut self.player.cannon2_pitch)
                    };
                    let mut yaw_err = (desired_yaw - *yaw_ref + std::f32::consts::PI)
                        .rem_euclid(std::f32::consts::TAU)
                        - std::f32::consts::PI;
                    let mut pitch_err = desired_pitch - *pitch_ref;

                    *yaw_ref += step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                    *pitch_ref = (*pitch_ref
                        + step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt))
                    .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                }
            }

            if fire_requested[slot]
                && self.fire_cooldown[slot] <= 0.0
                && self.lasers.len() < MAX_CYLINDER_INSTANCES - 8
            {
                let spawn_origin = self.player.cannon_tip(slot);
                let spawn_dir = self.player.cannon_dir(slot);
                let shot_dir = if let Some(idx) = locked_idx {
                    let d = (self.enemies[idx].pos - spawn_origin).normalize_or_zero();
                    // Il cannone inferiore rispetta il limite d'alzo anche in aggancio per non sparare al cannone superiore
                    if slot == 0 && d.y.clamp(-1.0, 1.0).asin() > max_pitch {
                        spawn_dir
                    } else {
                        d
                    }
                } else {
                    spawn_dir
                };
                self.lasers.push(LaserShot {
                    owner: slot as u8,
                    pos: spawn_origin,
                    dir: shot_dir,
                    speed: LASER_SPEED,
                    length: 1.35,
                    ttl: 4.5,
                });
                self.fire_cooldown[slot] = 0.14;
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

            // 1. Impatto sul nemico
            let mut hit_enemy_idx = None;
            for (idx, enemy) in self.enemies.iter().enumerate() {
                let hit_r = (enemy.radius + 0.50).max(ENEMY_HIT_RADIUS);
                if segment_hits_sphere(prev_pos, seg_end, enemy.pos, hit_r) {
                    hit_enemy_idx = Some(idx);
                    break;
                }
            }
            if let Some(idx) = hit_enemy_idx {
                let enemy = self.enemies.remove(idx);
                if self.match_phase != MatchPhase::Finished {
                    self.enemies_shot_down += 1;
                    let owner = (laser.owner as usize).min(1);
                    self.player_scores[owner] += enemy.value;
                    self.player_kills[owner] += 1;
                }
                self.audio.play(
                    SoundEffect::EnemyShotDown,
                    self.audio_enabled,
                    self.audio_volume_pct,
                );
                let burst = spawn_disintegration_burst(
                    &mut self.rng,
                    enemy.pos,
                    enemy.kind.explosion_rgb(),
                    14,
                );
                self.particles.extend(burst);
                continue;
            }

            // 2. Impatto sulla mezza cupola esterna
            let hit_dome =
                ray_hit_dome(prev_pos, laser.dir).filter(|(t, _)| *t <= step + 0.08);
            if let Some((_, hit_pos)) = hit_dome {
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
            }
        }
        self.lasers = surviving_lasers;

        // Avanzamento nemici verso il personaggio + disintegrazione sulla barriera invisibile
        let player_center = self.player.pos + Vec3::Y * 0.15;
        let mut surviving_enemies = Vec::with_capacity(self.enemies.len());
        for mut enemy in self.enemies.drain(..) {
            let to_player = player_center - enemy.pos;
            let dist = to_player.length();
            if dist <= BARRIER_RADIUS {
                // Disintegrazione sulla barriera semisferica invisibile di protezione
                self.enemies_barrier_destroyed += 1;
                self.audio.play(
                    SoundEffect::BarrierDisintegrate,
                    self.audio_enabled,
                    self.audio_volume_pct,
                );
                let burst =
                    spawn_disintegration_burst(&mut self.rng, enemy.pos, [0.30, 0.90, 1.0], 14);
                self.particles.extend(burst);
                continue;
            }
            enemy.vel = (to_player / dist) * enemy.speed;
            enemy.pos += enemy.vel * dt;
            enemy.spin_yaw += enemy.kind.spin_speed() * dt;
            if (player_center - enemy.pos).length() <= BARRIER_RADIUS {
                self.enemies_barrier_destroyed += 1;
                self.audio.play(
                    SoundEffect::BarrierDisintegrate,
                    self.audio_enabled,
                    self.audio_volume_pct,
                );
                let burst =
                    spawn_disintegration_burst(&mut self.rng, enemy.pos, [0.30, 0.90, 1.0], 14);
                self.particles.extend(burst);
                continue;
            }
            surviving_enemies.push(enemy);
        }
        self.enemies = surviving_enemies;

        // Avanzamento particelle di esplosione / disintegrazione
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
        let active_slots = [
            self.player_devices[0] != ControlDevice::None,
            self.player_devices[1] != ControlDevice::None,
        ];
        let mut open_cyl_count: usize = 0;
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
                        self.player.radius(),
                    ],
                    color: [0.15, 0.85, 0.95, sphere_alpha],
                    yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
                });
            }
            let nose_radius = self.player.nose_radius();
            let front_len = self.player.nose_front_len();
            let rear_overhang = 0.04_f32 * self.player.scale;
            let cone_len = front_len * 0.2;
            let nose_alpha = (self.nose_alpha_pct / 100.0).clamp(0.1, 1.0);

            let mut cannon_geoms: Vec<(Vec3, Vec3, Vec3)> = Vec::with_capacity(2);
            for slot in 0..2 {
                let dir = self.player.cannon_dir(slot);
                let base = self.player.cannon_base(slot);
                let start = base - dir * (self.player.radius() + rear_overhang);
                let body_end = base + dir * (front_len - cone_len);
                let tip = base + dir * front_len;
                cannon_geoms.push((start, body_end, tip));
            }

            // Corpi aperti (2 istanze: 0 = G1 multicolor arancione, 1 = G2 pieno illuminato ciano)
            let (s0, b0, t0) = cannon_geoms[0];
            let (s1, b1, t1) = cannon_geoms[1];
            cyl_instances.push(CylinderInstance {
                start_and_radius: [s0.x, s0.y, s0.z, nose_radius],
                end_and_pad: [b0.x, b0.y, b0.z, nose_radius],
                color: [1.0, 0.45, 0.15, nose_alpha],
            });
            cyl_instances.push(CylinderInstance {
                start_and_radius: [s1.x, s1.y, s1.z, -nose_radius],
                end_and_pad: [b1.x, b1.y, b1.z, nose_radius],
                color: [0.16, 0.72, 0.94, nose_alpha],
            });
            open_cyl_count = 2;

            // Punte chiuse (piramidi tronche) + tubo verticale centrale infilato nei due cannoni
            cyl_instances.push(CylinderInstance {
                start_and_radius: [b0.x, b0.y, b0.z, nose_radius],
                end_and_pad: [t0.x, t0.y, t0.z, nose_radius * 0.45],
                color: [0.18, 0.20, 0.24, nose_alpha],
            });
            cyl_instances.push(CylinderInstance {
                start_and_radius: [b1.x, b1.y, b1.z, -nose_radius],
                end_and_pad: [t1.x, t1.y, t1.z, nose_radius * 0.45],
                color: [0.16, 0.24, 0.34, nose_alpha],
            });
            let mast_r = MAST_RADIUS * self.player.scale;
            let mast_bot = self.player.pos;
            let mast_top = self.player.mast_top();
            cyl_instances.push(CylinderInstance {
                start_and_radius: [mast_bot.x, mast_bot.y, mast_bot.z, -mast_r],
                end_and_pad: [mast_top.x, mast_top.y, mast_top.z, mast_r],
                color: [0.46, 0.52, 0.60, 1.0],
            });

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
            outline_verts = build_body_outlines(&self.player, &cannon_geoms, nose_radius);
        }

        let mut dot_instances: Vec<SphereInstance> = Vec::with_capacity(MAX_DOT_INSTANCES);

        // Mirini, crocette, cerchi di aggancio e raggi guida per Giocatore 1 (verde) e Giocatore 2 (ciano)
        let sight_colors = [
            [0.0, 240.0 / 255.0, 0.0, 1.0], // G1: #00F000FF
            [0.16, 0.92, 1.0, 1.0],          // G2: ciano brillante
        ];
        let mut locked_idx: [Option<usize>; 2] = [None, None];
        let mut crosshair_world_pos: [Option<Vec3>; 2] = [None, None];

        for slot in 0..2 {
            if !active_slots[slot] {
                continue;
            }
            let sight_dir = self.player.cannon_dir(slot);
            let sight_start = self.player.cannon_tip(slot);
            let s_col = sight_colors[slot];
            let slot_locked = if self.player_sight_on[slot] {
                find_locked_enemy(sight_start, sight_dir, &self.enemies)
            } else {
                None
            };
            locked_idx[slot] = slot_locked;
            let dome_hit = ray_hit_dome(sight_start, sight_dir);
            crosshair_world_pos[slot] = slot_locked
                .map(|i| self.enemies[i].pos)
                .or_else(|| dome_hit.map(|(_, hp)| hp));

            if let Some(idx) = slot_locked {
                // Cerchio di aggancio (doppio anello concentrico verso la camera)
                let e_pos = self.enemies[idx].pos;
                let to_cam = (eye - e_pos).normalize_or_zero();
                let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
                let right_v = to_cam.cross(up_ref).normalize_or_zero();
                let up_v = right_v.cross(to_cam).normalize_or_zero();
                let dist = (e_pos - eye).length();
                let extra_scale = if slot == 1 && locked_idx[0] == Some(idx) {
                    1.26
                } else {
                    1.0
                };
                let r = (dist * 0.036).clamp(0.75, 1.95) * extra_scale;
                const CIRCLE_SEGMENTS: usize = 24;
                for ring_r in [r, r * 1.12] {
                    for i in 0..CIRCLE_SEGMENTS {
                        let a0 = (i as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                        let a1 = ((i + 1) as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                        let p0 = e_pos + (right_v * a0.cos() + up_v * a0.sin()) * ring_r;
                        let p1 = e_pos + (right_v * a1.cos() + up_v * a1.sin()) * ring_r;
                        outline_verts.push(LineVertex {
                            world_pos: p0.to_array(),
                            color: s_col,
                        });
                        outline_verts.push(LineVertex {
                            world_pos: p1.to_array(),
                            color: s_col,
                        });
                    }
                }
            } else if let Some((_, hit_pos)) = dome_hit {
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

            if self.player_sight_on[slot] && cyl_instances.len() < MAX_CYLINDER_INSTANCES {
                let sight_end = if let Some(idx) = slot_locked {
                    self.enemies[idx].pos
                } else {
                    let max_len = if let Some((t_dome, _)) = dome_hit {
                        t_dome
                    } else if sight_dir.y < -1e-4 {
                        (-sight_start.y / sight_dir.y).clamp(0.2, 160.0)
                    } else {
                        160.0
                    };
                    sight_start + sight_dir * max_len
                };
                let sight_r = 0.0045_f32 * self.player.scale.sqrt();
                cyl_instances.push(CylinderInstance {
                    start_and_radius: [sight_start.x, sight_start.y, sight_start.z, sight_r],
                    end_and_pad: [sight_end.x, sight_end.y, sight_end.z, -sight_r],
                    color: s_col,
                });
                if slot_locked.is_some() {
                    dot_instances.push(SphereInstance {
                        pos_and_radius: [sight_end.x, sight_end.y, sight_end.z, 0.28],
                        color: s_col,
                        yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                    });
                } else if let Some((_, hit_pos)) = dome_hit {
                    dot_instances.push(SphereInstance {
                        pos_and_radius: [hit_pos.x, hit_pos.y, hit_pos.z, 0.24],
                        color: s_col,
                        yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                    });
                }
            }
        }
        if !outline_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.outline_vertex_buffer,
                0,
                bytemuck::cast_slice(&outline_verts),
            );
        }

        // Nemici attivi (3 categorie/forme): luminosità dal più scuro (vicino allo schermo) al più chiaro (lontano)
        let mut enemy_octa_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ACTIVE_ENEMIES);
        let mut enemy_cube_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ACTIVE_ENEMIES);
        for (idx, enemy) in self.enemies.iter().enumerate() {
            let is_locked = locked_idx[0] == Some(idx) || locked_idx[1] == Some(idx);
            let dist_from_screen = (enemy.pos - eye).length();
            let far_t = ((dist_from_screen - 6.0) / 70.0).clamp(0.0, 1.0);
            let col = if is_locked {
                // Giallo: ocra più scuro vicino allo schermo -> giallo chiarissimo lontano
                [
                    0.58 + 0.42 * far_t,
                    0.52 + 0.47 * far_t,
                    0.05 + 0.60 * far_t,
                    1.0,
                ]
            } else {
                enemy.kind.color_for_far_t(far_t)
            };
            let r = if is_locked {
                enemy.radius * 1.15
            } else {
                enemy.radius
            };
            let inst = SphereInstance {
                pos_and_radius: [enemy.pos.x, enemy.pos.y, enemy.pos.z, r],
                color: col,
                yaw_and_pad: [enemy.spin_yaw, 0.0, 0.0, 0.0],
            };
            match enemy.kind {
                EnemyKind::Scout => {
                    if dot_instances.len() < MAX_DOT_INSTANCES {
                        dot_instances.push(inst);
                    }
                }
                EnemyKind::Striker => {
                    if enemy_octa_instances.len() < MAX_ACTIVE_ENEMIES.max(16) {
                        enemy_octa_instances.push(inst);
                    }
                }
                EnemyKind::Heavy => {
                    if enemy_cube_instances.len() < MAX_ACTIVE_ENEMIES.max(16) {
                        enemy_cube_instances.push(inst);
                    }
                }
            }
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

        let full_output = gpu.egui_ctx.run(raw_input, |ctx| {
            let mut ui_state = UiStateMut {
                fps: self.fps,
                avg_calc_ms: self.avg_calc_ms,
                budget_ms,
                pad_connected,
                raw_pad_state: &raw_pad_state,
                sticks: (sticks_l, sticks_r),
                player: &self.player,
                camera: &self.camera,
                active_lasers: self.lasers.len(),
                enemies: &self.enemies,
                player_devices: &mut self.player_devices,
                player_sight_on: &mut self.player_sight_on,
                locked_enemy_idx: locked_idx,
                player_scores: self.player_scores,
                player_kills: self.player_kills,
                match_phase: self.match_phase,
                match_duration_secs: &mut self.match_duration_secs,
                match_time_left: self.match_time_left,
                enemies_shot_down: self.enemies_shot_down,
                enemies_barrier_destroyed: self.enemies_barrier_destroyed,
                swap_sticks: &mut self.swap_sticks,
                invert_cannon_y: &mut self.invert_cannon_y,
                show_joystick_widget: &mut self.show_joystick_widget,
                show_grid: &mut self.show_grid,
                show_compass: &mut self.show_compass,
                show_arrow: &mut self.show_arrow,
                show_barrier_dome: &mut self.show_barrier_dome,
                audio_available: self.audio.is_available(),
                audio_enabled: &mut self.audio_enabled,
                audio_volume_pct: &mut self.audio_volume_pct,
                show_help: &mut self.show_help,
                show_exit_confirm: self.show_exit_confirm,
                move_speed_pct: &mut self.move_speed_pct,
                rot_speed_pct: &mut self.rot_speed_pct,
                mouse_sens_pct: &mut self.mouse_sens_pct,
                sphere_alpha_pct: &mut self.sphere_alpha_pct,
                nose_alpha_pct: &mut self.nose_alpha_pct,
                turret_scale: &mut self.turret_scale,
                last_save_status: &self.last_save_status,
            };
            ui_actions = draw_hud_ui(ctx, &mut ui_state);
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

        let game_overlay = {
            let game_ppp = gpu.game_window.scale_factor() as f32;
            let game_logical_w = gpu.game_config.width as f32 / game_ppp;
            let game_logical_h = gpu.game_config.height as f32 / game_ppp;
            let mut game_raw_input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(game_logical_w, game_logical_h),
                )),
                ..Default::default()
            };
            game_raw_input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(game_ppp);
            let game_full_output = gpu.game_egui_ctx.run(game_raw_input, |ctx| {
                draw_game_scores_overlay(
                    ctx,
                    self.player_devices,
                    self.player_scores,
                    self.player_kills,
                    self.enemies_barrier_destroyed,
                    self.match_phase,
                    self.match_time_left,
                );
                if self.show_compass {
                    draw_game_minimap_overlay(
                        ctx,
                        &self.player,
                        self.camera.yaw,
                        &self.enemies,
                        &self.lasers,
                        active_slots,
                        locked_idx,
                        crosshair_world_pos,
                    );
                }
            });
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

            // 2. Freccia direzionale e bussola 3D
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
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.barrier_wire_vertex_buffer.slice(..));
                pass.draw(0..gpu.barrier_wire_vertex_count, 0..1);

                pass.set_pipeline(&gpu.dome_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.barrier_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.barrier_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.barrier_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..gpu.barrier_index_count, 0, 0..1);
            }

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

            // 7. Puntini/sfere (Sonda, scintille, impatti cupola) + nemici Caccia (ottaedro) e Corazzato (cubo)
            if !dot_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, &gpu.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.dot_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dot_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dot_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dot_index_count, 0, 0..dot_instances.len() as u32);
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

        if ui_actions.save_clicked {
            self.save_state();
        }
        if ui_actions.reset_clicked {
            self.player = PlayerState::default();
            self.camera.roll = 0.0;
        }
        if ui_actions.reset_view_clicked {
            self.reset_view();
        }
        if ui_actions.reset_scores_clicked {
            self.player_scores = [0, 0];
            self.player_kills = [0, 0];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.match_time_left = self.match_duration_secs as f32;
            if self.match_phase == MatchPhase::Finished {
                self.match_phase = MatchPhase::Running;
            }
        }
        if ui_actions.start_match_clicked {
            self.player_scores = [0, 0];
            self.player_kills = [0, 0];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.match_time_left = self.match_duration_secs as f32;
            self.match_phase = MatchPhase::Running;
        }
        if ui_actions.stop_match_clicked {
            self.match_phase = MatchPhase::Idle;
            self.match_time_left = self.match_duration_secs as f32;
        }
        if ui_actions.test_shot_sound {
            self.audio.play(
                SoundEffect::EnemyShotDown,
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
        if ui_actions.cancel_exit {
            self.show_exit_confirm = false;
        }
        if let Some(save_before_exit) = ui_actions.exit_action {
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
        self.player.cannon2_pitch = 0.0;
        self.camera.clamp_pitch();
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_none() {
            let hud_attrs = Window::default_attributes()
                .with_title(format!("RUST-JOYSTICK {} — Controlli & Telemetria", APP_VERSION))
                .with_inner_size(LogicalSize::new(395.0, 760.0))
                .with_position(LogicalPosition::new(30.0, 60.0));
            let hud_window = Arc::new(
                event_loop
                    .create_window(hud_attrs)
                    .expect("Impossibile creare la finestra Controlli"),
            );

            let game_attrs = Window::default_attributes()
                .with_title(format!("RUST-JOYSTICK {} — Area Gioco 3D (25 FPS)", APP_VERSION))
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
            WindowEvent::MouseInput { state, button, .. } if is_game => match button {
                MouseButton::Left => {
                    self.input.mouse_left_down = state == ElementState::Pressed;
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
                if self.input.mouse_right_down || self.input.mouse_middle_down {
                    if let Some((lx, ly)) = self.input.last_mouse_pos {
                        let dx = (position.x - lx) as f32;
                        let dy = (position.y - ly) as f32;
                        let sens = self.mouse_sens_pct / 100.0;
                        if self.input.mouse_right_down {
                            self.input.mouse_aim_dx += dx;
                            self.input.mouse_aim_dy += dy;
                        }
                        if self.input.mouse_middle_down {
                            self.camera.yaw += dx * 0.005 * sens;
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
