//! Salvataggio/ripristino stato e dialoghi di caricamento di `App`.

use super::*;

impl App {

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
    pub(crate) fn apply_saved_state(&mut self, saved: SavedState, apply_window_rects: bool) {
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
        self.camera.first_person = false;
        self.camera.fps_cannon_slot = saved.fps_cannon_slot.min(1);
        self.camera.fps_pullback_enabled = saved.fps_pullback_enabled;
        self.camera.fps_scope_enabled = saved.fps_scope_enabled;
        self.camera.fps_deadzone_box_visible = saved.fps_deadzone_box_visible;
        self.camera.fps_deadzone_h_pct = saved.fps_deadzone_h_pct.clamp(20.0, 150.0);
        self.camera.fps_deadzone_v_pct = saved.fps_deadzone_v_pct.clamp(20.0, 150.0);
        self.camera.fps_deadzone_unlock_recenter = saved.fps_deadzone_unlock_recenter;
        self.camera.saved_third_person_pitch = None;
        self.camera.set_first_person(saved.first_person, &self.player);
        if self.camera.first_person && self.camera.fps_pullback_enabled {
            let pb = if saved.fps_pullback.is_finite() {
                saved.fps_pullback.clamp(0.0, FPS_MAX_PULLBACK_DIST)
            } else {
                0.0
            };
            self.camera.fps_pullback = pb;
            self.camera.fps_pullback_target = pb;
            if pb > 0.05 {
                if let Some(vy) = saved.fps_view_yaw.filter(|v| v.is_finite()) {
                    self.camera.fps_view_yaw = vy;
                }
                if let Some(vp) = saved.fps_view_pitch.filter(|v| v.is_finite()) {
                    self.camera.fps_view_pitch =
                        vp.clamp(-65.0_f32.to_radians(), -3.0_f32.to_radians());
                } else {
                    self.camera.fps_view_pitch = self
                        .camera
                        .fps_view_pitch
                        .clamp(-65.0_f32.to_radians(), -3.0_f32.to_radians());
                }
                let slot = self.camera.fps_slot();
                let clamped_p = self.camera.fps_view_pitch.clamp(
                    self.camera.effective_min_pitch(slot),
                    self.camera.effective_max_pitch(slot),
                );
                if slot == 0 {
                    self.player.nose_pitch = clamped_p;
                } else {
                    self.player.cannon2_pitch = clamped_p;
                }
                self.camera.sync_from_fps_cannon(&self.player);
            }
        }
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
        self.show_trackpad_widget = saved.show_trackpad_widget;
        self.show_magic_mouse_widget = saved.show_magic_mouse_widget;
        self.show_grid = saved.show_grid;
        self.show_compass = saved.show_compass;
        self.show_minimap = saved.show_minimap;
        self.show_arrow = saved.show_arrow;

        self.player_enabled = [saved.p1_enabled, saved.p2_enabled];
        self.player_auto = [saved.p1_auto, saved.p2_auto];
        self.player_sniffer = [saved.p1_sniffer, saved.p2_sniffer];
        self.player_sniffer_density = [saved.p1_sniffer_density, saved.p2_sniffer_density];
        self.player_sniffer_density_radius = [
            if saved.p1_sniffer_density_radius.is_finite() {
                saved
                    .p1_sniffer_density_radius
                    .clamp(SNIFFER_DENSITY_RADIUS_MIN, SNIFFER_DENSITY_RADIUS_MAX)
            } else {
                SNIFFER_DENSITY_RADIUS_DEFAULT
            },
            if saved.p2_sniffer_density_radius.is_finite() {
                saved
                    .p2_sniffer_density_radius
                    .clamp(SNIFFER_DENSITY_RADIUS_MIN, SNIFFER_DENSITY_RADIUS_MAX)
            } else {
                SNIFFER_DENSITY_RADIUS_DEFAULT
            },
        ];
        self.player_sniffer_density_min = [
            saved
                .p1_sniffer_density_min
                .clamp(SNIFFER_DENSITY_MIN_COUNT, SNIFFER_DENSITY_MAX_COUNT),
            saved
                .p2_sniffer_density_min
                .clamp(SNIFFER_DENSITY_MIN_COUNT, SNIFFER_DENSITY_MAX_COUNT),
        ];
        self.player_auto_elevation = [saved.p1_auto_elevation, saved.p2_auto_elevation];
        self.player_fire_only_centered = [saved.p1_fire_only_centered, saved.p2_fire_only_centered];
        self.player_double_fire_rate = [saved.p1_double_fire_rate, saved.p2_double_fire_rate];
        self.player_red_lock_fire_delay_ms = [
            saved
                .p1_red_lock_fire_delay_ms
                .min(RED_LOCK_FIRE_DELAY_MAX_MS),
            saved
                .p2_red_lock_fire_delay_ms
                .min(RED_LOCK_FIRE_DELAY_MAX_MS),
        ];
        self.laser_instant_hit = saved.laser_instant_hit;
        self.laser_speed = if saved.laser_speed.is_finite() {
            saved.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX)
        } else {
            LASER_SPEED
        };
        self.player_devices = [saved.p1_device, saved.p2_device];
        if self.player_devices[0] != ControlDevice::None
            && self.player_devices[0] == self.player_devices[1]
        {
            self.player_devices[1] = ControlDevice::None;
        }
        self.player_sight_on = [saved.sight_laser_on, saved.p2_sight_laser_on];
        self.player_burst_count = [
            crate::state::sanitize_burst_count(saved.p1_burst_count),
            crate::state::sanitize_burst_count(saved.p2_burst_count),
        ];
        self.player_scan_scale = [
            saved.p1_scan_scale.min(crate::state::SCAN_SCALE_X10_MODE),
            saved.p2_scan_scale.min(crate::state::SCAN_SCALE_X10_MODE),
        ];
        self.player_multishot = [saved.p1_multishot.min(100), saved.p2_multishot.min(100)];

        self.show_outer_dome = saved.show_outer_dome;
        self.show_dome_breaches = saved.show_dome_breaches;
        self.show_alarm_rings = saved.show_alarm_rings;
        self.alarm_priority_target = saved.alarm_priority_target;
        self.block_fire_on_character = saved.block_fire_on_character;
        self.sniffer_aim_line = saved.sniffer_aim_line;
        self.show_game_scores = saved.show_game_scores;
        self.show_game_bottom_hud = saved.show_game_bottom_hud;
        self.show_game_clock = saved.show_game_clock;
        self.show_game_options_btn = saved.show_game_options_btn;
        self.interstellar_travel = saved.interstellar_travel;
        self.interstellar_ship_align = saved.interstellar_ship_align;
        self.interstellar_speed = saved.interstellar_speed.clamp(0.0, 100.0);
        self.interstellar_route_markers = saved.interstellar_route_markers;
        self.interstellar_route_ref_points = saved.interstellar_route_ref_points;
        self.interstellar_ref_ns_pct = saved.interstellar_ref_ns_pct.clamp(10.0, 100.0);
        self.interstellar_ref_we_pct = saved.interstellar_ref_we_pct.clamp(10.0, 100.0);
        self.interstellar_road_color = saved.interstellar_road_color.clone();
        self.interstellar_road_height = saved.interstellar_road_height.clamp(1.0, 20.0);
        self.interstellar_asteroids_enabled = saved.interstellar_asteroids_enabled;
        self.interstellar_geometric_asteroids = saved.interstellar_geometric_asteroids;
        if let Some(mut opts) = saved.character_options {
            for (i, o) in opts.iter_mut().enumerate() {
                o.scale = o.scale.clamp(0.3, 5.0);
                o.shot_interval_s = o.shot_interval_s.clamp(2.0, 25.0);
                o.camera_face_angle_deg = o.camera_face_angle_deg.clamp(-180.0, 180.0);
                let max_expr = CharacterKind::ALL[i]
                    .expression_choices()
                    .last()
                    .map(|(id, _)| *id)
                    .unwrap_or(0);
                o.expression_mode = o.expression_mode.min(max_expr);
            }
            self.character_options = opts;
        } else {
            let legacy_scale = saved.character_scale.clamp(0.3, 5.0);
            let legacy_interval = saved.pachul_shot_interval_s.clamp(2.0, 25.0);
            let visibles = [saved.show_pachul, saved.show_daryl, saved.show_galatto];
            for (i, vis) in visibles.into_iter().enumerate() {
                self.character_options[i] = CharacterOptions {
                    visible: vis,
                    scale: legacy_scale,
                    can_shoot: saved.pachul_can_shoot,
                    prefer_heavies: saved.pachul_prefer_heavies,
                    shot_interval_s: legacy_interval,
                    lock_camera_face: false,
                    camera_face_angle_deg: 0.0,
                    expression_mode: 0,
                    is_villain: false,
                };
            }
        }
        self.pachul_camera_follow = saved.pachul_camera_follow;
        self.camera_follow_character = saved.camera_follow_character;
        self.show_barrier_dome = saved.show_barrier_dome;
        self.show_universe = saved.show_universe;
        self.bg_color_no_universe = saved.bg_color_no_universe;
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
        self.ground_terrain = saved.ground_terrain.min(4);
        self.ground_glass_alpha_pct = saved.ground_glass_alpha_pct.clamp(1.0, 70.0);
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
        self.audio_music_enabled = saved.audio_music_enabled;
        self.audio_music_volume_pct = saved.audio_music_volume_pct.clamp(0.0, 200.0);
        self.audio_music_loop = saved.audio_music_loop;
        self.audio_music_track = if saved.audio_music_track.trim().is_empty() {
            crate::state::default_audio_music_track()
        } else {
            saved.audio_music_track.clone()
        };
        self.audio_music_range_enabled = saved.audio_music_range_enabled;
        self.audio_music_start_s = saved.audio_music_start_s.max(0.0);
        self.audio_music_end_s = saved.audio_music_end_s.max(0.0);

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
        self.stick_sens_pct = saved.stick_sens_pct.clamp(10.0, 200.0);
        self.game_cursor_mode = saved.game_cursor_mode;
        self.mouse_lock_in_game = saved.mouse_lock_in_game;
        self.sphere_alpha_pct = saved.sphere_alpha_pct.clamp(0.0, 100.0);
        self.nose_alpha_pct = saved.nose_alpha_pct.clamp(10.0, 100.0);
        self.hud_alpha_pct = saved.hud_alpha_pct.clamp(10.0, 100.0);
        self.hud_bg_pct = saved.hud_bg_pct.clamp(10.0, 100.0);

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
    pub(crate) fn simulate_first_launch(&mut self) {
        let path = state_json_path();
        if path.exists() {
            if let Err(err) = std::fs::remove_file(&path) {
                eprintln!("Avviso rimozione {}: {err}", path.display());
            }
        }

        self.apply_saved_state(crate::presets::preset_state(self.first_launch_preset), false);
        self.first_run = false;

        self.lasers.clear();
        self.dome_hits.clear();
        self.outer_dome_flicker_timer = 0.0;
        self.outer_dome_flicker_alpha = 14.0 / 255.0;
        self.particles.clear();
        self.dome_breaches.clear();
        self.striker_gunfire.clear();
        self.striker_trails.clear();
        self.heavy_trails.clear();
        self.toxic_trails.clear();
        self.locked_enemy_id = [None, None];
        self.sticky_target_id = [None, None];
        self.sticky_release_cooldown = [0.0, 0.0];
        self.prev_fire_requested = [false, false];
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
        self.sniffer_density_timer = [0.0, 0.0];
        self.sniffer_density_target_id = [None, None];
        self.sniffer_ignored_id = [None, None];
        self.sniffer_ignored_timer = [0.0, 0.0];
        self.red_lock_hold_id = [None, None];
        self.red_lock_hold_secs = [0.0, 0.0];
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
        self.player_fire_requests = [0, 0];
        self.player_hits = [0, 0];
        self.player_misses = [0, 0];
        self.character_stats = [CharacterStats::default(); 3];
        self.match_phase = MatchPhase::Idle;
        self.match_ended_by_timeout = false;
        self.match_end_enemies_remaining = 0;
        self.match_elapsed_secs = 0.0;
        self.last_save_status = if self.first_launch_preset
            == crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX
            && crate::state::has_custom_first_launch_json()
        {
            self.loaded_match_path = crate::state::custom_first_launch_json_path()
                .display()
                .to_string();
            String::from("Simulato primo avvio (setup personalizzato caricato)")
        } else {
            let preset_name = crate::presets::PRESETS
                .get(self.first_launch_preset)
                .map(|(n, _)| *n)
                .unwrap_or("Default");
            self.loaded_match_path = format!("Preset incorporato: {preset_name}");
            String::from("Simulato primo avvio (JSON rimosso, default di fabbrica ripristinato)")
        };
    }

    /// Salva lo stato corrente come "setup di primo avvio personalizzato"
    /// (`~/Downloads/rust_joystick_first_launch.json`), senza toccare il default di fabbrica.
    pub(crate) fn save_custom_first_launch(&mut self) {
        let path = crate::state::custom_first_launch_json_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let saved = self.build_saved_state();
        match serde_json::to_string_pretty(&saved) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&path, &json) {
                    self.last_save_status = format!("Errore salvataggio primo avvio: {err}");
                    eprintln!("Errore salvataggio primo avvio personalizzato: {err}");
                } else {
                    self.first_launch_preset = crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX;
                    self.last_save_status = format!(
                        "Setup salvato come primo avvio personalizzato ({})",
                        path.display()
                    );
                }
            }
            Err(err) => {
                self.last_save_status = format!("Errore serializzazione primo avvio: {err}");
                eprintln!("Errore serializzazione primo avvio personalizzato: {err}");
            }
        }
    }

    /// Rimuove il setup di primo avvio personalizzato per tornare al default di fabbrica.
    pub(crate) fn clear_custom_first_launch(&mut self) {
        let path = crate::state::custom_first_launch_json_path();
        if path.exists() {
            if let Err(err) = std::fs::remove_file(&path) {
                self.last_save_status = format!("Errore rimozione primo avvio personalizzato: {err}");
                eprintln!("Errore rimozione {}: {err}", path.display());
                return;
            }
        }
        self.first_launch_preset = 0;
        self.last_save_status =
            String::from("Primo avvio ripristinato al default di fabbrica");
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
    pub(crate) fn capture_window_rects(&mut self) {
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
    pub(crate) fn has_modal_open(&self) -> bool {
        self.show_exit_confirm
            || self.show_first_launch_confirm
            || self.show_save_dialog
            || self.show_load_dialog
    }

    pub(crate) fn save_state(&mut self) {
        self.save_state_with_optional_name(None);
    }

    fn build_saved_state(&mut self) -> SavedState {
        self.capture_window_rects();
        SavedState {
            player_pos: self.player.pos.to_array(),
            player_facing_yaw: self.player.facing_yaw,
            player2_facing_yaw: self.player.cannon2_yaw,
            camera_yaw: self.camera.yaw,
            camera_pitch: self.camera.pitch,
            camera_distance: self.camera.distance,
            first_person: self.camera.first_person,
            fps_cannon_slot: self.camera.fps_cannon_slot.min(1),
            fps_pullback_enabled: self.camera.fps_pullback_enabled,
            fps_pullback: if self.camera.first_person && self.camera.fps_pullback_enabled {
                self.camera.fps_pullback_target.clamp(0.0, FPS_MAX_PULLBACK_DIST)
            } else {
                0.0
            },
            fps_view_yaw: if self.camera.first_person
                && self.camera.fps_pullback_enabled
                && self.camera.fps_pullback_target > 0.05
            {
                Some(self.camera.fps_view_yaw)
            } else {
                None
            },
            fps_view_pitch: if self.camera.first_person
                && self.camera.fps_pullback_enabled
                && self.camera.fps_pullback_target > 0.05
            {
                Some(self.camera.fps_view_pitch)
            } else {
                None
            },
            fps_scope_enabled: self.camera.fps_scope_enabled,
            fps_deadzone_box_visible: self.camera.fps_deadzone_box_visible,
            fps_deadzone_h_pct: self.camera.fps_deadzone_h_pct,
            fps_deadzone_v_pct: self.camera.fps_deadzone_v_pct,
            fps_deadzone_unlock_recenter: self.camera.fps_deadzone_unlock_recenter,
            swap_sticks: self.swap_sticks,
            invert_cannon_y: self.invert_cannon_y,
            rotate_turret_with_world: self.rotate_turret_with_world,
            show_joystick_widget: self.show_joystick_widget,
            show_trackpad_widget: self.show_trackpad_widget,
            show_magic_mouse_widget: self.show_magic_mouse_widget,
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
            p1_sniffer_density: self.player_sniffer_density[0],
            p2_sniffer_density: self.player_sniffer_density[1],
            p1_sniffer_density_radius: self.player_sniffer_density_radius[0]
                .clamp(SNIFFER_DENSITY_RADIUS_MIN, SNIFFER_DENSITY_RADIUS_MAX),
            p2_sniffer_density_radius: self.player_sniffer_density_radius[1]
                .clamp(SNIFFER_DENSITY_RADIUS_MIN, SNIFFER_DENSITY_RADIUS_MAX),
            p1_sniffer_density_min: self.player_sniffer_density_min[0]
                .clamp(SNIFFER_DENSITY_MIN_COUNT, SNIFFER_DENSITY_MAX_COUNT),
            p2_sniffer_density_min: self.player_sniffer_density_min[1]
                .clamp(SNIFFER_DENSITY_MIN_COUNT, SNIFFER_DENSITY_MAX_COUNT),
            p1_auto_elevation: self.player_auto_elevation[0],
            p2_auto_elevation: self.player_auto_elevation[1],
            p1_fire_only_centered: self.player_fire_only_centered[0],
            p2_fire_only_centered: self.player_fire_only_centered[1],
            p1_double_fire_rate: self.player_double_fire_rate[0],
            p2_double_fire_rate: self.player_double_fire_rate[1],
            p1_red_lock_fire_delay_ms: self.player_red_lock_fire_delay_ms[0]
                .min(RED_LOCK_FIRE_DELAY_MAX_MS),
            p2_red_lock_fire_delay_ms: self.player_red_lock_fire_delay_ms[1]
                .min(RED_LOCK_FIRE_DELAY_MAX_MS),
            laser_instant_hit: self.laser_instant_hit,
            laser_speed: self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX),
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
            show_dome_breaches: self.show_dome_breaches,
            show_alarm_rings: self.show_alarm_rings,
            alarm_priority_target: self.alarm_priority_target,
            block_fire_on_character: self.block_fire_on_character,
            sniffer_aim_line: self.sniffer_aim_line,
            show_game_scores: self.show_game_scores,
            show_game_bottom_hud: self.show_game_bottom_hud,
            show_game_clock: self.show_game_clock,
            show_game_options_btn: self.show_game_options_btn,
            interstellar_travel: self.interstellar_travel,
            interstellar_ship_align: self.interstellar_ship_align,
            interstellar_speed: self.interstellar_speed,
            interstellar_route_markers: self.interstellar_route_markers,
            interstellar_route_ref_points: self.interstellar_route_ref_points,
            interstellar_ref_ns_pct: self.interstellar_ref_ns_pct.clamp(10.0, 100.0),
            interstellar_ref_we_pct: self.interstellar_ref_we_pct.clamp(10.0, 100.0),
            interstellar_road_color: self.interstellar_road_color.clone(),
            interstellar_road_height: self.interstellar_road_height.clamp(1.0, 20.0),
            interstellar_asteroids_enabled: self.interstellar_asteroids_enabled,
            interstellar_geometric_asteroids: self.interstellar_geometric_asteroids,
            show_barrier_dome: self.show_barrier_dome,
            show_outer_wire: self.show_outer_wire,
            show_barrier_wire: self.show_barrier_wire,
            cull_outer_wire_back: self.cull_outer_wire_back,
            cull_barrier_wire_back: self.cull_barrier_wire_back,
            ground_terrain: self.ground_terrain.min(4),
            ground_glass_alpha_pct: self.ground_glass_alpha_pct.clamp(1.0, 70.0),
            show_enemy_droplines: self.show_enemy_droplines,
            show_aim_arc_guides: self.show_aim_arc_guides,
            show_pachul: self.character_options[0].visible,
            show_daryl: self.character_options[1].visible,
            show_galatto: self.character_options[2].visible,
            pachul_camera_follow: self.pachul_camera_follow,
            camera_follow_character: self.camera_follow_character,
            character_scale: self.character_options[0].scale.clamp(0.3, 5.0),
            pachul_can_shoot: self.character_options.iter().any(|o| o.can_shoot),
            pachul_prefer_heavies: self.character_options[0].prefer_heavies,
            pachul_shot_interval_s: self.character_options[0].shot_interval_s.clamp(2.0, 25.0),
            character_options: Some(self.character_options.map(|mut o| {
                o.scale = o.scale.clamp(0.3, 5.0);
                o.shot_interval_s = o.shot_interval_s.clamp(2.0, 25.0);
                o.camera_face_angle_deg = o.camera_face_angle_deg.clamp(-180.0, 180.0);
                o
            })),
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
            audio_music_enabled: self.audio_music_enabled,
            audio_music_volume_pct: self.audio_music_volume_pct,
            audio_music_loop: self.audio_music_loop,
            audio_music_track: self.audio_music_track.clone(),
            audio_music_range_enabled: self.audio_music_range_enabled,
            audio_music_start_s: self.audio_music_start_s.max(0.0),
            audio_music_end_s: self.audio_music_end_s.max(0.0),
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
            stick_sens_pct: self.stick_sens_pct,
            game_cursor_mode: self.game_cursor_mode,
            mouse_lock_in_game: self.mouse_lock_in_game,
            sphere_alpha_pct: self.sphere_alpha_pct,
            nose_alpha_pct: self.nose_alpha_pct,
            hud_alpha_pct: self.hud_alpha_pct,
            hud_bg_pct: self.hud_bg_pct,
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
            bg_color_no_universe: self.bg_color_no_universe,
            universe_twinkle: self.universe_twinkle,
            universe_stars: self.universe_stars.clone(),
            universe_deepsky: self.universe_deepsky.clone(),
            universe_seed: self.universe_seed,
            camera_screen_offset: self.camera.screen_offset,
            yaw_detent_ms: self.yaw_detent_ms.min(1000),
        }
    }

    pub(crate) fn save_state_with_optional_name(&mut self, match_name: Option<&str>) {
        let path = state_json_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let saved = self.build_saved_state();
        match serde_json::to_string_pretty(&saved) {
            Ok(json) => {
                if let Err(err) = std::fs::write(&path, &json) {
                    self.last_save_status = format!("Errore salvataggio: {err}");
                    eprintln!("Errore salvataggio stato JSON: {err}");
                } else if let Some(raw_name) = match_name {
                    let clean = {
                        let s = sanitize_save_name(raw_name);
                        if s.is_empty() {
                            crate::state::default_timestamped_match_name()
                        } else {
                            s
                        }
                    };
                    if let Some(named_path) = named_state_json_path(&clean) {
                        if let Err(err) = std::fs::write(&named_path, &json) {
                            self.last_save_status =
                                format!("Default salvato, errore partita '{clean}': {err}");
                            eprintln!("Errore salvataggio partita JSON: {err}");
                        } else {
                            self.last_save_status =
                                format!("Salvato default + partita '{clean}.json'");
                            self.loaded_match_path = named_path.display().to_string();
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

    pub(crate) fn export_help_markdown(&mut self) {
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

    pub(crate) fn load_state_from_path(&mut self, path: &std::path::Path, label: &str) {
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
        self.outer_dome_flicker_timer = 0.0;
        self.outer_dome_flicker_alpha = 14.0 / 255.0;
        self.particles.clear();
        self.dome_breaches.clear();
        self.striker_gunfire.clear();
        self.striker_trails.clear();
        self.heavy_trails.clear();
        self.toxic_trails.clear();
        self.locked_enemy_id = [None, None];
        self.sticky_target_id = [None, None];
        self.sticky_release_cooldown = [0.0, 0.0];
        self.prev_fire_requested = [false, false];
        self.burst_remaining = [0, 0];
        self.multishot_remaining = [0, 0];
        self.multishot_target_id = [None, None];
        self.multishot_shot_ids = [Vec::new(), Vec::new()];
        self.auto_threat_timer = [0.0, 0.0];
        self.auto_priority_id = [None, None];
        self.sniffer_density_timer = [0.0, 0.0];
        self.sniffer_density_target_id = [None, None];
        self.sniffer_ignored_id = [None, None];
        self.sniffer_ignored_timer = [0.0, 0.0];
        self.red_lock_hold_id = [None, None];
        self.red_lock_hold_secs = [0.0, 0.0];
        self.close_threat_check_timer = 0.0;
        self.close_threat_present = false;
        self.prealarm_threat_present = false;
        self.match_ended_by_timeout = false;
        self.match_end_enemies_remaining = 0;
        self.last_frame = Instant::now();
        self.loaded_match_path = path.display().to_string();
        self.last_save_status = format!("Caricato: {label}");
    }
}
