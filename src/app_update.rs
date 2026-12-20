//! Logica di simulazione per frame (`App::update`).

use super::*;

impl App {
    /// Verifica se la traiettoria di sparo del cannone `slot` intercetta un personaggio visibile
    /// prima di colpire un eventuale nemico lungo la stessa linea di tiro.
    pub(crate) fn character_blocking_fire_for(
        player: &PlayerState,
        camera: &CameraState,
        player_enabled: bool,
        characters: &[Character],
        character_options: &[CharacterOptions; 3],
        enemies: &[Enemy],
        slot: usize,
    ) -> Option<(CharacterKind, f32, Vec3)> {
        if !player_enabled {
            return None;
        }
        let origin = if camera.first_person && slot == camera.fps_slot() {
            camera.fps_cannon_tip(player)
        } else {
            player.cannon_tip(slot)
        };
        let dir = player.cannon_dir(slot);
        let (kind, char_t, center_world) =
            characters::ray_hits_visible_character(origin, dir, characters, character_options)?;
        // Se c'è un nemico dentro la cupola più vicino del personaggio lungo lo stesso raggio,
        // il laser si fermerebbe sul nemico senza colpire il personaggio.
        let enemy_in_front = enemies.iter().any(|e| {
            if !e.is_inside_dome() {
                return false;
            }
            let to_e = e.pos - origin;
            let proj = to_e.dot(dir);
            if proj <= 0.1 || proj >= char_t {
                return false;
            }
            let perp = (to_e - dir * proj).length();
            perp <= e.radius
        });
        if enemy_in_front {
            None
        } else {
            Some((kind, char_t, center_world))
        }
    }

    pub(crate) fn character_blocking_fire(&self, slot: usize) -> Option<(CharacterKind, f32, Vec3)> {
        if !self.block_fire_on_character {
            return None;
        }
        Self::character_blocking_fire_for(
            &self.player,
            &self.camera,
            self.player_enabled[slot],
            &self.characters,
            &self.character_options,
            &self.enemies,
            slot,
        )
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
    pub(crate) fn update(&mut self, dt: f32) -> (bool, (f32, f32), (f32, f32)) {
        self.audio.sync_background_music(
            self.audio_enabled,
            self.audio_volume_pct,
            self.audio_music_enabled,
            self.audio_music_volume_pct,
            self.audio_music_loop,
            &self.audio_music_track,
            self.audio_music_range_enabled,
            self.audio_music_start_s,
            self.audio_music_end_s,
        );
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
        let trackpad_dx = self.input.trackpad_aim_dx;
        let trackpad_dy = self.input.trackpad_aim_dy;
        let magic_mouse_dx = self.input.magic_mouse_aim_dx;
        let magic_mouse_dy = self.input.magic_mouse_aim_dy;
        let decay = (1.0 - 10.0 * dt).max(0.0);
        self.input.trackpad_scroll_vis_x *= decay;
        self.input.trackpad_scroll_vis_y *= decay;
        self.input.trackpad_pinch_vis *= decay;
        self.input.trackpad_rot_vis *= decay;
        self.input.magic_mouse_scroll_vis_x *= decay;
        self.input.magic_mouse_scroll_vis_y *= decay;
        self.input.jump_pressed = false;
        self.input.fire_pressed = false;
        self.input.mouse_fire_pressed = false;
        self.input.mouse_aim_dx = 0.0;
        self.input.mouse_aim_dy = 0.0;
        self.input.trackpad_aim_dx = 0.0;
        self.input.trackpad_aim_dy = 0.0;
        self.input.magic_mouse_aim_dx = 0.0;
        self.input.magic_mouse_aim_dy = 0.0;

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
        self.camera.fps_recoil_kick = (self.camera.fps_recoil_kick - dt * 10.0).max(0.0);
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
                if !self.camera.first_person {
                    let slot = self.camera.fps_slot();
                    self.player_enabled[slot] = true;
                }
                self.input.last_mouse_pos = None;
                self.camera
                    .set_first_person(!self.camera.first_person, &self.player);
            }
            if st.circle && !self.prev_circle {
                self.player = PlayerState::default();
                self.camera.roll = 0.0;
                self.camera.sync_from_fps_cannon(&self.player);
            }
            if self.camera.first_person {
                let l2_out = if st.l2_analog > 0.02 {
                    st.l2_analog.clamp(0.0, 1.0)
                } else if st.l2 {
                    1.0
                } else {
                    0.0
                };
                let r2_in = if self.haptics_options.r2_fire_enabled {
                    0.0
                } else if st.r2_analog > 0.02 {
                    st.r2_analog.clamp(0.0, 1.0)
                } else if st.r2 {
                    1.0
                } else {
                    0.0
                };
                let dpad_in = if self.haptics_options.r2_fire_enabled && st.dpad_up {
                    0.65
                } else {
                    0.0
                };
                let zoom_out_delta = l2_out - r2_in - dpad_in;
                if self.camera.fps_pullback_enabled {
                    let pb_step = (self.camera.fps_pullback_target * 1.4).max(18.0);
                    self.camera.fps_pullback_target = (self.camera.fps_pullback_target
                        + zoom_out_delta * pb_step * dt)
                        .clamp(0.0, FPS_MAX_PULLBACK_DIST);
                } else {
                    self.camera.fps_wheel_zoom = (self.camera.fps_wheel_zoom
                        - zoom_out_delta * 0.95 * dt)
                        .clamp(0.0, 1.0);
                }
            } else {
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

        if self.camera.first_person {
            let shift_or_rmb_zoom: f32 = if self.input.sprint || self.input.mouse_right_down {
                1.0
            } else {
                0.0
            };
            let target_zoom = shift_or_rmb_zoom.max(self.camera.fps_wheel_zoom.clamp(0.0, 1.0));
            let alpha = (dt * 12.0).clamp(0.0, 1.0);
            self.camera.fps_zoom += (target_zoom - self.camera.fps_zoom) * alpha;
            if self.camera.fps_pullback_enabled {
                let pb_alpha = (dt * 10.0).clamp(0.0, 1.0);
                self.camera.fps_pullback +=
                    (self.camera.fps_pullback_target - self.camera.fps_pullback) * pb_alpha;
                if self.camera.fps_pullback < 0.02 && self.camera.fps_pullback_target <= 0.0 {
                    self.camera.fps_pullback = 0.0;
                } else if self.camera.fps_pullback > 0.05 {
                    // Appena si arretra mantiene subito la visuale leggermente sopra il piano astronave
                    self.camera.fps_view_pitch = self
                        .camera
                        .fps_view_pitch
                        .clamp(-65.0_f32.to_radians(), -3.0_f32.to_radians());
                }
            } else {
                self.camera.fps_pullback = 0.0;
                self.camera.fps_pullback_target = 0.0;
                let slot = self.camera.fps_slot();
                let max_p = PlayerState::max_pitch_for(slot);
                if slot == 0 {
                    self.player.nose_pitch =
                        self.player.nose_pitch.clamp(MIN_NOSE_PITCH_RAD, max_p);
                } else {
                    self.player.cannon2_pitch =
                        self.player.cannon2_pitch.clamp(MIN_NOSE_PITCH_RAD, max_p);
                }
            }
        } else {
            self.camera.fps_zoom = 0.0;
            self.camera.fps_wheel_zoom = 0.0;
            self.camera.fps_pullback = 0.0;
            self.camera.fps_pullback_target = 0.0;
        }

        let rot_mult = self.rot_speed_pct / 100.0;
        if !self.camera.first_person
            && self.auto_yaw_enabled
            && !self.auto_yaw_paused
            && self.auto_yaw_deg_per_sec.abs() > 1e-4
        {
            self.camera.yaw = (self.camera.yaw + self.auto_yaw_deg_per_sec.to_radians() * dt)
                .rem_euclid(std::f32::consts::TAU);
        }
        let mouse_sens = self.mouse_sens_pct / 100.0;
        let stick_sens = self.stick_sens_pct / 100.0;

        let kb_target_x = (self.input.right as i32 - self.input.left as i32) as f32;
        let kb_target_y = ((self.input.forward as i32 - self.input.backward as i32)
            + (self.input.pitch_up as i32 - self.input.pitch_down as i32))
            .clamp(-1, 1) as f32;
        self.input.kb_smooth_x = smooth_axis(self.input.kb_smooth_x, kb_target_x, dt);
        self.input.kb_smooth_y = smooth_axis(self.input.kb_smooth_y, kb_target_y, dt);

        let mouse_in_use = (0..2).any(|s| {
            self.player_enabled[s]
                && !self.player_auto[s]
                && self.player_devices[s] == ControlDevice::Mouse
        });
        let trackpad_in_use = (0..2).any(|s| {
            self.player_enabled[s]
                && !self.player_auto[s]
                && self.player_devices[s] == ControlDevice::Trackpad
        });
        let mt_snap = self.trackpad.snapshot();
        let mm_finger_count = mt_snap.magic_mouse_fingers.len();
        let mm_touching = mm_finger_count > 0;
        let trackpad_fire = if mouse_in_use {
            self.input.trackpad_stage >= 2
        } else {
            mouse_fire || self.input.trackpad_stage >= 1
        };
        let magic_mouse_fire = if mouse_in_use {
            mm_finger_count >= 2
        } else if trackpad_in_use {
            mm_touching && mouse_fire
        } else {
            mouse_fire
        };

        let fps_slot = self.camera.fps_slot();
        // Rileva subito lo stato del tasto sparo per ciascuno slot
        let mut fire_requested = [false; 2];
        if self.camera.first_person {
            // Modalità First Person Shoot: cannone selezionato (G1 o G2) con DualSense, Mouse e Tastiera
            if self.player_enabled[fps_slot] {
                fire_requested[fps_slot] = pad_r1 || mouse_fire || kb_fire;
            }
        } else {
            #[allow(clippy::needless_range_loop)]
            for slot in 0..2 {
                if !self.player_enabled[slot] {
                    continue;
                }
                fire_requested[slot] = match self.player_devices[slot] {
                    ControlDevice::Joystick1 => pad_r1,
                    ControlDevice::Mouse => mouse_fire,
                    ControlDevice::Keyboard => kb_fire,
                    ControlDevice::Trackpad => trackpad_fire,
                    ControlDevice::MagicMouse => magic_mouse_fire,
                    ControlDevice::None | ControlDevice::Joystick2 => false,
                };
            }
        }

        // Se il tasto sparo è rilasciato e giro il mondo, termina la sequenza multisparo e ricalcola i bersagli
        let stick_rotates_world = !pad_square;
        let edge_x = if self.game_cursor_locked || self.game_cursor_inside {
            self.input.mouse_edge_turn_x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let world_turned = self.world_turned_event
            || (stick_rotates_world && (lx.abs() > 1e-4 || ly.abs() > 1e-4))
            || (!self.camera.first_person && edge_x.abs() > 1e-4)
            || (self.input.sprint
                && (self.input.kb_smooth_x.abs() > 1e-4 || self.input.kb_smooth_y.abs() > 1e-4));
        self.world_turned_event = false;
        if world_turned {
            #[allow(clippy::needless_range_loop)]
            for slot in 0..2 {
                if self.is_multishot_active(slot) && !fire_requested[slot] {
                    self.cancel_multishot(slot);
                }
            }
        }

        // Controlli vista mondo condivisi (solo in 3ª persona; in 1ª persona entrambi gli stick DualSense mirano G1)
        let mut world_turned_turret = !self.camera.first_person
            && self.rotate_turret_with_world
            && self.input.mouse_middle_down
            && !self.input.control_down;
        if !self.camera.first_person {
            if pad_square {
                if lx.abs() > 1e-4 || ly.abs() > 1e-4 {
                    let pan_speed = 0.85 * rot_mult * stick_sens;
                    self.camera.screen_offset[0] =
                        (self.camera.screen_offset[0] + lx * pan_speed * dt).clamp(-0.85, 0.85);
                    self.camera.screen_offset[1] =
                        (self.camera.screen_offset[1] - ly * pan_speed * dt).clamp(-0.85, 0.85);
                }
            } else {
                if lx.abs() > 1e-4 {
                    self.rotate_world_yaw(lx * 2.4 * rot_mult * stick_sens * dt);
                    if self.rotate_turret_with_world {
                        world_turned_turret = true;
                    }
                }
                if ly.abs() > 1e-4 {
                    self.camera.pitch -= ly * 1.6 * rot_mult * stick_sens * dt;
                    self.camera.clamp_pitch();
                }
            }
            if !pad_square && edge_x.abs() > 1e-4 {
                self.rotate_world_yaw(edge_x * 2.4 * rot_mult * dt);
                if self.rotate_turret_with_world {
                    world_turned_turret = true;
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
        }

        // Routing controlli separati per Giocatore 1 (slot 0, cannone sotto) e Giocatore 2 (slot 1, cannone sopra)
        self.lasers.retain(|l| {
            if let Some(kind) = character_kind_from_laser_owner(l.owner) {
                let opts = self.character_options[kind.index()];
                opts.visible && opts.can_shoot
            } else {
                self.player_enabled
                    .get(l.owner as usize)
                    .copied()
                    .unwrap_or(false)
            }
        });
        let mut manual_aim_active = [world_turned_turret; 2];
        let mut manual_pitch_active = [false; 2];
        let mut sharp_manual_turn = [false; 2];
        for slot in 0..2 {
            if !self.player_enabled[slot] || (self.camera.first_person && slot != fps_slot) {
                self.burst_remaining[slot] = 0;
                continue;
            }
            if self.camera.first_person && slot == fps_slot {
                // Modalità First Person Shoot: cannone selezionato (G1 o G2) con DualSense, Mouse (movimento libero) e Tastiera
                let aim_x = (rx + lx).clamp(-1.0, 1.0);
                let aim_y = (ry + ly).clamp(-1.0, 1.0);
                let kb_x = (self.input.kb_smooth_x + edge_x).clamp(-1.0, 1.0);
                let kb_y = self.input.kb_smooth_y;
                let stick_turned = aim_x.abs() > 0.0 || aim_y.abs() > 0.0;
                let kb_turned = kb_x.abs() > 1e-4 || kb_y.abs() > 1e-4;
                let mouse_turned = mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0;
                if aim_x.hypot(aim_y) >= 0.72
                    || kb_x.hypot(kb_y) >= 0.85
                    || mouse_dx.hypot(mouse_dy) >= 14.0
                {
                    sharp_manual_turn[slot] = true;
                }
                let turret_turned = stick_turned || kb_turned || mouse_turned;
                if self.is_multishot_active(slot) && !fire_requested[slot] && turret_turned {
                    self.cancel_multishot(slot);
                }
                let slot_ms_active = self.is_multishot_active(slot);
                if !slot_ms_active && turret_turned {
                    let zoom_sens = 1.0 - 0.55 * self.camera.fps_zoom.clamp(0.0, 1.0);
                    let scope_sens = self.camera.fps_scope_move_sens();
                    let total_sens = zoom_sens * scope_sens;
                    let cannon_ay = if self.invert_cannon_y { -aim_y } else { aim_y };
                    let cannon_mdy = if self.invert_cannon_y {
                        -mouse_dy
                    } else {
                        mouse_dy
                    };
                    let fps_max_pitch = if slot == 0 {
                        80.0_f32.to_radians()
                    } else {
                        89.0_f32.to_radians()
                    };
                    let fps_min_pitch = if self.camera.fps_is_pulled_back() {
                        -72.0_f32.to_radians()
                    } else {
                        MIN_NOSE_PITCH_RAD
                    };
                    let delta_yaw = (aim_x * stick_sens + kb_x) * 2.4 * rot_mult * total_sens * dt
                        + mouse_dx * 0.003 * mouse_sens * total_sens;
                    let delta_pitch =
                        (-cannon_ay * stick_sens + kb_y) * 1.8 * rot_mult * total_sens * dt
                            - cannon_mdy * 0.006 * mouse_sens * total_sens;
                    let next_yaw = self.player.cannon_yaw(slot) + delta_yaw;
                    let mut next_pitch = (self.player.cannon_pitch(slot) + delta_pitch)
                        .clamp(fps_min_pitch, fps_max_pitch);
                    if slot == 0 {
                        self.player.facing_yaw = next_yaw;
                        self.player.nose_pitch = next_pitch;
                    } else {
                        self.player.cannon2_yaw = next_yaw;
                        self.player.cannon2_pitch = next_pitch;
                    }
                    if self.camera.fps_is_pulled_back() {
                        // Doppia rotazione: dentro il cono cupola ruota il cannone; oltre i bordi trascina il mondo/astronave
                        self.camera.sync_from_fps_cannon(&self.player);
                        let (_, max_pitch_up, max_pitch_down) =
                            self.camera.fps_pullback_cone_limits();
                        next_pitch = next_pitch.clamp(
                            (self.camera.fps_view_pitch - max_pitch_down).max(fps_min_pitch),
                            (self.camera.fps_view_pitch + max_pitch_up).min(fps_max_pitch),
                        );
                        if slot == 0 {
                            self.player.nose_pitch = next_pitch;
                        } else {
                            self.player.cannon2_pitch = next_pitch;
                        }
                    }
                    manual_aim_active[slot] = true;
                    if aim_y.abs() > 0.0 || kb_y.abs() > 1e-4 || mouse_dy.abs() > 0.0 {
                        manual_pitch_active[slot] = true;
                    }
                }
                continue;
            }
            let tp_dx = trackpad_dx + if !mouse_in_use { mouse_dx } else { 0.0 };
            let tp_dy = trackpad_dy + if !mouse_in_use { mouse_dy } else { 0.0 };
            let mm_share_mouse = !mouse_in_use && (!trackpad_in_use || mm_touching);
            let mm_dx = magic_mouse_dx + if mm_share_mouse { mouse_dx } else { 0.0 };
            let mm_dy = magic_mouse_dy + if mm_share_mouse { mouse_dy } else { 0.0 };
            let turret_turned = match self.player_devices[slot] {
                ControlDevice::Joystick1 => rx.abs() > 0.0 || ry.abs() > 0.0,
                ControlDevice::Mouse => mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0,
                ControlDevice::Keyboard => {
                    !self.input.sprint
                        && (self.input.kb_smooth_x.abs() > 1e-4
                            || self.input.kb_smooth_y.abs() > 1e-4)
                }
                ControlDevice::Trackpad => tp_dx.abs() > 0.0 || tp_dy.abs() > 0.0,
                ControlDevice::MagicMouse => mm_dx.abs() > 0.0 || mm_dy.abs() > 0.0,
                ControlDevice::None | ControlDevice::Joystick2 => false,
            };
            sharp_manual_turn[slot] = match self.player_devices[slot] {
                ControlDevice::Joystick1 => rx.hypot(ry) >= 0.72,
                ControlDevice::Mouse => mouse_dx.hypot(mouse_dy) >= 14.0,
                ControlDevice::Keyboard => {
                    !self.input.sprint
                        && self.input.kb_smooth_x.hypot(self.input.kb_smooth_y) >= 0.85
                }
                ControlDevice::Trackpad => tp_dx.hypot(tp_dy) >= 14.0,
                ControlDevice::MagicMouse => mm_dx.hypot(mm_dy) >= 14.0,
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
                        next_yaw += rx * 2.4 * rot_mult * stick_sens * dt;
                        next_pitch = (next_pitch - cannon_ry * 1.8 * rot_mult * stick_sens * dt)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if ry.abs() > 0.0 {
                            manual_pitch_active[slot] = true;
                        }
                    }
                }
                ControlDevice::Mouse => {
                    if !slot_ms_active && (mouse_dx.abs() > 0.0 || mouse_dy.abs() > 0.0) {
                        let cannon_dy = if self.invert_cannon_y {
                            -mouse_dy
                        } else {
                            mouse_dy
                        };
                        next_yaw += mouse_dx * 0.003 * mouse_sens;
                        next_pitch = (next_pitch - cannon_dy * 0.006 * mouse_sens)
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
                ControlDevice::Trackpad => {
                    if !slot_ms_active && (tp_dx.abs() > 0.0 || tp_dy.abs() > 0.0) {
                        let cannon_dy = if self.invert_cannon_y { -tp_dy } else { tp_dy };
                        next_yaw += tp_dx * 0.003 * mouse_sens;
                        next_pitch = (next_pitch - cannon_dy * 0.006 * mouse_sens)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if tp_dy.abs() > 0.0 {
                            manual_pitch_active[slot] = true;
                        }
                    }
                }
                ControlDevice::MagicMouse => {
                    if !slot_ms_active && (mm_dx.abs() > 0.0 || mm_dy.abs() > 0.0) {
                        let cannon_dy = if self.invert_cannon_y { -mm_dy } else { mm_dy };
                        next_yaw += mm_dx * 0.003 * mouse_sens;
                        next_pitch = (next_pitch - cannon_dy * 0.006 * mouse_sens)
                            .clamp(MIN_NOSE_PITCH_RAD, max_pitch);
                        manual_aim_active[slot] = true;
                        if mm_dy.abs() > 0.0 {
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
        let manual_fire_just_released = [
            self.prev_fire_requested[0] && !fire_requested[0],
            self.prev_fire_requested[1] && !fire_requested[1],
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
        if (self.continuous_mode || self.match_phase != MatchPhase::Finished)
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
        let active_slots = if self.camera.first_person {
            let mut a = [false; 2];
            a[fps_slot] = self.player_enabled[fps_slot];
            a
        } else {
            [
                self.player_enabled[0]
                    && (self.player_auto[0] || self.player_devices[0] != ControlDevice::None),
                self.player_enabled[1]
                    && (self.player_auto[1] || self.player_devices[1] != ControlDevice::None),
            ]
        };
        let sight_active = [
            self.player_sight_on[0] || self.player_auto[0],
            self.player_sight_on[1] || self.player_auto[1],
        ];
        // Controllo periodico (~0.2 s) degli obiettivi nelle 2 zone attorno alla cupola interna:
        // - ALLARME (cerchio rosso #FF0000FF): raggio = 2 * BARRIER_RADIUS (9 m)
        // - PRE-ALLARME (cerchio arancione #FF8800FF): raggio = 4 * BARRIER_RADIUS (18 m)
        // I cerchi sul piano/minimappa sono sempre attivi come avviso visivo; lo spostamento
        // prioritario sul bersaglio più vicino alla torretta avviene quando l'opzione
        // `alarm_priority_target` è attiva insieme a Sniffer (o in Automatico).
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
            if !active_slots[slot]
                || !sniffer_on
                || !self.alarm_priority_target
                || !allow_activity
            {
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
                let base = self.effective_cannon_base(slot);
                let min_pitch = self.camera.effective_min_pitch(slot);
                let max_pitch = self.camera.effective_max_pitch(slot);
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
                            (pitch >= min_pitch - 0.02 && pitch <= max_pitch + 0.04)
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

        // Sniffer densità (anti "vittima sacrificale"): se il bersaglio attuale è isolato
        // o in una zona poco densa, lo sgancia (con breve cooldown anti-riaggancio) e punta
        // un bersaglio nella zona più densa di avversari entro il raggio configurato.
        const SNIFFER_DENSITY_CHECK_SECS: f32 = 0.25;
        const SNIFFER_DECOY_IGNORE_SECS: f32 = 1.8;
        for slot in 0..2 {
            if self.sniffer_ignored_timer[slot] > 0.0 {
                self.sniffer_ignored_timer[slot] = (self.sniffer_ignored_timer[slot] - dt).max(0.0);
                if self.sniffer_ignored_timer[slot] <= 0.0 {
                    self.sniffer_ignored_id[slot] = None;
                }
            }
            let no_pyramid = is_no_pyramid_mode(self.player_scan_scale[slot]);
            let totally_manual = no_pyramid && !self.player_auto[slot];
            let sniffer_on =
                (!totally_manual && self.player_sniffer[slot]) || self.player_auto[slot];
            let density_active = active_slots[slot]
                && allow_activity
                && !manual_aim_active[slot]
                && !self.is_multishot_active(slot)
                && sniffer_on
                && sight_active[slot]
                && self.player_sniffer_density[slot]
                && self.auto_priority_id[slot].is_none();
            if !density_active {
                self.sniffer_density_target_id[slot] = None;
                self.sniffer_density_timer[slot] = 0.0;
                continue;
            }
            if let Some(did) = self.sniffer_density_target_id[slot] {
                if !self
                    .enemies
                    .iter()
                    .any(|e| e.id == did && e.is_inside_dome())
                {
                    self.sniffer_density_target_id[slot] = None;
                }
            }
            self.sniffer_density_timer[slot] -= dt;
            if self.sniffer_density_timer[slot] <= 0.0 {
                self.sniffer_density_timer[slot] = SNIFFER_DENSITY_CHECK_SECS;
                let zone_r = self.player_sniffer_density_radius[slot]
                    .clamp(SNIFFER_DENSITY_RADIUS_MIN, SNIFFER_DENSITY_RADIUS_MAX);
                let zone_r_sq = zone_r * zone_r;
                let min_density = self.player_sniffer_density_min[slot]
                    .clamp(SNIFFER_DENSITY_MIN_COUNT, SNIFFER_DENSITY_MAX_COUNT)
                    as usize;
                let base = self.effective_cannon_base(slot);
                let aim_dir = self.player.cannon_dir(slot);
                let min_pitch = self.camera.effective_min_pitch(slot);
                let max_pitch = self.camera.effective_max_pitch(slot);
                let other_taken = self.locked_enemy_id[1 - slot]
                    .or(self.sniffer_density_target_id[1 - slot]);

                let cluster_count = |center: Vec3| -> usize {
                    self.enemies
                        .iter()
                        .filter(|e| {
                            e.is_inside_dome() && (e.pos - center).length_squared() <= zone_r_sq
                        })
                        .count()
                };
                let cur_id = self.sticky_target_id[slot]
                    .or(self.locked_enemy_id[slot])
                    .or(self.sniffer_density_target_id[slot]);
                let cur_density = cur_id
                    .and_then(|cid| {
                        self.enemies
                            .iter()
                            .find(|e| e.id == cid && e.is_inside_dome())
                    })
                    .map(|e| cluster_count(e.pos))
                    .unwrap_or(0);

                // Se stiamo già inseguendo un bersaglio dentro una zona sufficientemente densa,
                // richiedi un margine di isteresi (+2 nemici) per evitare oscillazioni tra gruppi simili.
                let required_count = if cur_id.is_some() && cur_density >= min_density {
                    cur_density + 2
                } else {
                    min_density
                };

                let sniffer_score = |pos: Vec3| -> f32 {
                    let v = pos - base;
                    if self.sniffer_aim_line {
                        1.0 - v.normalize_or_zero().dot(aim_dir)
                    } else {
                        v.length_squared()
                    }
                };
                let pick_dense = |exclude_other: bool| -> Option<u64> {
                    let mut best: Option<(u64, usize, f32)> = None;
                    for e in &self.enemies {
                        if !e.is_inside_dome() {
                            continue;
                        }
                        if Some(e.id) == cur_id {
                            continue;
                        }
                        if exclude_other && Some(e.id) == other_taken {
                            continue;
                        }
                        let v = (e.pos - base).normalize_or_zero();
                        let pitch = v.y.clamp(-1.0, 1.0).asin();
                        if pitch < min_pitch - 0.02 || pitch > max_pitch + 0.04 {
                            continue;
                        }
                        let count = cluster_count(e.pos);
                        if count < required_count {
                            continue;
                        }
                        let score = sniffer_score(e.pos);
                        let better = match best {
                            None => true,
                            Some((_, best_count, best_score)) => {
                                count > best_count || (count == best_count && score < best_score)
                            }
                        };
                        if better {
                            best = Some((e.id, count, score));
                        }
                    }
                    best.map(|(id, _, _)| id)
                };

                if let Some(new_id) = pick_dense(true).or_else(|| pick_dense(false)) {
                    if let Some(old_id) = cur_id {
                        if old_id != new_id {
                            self.sniffer_ignored_id[slot] = Some(old_id);
                            self.sniffer_ignored_timer[slot] = SNIFFER_DECOY_IGNORE_SECS;
                        }
                    }
                    self.locked_enemy_id[slot] = None;
                    self.sticky_target_id[slot] = None;
                    self.sniffer_density_target_id[slot] = Some(new_id);
                    self.auto_fire_delay[slot] = 0.0;
                }
            }
        }

        let resolved_locked = Self::compute_exclusive_locks_for(
            &self.player,
            &self.camera,
            &self.enemies,
            self.player_scan_scale,
            self.player_auto,
            self.locked_enemy_id,
            self.sniffer_ignored_id,
            active_slots,
            active_slots,
        );
        self.locked_enemy_id = resolved_locked.map(|opt| opt.map(|i| self.enemies[i].id));

        // Aggancio mirino, sniffer/automatico AI, inseguimento, multisparo e sparo per ciascuno dei 2 cannoni
        for slot in 0..2 {
            if !active_slots[slot] {
                self.burst_remaining[slot] = 0;
                self.multishot_remaining[slot] = 0;
                self.multishot_target_id[slot] = None;
                self.multishot_shot_ids[slot].clear();
                self.red_lock_hold_id[slot] = None;
                self.red_lock_hold_secs[slot] = 0.0;
                continue;
            }
            let min_pitch = self.camera.effective_min_pitch(slot);
            let max_pitch = self.camera.effective_max_pitch(slot);
            let other_cannon_active = self.player_enabled[1 - slot] && !self.camera.first_person;
            let aim_dir = self.player.cannon_dir(slot);
            let aim_origin = self.effective_cannon_tip(slot);
            let no_pyramid = is_no_pyramid_mode(self.player_scan_scale[slot]);
            let is_target_mode =
                self.player_scan_scale[slot] == SCAN_SCALE_TARGET_MODE && !self.player_auto[slot];
            let scan_scale = self
                .camera
                .effective_scan_scale(slot, self.player_scan_scale[slot]);
            let totally_manual = no_pyramid && !self.player_auto[slot];
            self.sticky_release_cooldown[slot] = (self.sticky_release_cooldown[slot] - dt).max(0.0);
            if !is_target_mode {
                self.sticky_target_id[slot] = None;
            } else {
                // Modalità Target: sgancia solo al rilascio del tasto di sparo o su brusca variazione di mira
                if (manual_fire_just_released[slot] || sharp_manual_turn[slot])
                    && self.sticky_target_id[slot].is_some()
                {
                    self.sticky_target_id[slot] = None;
                    self.sticky_release_cooldown[slot] = 0.35;
                }
                // Verifica che l'eventuale bersaglio agganciato sia ancora vivo e dentro la cupola
                if let Some(tid) = self.sticky_target_id[slot] {
                    let still_valid = self
                        .enemies
                        .iter()
                        .any(|e| e.id == tid && e.is_inside_dome());
                    if !still_valid {
                        self.sticky_target_id[slot] = None;
                    }
                }
                // Ricerca manuale: appena il mirino magenta (cattura doppia 4× in modalità Target) prende un bersaglio, lo aggancia
                if self.sticky_target_id[slot].is_none()
                    && self.sticky_release_cooldown[slot] <= 0.0
                {
                    let mut best_hit: Option<(u64, f32)> = None;
                    for enemy in &self.enemies {
                        if !enemy.is_inside_dome() || self.sniffer_ignored_id[slot] == Some(enemy.id) {
                            continue;
                        }
                        let to_e = enemy.pos - aim_origin;
                        let proj = to_e.dot(aim_dir);
                        if proj <= 0.1 {
                            continue;
                        }
                        let perp = (to_e - aim_dir * proj).length();
                        if perp <= target_capture_radius(enemy.radius)
                            && best_hit.is_none_or(|(_, bp)| proj < bp)
                        {
                            best_hit = Some((enemy.id, proj));
                        }
                    }
                    if let Some((tid, _)) = best_hit {
                        self.sticky_target_id[slot] = Some(tid);
                    }
                }
            }
            let sticky_target_idx = self.sticky_target_id[slot].and_then(|tid| {
                self.enemies
                    .iter()
                    .position(|e| e.id == tid && e.is_inside_dome())
            });
            let locked_idx = resolved_locked[slot];
            let other_locked_idx = resolved_locked[1 - slot];
            let multishot_busy = self.is_multishot_active(slot);
            if locked_idx.is_none() && self.player_auto[slot] && self.auto_prev_locked[slot] {
                // In modalità Automatico ricalcola volta per volta (0.1x..0.4x) la velocità sniffer al nuovo bersaglio
                self.auto_sniffer_mult[slot] = self.rng.range_f32(0.10, 0.40);
            }
            self.auto_prev_locked[slot] = locked_idx.is_some();

            let use_sniffer = (!totally_manual && self.player_sniffer[slot]) || self.player_auto[slot];
            let use_auto_elev =
                !totally_manual && !self.player_auto[slot] && self.player_auto_elevation[slot];
            let meridian_target_idx = if use_auto_elev && !multishot_busy {
                find_enemy_on_meridian(
                    self.effective_cannon_base(slot),
                    self.player.cannon_yaw(slot),
                    min_pitch,
                    max_pitch,
                    &self.enemies,
                    scan_scale,
                    other_locked_idx,
                )
            } else {
                None
            };
            let prio_idx = if totally_manual {
                None
            } else {
                self.auto_priority_id[slot]
                    .and_then(|pid| self.enemies.iter().position(|e| e.id == pid))
            };
            let mut density_idx = if totally_manual {
                None
            } else {
                self.sniffer_density_target_id[slot].and_then(|did| {
                    self.enemies
                        .iter()
                        .position(|e| e.id == did && e.is_inside_dome())
                })
            };
            if density_idx.is_some() && locked_idx == density_idx {
                self.sniffer_density_target_id[slot] = None;
                density_idx = None;
            }
            let auto_target_idx = if multishot_busy {
                None
            } else if let Some(s_idx) = sticky_target_idx {
                // Modalità Target: mantiene in mira il bersaglio agganciato manualmente dal mirino magenta
                Some(s_idx)
            } else if let Some(p_idx) = prio_idx {
                // Minaccia ravvicinata entro 2x cupola interna: priorità assoluta verso il più vicino
                Some(p_idx)
            } else if let Some(d_idx) = density_idx {
                // Sniffer densità: sganciata l'esca, punta il bersaglio nella zona a densità maggiore
                Some(d_idx)
            } else if let Some(idx) = locked_idx {
                // Bersaglio intercettato: continua sempre l'allineamento fino al centro del bersaglio
                Some(idx)
            } else if let Some(m_idx) = meridian_target_idx {
                // Alzo automatico (solo manuale): bersaglio rilevato istantaneamente lungo il meridiano verticale
                Some(m_idx)
            } else if use_sniffer && sight_active[slot] {
                // Modalità Sniffer / Automatico: punta il nemico più vicino (alla torretta o alla linea di tiro)
                // dentro la cupola escludendo quello già lockato dall'altro cannone
                let base = self.effective_cannon_base(slot);
                let ignored_id = self.sniffer_ignored_id[slot];
                let sniffer_score = |pos: Vec3| -> f32 {
                    let v = pos - base;
                    if self.sniffer_aim_line {
                        1.0 - v.normalize_or_zero().dot(aim_dir)
                    } else {
                        v.length_squared()
                    }
                };
                self.enemies
                    .iter()
                    .enumerate()
                    .filter(|(i, e)| {
                        e.is_inside_dome()
                            && Some(*i) != other_locked_idx
                            && ignored_id != Some(e.id)
                    })
                    .filter_map(|(i, e)| {
                        let v = e.pos - base;
                        let pitch = v.normalize_or_zero().y.clamp(-1.0, 1.0).asin();
                        (pitch <= max_pitch + 0.02).then_some((i, sniffer_score(e.pos)))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
                    .or_else(|| {
                        self.enemies
                            .iter()
                            .enumerate()
                            .filter(|(i, e)| e.is_inside_dome() && Some(*i) != other_locked_idx)
                            .min_by(|(_, a), (_, b)| {
                                sniffer_score(a.pos).total_cmp(&sniffer_score(b.pos))
                            })
                            .map(|(i, _)| i)
                    })
            } else {
                None
            };

            let fps_edge_guard = self.camera.fps_is_pulled_back()
                && slot == fps_slot
                && self.camera.fps_deadzone_unlock_recenter;

            if let Some(mut idx) = auto_target_idx {
                let mut sticky_tracking =
                    sticky_target_idx == Some(idx) && !sharp_manual_turn[slot];
                if !manual_aim_active[slot] || sticky_tracking {
                    // Opzione 1ª persona arretrata: impedisce che un aggancio trascini il cannone
                    // oltre i limiti del riquadro. Se il bersaglio corrente è ai limiti o fuori dal
                    // riquadro, lo sgancia e cerca un nuovo bersaglio dentro il riquadro;
                    // se non ce ne sono, resta fermo in attesa senza ruotare la visuale.
                    let mut hold_still_waiting = false;
                    if fps_edge_guard && !manual_aim_active[slot] {
                        let cannon_base = self.effective_cannon_base(slot);
                        let (max_yaw, max_pitch_up, max_pitch_down) =
                            self.camera.fps_pullback_cone_limits();
                        let margin = 0.90_f32;
                        let is_inside_box = |pos: Vec3| -> bool {
                            let v = (pos - cannon_base).normalize_or_zero();
                            if v.length_squared() < 1e-6 {
                                return false;
                            }
                            let ey = v.x.atan2(-v.z);
                            let ep = v.y.clamp(-1.0, 1.0).asin();
                            let dy = (ey - self.camera.fps_view_yaw + std::f32::consts::PI)
                                .rem_euclid(std::f32::consts::TAU)
                                - std::f32::consts::PI;
                            let dp = ep - self.camera.fps_view_pitch;
                            (max_yaw <= 1e-3 || dy.abs() < max_yaw * margin)
                                && (max_pitch_up <= 1e-3 || dp < max_pitch_up * margin)
                                && (max_pitch_down <= 1e-3 || dp > -max_pitch_down * margin)
                        };

                        if !is_inside_box(self.enemies[idx].pos) {
                            // Sgancia il bersaglio arrivato ai limiti del riquadro
                            self.locked_enemy_id[slot] = None;
                            self.sticky_target_id[slot] = None;
                            self.auto_priority_id[slot] = None;
                            self.sniffer_density_target_id[slot] = None;
                            // Cerca un nuovo bersaglio dentro il riquadro (il più vicino alla linea di mira)
                            let cur_dir = self.player.cannon_dir(slot);
                            let replacement = self
                                .enemies
                                .iter()
                                .enumerate()
                                .filter(|(i, e)| {
                                    *i != idx && e.is_inside_dome() && is_inside_box(e.pos)
                                })
                                .min_by(|(_, a), (_, b)| {
                                    let da =
                                        1.0 - (a.pos - cannon_base).normalize_or_zero().dot(cur_dir);
                                    let db =
                                        1.0 - (b.pos - cannon_base).normalize_or_zero().dot(cur_dir);
                                    da.total_cmp(&db)
                                })
                                .map(|(i, _)| i);

                            if let Some(new_idx) = replacement {
                                idx = new_idx;
                                let new_id = self.enemies[new_idx].id;
                                if is_target_mode {
                                    self.sticky_target_id[slot] = Some(new_id);
                                    sticky_tracking = true;
                                } else {
                                    self.locked_enemy_id[slot] = Some(new_id);
                                }
                            } else {
                                // Nessun bersaglio nel riquadro: rimane fermo in attesa
                                hold_still_waiting = true;
                            }
                        }
                    }

                    if !hold_still_waiting {
                        let (yaw_speed, pitch_speed, gain) = if sticky_tracking {
                            // Modalità Target: inseguimento pronto e tenace del bersaglio catturato
                            ((4.2 * rot_mult).max(1.4), (3.4 * rot_mult).max(1.1), 11.0)
                        } else if locked_idx.is_none()
                            && prio_idx.is_none()
                            && self.locked_enemy_id[slot].is_none()
                        {
                            if self.player_auto[slot] {
                                // Automatico (AI): sniffer variabile 0.1x..0.4x della velocità normale;
                                // se sta liberando un bersaglio già lockato dall'altro cannone, si sposta via più prontamente
                                let escaping_other_lock = other_locked_idx.is_some_and(|oi| {
                                    enemy_lock_score(
                                        aim_origin,
                                        aim_dir,
                                        &self.enemies[oi],
                                        scan_scale,
                                    )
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
                        } else if density_idx == Some(idx) {
                            // Sniffer densità: spostamento pronto verso la zona più densa
                            if self.player_auto[slot] {
                                let base_m = self.auto_sniffer_mult[slot].clamp(0.10, 0.40);
                                let m = base_m.max(0.35);
                                (3.2 * m * rot_mult, 2.4 * m * rot_mult, 6.0)
                            } else {
                                ((9.6 * rot_mult).max(1.8), (7.2 * rot_mult).max(1.4), 12.0)
                            }
                        } else if prio_idx.is_some() && !self.player_auto[slot] {
                            // Sniffer manuale su emergenza nel cerchio rosso: spostamento pronto
                            ((9.6 * rot_mult).max(1.8), (7.2 * rot_mult).max(1.4), 12.0)
                        } else {
                            // Inseguimento del bersaglio agganciato (x1..x10): prontezza sufficiente a
                            // centrare anche Caccia veloci in manovra o spline casuale
                            ((4.2 * rot_mult).max(1.4), (3.4 * rot_mult).max(1.1), 11.0)
                        };

                        // Compensazione anticipo (feed-forward `1 / gain`) sul bersaglio agganciato:
                        // annulla il ritardo a regime del controllore proporzionale così il mirino resta
                        // esattamente centrato sul bersaglio anche durante passaggi veloci.
                        let is_locked_tracking = sticky_tracking
                            || locked_idx == Some(idx)
                            || prio_idx == Some(idx)
                            || self.locked_enemy_id[slot] == Some(self.enemies[idx].id);
                        let lead_t: f32 = if is_locked_tracking {
                            (1.0_f32 / gain).clamp(0.0, 0.14)
                        } else {
                            0.0
                        };
                        let target_pos = self.enemies[idx].pos + self.enemies[idx].vel * lead_t;
                        let to_enemy =
                            (target_pos - self.effective_cannon_base(slot)).normalize_or_zero();
                        let desired_yaw = to_enemy.x.atan2(-to_enemy.z);
                        let desired_pitch = to_enemy
                            .y
                            .clamp(-1.0, 1.0)
                            .asin()
                            .clamp(min_pitch, max_pitch);

                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut pitch_err = desired_pitch - cur_pitch;

                        let next_yaw =
                            cur_yaw + step_toward_delta(&mut yaw_err, yaw_speed, gain, dt);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, pitch_speed, gain, dt))
                        .clamp(min_pitch, max_pitch);

                        // Ulteriore guardia: se la compensazione di anticipo porterebbe oltre il bordo,
                        // resta fermo entro il riquadro senza mai ruotare la visuale.
                        let allow_apply = if fps_edge_guard && !manual_aim_active[slot] {
                            let (max_yaw, max_pitch_up, max_pitch_down) =
                                self.camera.fps_pullback_cone_limits();
                            let dy = (next_yaw - self.camera.fps_view_yaw + std::f32::consts::PI)
                                .rem_euclid(std::f32::consts::TAU)
                                - std::f32::consts::PI;
                            let dp = next_pitch - self.camera.fps_view_pitch;
                            let margin = 0.92_f32;
                            (max_yaw <= 1e-3 || dy.abs() < max_yaw * margin)
                                && (max_pitch_up <= 1e-3 || dp < max_pitch_up * margin)
                                && (max_pitch_down <= 1e-3 || dp > -max_pitch_down * margin)
                        } else {
                            true
                        };

                        if allow_apply {
                            self.player.apply_cannon_aim_with_limits(
                                slot,
                                next_yaw,
                                next_pitch,
                                min_pitch,
                                max_pitch,
                                other_cannon_active,
                            );
                        }
                    }
                } else if use_auto_elev && !manual_pitch_active[slot] {
                    // Mentre il giocatore ruota solo in orizzontale (longitudine/azimut), adegua al volo
                    // l'alzo sul bersaglio rilevato nella fetta meridiana senza interferire con lo yaw manuale
                    if let Some(m_idx) = meridian_target_idx {
                        let to_enemy = (self.enemies[m_idx].pos - self.effective_cannon_base(slot))
                            .normalize_or_zero();
                        let desired_pitch = to_enemy
                            .y
                            .clamp(-1.0, 1.0)
                            .asin()
                            .clamp(min_pitch, max_pitch);
                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let mut pitch_err = desired_pitch - cur_pitch;
                        let pitch_speed = (7.2 * rot_mult).max(3.5);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, pitch_speed, 14.0, dt))
                        .clamp(min_pitch, max_pitch);
                        self.player.apply_cannon_aim_with_limits(
                            slot,
                            cur_yaw,
                            next_pitch,
                            min_pitch,
                            max_pitch,
                            other_cannon_active,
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
                            (other_enemy.pos - self.effective_cannon_base(slot)).normalize_or_zero();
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
                            0.30_f32.clamp(min_pitch, max_pitch)
                        } else {
                            cur_pitch.clamp(0.10_f32.max(min_pitch), max_pitch.min(0.65))
                        };
                        let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut pitch_err = desired_pitch - cur_pitch;
                        let next_yaw =
                            cur_yaw + step_toward_delta(&mut yaw_err, 3.2 * rot_mult, 8.0, dt);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, 2.4 * rot_mult, 8.0, dt))
                        .clamp(min_pitch, max_pitch);
                        self.player.apply_cannon_aim_with_limits(
                            slot,
                            next_yaw,
                            next_pitch,
                            min_pitch,
                            max_pitch,
                            other_cannon_active,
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
            let red_lock_delay_s = (self.player_red_lock_fire_delay_ms[slot]
                .min(RED_LOCK_FIRE_DELAY_MAX_MS) as f32)
                * 0.001;
            let mut ai_fired = false;
            if self.player_auto[slot] {
                if !allow_activity || lower_fire_blocked {
                    self.burst_remaining[slot] = 0;
                    self.red_lock_hold_id[slot] = None;
                    self.red_lock_hold_secs[slot] = 0.0;
                } else if !multishot_busy {
                    let ai_fire_idx = if let Some(p_idx) = prio_idx {
                        (locked_idx == Some(p_idx)).then_some(p_idx)
                    } else {
                        locked_idx
                    };
                    let mut ai_on_target = false;
                    if let Some(idx) = ai_fire_idx {
                        let cur_origin = self.effective_cannon_tip(slot);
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
                        if proj > 0.1 && perp <= aim_tol {
                            ai_on_target = true;
                            if self.red_lock_hold_id[slot] == Some(enemy.id) {
                                self.red_lock_hold_secs[slot] += dt;
                            } else {
                                self.red_lock_hold_id[slot] = Some(enemy.id);
                                self.red_lock_hold_secs[slot] = 0.0;
                            }
                            if self.red_lock_hold_secs[slot] >= red_lock_delay_s
                                && self.burst_remaining[slot] == 0
                                && self.fire_cooldown[slot] <= 0.0
                                && self.auto_fire_delay[slot] <= 0.0
                            {
                                fire_requested[slot] = true;
                                ai_fired = true;
                                let eff_laser_speed =
                                    self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX);
                                let travel_s = if self.laser_instant_hit {
                                    0.05
                                } else {
                                    (proj / eff_laser_speed).clamp(0.06, 0.45)
                                };
                                let rate_mult =
                                    if self.player_double_fire_rate[slot] { 0.5 } else { 1.0 };
                                self.auto_fire_delay[slot] = (travel_s + 0.06) * rate_mult;
                            }
                        }
                    }
                    if !ai_on_target {
                        self.red_lock_hold_id[slot] = None;
                        self.red_lock_hold_secs[slot] = 0.0;
                        if self.player_burst_count[slot] > 6 {
                            self.burst_remaining[slot] = 0;
                        }
                    }
                } else if self.player_burst_count[slot] > 6 {
                    let target_alive = self.multishot_target_id[slot]
                        .is_some_and(|tid| self.enemies.iter().any(|e| e.id == tid));
                    if !target_alive {
                        self.burst_remaining[slot] = 0;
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
                let cone_origin = self.effective_cannon_tip(slot);
                let cone_dir = self.player.cannon_dir(slot);
                let base = self.effective_cannon_base(slot);
                let has_in_cone = self.enemies.iter().any(|e| {
                    if enemy_lock_score(cone_origin, cone_dir, e, scan_scale).is_none() {
                        return false;
                    }
                    let v = (e.pos - base).normalize_or_zero();
                    let pitch = v.y.clamp(-1.0, 1.0).asin();
                    if pitch < min_pitch - 0.02 || pitch > max_pitch + 0.04 {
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

            if !fire_requested[slot] || manual_fire_just_pressed[slot] {
                self.burst_exhausted[slot] = false;
            }
            let in_multishot = self.is_multishot_active(slot);
            let mut req_counted = manual_fire_just_pressed[slot] || ai_fired;

            if in_multishot {
                let cone_origin = self.multishot_cone_origin[slot];
                let cone_dir = Self::dir_from_yaw_pitch(
                    self.multishot_cone_yaw[slot],
                    self.multishot_cone_pitch[slot],
                );
                let base = self.effective_cannon_base(slot);
                if self.burst_remaining[slot] > 0 {
                    // Durante l'eventuale raffica mantiene il cannone centrato sul bersaglio corrente
                    if let Some(cur_id) = self.multishot_target_id[slot] {
                        if let Some(enemy) = self.enemies.iter().find(|e| e.id == cur_id) {
                            let to_e = enemy.pos - base;
                            let eff_laser_speed =
                                self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX);
                            let lead_t = if self.laser_instant_hit {
                                0.0
                            } else {
                                (to_e.length() / eff_laser_speed).clamp(0.0, 0.55)
                            };
                            let aim_v = (enemy.pos + enemy.vel * lead_t - base).normalize_or_zero();
                            let desired_yaw = aim_v.x.atan2(-aim_v.z);
                            let desired_pitch = aim_v
                                .y
                                .clamp(-1.0, 1.0)
                                .asin()
                                .clamp(min_pitch, max_pitch);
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
                            .clamp(min_pitch, max_pitch);
                            self.player.apply_cannon_aim_with_limits(
                                slot,
                                next_yaw,
                                next_pitch,
                                min_pitch,
                                max_pitch,
                                other_cannon_active,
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
                                if pitch < min_pitch - 0.02 || pitch > max_pitch + 0.04 {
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
                                if pitch < min_pitch - 0.02 || pitch > max_pitch + 0.04 {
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
                        let eff_laser_speed =
                            self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX);
                        let ms_gain = 11.0_f32;
                        let ctrl_lead_t = (1.0_f32 / ms_gain).clamp(0.0, 0.14);
                        let flight_lead_t = if self.laser_instant_hit {
                            0.0
                        } else {
                            (to_e.length() / eff_laser_speed).clamp(0.0, 0.55)
                        };
                        let aim_target_pos = enemy.pos + enemy.vel * (ctrl_lead_t + flight_lead_t);
                        let aim_v = (aim_target_pos - base).normalize_or_zero();
                        let desired_yaw = aim_v.x.atan2(-aim_v.z);
                        let desired_pitch = aim_v
                            .y
                            .clamp(-1.0, 1.0)
                            .asin()
                            .clamp(min_pitch, max_pitch);
                        let cur_yaw = self.player.cannon_yaw(slot);
                        let cur_pitch = self.player.cannon_pitch(slot);
                        let mut yaw_err = (desired_yaw - cur_yaw + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        let mut pitch_err = desired_pitch - cur_pitch;
                        // Movimento fluido con compensazione di anticipo (1/gain) per centrare anche bersagli veloci
                        let ms_yaw_speed = (4.2 * rot_mult).max(1.4);
                        let ms_pitch_speed = (3.4 * rot_mult).max(1.1);
                        let next_yaw =
                            cur_yaw + step_toward_delta(&mut yaw_err, ms_yaw_speed, ms_gain, dt);
                        let next_pitch = (cur_pitch
                            + step_toward_delta(&mut pitch_err, ms_pitch_speed, ms_gain, dt))
                        .clamp(min_pitch, max_pitch);
                        self.player.apply_cannon_aim_with_limits(
                            slot,
                            next_yaw,
                            next_pitch,
                            min_pitch,
                            max_pitch,
                            other_cannon_active,
                        );

                        let cur_origin = self.effective_cannon_tip(slot);
                        let cur_dir = self.player.cannon_dir(slot);
                        let check_pos = enemy.pos + enemy.vel * flight_lead_t;
                        let to_target = check_pos - cur_origin;
                        let proj = to_target.dot(cur_dir);
                        let perp = (to_target - cur_dir * proj).length();
                        // Soglia allineata al cerchio rosso (#FF0000FF = enemy.radius)
                        let aim_tol = enemy.radius;
                        let cur_blocked = slot == 0
                            && self
                                .player
                                .lower_fire_upper_cannon_hit(self.player_enabled[1])
                                .is_some();
                        if proj > 0.1 && perp <= aim_tol && !cur_blocked {
                            self.locked_enemy_id[slot] = Some(enemy.id);
                            if self.red_lock_hold_id[slot] == Some(enemy.id) {
                                self.red_lock_hold_secs[slot] += dt;
                            } else {
                                self.red_lock_hold_id[slot] = Some(enemy.id);
                                self.red_lock_hold_secs[slot] = 0.0;
                            }
                            if self.red_lock_hold_secs[slot] >= red_lock_delay_s {
                                self.red_lock_hold_id[slot] = None;
                                self.red_lock_hold_secs[slot] = 0.0;
                                self.multishot_shot_ids[slot].push(enemy.id);
                                self.multishot_remaining[slot] -= 1;
                                self.burst_remaining[slot] =
                                    crate::state::sanitize_burst_count(self.player_burst_count[slot]);
                                self.fire_cooldown[slot] = 0.0;
                                if self.multishot_remaining[slot] == 0 && self.player_auto[slot] {
                                    let travel_s = if self.laser_instant_hit {
                                        0.05
                                    } else {
                                        (proj / eff_laser_speed).clamp(0.06, 0.45)
                                    };
                                    let rate_mult =
                                        if self.player_double_fire_rate[slot] { 0.5 } else { 1.0 };
                                    self.auto_fire_delay[slot] = (travel_s + 0.06) * rate_mult;
                                }
                            }
                        } else {
                            self.red_lock_hold_id[slot] = None;
                            self.red_lock_hold_secs[slot] = 0.0;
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
                    || if is_no_pyramid_mode(self.player_scan_scale[slot]) {
                        has_manual_hit_enemy_in_dome(
                            self.effective_cannon_tip(slot),
                            self.player.cannon_dir(slot),
                            &self.enemies,
                        )
                    } else {
                        has_centered_enemy_in_dome(
                            self.effective_cannon_tip(slot),
                            self.player.cannon_dir(slot),
                            &self.enemies,
                        )
                    };
                if fire_requested[slot]
                    && centered_ok
                    && self.burst_remaining[slot] == 0
                    && self.fire_cooldown[slot] <= 0.0
                    && ((multishot_count == 0 && self.player_burst_count[slot] <= 6)
                        || (self.player_burst_count[slot] > 6 && !self.burst_exhausted[slot])
                        || manual_fire_just_pressed[slot]
                        || ai_fired)
                {
                    req_counted = true;
                    self.burst_remaining[slot] =
                        crate::state::sanitize_burst_count(self.player_burst_count[slot]);
                }
            }

            if req_counted && self.match_phase != MatchPhase::Finished {
                self.player_fire_requests[slot] += 1;
            }

            // Rivaluta il vincolo di sicurezza dopo l'eventuale aggiornamento della mira
            let char_blocked = self.character_blocking_fire(slot).is_some();
            let fire_blocked = char_blocked
                || (slot == 0
                    && !self.camera.first_person
                    && self
                        .player
                        .lower_fire_upper_cannon_hit(self.player_enabled[1])
                        .is_some())
                || (!in_multishot
                    && self.player_fire_only_centered[slot]
                    && !if is_no_pyramid_mode(self.player_scan_scale[slot]) {
                        has_manual_hit_enemy_in_dome(
                            self.effective_cannon_tip(slot),
                            self.player.cannon_dir(slot),
                            &self.enemies,
                        )
                    } else {
                        has_centered_enemy_in_dome(
                            self.effective_cannon_tip(slot),
                            self.player.cannon_dir(slot),
                            &self.enemies,
                        )
                    });
            if char_blocked {
                if in_multishot {
                    self.cancel_multishot(slot);
                }
                self.burst_remaining[slot] = 0;
            }
            if !self.player_auto[slot]
                && !fire_requested[slot]
                && (!in_multishot || self.player_burst_count[slot] > 6)
            {
                if in_multishot {
                    self.cancel_multishot(slot);
                } else {
                    self.burst_remaining[slot] = 0;
                }
            }
            if fire_blocked && self.player_burst_count[slot] <= 6 {
                self.burst_remaining[slot] = 0;
            }

            if !fire_blocked
                && self.burst_remaining[slot] > 0
                && self.fire_cooldown[slot] <= 0.0
                && self.lasers.len() < MAX_CYLINDER_INSTANCES - 8
            {
                let spawn_origin = self.effective_cannon_tip(slot);
                let spawn_dir = self.player.cannon_dir(slot);
                let eff_laser_speed = self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX);
                let (shot_speed, shot_length) =
                    if self.camera.fps_is_pulled_back() && slot == fps_slot {
                        (eff_laser_speed, 1.35 + self.camera.fps_pullback * 0.045)
                    } else {
                        (eff_laser_speed, 1.35)
                    };
                let shot_ttl = (4.5_f32)
                    .max((self.camera.fps_pullback + DOME_RADIUS_XZ * 2.5) / shot_speed.max(1.0) + 0.5);
                // Il raggio laser esce sempre dritto lungo l'asse del cannone (non curva nel vuoto)
                self.lasers.push(LaserShot {
                    owner: slot as u8,
                    target_id: None,
                    pos: spawn_origin,
                    dir: spawn_dir,
                    speed: shot_speed,
                    length: shot_length,
                    ttl: shot_ttl,
                    from_outside_dome: dome_ellipsoid_norm(spawn_origin) > 1.0 + 1e-4,
                    instant_hit: self.laser_instant_hit,
                    visual_only: false,
                });
                // Mostra brevemente la mesh `cannone_rinculo` (canna arretrata + fiamma laser)
                let rate_mult = if self.player_double_fire_rate[slot] { 0.5 } else { 1.0 };
                self.cannon_recoil_timer[slot] = 0.065 * rate_mult;
                if self.camera.first_person && slot == fps_slot {
                    self.camera.fps_recoil_kick = 1.0;
                }
                let muzzle_fx = crate::state::spawn_muzzle_flash_and_smoke(
                    &mut self.rng,
                    spawn_origin,
                    spawn_dir,
                    self.player.scale,
                );
                self.particles.extend(muzzle_fx);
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
                if self.player_devices[slot] == ControlDevice::Joystick1
                    || (self.camera.first_person && slot == fps_slot)
                {
                    self.haptics
                        .trigger_laser(&self.haptics_options, self.player_shot_sound[slot]);
                }
                self.burst_remaining[slot] -= 1;
                if self.burst_remaining[slot] == 0 {
                    if self.player_burst_count[slot] > 6 {
                        self.burst_exhausted[slot] = true;
                    }
                    if self.multishot_remaining[slot] == 0 {
                        self.multishot_target_id[slot] = None;
                        self.multishot_shot_ids[slot].clear();
                    }
                }
                self.fire_cooldown[slot] = if self.burst_remaining[slot] > 0 {
                    0.085 * rate_mult
                } else if self.player_burst_count[slot] > 1 {
                    0.24 * rate_mult
                } else {
                    0.14 * rate_mult
                };
            }
        }

        // Mantiene la camera FPS sempre agganciata 1:1 al cannone selezionato (anche dopo Sniffer/AI/Multisparo)
        self.camera.sync_from_fps_cannon(&self.player);

        // Feedback DualSense LOCK: invia un micro-impulso tattile continuo ogni ~150 ms
        // finché un bersaglio è centrato sul raggio di tiro (cerchio rosso in x1..x4,
        // oppure cerchio magenta 2× in modalità Nessuna / Target), così si percepisce
        // al tatto che si può sparare anche senza guardare il mirino.
        let joy_slot = if self.camera.first_person && self.player_enabled[fps_slot] {
            Some(fps_slot)
        } else {
            (0..2).find(|&s| {
                self.player_enabled[s] && self.player_devices[s] == ControlDevice::Joystick1
            })
        };
        let cur_joy_centered = joy_slot.and_then(|s| {
            let sight_start = self.effective_cannon_tip(s);
            let beam_dir = self.player.cannon_dir(s);
            if is_no_pyramid_mode(self.player_scan_scale[s]) {
                // Cerchio magenta 2× (Nessuna / Target): qualunque nemico in cupola entro il raggio efficace manuale
                self.enemies
                    .iter()
                    .filter(|e| e.is_inside_dome())
                    .filter_map(|e| {
                        let to_e = e.pos - sight_start;
                        let proj = to_e.dot(beam_dir);
                        if proj <= 0.1 {
                            return None;
                        }
                        let perp = (to_e - beam_dir * proj).length();
                        (perp <= manual_effective_hit_radius(e.radius)).then_some((e.id, proj))
                    })
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(id, _)| id)
            } else {
                // Cerchio rosso (x1..x4): bersaglio agganciato centrato dal laser-mirino
                let lid = self.locked_enemy_id[s]?;
                let enemy = self.enemies.iter().find(|e| e.id == lid && e.is_inside_dome())?;
                let to_e = enemy.pos - sight_start;
                let proj = to_e.dot(beam_dir);
                let perp = (to_e - beam_dir * proj).length();
                (proj > 0.1 && perp <= enemy.radius).then_some(lid)
            }
        });
        if cur_joy_centered.is_some() {
            const LOCK_PULSE_INTERVAL_SECS: f32 = 0.15;
            if cur_joy_centered != self.prev_joy_locked_id || self.joy_lock_pulse_timer <= 0.0 {
                self.haptics.trigger_lock_acquired(&self.haptics_options);
                self.joy_lock_pulse_timer = LOCK_PULSE_INTERVAL_SECS;
            } else {
                self.joy_lock_pulse_timer = (self.joy_lock_pulse_timer - dt).max(0.0);
            }
        } else {
            self.joy_lock_pulse_timer = 0.0;
        }
        self.prev_joy_locked_id = cur_joy_centered;

        // Avanzamento dei raggi laser + collisione con nemici e con la mezza cupola
        let mut surviving_lasers = Vec::with_capacity(self.lasers.len());
        for mut laser in self.lasers.drain(..) {
            if laser.visual_only {
                laser.ttl -= dt;
                if laser.ttl > 0.0 {
                    surviving_lasers.push(laser);
                }
                continue;
            }
            if let Some(tid) = laser.target_id {
                if let Some(target) = self.enemies.iter().find(|e| e.id == tid && e.is_inside_dome()) {
                    let to_target = (target.pos - laser.pos).normalize_or_zero();
                    if to_target.length_squared() > 0.5 {
                        laser.dir = to_target;
                    }
                }
            }
            let prev_pos = laser.pos;
            let is_instant = laser.instant_hit;
            let dome_exit_instant = if is_instant && dome_ellipsoid_norm(prev_pos) <= 1.0 + 1e-4 {
                ray_hit_dome(prev_pos, laser.dir)
            } else {
                None
            };
            let step = if is_instant {
                dome_exit_instant
                    .map(|(t, _)| t + 0.08)
                    .unwrap_or_else(|| (prev_pos.length() + DOME_RADIUS_XZ * 2.0).max(120.0))
            } else {
                laser.speed * dt
            };
            let next_pos = prev_pos + laser.dir * step;
            let seg_end = if is_instant {
                next_pos
            } else {
                next_pos + laser.dir * (laser.length * 0.35)
            };
            laser.ttl -= dt;

            // 1. Impatto sul nemico (solo per bersagli entrati dentro la cupola esterna)
            let is_manual_no_lock = !is_character_laser_owner(laser.owner)
                && is_no_pyramid_mode(self.player_scan_scale[(laser.owner as usize).min(1)]);
            let mut hit_enemy_idx = None;
            let mut best_hit_t = f32::INFINITY;
            for (idx, enemy) in self.enemies.iter().enumerate() {
                if !enemy.is_inside_dome() {
                    continue;
                }
                let hit_r = if is_manual_no_lock {
                    manual_effective_hit_radius(enemy.radius)
                } else {
                    (enemy.radius + 0.50).max(ENEMY_HIT_RADIUS)
                };
                if segment_hits_sphere(prev_pos, seg_end, enemy.pos, hit_r) {
                    if is_instant {
                        let proj_t = (enemy.pos - prev_pos).dot(laser.dir).max(0.0);
                        if proj_t < best_hit_t {
                            best_hit_t = proj_t;
                            hit_enemy_idx = Some(idx);
                        }
                    } else {
                        hit_enemy_idx = Some(idx);
                        break;
                    }
                }
            }
            if is_instant {
                let beam_len = if let Some(idx) = hit_enemy_idx {
                    (self.enemies[idx].pos - prev_pos).dot(laser.dir).max(0.5)
                } else {
                    dome_exit_instant
                        .map(|(t, _)| t)
                        .unwrap_or_else(|| step.min(120.0))
                        .max(0.5)
                };
                if surviving_lasers.len() < MAX_CYLINDER_INSTANCES - 8 {
                    surviving_lasers.push(LaserShot {
                        owner: laser.owner,
                        target_id: None,
                        pos: prev_pos,
                        dir: laser.dir,
                        speed: 0.0,
                        length: beam_len,
                        ttl: 0.065,
                        from_outside_dome: laser.from_outside_dome,
                        instant_hit: false,
                        visual_only: true,
                    });
                }
            }
            if let Some(idx) = hit_enemy_idx {
                let laser_char_kind = character_kind_from_laser_owner(laser.owner);
                if laser_char_kind.is_none() && self.match_phase != MatchPhase::Finished {
                    let owner = (laser.owner as usize).min(1);
                    self.player_hits[owner] += 1;
                }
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
                    if laser_char_kind.is_none() {
                        let owner_slot = (laser.owner as usize).min(1);
                        let hit_scale =
                            if self.player_devices[owner_slot] == ControlDevice::Joystick1 {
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
                    }
                    let sparks =
                        spawn_disintegration_burst(&mut self.rng, hit_pos, [1.0, 0.86, 0.35], 5);
                    self.particles.extend(sparks);
                    if laser_char_kind.is_some() {
                        continue;
                    }
                } else {
                    // Ultimo colpo: bersaglio abbattuto e aggiornamento conteggi/punteggi
                    let enemy = self.enemies.remove(idx);
                    if self.match_phase != MatchPhase::Finished {
                        self.enemies_shot_down += 1;
                        if let Some(ch_kind) = laser_char_kind {
                            let st = &mut self.character_stats[ch_kind.index()];
                            st.kills += 1;
                            if enemy.kind == EnemyKind::Heavy {
                                st.heavies_killed += 1;
                            }
                        } else {
                            let owner = (laser.owner as usize).min(1);
                            self.player_scores[owner] += enemy.value;
                            self.player_kills[owner] += 1;
                        }
                    }
                    // Modula il volume dell'abbattimento in funzione della distanza dalla torretta:
                    // 100% vicino alla cupola interna (4.5 m) -> ~22% sul bordo esterno (45 m)
                    self.audio.play(
                        SoundEffect::EnemyShotDown(enemy.kind),
                        self.audio_enabled && self.audio_hit_enabled,
                        self.audio_volume_pct * dist_gain,
                    );
                    if laser_char_kind.is_none() {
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
                    }
                    let burst = spawn_disintegration_burst(
                        &mut self.rng,
                        enemy.pos,
                        enemy.kind.explosion_rgb(),
                        14,
                    );
                    self.particles.extend(burst);
                    if laser_char_kind.is_none() {
                        let owner_slot = (laser.owner as usize).min(1);
                        if self.burst_remaining[owner_slot] > 0
                            && (self.player_burst_count[owner_slot] <= 6
                                || self.multishot_remaining[owner_slot] > 0
                                || self.player_auto[owner_slot])
                        {
                            self.burst_remaining[owner_slot] = 0;
                            if self.multishot_remaining[owner_slot] == 0 {
                                self.multishot_target_id[owner_slot] = None;
                                self.multishot_shot_ids[owner_slot].clear();
                            }
                        }
                    }
                }
                continue;
            }

            if is_instant {
                if self.match_phase != MatchPhase::Finished && !is_character_laser_owner(laser.owner) {
                    let owner = (laser.owner as usize).min(1);
                    self.player_misses[owner] += 1;
                }
                if !laser.from_outside_dome {
                    if let Some((_, hit_pos)) = dome_exit_instant {
                        if self.dome_hits.len() >= MAX_DOT_INSTANCES / 2 {
                            self.dome_hits.remove(0);
                        }
                        self.dome_hits.push(DomeHitDot {
                            pos: hit_pos,
                            ttl: 2.5,
                            max_ttl: 2.5,
                        });
                    }
                }
                continue;
            }

            // 2. Impatto sulla mezza cupola esterna in uscita (colpo a vuoto):
            // se il laser parte da fuori cupola (es. 1ª persona arretrata), attraversa la parete di ingresso
            // senza fermarsi e impatta solo uscendo dalla parete opposta una volta entrato.
            let hit_dome = if dome_ellipsoid_norm(prev_pos) <= 1.0 + 1e-4 {
                ray_hit_dome(prev_pos, laser.dir).filter(|(t, _)| *t <= step + 0.08)
            } else {
                None
            };
            if let Some((_, hit_pos)) = hit_dome {
                if self.match_phase != MatchPhase::Finished && !is_character_laser_owner(laser.owner) {
                    let owner = (laser.owner as usize).min(1);
                    self.player_misses[owner] += 1;
                }
                if !laser.from_outside_dome {
                    if self.dome_hits.len() >= MAX_DOT_INSTANCES / 2 {
                        self.dome_hits.remove(0);
                    }
                    self.dome_hits.push(DomeHitDot {
                        pos: hit_pos,
                        ttl: 2.5,
                        max_ttl: 2.5,
                    });
                }
                continue;
            }

            laser.pos = next_pos;
            if laser.ttl > 0.0 && laser.pos.y > -0.05 {
                surviving_lasers.push(laser);
            } else if self.match_phase != MatchPhase::Finished && !is_character_laser_owner(laser.owner) {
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
            let dome_trajectory_pct = self.enemy_options.dome_trajectory_pct(enemy.kind);
            let dome_random_spline = self.enemy_options.dome_random_spline_enabled(enemy.kind);
            match step_enemy_flight(
                &mut enemy,
                player_center,
                enemy_speed_mult,
                dt,
                allow_heavy_entry,
                front_extent,
                dome_trajectory_pct,
                dome_random_spline,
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
        self.striker_gunfire.update(
            dt,
            &self.enemies,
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

        if self.interstellar_travel {
            let speed_norm = (self.interstellar_speed / 100.0).clamp(0.0, 1.0);
            let base_speed = (6.0 + speed_norm * 240.0) * 2.0;

            if self.interstellar_asteroids_enabled {
                self.interstellar_asteroid_spawn_timer -= dt;
            if self.interstellar_asteroid_spawn_timer <= 0.0
                && self.interstellar_asteroids.len() < 14
            {
                self.interstellar_asteroid_spawn_timer = self.rng.range_f32(1.2, 3.2);
                let slow_factor = self.rng.range_f32(5.0, 10.0);
                let speed = base_speed / slow_factor;
                let radius = self.rng.range_f32(1.4, 5.5);

                // Alcuni asteroidi puntano vicino al centro per poter collidere con la cupola esterna
                let angle = self.rng.range_f32(0.0, std::f32::consts::TAU);
                let radial = if self.rng.range_f32(0.0, 1.0) < 0.35 {
                    self.rng.range_f32(0.0, DOME_RADIUS_XZ * 0.85)
                } else {
                    self.rng.range_f32(DOME_RADIUS_XZ * 0.85, 220.0)
                };
                let lx = angle.cos() * radial;
                let ly = angle.sin() * radial * 0.72 + 25.0;
                let pos = Vec3::new(lx, ly, -420.0);
                let vel = Vec3::new(0.0, 0.0, speed);
                let gray = self.rng.range_f32(0.10, 0.50);
                let color = [gray, gray, gray, 1.0];
                let rot_speed = self.rng.range_f32(-1.6, 1.6);
                let shape_kind = if self.interstellar_geometric_asteroids {
                    (self.rng.range_f32(0.0, 6.0) as u8).min(5)
                } else if self.rng.range_f32(0.0, 1.0) < 0.5 {
                    4
                } else {
                    5
                };
                self.interstellar_asteroids.push(InterstellarAsteroid {
                    pos,
                    vel,
                    radius,
                    color,
                    rot_angle: self.rng.range_f32(0.0, std::f32::consts::TAU),
                    rot_speed,
                    shape_kind,
                    collided_dome: false,
                    dome_hit_pos: None,
                });
            }

            for ast in &mut self.interstellar_asteroids {
                ast.pos += ast.vel * dt;
                ast.rot_angle += ast.rot_speed * dt;
                if !ast.collided_dome
                    && ast.pos.y >= -ast.radius
                    && dome_ellipsoid_norm(ast.pos) <= 1.0 + (ast.radius / DOME_RADIUS_XZ)
                {
                    let (hit_pos, normal) = crate::state::project_pos_onto_dome(ast.pos);
                    ast.collided_dome = true;
                    ast.dome_hit_pos = Some(hit_pos);

                    let burst = crate::state::spawn_asteroid_dome_explosion(
                        &mut self.rng,
                        hit_pos,
                        normal,
                        ast.radius,
                    );
                    self.particles.extend(burst);

                    if self.dome_hits.len() >= MAX_DOT_INSTANCES / 2 {
                        self.dome_hits.remove(0);
                    }
                    self.dome_hits.push(DomeHitDot {
                        pos: hit_pos,
                        ttl: 1.8,
                        max_ttl: 1.8,
                    });

                    let intensity = ((ast.radius - 1.4) / (5.5 - 1.4)).clamp(0.0, 1.0);
                    self.audio.play(
                        SoundEffect::AsteroidImpact { intensity },
                        self.audio_enabled && (self.audio_hit_enabled || self.audio_barrier_enabled),
                        self.audio_volume_pct,
                    );
                    self.outer_dome_flicker_timer = 1.0;
                }
            }
            self.interstellar_asteroids
                .retain(|a| !a.collided_dome && a.pos.z < 460.0);
            } else if !self.interstellar_asteroids.is_empty() {
                self.interstellar_asteroids.clear();
            }
        } else if !self.interstellar_asteroids.is_empty() {
            self.interstellar_asteroids.clear();
        }

        if self.outer_dome_flicker_timer > 0.0 {
            self.outer_dome_flicker_timer = (self.outer_dome_flicker_timer - dt).max(0.0);
            let decay = self.outer_dome_flicker_timer.clamp(0.0, 1.0);
            let min_a = if self.show_outer_dome { 0.02 } else { 0.008 };
            let max_a = (0.28 * (0.35 + 0.65 * decay)).max(min_a + 0.01);
            self.outer_dome_flicker_alpha = self.rng.range_f32(min_a, max_a);
        } else {
            self.outer_dome_flicker_alpha = 14.0 / 255.0;
        }

        if self.character_options.iter().any(|o| o.visible) {
            let mut cannon_rays = Vec::with_capacity(2);
            for slot in 0..2 {
                let active =
                    self.player_enabled[slot] && (!self.camera.first_person || slot == fps_slot);
                if active {
                    cannon_rays.push((self.effective_cannon_tip(slot), self.player.cannon_dir(slot)));
                }
            }
            let eff_laser_speed = self.laser_speed.clamp(LASER_SPEED_MIN, LASER_SPEED_MAX);
            let pachul_shots = update_characters_with_laser_speed(
                &mut self.characters,
                &self.character_options,
                dt,
                &self.enemies,
                &cannon_rays,
                &mut self.rng,
                if self.laser_instant_hit {
                    None
                } else {
                    Some(eff_laser_speed)
                },
            );
            for req in pachul_shots {
                if self.lasers.len() >= MAX_CYLINDER_INSTANCES - 8 {
                    break;
                }
                let char_ttl =
                    (4.5_f32).max(DOME_RADIUS_XZ * 2.5 / eff_laser_speed.max(1.0) + 0.5);
                self.lasers.push(LaserShot {
                    owner: character_laser_owner(req.shooter),
                    target_id: if self.laser_instant_hit {
                        Some(req.target_id)
                    } else {
                        None
                    },
                    pos: req.origin,
                    dir: req.dir,
                    speed: eff_laser_speed,
                    length: 1.45,
                    ttl: char_ttl,
                    from_outside_dome: dome_ellipsoid_norm(req.origin) > 1.0 + 1e-4,
                    instant_hit: self.laser_instant_hit,
                    visual_only: false,
                });
                if self.match_phase != MatchPhase::Finished {
                    self.character_stats[req.shooter.index()].shots_fired += 1;
                }
                self.audio.play(
                    SoundEffect::LaserBurst {
                        sound: ShotSound::Plasma,
                        owner: PACHUL_LASER_OWNER,
                    },
                    self.audio_enabled && self.audio_laser_enabled,
                    self.audio_volume_pct * 0.75,
                );
            }
        }

        (pad_connected, (lx, ly), (rx, ry))
    }
}
