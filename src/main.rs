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
    default_audio_volume_pct, default_sphere_alpha_pct, default_turret_scale, find_locked_enemy,
    ray_hit_dome, segment_hits_sphere, smooth_axis, spawn_disintegration_burst,
    spawn_enemy_on_dome, state_json_path, step_toward_delta, BurstParticle, CameraState,
    DomeHitDot, Enemy, EnemyKind, InputState, LaserShot, PlayerState, SavedState, SimpleRng,
    BARRIER_RADIUS, DOME_HEIGHT_Y, DOME_RADIUS_XZ, ENEMY_HIT_RADIUS, FRAME_DURATION, GRAVITY,
    JUMP_SPEED, LASER_SPEED, MAX_ACTIVE_ENEMIES, MAX_CYLINDER_INSTANCES, MAX_DOT_INSTANCES,
    MAX_NOSE_PITCH_RAD, MAX_ZOOM_DIST, MIN_NOSE_PITCH_RAD, MIN_ZOOM_DIST, ROLLING_WINDOW,
    TARGET_FPS,
};
use crate::ui::{draw_game_minimap_overlay, draw_hud_ui, UiStateMut};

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
    fire_cooldown: f32,
    sight_laser_on: bool,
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
        let mut sight_laser_on = true;
        let mut show_barrier_dome = true;
        let mut audio_enabled = true;
        let mut audio_volume_pct = default_audio_volume_pct();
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
                    sight_laser_on = saved.sight_laser_on;
                    show_barrier_dome = saved.show_barrier_dome;
                    audio_enabled = saved.audio_enabled;
                    audio_volume_pct = saved.audio_volume_pct.clamp(0.0, 100.0);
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
            fire_cooldown: 0.0,
            sight_laser_on,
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
            sight_laser_on: self.sight_laser_on,
            show_barrier_dome: self.show_barrier_dome,
            audio_enabled: self.audio_enabled,
            audio_volume_pct: self.audio_volume_pct,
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
        let mut jump = self.input.jump_pressed;
        let mut fire_laser =
            self.input.fire_pressed || self.input.fire_held || self.input.mouse_left_down;
        self.input.jump_pressed = false;
        self.input.fire_pressed = false;
        self.fire_cooldown = (self.fire_cooldown - dt).max(0.0);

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

            if st.r1 {
                fire_laser = true;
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

        let rot_mult = self.rot_speed_pct / 100.0;

        // Stick sinistro (solo laterale, su/giù non fa niente): ruota la visione del mondo
        if lx.abs() > 1e-4 {
            self.camera.yaw += lx * 2.4 * rot_mult * dt;
        }

        // Tastiera:
        // - Con Shift: Frecce / W-S-A-D muovono/ruotano la visione del mondo (yaw e pitch camera)
        // - Senza Shift: Frecce / W-S-A-D (+ Q/E) controllano pitch cannone e rotazione personaggio
        let kb_target_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_target_y = ((self.input.forward as i32 - self.input.backward as i32)
            + (self.input.pitch_up as i32 - self.input.pitch_down as i32))
            .clamp(-1, 1) as f32;
        self.input.kb_smooth_x = smooth_axis(self.input.kb_smooth_x, kb_target_x, dt);
        self.input.kb_smooth_y = smooth_axis(self.input.kb_smooth_y, kb_target_y, dt);
        let kb_aiming_cannon = !self.input.sprint
            && (self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4);
        if self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4 {
            if self.input.sprint {
                self.camera.yaw += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
                self.camera.pitch += self.input.kb_smooth_y * 1.6 * rot_mult * dt;
                self.camera.clamp_pitch();
            } else if self.camera.first_person {
                self.camera.yaw += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
                self.camera.pitch -= self.input.kb_smooth_y * 1.8 * rot_mult * dt;
                self.camera.clamp_pitch();
                self.player.facing_yaw = self.camera.yaw;
            } else {
                self.player.facing_yaw += self.input.kb_smooth_x * 2.4 * rot_mult * dt;
                self.player.nose_pitch =
                    (self.player.nose_pitch + self.input.kb_smooth_y * 1.8 * rot_mult * dt)
                        .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
            }
        }

        // Stick destro: laterale ruota il personaggio, su/giù regola l'alzo del cannone (0°..89°)
        if rx.abs() > 0.0 || ry.abs() > 0.0 {
            let cannon_ry = if self.invert_cannon_y { -ry } else { ry };
            if self.camera.first_person {
                self.camera.yaw += rx * 2.4 * rot_mult * dt;
                self.camera.pitch += cannon_ry * 1.8 * rot_mult * dt;
                self.camera.clamp_pitch();
                self.player.facing_yaw = self.camera.yaw;
            } else {
                self.player.facing_yaw += rx * 2.4 * rot_mult * dt;
                self.player.nose_pitch = (self.player.nose_pitch - cannon_ry * 1.8 * rot_mult * dt)
                    .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
            }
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

        // Calcolo raggio di mira corrente e aggancio del raggio verde sul nemico
        let compute_aim_ray = |camera: &CameraState, player: &PlayerState| -> (Vec3, Vec3) {
            if camera.first_person {
                let (eye, target) = camera.eye_and_target(player);
                let dir = (target - eye).normalize();
                (eye - Vec3::Y * 0.14 + dir * 0.45, dir)
            } else {
                let dir = player.nose_dir();
                let tip = player.nose_tip();
                (tip, dir)
            }
        };
        let (aim_origin, aim_dir) = compute_aim_ray(&self.camera, &self.player);
        let locked_enemy_idx = if self.sight_laser_on {
            find_locked_enemy(aim_origin, aim_dir, &self.enemies)
        } else {
            None
        };

        // Inseguimento automatico torretta/cannone quando il raggio verde aggancia il nemico
        let manual_aim_active = rx.abs() > 0.0
            || ry.abs() > 0.0
            || kb_aiming_cannon
            || self.input.mouse_dragged_this_frame;
        self.input.mouse_dragged_this_frame = false;
        if let Some(idx) = locked_enemy_idx {
            if !manual_aim_active {
                let to_enemy =
                    (self.enemies[idx].pos - self.player.nose_base()).normalize_or_zero();
                let desired_yaw = to_enemy.x.atan2(-to_enemy.z);
                let desired_pitch = to_enemy
                    .y
                    .clamp(-1.0, 1.0)
                    .asin()
                    .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);

                let mut yaw_err = (desired_yaw - self.player.facing_yaw + std::f32::consts::PI)
                    .rem_euclid(std::f32::consts::TAU)
                    - std::f32::consts::PI;
                let mut pitch_err = desired_pitch - self.player.nose_pitch;

                let track_yaw_step = step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                let track_pitch_step = step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt);
                self.player.facing_yaw += track_yaw_step;
                self.player.nose_pitch = (self.player.nose_pitch + track_pitch_step)
                    .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
                if self.camera.first_person {
                    self.camera.yaw = self.player.facing_yaw;
                    self.camera.pitch = -self.player.nose_pitch;
                    self.camera.clamp_pitch();
                }
            }
        }

        // Lancio raggio laser (R1 DualSense, Mouse SX, Spazio o F) con aggancio automatico al nemico
        if fire_laser && self.fire_cooldown <= 0.0 && self.lasers.len() < MAX_CYLINDER_INSTANCES - 4
        {
            let (spawn_origin, spawn_dir) = compute_aim_ray(&self.camera, &self.player);
            let shot_dir = if let Some(idx) = locked_enemy_idx {
                (self.enemies[idx].pos - spawn_origin).normalize_or_zero()
            } else {
                spawn_dir
            };
            self.lasers.push(LaserShot {
                pos: spawn_origin,
                dir: shot_dir,
                speed: LASER_SPEED,
                length: 1.35,
                ttl: 4.5,
            });
            self.fire_cooldown = 0.14;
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
                self.enemies_shot_down += 1;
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
                        self.player.radius(),
                    ],
                    color: [0.15, 0.85, 0.95, sphere_alpha],
                    yaw_and_pad: [self.player.facing_yaw, 0.0, 0.0, 0.0],
                });
            }
            let nose_dir = self.player.nose_dir();
            let nose_radius = self.player.nose_radius();
            let front_len = self.player.nose_front_len();
            let rear_overhang = 0.04_f32 * self.player.scale;
            let cone_len = front_len * 0.2;
            let nose_base = self.player.nose_base();
            let nose_start = nose_base - nose_dir * (self.player.radius() + rear_overhang);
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

        // Calcolo punto di arrivo del mirino (aggancio nemico o cupola esterna)
        let (sight_start, sight_dir) = if self.camera.first_person {
            let dir = (target - eye).normalize();
            (eye - Vec3::Y * 0.14 + dir * 0.45, dir)
        } else {
            let dir = self.player.nose_dir();
            let tip = self.player.nose_tip();
            (tip, dir)
        };
        let locked_idx = if self.sight_laser_on {
            find_locked_enemy(sight_start, sight_dir, &self.enemies)
        } else {
            None
        };
        let dome_hit = ray_hit_dome(sight_start, sight_dir);
        let sight_green = [0.0, 240.0 / 255.0, 0.0, 1.0]; // #00F000FF

        if let Some(idx) = locked_idx {
            // Mirino agganciato sul nemico: cerchio verde orientato verso la camera
            let e_pos = self.enemies[idx].pos;
            let to_cam = (eye - e_pos).normalize_or_zero();
            let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
            let right_v = to_cam.cross(up_ref).normalize_or_zero();
            let up_v = right_v.cross(to_cam).normalize_or_zero();
            let dist = (e_pos - eye).length();
            let r = (dist * 0.036).clamp(0.75, 1.95);
            const CIRCLE_SEGMENTS: usize = 24;
            for ring_r in [r, r * 1.12] {
                for i in 0..CIRCLE_SEGMENTS {
                    let a0 = (i as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                    let a1 = ((i + 1) as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                    let p0 = e_pos + (right_v * a0.cos() + up_v * a0.sin()) * ring_r;
                    let p1 = e_pos + (right_v * a1.cos() + up_v * a1.sin()) * ring_r;
                    outline_verts.push(LineVertex {
                        world_pos: p0.to_array(),
                        color: sight_green,
                    });
                    outline_verts.push(LineVertex {
                        world_pos: p1.to_array(),
                        color: sight_green,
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

        // Raggio mirino laser verde (#00F000FF) on/off alternato (Mouse DX, L1 o Z)
        if self.sight_laser_on && cyl_instances.len() < MAX_CYLINDER_INSTANCES {
            let sight_end = if let Some(idx) = locked_idx {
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
                color: sight_green,
            });
            if locked_idx.is_some() {
                dot_instances.push(SphereInstance {
                    pos_and_radius: [sight_end.x, sight_end.y, sight_end.z, 0.28],
                    color: sight_green,
                    yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                });
            } else if let Some((_, hit_pos)) = dome_hit {
                dot_instances.push(SphereInstance {
                    pos_and_radius: [hit_pos.x, hit_pos.y, hit_pos.z, 0.24],
                    color: sight_green,
                    yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
                });
            }
        }

        // Nemici attivi (3 categorie/forme): luminosità dal più scuro (vicino allo schermo) al più chiaro (lontano)
        let mut enemy_octa_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ACTIVE_ENEMIES);
        let mut enemy_cube_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ACTIVE_ENEMIES);
        for (idx, enemy) in self.enemies.iter().enumerate() {
            let is_locked = locked_idx == Some(idx);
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

        // Raggi laser emissivi (#ff0000ff): spessore e lunghezza adattivi alla distanza dalla camera
        for laser in &self.lasers {
            if cyl_instances.len() >= MAX_CYLINDER_INSTANCES {
                break;
            }
            let tail = laser.pos;
            let dist_cam = (tail - eye).length();
            let laser_r = (dist_cam * 0.0026).max(0.013);
            let vis_len = laser.length.max(dist_cam * 0.045);
            let head = tail + laser.dir * vis_len;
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
                sight_laser_on: &mut self.sight_laser_on,
                locked_enemy_idx: locked_idx,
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

        let game_overlay = if self.show_compass {
            let crosshair_world_pos = locked_idx
                .map(|i| self.enemies[i].pos)
                .or_else(|| dome_hit.map(|(_, hit_pos)| hit_pos));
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
                draw_game_minimap_overlay(
                    ctx,
                    &self.player,
                    self.camera.yaw,
                    &self.enemies,
                    &self.lasers,
                    locked_idx,
                    crosshair_world_pos,
                );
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
        } else {
            None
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
                if nose_cyl_count >= 1 {
                    pass.draw_indexed(0..gpu.cylinder_open_index_count, 0, 0..1);
                }
                if nose_cyl_count >= 2 {
                    pass.draw_indexed(0..gpu.cylinder_index_count, 0, 1..2);
                }
                if cyl_instances.len() > nose_cyl_count {
                    pass.draw_indexed(
                        0..gpu.cylinder_index_count,
                        0,
                        nose_cyl_count as u32..cyl_instances.len() as u32,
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
                    if self.input.mouse_left_down {
                        self.input.fire_pressed = true;
                    }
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
                            self.player.facing_yaw += dx * 0.003 * sens;
                            self.player.nose_pitch = (self.player.nose_pitch - dy * 0.006 * sens)
                                .clamp(MIN_NOSE_PITCH_RAD, MAX_NOSE_PITCH_RAD);
                            if dx.abs() > 0.0 || dy.abs() > 0.0 {
                                self.input.mouse_dragged_this_frame = true;
                            }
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
