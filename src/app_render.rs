//! Rendering 3D + HUD per frame (`App::render`).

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
    pub(crate) fn render(&mut self) {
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

        let modal_open = self.has_modal_open();
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };

        let aspect = gpu.game_config.width as f32 / gpu.game_config.height.max(1) as f32;
        let any_character_visible = self.character_options.iter().any(|o| o.visible);
        let followed_char = if self.pachul_camera_follow
            && any_character_visible
            && !self.camera.first_person
        {
            self.characters
                .iter()
                .find(|ch| {
                    ch.kind == self.camera_follow_character
                        && self.character_options[ch.kind.index()].visible
                })
                .or_else(|| {
                    self.characters
                        .iter()
                        .find(|ch| self.character_options[ch.kind.index()].visible)
                })
        } else {
            None
        };
        if let Some(ch) = followed_char {
            let opts = self.character_options[ch.kind.index()];
            if opts.lock_camera_face {
                // 0° = camera frontale davanti alla faccia del personaggio; ruota il mondo seguendo `ch.yaw`
                self.camera.yaw = (ch.yaw
                    + std::f32::consts::PI
                    + opts.camera_face_angle_deg.clamp(-180.0, 180.0).to_radians())
                .rem_euclid(std::f32::consts::TAU);
            }
        }
        let (mut eye_raw, mut target_local) = self.camera.eye_and_target(&self.player);
        if let Some(ch) = followed_char {
            let char_scale = self.character_options[ch.kind.index()].scale;
            let char_target = Vec3::new(
                ch.pos.x,
                ch.kind.camera_focus_y() * char_scale,
                ch.pos.z,
            );
            let delta = char_target - target_local;
            target_local += delta;
            eye_raw += delta;
        }
        let route_elapsed = self.app_start_instant.elapsed().as_secs_f32();
        let route_yaw_d = self.interstellar_dest_yaw;
        let route_pitch_d = self.interstellar_dest_pitch;
        let route_dest_dir = Vec3::new(
            route_pitch_d.cos() * route_yaw_d.sin(),
            route_pitch_d.sin(),
            -route_pitch_d.cos() * route_yaw_d.cos(),
        )
        .normalize_or_zero();
        let route_up_ref = if route_dest_dir.y.abs() > 0.92 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let route_dest_right = route_dest_dir.cross(route_up_ref).normalize_or_zero();
        let route_dest_up = route_dest_right.cross(route_dest_dir).normalize_or_zero();
        let route_dest_pos = route_dest_dir * 260.0;
        let route_p_start = -route_dest_dir * 72.0;
        let route_raw_curve = |t: f32| -> Vec3 {
            let env = (t * std::f32::consts::PI).sin();
            let bend_h = ((t * std::f32::consts::PI * 1.35 + route_elapsed * 0.28).sin() * 48.0
                + (t * std::f32::consts::PI * 2.15 - route_elapsed * 0.18).cos() * 18.0)
                * env;
            let bend_v = (t * std::f32::consts::PI * 0.85 - route_elapsed * 0.16).cos() * 28.0 * env
                + (t * std::f32::consts::PI * 1.15 + route_elapsed * 0.11).sin() * 11.0 * env;
            route_p_start.lerp(route_dest_pos, t)
                + route_dest_right * bend_h
                + route_dest_up * bend_v
        };
        let route_t_c = 72.0 / (72.0 + 260.0);
        let route_c_tc = route_raw_curve(route_t_c);
        let route_base_curve = |t: f32| -> Vec3 {
            route_raw_curve(t) - route_c_tc * (1.0 - t * t * t)
        };
        let route_cross = |t: f32| -> (Vec3, Vec3, f32) {
            let dt = 0.015;
            let tang = (route_base_curve((t + dt).min(1.0))
                - route_base_curve((t - dt).max(0.0)))
            .normalize_or_zero();
            let up_r = if tang.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
            let h_right = tang.cross(up_r).normalize_or_zero();
            let l_up = h_right.cross(tang).normalize_or_zero();
            let half_w = 6.3 + 61.7 * (1.0 - t).powf(1.15);
            let env = (t * std::f32::consts::PI).sin();
            // Pendenza laterale della strada limitata entro ±3 metri sul bordo
            let bank_m = ((t * std::f32::consts::PI * 1.50 + route_elapsed * 0.22).sin() * 2.2
                + (t * std::f32::consts::PI * 0.90 - route_elapsed * 0.14).cos() * 0.8)
                * env;
            let lat_dir = (h_right * half_w + l_up * bank_m).normalize_or_zero();
            (tang, lat_dir, half_w)
        };
        // Proiezione dei punti estremi del piano (±62 m scalati N/S e O/E) sulla strada
        let ref_ns_dist = 62.0 * (self.interstellar_ref_ns_pct.clamp(10.0, 100.0) / 100.0);
        let ref_we_dist = 62.0 * (self.interstellar_ref_we_pct.clamp(10.0, 100.0) / 100.0);
        let dt_plane = ref_ns_dist / (72.0 + 260.0);
        let route_t_south = (route_t_c - dt_plane).max(0.0);
        let route_t_north = (route_t_c + dt_plane).min(1.0);
        let p_south = route_base_curve(route_t_south);
        let p_north = route_base_curve(route_t_north);
        let (_tang_tc, lat_tc, _hw_tc) = route_cross(route_t_c);
        let p_west = route_base_curve(route_t_c) - lat_tc * ref_we_dist;
        let p_east = route_base_curve(route_t_c) + lat_tc * ref_we_dist;
        let route_plane_fwd = (p_north - p_south).normalize_or_zero();
        let route_v_lat = (p_east - p_west).normalize_or_zero();
        let route_plane_up = route_v_lat.cross(route_plane_fwd).normalize_or_zero();
        let route_plane_right = route_plane_fwd.cross(route_plane_up).normalize_or_zero();
        let route_plane_rot =
            glam::Mat3::from_cols(route_plane_right, route_plane_up, -route_plane_fwd);

        let road_plane_rot = if self.interstellar_travel && self.interstellar_ship_align {
            route_plane_rot
        } else {
            glam::Mat3::IDENTITY
        };
        let road_inv_rot = road_plane_rot.transpose();

        let (eye_world, target_world) = if self.camera.first_person {
            (road_plane_rot * eye_raw, road_plane_rot * target_local)
        } else {
            let tw = road_plane_rot * target_local;
            (eye_raw - target_local + tw, tw)
        };
        let forward_dir = (target_world - eye_world).normalize();
        let up_world = if self.camera.first_person {
            let (_, _, fps_up) = self.camera.fps_eye_and_basis(&self.player);
            road_plane_rot * fps_up
        } else if forward_dir.y.abs() > 0.99 {
            Vec3::new(self.camera.yaw.sin(), 0.0, -self.camera.yaw.cos())
        } else {
            Vec3::Y
        };
        let mut view_world = Mat4::look_at_rh(eye_world, target_world, up_world);
        if self.camera.roll.abs() > 1e-5 {
            view_world = Mat4::from_axis_angle(Vec3::Z, self.camera.roll) * view_world;
        }
        let view = view_world * Mat4::from_mat3(road_plane_rot);
        let eye = road_inv_rot * eye_world;
        let eye_dist = eye_world.length();
        // Sfera universo: raggio base 100 m (diametro 200 m = 2x piano 100×100 m), si allarga automaticamente con lo zoom
        let universe_radius = UNIVERSE_BASE_RADIUS.max(eye_dist + 45.0);
        let far_plane = (universe_radius * 2.6 + 100.0).max(500.0);
        let mut proj = Mat4::perspective_rh(
            self.camera.fov_deg().to_radians(),
            aspect,
            0.05,
            far_plane,
        );
        if !self.camera.first_person {
            // Sposta il centro scena (torretta, griglia, terreni) nella finestra GPU (default [0.0, 0.18], regolabile con □ + Stick SX)
            proj = Mat4::from_translation(Vec3::new(
                self.camera.screen_offset[0],
                self.camera.screen_offset[1],
                0.0,
            )) * proj;
        }
        let universe_view_proj = proj * view_world;
        let view_proj = proj * view;

        let sky_params = [
            self.universe_time,
            if self.universe_twinkle { 1.0 } else { 0.0 },
            self.universe_seed,
            if self.ground_terrain == 4 {
                (self.ground_glass_alpha_pct / 100.0).clamp(0.01, 0.70)
            } else {
                1.0
            },
        ];
        let universe_cam_uniform = CameraUniform {
            view_proj: universe_view_proj.to_cols_array_2d(),
            camera_pos: [
                eye_world.x,
                eye_world.y,
                eye_world.z,
                if self.depth_lighting_fog { 1.0 } else { 0.0 },
            ],
            sky_params,
        };
        gpu.queue.write_buffer(
            &gpu.universe_camera_buffer,
            0,
            bytemuck::cast_slice(&[universe_cam_uniform]),
        );

        let cam_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_pos: [
                eye.x,
                eye.y,
                eye.z,
                if self.depth_lighting_fog { 1.0 } else { 0.0 },
            ],
            sky_params,
        };
        gpu.queue
            .write_buffer(&gpu.camera_buffer, 0, bytemuck::cast_slice(&[cam_uniform]));

        // Cannocchiale ottico circolare 1ª persona (solo quando opzione attiva e cannone arretrato):
        // dimensione piena (senza riduzione) con viewport quadrato mascherato a cerchio,
        // posizionato a destra vicino alla minimappa senza mai sovrapporsi ad essa.
        let mut scope_viewport: Option<(u32, u32, u32, u32)> = None;
        let mut scope_view_proj: Option<Mat4> = None;
        if self.camera.fps_scope_visible()
            && gpu.game_config.width >= 320
            && gpu.game_config.height >= 240
        {
            let phys_w = gpu.game_config.width as f32;
            let phys_h = gpu.game_config.height as f32;
            let dpi = (gpu.game_window.scale_factor() as f32).max(1.0);
            let margin_x = (14.0 * dpi).max(12.0);
            let margin_bottom = (30.0 * dpi).max(24.0);
            let gap = 12.0 * dpi;
            let diameter = (phys_w * 0.25)
                .min(phys_h * 0.36)
                .clamp((160.0 * dpi).min(phys_w * 0.42), phys_w * 0.42);
            let minimap_px = 320.0 * dpi;
            let (vx, vy) = if self.show_minimap {
                let left_of_map = phys_w - margin_x - minimap_px - gap - diameter;
                if left_of_map >= margin_x {
                    // Affiancato subito a sinistra della minimappa, allineato sul bordo inferiore
                    (left_of_map, (phys_h - diameter - margin_bottom).max(margin_x))
                } else {
                    // Finestra molto stretta: impilato subito sopra la minimappa sul bordo destro
                    let above_map =
                        (phys_h - margin_bottom - minimap_px - gap - diameter).max(margin_x);
                    ((phys_w - margin_x - diameter).max(margin_x), above_map)
                }
            } else {
                // Senza minimappa: ancorato in basso a destra
                (
                    (phys_w - margin_x - diameter).max(margin_x),
                    (phys_h - diameter - margin_bottom).max(margin_x),
                )
            };
            let vxi = vx.round() as u32;
            let vyi = vy.round() as u32;
            let max_side = gpu
                .game_config
                .width
                .saturating_sub(vxi)
                .min(gpu.game_config.height.saturating_sub(vyi));
            let side = (diameter.round() as u32).min(max_side);
            let vwi = side;
            let vhi = side;
            if vwi >= 64 && vhi >= 64 {
                let (scope_eye_local, scope_fwd_local, scope_up_local) =
                    self.camera.fps_scope_eye_and_basis(&self.player);
                let scope_eye_world = road_plane_rot * scope_eye_local;
                let scope_target_world =
                    road_plane_rot * (scope_eye_local + scope_fwd_local * 50.0);
                let scope_up_world = road_plane_rot * scope_up_local;
                let scope_view_world =
                    Mat4::look_at_rh(scope_eye_world, scope_target_world, scope_up_world);
                let scope_view = scope_view_world * Mat4::from_mat3(road_plane_rot);
                let scope_aspect = vwi as f32 / vhi.max(1) as f32;
                let scope_proj = Mat4::perspective_rh(
                    self.camera.fps_scope_fov_deg().to_radians(),
                    scope_aspect,
                    0.15,
                    far_plane,
                );
                let s_uni_vp = scope_proj * scope_view_world;
                let s_vp = scope_proj * scope_view;
                let scope_uni_uniform = CameraUniform {
                    view_proj: s_uni_vp.to_cols_array_2d(),
                    camera_pos: [
                        scope_eye_world.x,
                        scope_eye_world.y,
                        scope_eye_world.z,
                        if self.depth_lighting_fog { 1.0 } else { 0.0 },
                    ],
                    sky_params,
                };
                let scope_cam_uniform = CameraUniform {
                    view_proj: s_vp.to_cols_array_2d(),
                    camera_pos: [
                        scope_eye_local.x,
                        scope_eye_local.y,
                        scope_eye_local.z,
                        if self.depth_lighting_fog { 1.0 } else { 0.0 },
                    ],
                    sky_params,
                };
                gpu.queue.write_buffer(
                    &gpu.scope_universe_camera_buffer,
                    0,
                    bytemuck::cast_slice(&[scope_uni_uniform]),
                );
                gpu.queue.write_buffer(
                    &gpu.scope_camera_buffer,
                    0,
                    bytemuck::cast_slice(&[scope_cam_uniform]),
                );
                if !self.show_universe {
                    // Sfondo opaco personalizzato nel riquadro cannocchiale quando la sfera universo è disattiva
                    let bg_lin = crate::state::srgb_u8_to_linear_rgb(self.bg_color_no_universe);
                    let bg_inst = SphereInstance {
                        pos_and_radius: [0.0, 0.0, 0.0, universe_radius],
                        color: [bg_lin[0], bg_lin[1], bg_lin[2], 1.0],
                        yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
                    };
                    gpu.queue.write_buffer(
                        &gpu.universe_sphere_instance_buffer,
                        0,
                        bytemuck::cast_slice(&[bg_inst]),
                    );
                }
                scope_viewport = Some((vxi, vyi, vwi, vhi));
                scope_view_proj = Some(s_vp);
            }
        }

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
        let fps_slot = self.camera.fps_slot();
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
        } else if self.player_enabled[fps_slot] {
            // Modalità First Person Shoot: mostra solo il cannone selezionato (G1 o G2)
            // mantenendo fermo il corpo del cannone come in 3ª persona (arretra solo la canna
            // tramite la mesh `cannone_rinculo`), senza visualizzare mai la torretta centrale.
            let nose_alpha = (self.nose_alpha_pct / 100.0).clamp(0.1, 1.0);
            let dir = self.player.cannon_dir(fps_slot);
            let base = self.camera.effective_cannon_base(&self.player, fps_slot);
            if self.use_turret_mesh {
                let mesh_scale = self.player.turret_mesh_scale();
                let (turret_rgb, turret_shade) = if self.turret_dark_color {
                    ([0.32, 0.35, 0.40], 1.0_f32)
                } else {
                    ([1.0, 1.0, 1.0], 2.0_f32)
                };
                let is_recoiling = self.cannon_recoil_timer[fps_slot] > 0.0;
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
                        self.player.cannon_yaw(fps_slot),
                        0.0,
                        if is_recoiling { 3.0 } else { turret_shade },
                        self.player.cannon_pitch(fps_slot),
                    ],
                };
                if is_recoiling {
                    cannon_recoil_mesh_instances.push(inst);
                } else {
                    cannon_mesh_instances.push(inst);
                }
            } else {
                let nose_radius = self.player.nose_radius();
                let front_len = self.player.nose_front_len();
                let cone_len = front_len * 0.2;
                let recoil_frac = (self.cannon_recoil_timer[fps_slot] / 0.065).clamp(0.0, 1.0);
                let recoil_shift = recoil_frac * 0.14 * front_len;
                let start = base;
                let body_end = base + dir * (front_len - cone_len);
                let barrel_start = body_end - dir * recoil_shift;
                let tip = base + dir * (front_len - recoil_shift);
                let body_col = if fps_slot == 0 {
                    [1.0, 0.45, 0.15, nose_alpha]
                } else {
                    [0.16, 0.72, 0.94, nose_alpha]
                };
                cyl_instances.push(CylinderInstance {
                    start_and_radius: [start.x, start.y, start.z, nose_radius],
                    end_and_pad: [body_end.x, body_end.y, body_end.z, nose_radius],
                    color: body_col,
                });
                open_cyl_count = cyl_instances.len();
                cyl_instances.push(CylinderInstance {
                    start_and_radius: [barrel_start.x, barrel_start.y, barrel_start.z, nose_radius],
                    end_and_pad: [tip.x, tip.y, tip.z, nose_radius * 0.45],
                    color: [0.18, 0.20, 0.24, nose_alpha],
                });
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
                let cannon_tip = self.camera.effective_cannon_tip(&self.player, slot);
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
        let mut pyramid_hex_fill_verts: Vec<LineVertex> = Vec::new();
        let mut pyramid_outline_verts: Vec<LineVertex> = Vec::new();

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
            &self.camera,
            &self.enemies,
            self.player_scan_scale,
            self.player_auto,
            self.locked_enemy_id,
            self.sniffer_ignored_id,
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
                (self.camera.effective_cannon_tip(&self.player, slot), self.player.cannon_dir(slot))
            };
            let scan_scale = self
                .camera
                .effective_scan_scale(slot, self.player_scan_scale[slot]);
            if scan_scale <= 0.0 {
                continue;
            }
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
            let base = self.camera.effective_cannon_base(&self.player, slot);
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
                        let min_pitch = self.camera.effective_min_pitch(slot);
                        pitch >= min_pitch - 0.02 && pitch <= max_pitch + 0.04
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
            let sight_start = self.camera.effective_cannon_tip(&self.player, slot);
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
            let scan_scale = self
                .camera
                .effective_scan_scale(slot, self.player_scan_scale[slot]);
            let slot_locked = locked_idx[slot];
            let dome_hit = ray_hit_dome(cone_origin, cone_dir);
            let beam_dome_hit = if multishot_active[slot] {
                ray_hit_dome(sight_start, beam_dir)
            } else {
                dome_hit
            };
            crosshair_world_pos[slot] = beam_dome_hit.map(|(_, hp)| hp);

            // Visibilità del cono/piramide controllata da "Area intercettazione" (> 0) e "Nascondi piramide",
            // con luminosità modulata in base alla distanza del bersaglio più vicino nel cono
            if scan_scale > 0.0 && !self.hide_scan_on_lock {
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
                    &mut pyramid_hex_fill_verts,
                    &mut pyramid_outline_verts,
                );
                if self.show_scan_tunnel {
                    let tunnel_max_dist = dome_hit.map(|(t, _)| t).unwrap_or(45.0);
                    append_scan_tunnel_frames(
                        cone_origin,
                        cone_dir,
                        tunnel_max_dist,
                        s_col,
                        scan_scale,
                        &mut pyramid_outline_verts,
                    );
                }
            }
            if scan_scale > 0.0 && sight_active[slot] && self.show_scan_target_slice {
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
            } else if scan_scale == 0.0 {
                // Modalità "Nessuna" o "Target" (senza piramide): evidenzia con un cerchio magenta
                // la zona efficace 2× d'impatto; in modalità Target mostra il bersaglio mantenuto in mira.
                let sticky_idx = if self.player_scan_scale[slot] == SCAN_SCALE_TARGET_MODE {
                    self.sticky_target_id[slot].and_then(|tid| {
                        self.enemies
                            .iter()
                            .position(|e| e.id == tid && e.is_inside_dome())
                    })
                } else {
                    None
                };
                let mut manual_hit: Option<(usize, f32)> = sticky_idx.map(|idx| (idx, 0.0));
                if manual_hit.is_none() {
                    for (idx, enemy) in self.enemies.iter().enumerate() {
                        if !enemy.is_inside_dome() {
                            continue;
                        }
                        let to_e = enemy.pos - sight_start;
                        let proj = to_e.dot(beam_dir);
                        if proj <= 0.1 {
                            continue;
                        }
                        let perp = (to_e - beam_dir * proj).length();
                        let eff_hit_r = if self.player_scan_scale[slot] == SCAN_SCALE_TARGET_MODE {
                            target_capture_radius(enemy.radius)
                        } else {
                            manual_effective_hit_radius(enemy.radius)
                        };
                        if perp <= eff_hit_r
                            && manual_hit.is_none_or(|(_, best_proj)| proj < best_proj)
                        {
                            manual_hit = Some((idx, proj));
                        }
                    }
                }
                if let Some((idx, _)) = manual_hit {
                    centered_idx[slot] = Some(idx);
                    let enemy = &self.enemies[idx];
                    let e_pos = enemy.pos;
                    let to_cam = (eye - e_pos).normalize_or_zero();
                    let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
                    let right_v = to_cam.cross(up_ref).normalize_or_zero();
                    let up_v = right_v.cross(to_cam).normalize_or_zero();
                    let hit_r = manual_effective_hit_radius(enemy.radius);
                    let magenta_col = [1.0, 0.10, 0.92, 1.0];
                    const CIRCLE_SEGMENTS: usize = 24;
                    for ring_r in [hit_r, hit_r * 1.10] {
                        for i in 0..CIRCLE_SEGMENTS {
                            let a0 = (i as f32 / CIRCLE_SEGMENTS as f32) * std::f32::consts::TAU;
                            let a1 = ((i + 1) as f32 / CIRCLE_SEGMENTS as f32)
                                * std::f32::consts::TAU;
                            let p0 = e_pos + (right_v * a0.cos() + up_v * a0.sin()) * ring_r;
                            let p1 = e_pos + (right_v * a1.cos() + up_v * a1.sin()) * ring_r;
                            outline_verts.push(LineVertex {
                                world_pos: p0.to_array(),
                                color: magenta_col,
                            });
                            outline_verts.push(LineVertex {
                                world_pos: p1.to_array(),
                                color: magenta_col,
                            });
                        }
                    }
                    for dir_v in [right_v, -right_v, up_v, -up_v] {
                        let p0 = e_pos + dir_v * (hit_r * 0.85);
                        let p1 = e_pos + dir_v * (hit_r * 1.38);
                        outline_verts.push(LineVertex {
                            world_pos: p0.to_array(),
                            color: magenta_col,
                        });
                        outline_verts.push(LineVertex {
                            world_pos: p1.to_array(),
                            color: magenta_col,
                        });
                    }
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
                    let (sight_end, beam_col, hit_enemy_or_block) =
                        if let Some(t_block) = upper_block_t {
                            (
                                sight_start + beam_dir * t_block.clamp(0.05, max_len),
                                [1.0, 0.65, 0.10, 1.0],
                                true,
                            )
                        } else if let Some(idx) = slot_locked {
                            let enemy = &self.enemies[idx];
                            let to_e = enemy.pos - sight_start;
                            let proj = to_e.dot(beam_dir);
                            let perp = (to_e - beam_dir * proj).length();
                            let enemy_vis_r = enemy.radius;
                            if proj > 0.1 && proj < max_len && perp <= enemy_vis_r {
                                let half_chord =
                                    (enemy_vis_r * enemy_vis_r - perp * perp).max(0.0).sqrt();
                                let t_hit = (proj - half_chord).max(0.1);
                                (sight_start + beam_dir * t_hit, s_col, true)
                            } else {
                                (sight_start + beam_dir * max_len, s_col, false)
                            }
                        } else {
                            (sight_start + beam_dir * max_len, s_col, false)
                        };
                    crosshair_world_pos[slot] = Some(sight_end);
                    let sight_r = 0.0045_f32 * self.player.scale.sqrt();
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [sight_start.x, sight_start.y, sight_start.z, sight_r],
                        end_and_pad: [sight_end.x, sight_end.y, sight_end.z, -sight_r],
                        color: beam_col,
                    });
                    let sight_from_outside =
                        crate::state::dome_ellipsoid_norm(sight_start) > 1.0 + 1e-4;
                    if (!sight_from_outside || hit_enemy_or_block)
                        && dot_instances.len() < MAX_DOT_INSTANCES
                    {
                        dot_instances.push(SphereInstance {
                            pos_and_radius: [sight_end.x, sight_end.y, sight_end.z, 0.24],
                            color: beam_col,
                            yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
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
        if self.show_alarm_rings && (self.prealarm_threat_present || self.show_barrier_dome) {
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
        if self.show_alarm_rings && (self.close_threat_present || self.show_barrier_dome) {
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

        // Fasce a quadrilatero attorno alla base della torretta per indicare la condizione di 'locked'
        // (bersaglio centrato dal laser-mirino = cerchio rosso):
        // fascia interna = cannone inferiore (slot 0, verde mirino G1),
        // fascia esterna = cannone superiore (slot 1, ciano G2).
        if !self.paused {
            let turret_half = (0.23 * self.player.scale).max(0.45);
            let band_w = (0.030 * self.player.scale).clamp(0.06, 0.16);
            let band_y = 0.050_f32;
            let lock_band_specs = [
                (0usize, turret_half + band_w * 1.4, [0.0, 240.0 / 255.0, 0.0, 0.90]),
                (1usize, turret_half + band_w * 3.4, [0.0, 0.85, 1.0, 0.90]),
            ];
            for (slot, ri, col) in lock_band_specs {
                if centered_idx[slot].is_none() {
                    continue;
                }
                let ro = ri + band_w;
                let outer = [
                    [cx - ro, band_y, cz - ro],
                    [cx + ro, band_y, cz - ro],
                    [cx + ro, band_y, cz + ro],
                    [cx - ro, band_y, cz + ro],
                ];
                let inner = [
                    [cx - ri, band_y, cz - ri],
                    [cx + ri, band_y, cz - ri],
                    [cx + ri, band_y, cz + ri],
                    [cx - ri, band_y, cz + ri],
                ];
                for side in 0..4 {
                    let next = (side + 1) % 4;
                    for p in [
                        outer[side],
                        outer[next],
                        inner[next],
                        outer[side],
                        inner[next],
                        inner[side],
                    ] {
                        hex_fill_verts.push(LineVertex {
                            world_pos: p,
                            color: col,
                        });
                    }
                }
            }
        }

        // Nemici attivi (3 categorie: mesh 3D Sonda/Caccia/Corazzato o forme geometriche classiche)
        let mut scout_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut asteroide1_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut asteroide2_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_ENEMY_INSTANCES);
        let mut pachul_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
        let mut daryl_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
        let mut daryl_left_leg_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
        let mut daryl_right_leg_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
        let mut galatto_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
        let mut galatto_left_arm_mesh_instances: Vec<SphereInstance> =
            Vec::with_capacity(MAX_CHARACTER_INSTANCES);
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
        self.striker_gunfire.append_geometry(
            eye,
            &mut toxic_fill_verts,
            &mut toxic_line_verts,
        );
        self.heavy_trails
            .append_geometry(&self.enemy_options, &mut toxic_line_verts);
        append_striker_thrusters(&self.enemies, &self.enemy_options, &mut toxic_fill_verts);
        append_heavy_thrusters(&self.enemies, &self.enemy_options, &mut toxic_fill_verts);
        if self.enemy_options.show_outside_dome {
            append_distant_enemy_glints(&self.enemies, eye, &mut toxic_fill_verts);
        }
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
            if !self.enemy_options.show_outside_dome && !enemy.is_inside_dome() {
                continue;
            }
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
                    #[allow(clippy::needless_range_loop)]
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
        if self.show_dome_breaches {
            for breach in &self.dome_breaches {
                crate::geometry::append_dome_breach_crack(
                    breach,
                    &mut hex_fill_verts,
                    &mut outline_verts,
                );
            }
        }

        if self.show_outer_dome && self.show_outer_wire {
            const CARDINAL_SEGS: usize = 24;
            let cardinals: [([f32; 2], [f32; 4]); 4] = [
                ([0.0, -1.0], [0.25, 0.55, 0.95, 0.10]), // Nord (-Z): Blu
                ([1.0, 0.0], [0.85, 0.25, 0.25, 0.10]),  // Est (+X): Rosso
                ([0.0, 1.0], [0.95, 0.95, 0.95, 0.10]),  // Sud (+Z): Bianco
                ([-1.0, 0.0], [0.25, 0.85, 0.35, 0.10]), // Ovest (-X): Verde
            ];
            for (dir_xz, col) in cardinals {
                for s in 0..CARDINAL_SEGS {
                    let phi0 = (s as f32 / CARDINAL_SEGS as f32) * std::f32::consts::FRAC_PI_2;
                    let phi1 =
                        ((s + 1) as f32 / CARDINAL_SEGS as f32) * std::f32::consts::FRAC_PI_2;
                    let p0 = [
                        dir_xz[0] * DOME_RADIUS_XZ * phi0.cos(),
                        DOME_HEIGHT_Y * phi0.sin(),
                        dir_xz[1] * DOME_RADIUS_XZ * phi0.cos(),
                    ];
                    let p1 = [
                        dir_xz[0] * DOME_RADIUS_XZ * phi1.cos(),
                        DOME_HEIGHT_Y * phi1.sin(),
                        dir_xz[1] * DOME_RADIUS_XZ * phi1.cos(),
                    ];
                    outline_verts.push(LineVertex {
                        world_pos: p0,
                        color: col,
                    });
                    outline_verts.push(LineVertex {
                        world_pos: p1,
                        color: col,
                    });
                }
            }
        }

        if self.interstellar_travel {
            let elapsed = route_elapsed;
            let speed_norm = (self.interstellar_speed / 100.0).clamp(0.0, 1.0);
            let base_speed = (6.0 + speed_norm * 240.0) * 2.0;
            let base_streak = 0.45 + speed_norm * 28.0;

            if self.interstellar_route_markers {
                let road_col = {
                    let s = self.interstellar_road_color.trim().trim_start_matches('#');
                    if s.len() == 8 {
                        if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                            u8::from_str_radix(&s[0..2], 16),
                            u8::from_str_radix(&s[2..4], 16),
                            u8::from_str_radix(&s[4..6], 16),
                            u8::from_str_radix(&s[6..8], 16),
                        ) {
                            [
                                r as f32 / 255.0,
                                g as f32 / 255.0,
                                b as f32 / 255.0,
                                a as f32 / 255.0,
                            ]
                        } else {
                            [0.22, 0.24, 0.26, 0.20]
                        }
                    } else if s.len() == 6 {
                        if let (Ok(r), Ok(g), Ok(b)) = (
                            u8::from_str_radix(&s[0..2], 16),
                            u8::from_str_radix(&s[2..4], 16),
                            u8::from_str_radix(&s[4..6], 16),
                        ) {
                            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
                        } else {
                            [0.22, 0.24, 0.26, 0.20]
                        }
                    } else {
                        [0.22, 0.24, 0.26, 0.20]
                    }
                };
                const ROAD_SEGS: usize = 48;
                let road_h = self.interstellar_road_height.clamp(1.0, 20.0);
                let mut prev: Option<([Vec3; 3], [f32; 4])> = None;
                for s in 0..=ROAD_SEGS {
                    let t = s as f32 / ROAD_SEGS as f32;
                    let (tang, lat_dir, half_w) = route_cross(t);
                    // Strada sotto al piano lungo la normale del piano, convergente sulla meta a t = 1
                    let center_w =
                        route_base_curve(t) - route_plane_up * (road_h * (1.0 - t * t * t));
                    let slope = tang.dot(Vec3::Y);
                    let shade = (1.0 + slope * 0.85).clamp(0.42, 1.32);
                    let fade_far = (1.0 - t.powi(3) * 0.65).clamp(0.2, 1.0);
                    let c_line = [
                        (road_col[0] * shade).clamp(0.0, 1.0),
                        (road_col[1] * shade).clamp(0.0, 1.0),
                        (road_col[2] * shade).clamp(0.0, 1.0),
                        road_col[3] * fade_far,
                    ];
                    let pts = [
                        road_inv_rot * (center_w - lat_dir * half_w),
                        road_inv_rot * center_w,
                        road_inv_rot * (center_w + lat_dir * half_w),
                    ];
                    if let Some((p0, c0)) = prev {
                        for k in 0..3 {
                            outline_verts.push(LineVertex {
                                world_pos: p0[k].to_array(),
                                color: c0,
                            });
                            outline_verts.push(LineVertex {
                                world_pos: pts[k].to_array(),
                                color: c_line,
                            });
                        }
                    }
                    prev = Some((pts, c_line));
                }

                // Linea dal sotto del centro del piano (astronave) fino alla linea centrale della strada
                let (tang_tc, lat_tc, half_w_tc) = route_cross(route_t_c);
                let center_tc_w = route_base_curve(route_t_c)
                    - route_plane_up * (road_h * (1.0 - route_t_c.powi(3)));
                let p_road_center = road_inv_rot * center_tc_w;
                let p_road_west = (road_inv_rot * (center_tc_w - lat_tc * half_w_tc)).to_array();
                let p_road_east = (road_inv_rot * (center_tc_w + lat_tc * half_w_tc)).to_array();
                let slope_tc = tang_tc.dot(Vec3::Y);
                let shade_tc = (1.0 + slope_tc * 0.85).clamp(0.42, 1.32);
                let c_drop = [
                    (road_col[0] * shade_tc).clamp(0.0, 1.0),
                    (road_col[1] * shade_tc).clamp(0.0, 1.0),
                    (road_col[2] * shade_tc).clamp(0.0, 1.0),
                    road_col[3],
                ];
                let p_center_top = Vec3::new(0.0, -0.02, 0.0);
                let drop_len = (p_road_center - p_center_top).length();
                let y_bot = p_center_top.y - drop_len;
                let p_west_top = [-DOME_RADIUS_XZ, p_center_top.y, 0.0];
                let p_west_bot = [-DOME_RADIUS_XZ, y_bot, 0.0];
                let p_east_top = [DOME_RADIUS_XZ, p_center_top.y, 0.0];
                let p_east_bot = [DOME_RADIUS_XZ, y_bot, 0.0];
                outline_verts.push(LineVertex {
                    world_pos: p_center_top.to_array(),
                    color: c_drop,
                });
                outline_verts.push(LineVertex {
                    world_pos: p_road_center.to_array(),
                    color: c_drop,
                });
                // Linee perpendicolari dai bordi ovest ed est della cupola + traverse superiore e inferiore
                for (a, b) in [
                    (p_west_top, p_west_bot),
                    (p_east_top, p_east_bot),
                    (p_west_top, p_east_top),
                    (p_west_bot, p_east_bot),
                ] {
                    outline_verts.push(LineVertex {
                        world_pos: a,
                        color: c_drop,
                    });
                    outline_verts.push(LineVertex {
                        world_pos: b,
                        color: c_drop,
                    });
                }
                // Linea grigio scuro che congiunge i due bordi della strada al centro dell'astronave
                let c_road_cross = [0.25, 0.27, 0.30, 0.85];
                outline_verts.push(LineVertex {
                    world_pos: p_road_west,
                    color: c_road_cross,
                });
                outline_verts.push(LineVertex {
                    world_pos: p_road_east,
                    color: c_road_cross,
                });

                let halo_r = 2.5_f32;
                const HALO_SEGS: usize = 24;
                let halo_center_col = [0.62, 0.88, 1.0, 0.20];
                let halo_rim_col = [0.35, 0.72, 1.0, 0.0];
                let halo_center_local = road_inv_rot * route_dest_pos;
                for s in 0..HALO_SEGS {
                    let a0 = (s as f32 / HALO_SEGS as f32) * std::f32::consts::TAU;
                    let a1 = ((s + 1) as f32 / HALO_SEGS as f32) * std::f32::consts::TAU;
                    let p0 = road_inv_rot
                        * (route_dest_pos
                            + (route_dest_right * a0.cos() + route_dest_up * a0.sin()) * halo_r);
                    let p1 = road_inv_rot
                        * (route_dest_pos
                            + (route_dest_right * a1.cos() + route_dest_up * a1.sin()) * halo_r);
                    hex_fill_verts.push(LineVertex {
                        world_pos: halo_center_local.to_array(),
                        color: halo_center_col,
                    });
                    hex_fill_verts.push(LineVertex {
                        world_pos: p0.to_array(),
                        color: halo_rim_col,
                    });
                    hex_fill_verts.push(LineVertex {
                        world_pos: p1.to_array(),
                        color: halo_rim_col,
                    });
                }
            }

            if self.interstellar_route_ref_points {
                let road_h = self.interstellar_road_height.clamp(1.0, 20.0);
                let p_north_road =
                    p_north - route_plane_up * (road_h * (1.0 - route_t_north.powi(3)));
                let p_south_road =
                    p_south - route_plane_up * (road_h * (1.0 - route_t_south.powi(3)));
                let drop_tc = route_plane_up * (road_h * (1.0 - route_t_c.powi(3)));
                let p_west_road = p_west - drop_tc;
                let p_east_road = p_east - drop_tc;

                let base_pts = [
                    road_inv_rot * p_north,
                    road_inv_rot * p_east,
                    road_inv_rot * p_south,
                    road_inv_rot * p_west,
                ];
                let road_pts = [
                    road_inv_rot * p_north_road,
                    road_inv_rot * p_east_road,
                    road_inv_rot * p_south_road,
                    road_inv_rot * p_west_road,
                ];

                // Nord = blu, Est = rosso, Sud = giallo, Ovest = verde (trasparenza 50%)
                let ref_cols: [[f32; 4]; 4] = [
                    [0.20, 0.45, 1.00, 0.50],
                    [1.00, 0.25, 0.25, 0.50],
                    [1.00, 0.90, 0.15, 0.50],
                    [0.20, 0.95, 0.35, 0.50],
                ];

                let mut push_dot = |center: Vec3, r: f32, color: [f32; 4]| {
                    let top = (center + Vec3::Y * r).to_array();
                    let bot = (center - Vec3::Y * r).to_array();
                    let px = (center + Vec3::X * r).to_array();
                    let nx = (center - Vec3::X * r).to_array();
                    let pz = (center + Vec3::Z * r).to_array();
                    let nz = (center - Vec3::Z * r).to_array();
                    let tris = [
                        (top, px, pz),
                        (top, pz, nx),
                        (top, nx, nz),
                        (top, nz, px),
                        (bot, pz, px),
                        (bot, nx, pz),
                        (bot, nz, nx),
                        (bot, px, nz),
                    ];
                    for (a, b, c) in tris {
                        hex_fill_verts.push(LineVertex { world_pos: a, color });
                        hex_fill_verts.push(LineVertex { world_pos: b, color });
                        hex_fill_verts.push(LineVertex { world_pos: c, color });
                    }
                };

                for i in 0..4 {
                    push_dot(base_pts[i], 0.55, ref_cols[i]);
                    push_dot(road_pts[i], 0.50, ref_cols[i]);
                    outline_verts.push(LineVertex {
                        world_pos: base_pts[i].to_array(),
                        color: ref_cols[i],
                    });
                    outline_verts.push(LineVertex {
                        world_pos: road_pts[i].to_array(),
                        color: ref_cols[i],
                    });
                }
            }

            const STAR_COUNT: usize = 220;
            const Z_SPAN: f32 = 960.0;
            const Z_HALF: f32 = 480.0;
            let mix = |mut x: u32| -> f32 {
                x = x.wrapping_mul(0x9E37_79B9);
                x ^= x >> 16;
                x = x.wrapping_mul(0x85EB_CA6B);
                x ^= x >> 13;
                x = x.wrapping_mul(0xC2B2_AE35);
                x ^= x >> 16;
                x as f32 / u32::MAX as f32
            };
            for i in 0..STAR_COUNT {
                let idx = i as u32;
                let h1 = mix(idx ^ 0x1357_9BDF);
                let h2 = mix(idx ^ 0x2468_ACE0);
                let h3 = mix(idx ^ 0x369C_F147);
                let h4 = mix(idx ^ 0x48C0_E25A);

                let angle = h1 * std::f32::consts::TAU;
                let radial = (65.0 + h2.sqrt() * 340.0) * (2.0 / 3.0);
                let lx = angle.cos() * radial;
                let ly = angle.sin() * radial * 0.72;
                let speed_factor = 0.65 + h3 * 0.85;
                let z_head = ((h4 * Z_SPAN - elapsed * base_speed * speed_factor)
                    .rem_euclid(Z_SPAN))
                    - Z_HALF;
                let streak_len = base_streak * speed_factor;
                let z_tail = z_head + streak_len;

                let base_xy = route_plane_right * lx + route_plane_up * (ly + 25.0);
                let p_head = road_inv_rot * (base_xy + route_plane_fwd * z_head);
                let p_tail = road_inv_rot * (base_xy + route_plane_fwd * z_tail);

                let fade = (1.0 - (z_head.abs() / Z_HALF).powi(2)).clamp(0.15, 1.0);
                let hue = h1 * std::f32::consts::TAU;
                let color = [
                    0.5 + 0.5 * hue.cos(),
                    0.5 + 0.5 * (hue - std::f32::consts::TAU / 3.0).cos(),
                    0.5 + 0.5 * (hue + std::f32::consts::TAU / 3.0).cos(),
                ];
                let head_col = [color[0], color[1], color[2], 0.5 * fade];
                let tail_col = [color[0], color[1], color[2], 0.5 * fade];
                outline_verts.push(LineVertex {
                    world_pos: p_head.to_array(),
                    color: head_col,
                });
                outline_verts.push(LineVertex {
                    world_pos: p_tail.to_array(),
                    color: tail_col,
                });
            }

            if self.interstellar_asteroids_enabled {
                let ast_rot = road_inv_rot * route_plane_rot;
                for ast in &self.interstellar_asteroids {
                let ast_pos = ast_rot * ast.pos;
                let effective_shape = if !self.interstellar_geometric_asteroids && ast.shape_kind < 4 {
                    4 + (ast.shape_kind % 2)
                } else {
                    ast.shape_kind
                };
                if effective_shape == 4 {
                    if asteroide1_mesh_instances.len() < MAX_ENEMY_INSTANCES {
                        asteroide1_mesh_instances.push(SphereInstance {
                            pos_and_radius: [ast_pos.x, ast_pos.y, ast_pos.z, ast.radius],
                            color: [1.0, 1.0, 1.0, 1.0],
                            yaw_and_pad: [ast.rot_angle, 0.0, 1.0, ast.rot_angle * 0.5],
                        });
                    }
                    continue;
                }
                if effective_shape == 5 {
                    if asteroide2_mesh_instances.len() < MAX_ENEMY_INSTANCES {
                        asteroide2_mesh_instances.push(SphereInstance {
                            pos_and_radius: [ast_pos.x, ast_pos.y, ast_pos.z, ast.radius],
                            color: [1.0, 1.0, 1.0, 1.0],
                            yaw_and_pad: [ast.rot_angle, 0.0, 1.0, ast.rot_angle * 0.5],
                        });
                    }
                    continue;
                }
                let inst = SphereInstance {
                    pos_and_radius: [ast_pos.x, ast_pos.y, ast_pos.z, ast.radius],
                    color: ast.color,
                    yaw_and_pad: [ast.rot_angle, 0.0, 10.0 + effective_shape as f32, 0.0],
                };
                match effective_shape {
                    0 => enemy_octa_instances.push(inst),
                    1 => enemy_frustum_instances.push(inst),
                    2 => enemy_cube_instances.push(inst),
                    _ => dot_instances.push(inst),
                }
                }
            }
        }

        let outline_scope_count = outline_verts.len().min(MAX_OUTLINE_VERTICES);
        outline_verts.extend(pyramid_outline_verts);
        outline_verts.truncate(MAX_OUTLINE_VERTICES);
        if !outline_verts.is_empty() {
            gpu.queue.write_buffer(
                &gpu.outline_vertex_buffer,
                0,
                bytemuck::cast_slice(&outline_verts),
            );
        }
        let hex_fill_scope_count = hex_fill_verts.len().min(MAX_HEX_FILL_VERTICES);
        hex_fill_verts.extend(pyramid_hex_fill_verts);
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
        if !asteroide1_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.asteroide1_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&asteroide1_mesh_instances),
            );
        }
        if any_character_visible {
            for ch in &mut self.characters {
                let opts = self.character_options[ch.kind.index()];
                if !opts.visible {
                    continue;
                }
                ch.update_galatto_screen_expression(eye, opts.expression_mode);
                let target_vec = match ch.kind {
                    crate::characters::CharacterKind::Pachul => &mut pachul_mesh_instances,
                    crate::characters::CharacterKind::Daryl => &mut daryl_mesh_instances,
                    crate::characters::CharacterKind::Galatto => &mut galatto_mesh_instances,
                };
                if target_vec.len() < MAX_CHARACTER_INSTANCES {
                    target_vec.push(SphereInstance {
                        pos_and_radius: [ch.pos.x, ch.pos.y, ch.pos.z, opts.scale],
                        color: [1.0, 1.0, 1.0, 1.0],
                        yaw_and_pad: [ch.yaw, ch.shader_anim_param(), 1.0, ch.galatto_face_code()],
                    });
                }
                if ch.kind == crate::characters::CharacterKind::Daryl
                    && daryl_left_leg_mesh_instances.len() < MAX_CHARACTER_INSTANCES
                {
                    let (left_piv, right_piv) = ch.daryl_leg_pivots_world(opts.scale);
                    daryl_left_leg_mesh_instances.push(SphereInstance {
                        pos_and_radius: [left_piv.x, left_piv.y, left_piv.z, opts.scale],
                        color: [1.0, 1.0, 1.0, 1.0],
                        yaw_and_pad: [ch.yaw, 0.0, 1.0, ch.leg_swing],
                    });
                    daryl_right_leg_mesh_instances.push(SphereInstance {
                        pos_and_radius: [right_piv.x, right_piv.y, right_piv.z, opts.scale],
                        color: [1.0, 1.0, 1.0, 1.0],
                        yaw_and_pad: [ch.yaw, 0.0, 1.0, -ch.leg_swing],
                    });
                }
                if ch.kind == crate::characters::CharacterKind::Galatto
                    && galatto_left_arm_mesh_instances.len() < MAX_CHARACTER_INSTANCES
                {
                    let pivot = ch.galatto_left_arm_pivot_world(opts.scale);
                    galatto_left_arm_mesh_instances.push(SphereInstance {
                        pos_and_radius: [pivot.x, pivot.y, pivot.z, opts.scale],
                        color: [1.0, 1.0, 1.0, 1.0],
                        yaw_and_pad: [ch.yaw, 0.0, 1.0, ch.arm_pitch],
                    });
                }
            }
        }

        if !asteroide2_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.asteroide2_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&asteroide2_mesh_instances),
            );
        }
        if !pachul_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.pachul_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&pachul_mesh_instances),
            );
        }
        if !daryl_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.daryl_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&daryl_mesh_instances),
            );
        }
        if !daryl_left_leg_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.daryl_left_leg_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&daryl_left_leg_mesh_instances),
            );
        }
        if !daryl_right_leg_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.daryl_right_leg_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&daryl_right_leg_mesh_instances),
            );
        }
        if !galatto_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.galatto_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&galatto_mesh_instances),
            );
        }
        if !galatto_left_arm_mesh_instances.is_empty() {
            gpu.queue.write_buffer(
                &gpu.galatto_left_arm_mesh.instance_buffer,
                0,
                bytemuck::cast_slice(&galatto_left_arm_mesh_instances),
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

        // Scintille di esplosione / disintegrazione sulla barriera (visibili anche nel cannocchiale)
        for p in &self.particles {
            if p.kind == 1 || p.kind == 2 {
                continue;
            }
            if dot_instances.len() >= MAX_DOT_INSTANCES {
                break;
            }
            let fade = (p.ttl / p.max_ttl).clamp(0.0, 1.0);
            dot_instances.push(SphereInstance {
                pos_and_radius: [p.pos.x, p.pos.y, p.pos.z, p.radius * (0.4 + 0.6 * fade)],
                color: [p.color[0], p.color[1], p.color[2], fade],
                yaw_and_pad: [0.0, 1.0, 0.0, 0.0],
            });
        }

        // Punti rossi di impatto sulla cupola (visibili anche nel cannocchiale)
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
        let dot_instances_scope_count = dot_instances.len();

        // Nuvole FBM di fuoco/fumo alla bocca del cannone (disegnate nella vista principale ma omesse nel cannocchiale)
        for p in &self.particles {
            if p.kind != 1 && p.kind != 2 {
                continue;
            }
            if dot_instances.len() >= MAX_DOT_INSTANCES {
                break;
            }
            let fade = (p.ttl / p.max_ttl).clamp(0.0, 1.0);
            let (rad, yaw_pad) = if p.kind == 1 {
                (
                    // Fiamma volumetrica FBM: `fixed_color` in [20..36)
                    p.radius * (0.55 + 0.65 * fade),
                    [p.seed, 0.0, 20.0 + p.seed.rem_euclid(15.0), 0.0],
                )
            } else {
                (
                    // Fumo volumetrico FBM: si espande mentre svanisce, `fixed_color` in [40..56)
                    p.radius * (1.75 - 0.85 * fade),
                    [p.seed, 0.0, 40.0 + p.seed.rem_euclid(15.0), 0.0],
                )
            };
            dot_instances.push(SphereInstance {
                pos_and_radius: [p.pos.x, p.pos.y, p.pos.z, rad],
                color: [p.color[0], p.color[1], p.color[2], fade],
                yaw_and_pad: yaw_pad,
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
            let vis_len = if laser.visual_only {
                laser.length
            } else {
                laser.length.max(dist_cam * 0.045)
            };
            let head = tail + laser.dir * vis_len;
            let col = if laser.owner == 0 {
                [1.0, 0.0, 0.0, 1.0]
            } else if let Some(char_kind) = character_kind_from_laser_owner(laser.owner) {
                self.character_options[char_kind.index()].shot_laser_color()
            } else {
                [0.0, 0.85, 1.0, 1.0]
            };
            cyl_instances.push(CylinderInstance {
                start_and_radius: [tail.x, tail.y, tail.z, laser_r],
                end_and_pad: [head.x, head.y, head.z, -laser_r],
                color: col,
            });
        }
        // Laser sottile di puntamento dei personaggi (~1 s prima della raffica da 2 colpi:
        // magenta per i personaggi 'buoni', blu per i 'villain')
        // e linea orizzontale sotto il personaggio quando la sua parte anteriore è rivolta verso lo schermo (±45°)
        let mut facing_expr_labels: Vec<(Vec3, u8)> = Vec::new();
        if any_character_visible {
            for ch in &self.characters {
                let opts = self.character_options[ch.kind.index()];
                if !opts.visible {
                    continue;
                }
                if opts.can_shoot && cyl_instances.len() < MAX_CYLINDER_INSTANCES {
                    if let Some((origin, target_pos)) = ch.aim_laser_segment() {
                        let mid = (origin + target_pos) * 0.5;
                        let dist_cam = (mid - eye).length();
                        let beam_r = (dist_cam * 0.00055).max(0.003);
                        cyl_instances.push(CylinderInstance {
                            start_and_radius: [origin.x, origin.y, origin.z, beam_r],
                            end_and_pad: [target_pos.x, target_pos.y, target_pos.z, -beam_r],
                            color: opts.aim_beam_color(),
                        });
                    }
                }
                if ch.is_facing_camera(eye, crate::characters::CHARACTER_FACING_SCREEN_DEG)
                    && cyl_instances.len() < MAX_CYLINDER_INSTANCES
                {
                    let to_cam_xz =
                        Vec3::new(eye.x - ch.pos.x, 0.0, eye.z - ch.pos.z).normalize_or_zero();
                    let screen_right_xz = Vec3::new(to_cam_xz.z, 0.0, -to_cam_xz.x);
                    let half_len = ch.kind.footprint_radius() * opts.scale.max(0.1) * 0.95;
                    let base = Vec3::new(ch.pos.x, 0.035, ch.pos.z);
                    let start = base - screen_right_xz * half_len;
                    let end = base + screen_right_xz * half_len;
                    let dist_cam = (base - eye).length();
                    let line_r = (dist_cam * 0.0022).clamp(0.018, 0.09);
                    cyl_instances.push(CylinderInstance {
                        start_and_radius: [start.x, start.y, start.z, line_r],
                        end_and_pad: [end.x, end.y, end.z, -line_r],
                        color: [1.0, 0.92, 0.18, 1.0],
                    });
                    facing_expr_labels.push((end, ch.current_expression_number()));
                }
            }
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
        if self.show_outer_dome || self.outer_dome_flicker_timer > 0.0 {
            let dome_alpha = if self.outer_dome_flicker_timer > 0.0 {
                self.outer_dome_flicker_alpha
            } else {
                14.0 / 255.0
            };
            let dome_instance = SphereInstance {
                pos_and_radius: [0.0, 0.0, 0.0, 1.0],
                color: [0.0, 64.0 / 255.0, 64.0 / 255.0, dome_alpha],
                yaw_and_pad: [0.0, 0.0, 0.0, 0.0],
            };
            gpu.queue.write_buffer(
                &gpu.dome_instance_buffer,
                0,
                bytemuck::cast_slice(&[dome_instance]),
            );
        }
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
        let mut hud_alpha_now = 1.0_f32;

        self.trackpad.refresh_if_needed();
        let tp_snap = self.trackpad.snapshot();
        let magic_mouse_ui = ui::MagicMouseUiState {
            connected: tp_snap.magic_mouse_connected,
            device_count: tp_snap.magic_mouse_count,
            fingers: tp_snap.magic_mouse_fingers.clone(),
            left_down: self.input.mouse_left_down,
            right_down: self.input.mouse_right_down,
            scroll_x: self.input.magic_mouse_scroll_vis_x,
            scroll_y: self.input.magic_mouse_scroll_vis_y,
        };
        let trackpad_ui = ui::TrackpadUiState {
            connected: tp_snap.connected,
            external_magic_trackpad: tp_snap.external_magic_trackpad,
            device_count: tp_snap.device_count,
            fingers: tp_snap.fingers,
            pressure: self.input.trackpad_pressure,
            stage: self.input.trackpad_stage,
            left_down: self.input.mouse_left_down,
            right_down: self.input.mouse_right_down,
            scroll_x: self.input.trackpad_scroll_vis_x,
            scroll_y: self.input.trackpad_scroll_vis_y,
            pinch: self.input.trackpad_pinch_vis,
            rotation: self.input.trackpad_rot_vis,
        };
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
                camera: &mut self.camera,
                active_lasers: self.lasers.len(),
                enemies: &self.enemies,
                player_enabled: &mut self.player_enabled,
                player_auto: &mut self.player_auto,
                player_sniffer: &mut self.player_sniffer,
                player_sniffer_density: &mut self.player_sniffer_density,
                player_sniffer_density_radius: &mut self.player_sniffer_density_radius,
                player_sniffer_density_min: &mut self.player_sniffer_density_min,
                player_auto_elevation: &mut self.player_auto_elevation,
                player_fire_only_centered: &mut self.player_fire_only_centered,
                player_double_fire_rate: &mut self.player_double_fire_rate,
                player_red_lock_fire_delay_ms: &mut self.player_red_lock_fire_delay_ms,
                laser_instant_hit: &mut self.laser_instant_hit,
                laser_speed: &mut self.laser_speed,
                player_devices: &mut self.player_devices,
                player_sight_on: &mut self.player_sight_on,
                player_burst_count: &mut self.player_burst_count,
                burst_remaining: self.burst_remaining,
                burst_exhausted: self.burst_exhausted,
                player_scan_scale: &mut self.player_scan_scale,
                player_multishot: &mut self.player_multishot,
                player_scores: self.player_scores,
                player_kills: self.player_kills,
                player_shots_fired: self.player_shots_fired,
                player_fire_requests: self.player_fire_requests,
                player_hits: self.player_hits,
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
                show_trackpad_widget: &mut self.show_trackpad_widget,
                trackpad_ui: &trackpad_ui,
                show_magic_mouse_widget: &mut self.show_magic_mouse_widget,
                magic_mouse_ui: &magic_mouse_ui,
                show_grid: &mut self.show_grid,
                show_compass: &mut self.show_compass,
                show_minimap: &mut self.show_minimap,
                show_arrow: &mut self.show_arrow,
                show_outer_dome: &mut self.show_outer_dome,
                show_dome_breaches: &mut self.show_dome_breaches,
                show_alarm_rings: &mut self.show_alarm_rings,
                alarm_priority_target: &mut self.alarm_priority_target,
                block_fire_on_character: &mut self.block_fire_on_character,
                sniffer_aim_line: &mut self.sniffer_aim_line,
                show_game_scores: &mut self.show_game_scores,
                show_game_bottom_hud: &mut self.show_game_bottom_hud,
                show_game_clock: &mut self.show_game_clock,
                show_game_options_btn: &mut self.show_game_options_btn,
                interstellar_travel: &mut self.interstellar_travel,
                interstellar_ship_align: &mut self.interstellar_ship_align,
                interstellar_speed: &mut self.interstellar_speed,
                interstellar_route_markers: &mut self.interstellar_route_markers,
                interstellar_route_ref_points: &mut self.interstellar_route_ref_points,
                interstellar_ref_ns_pct: &mut self.interstellar_ref_ns_pct,
                interstellar_ref_we_pct: &mut self.interstellar_ref_we_pct,
                interstellar_road_color: &mut self.interstellar_road_color,
                interstellar_road_height: &mut self.interstellar_road_height,
                interstellar_asteroids_enabled: &mut self.interstellar_asteroids_enabled,
                interstellar_geometric_asteroids: &mut self.interstellar_geometric_asteroids,
                show_barrier_dome: &mut self.show_barrier_dome,
                show_universe: &mut self.show_universe,
                bg_color_no_universe: &mut self.bg_color_no_universe,
                universe_twinkle: &mut self.universe_twinkle,
                show_outer_wire: &mut self.show_outer_wire,
                show_barrier_wire: &mut self.show_barrier_wire,
                cull_outer_wire_back: &mut self.cull_outer_wire_back,
                cull_barrier_wire_back: &mut self.cull_barrier_wire_back,
                ground_terrain: &mut self.ground_terrain,
                ground_glass_alpha_pct: &mut self.ground_glass_alpha_pct,
                show_enemy_droplines: &mut self.show_enemy_droplines,
                show_aim_arc_guides: &mut self.show_aim_arc_guides,
                character_options: &mut self.character_options,
                character_stats: self.character_stats,
                pachul_camera_follow: &mut self.pachul_camera_follow,
                camera_follow_character: &mut self.camera_follow_character,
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
                audio_music_enabled: &mut self.audio_music_enabled,
                audio_music_volume_pct: &mut self.audio_music_volume_pct,
                audio_music_loop: &mut self.audio_music_loop,
                audio_music_track: &mut self.audio_music_track,
                available_music_tracks: self.audio.music_tracks(),
                audio_music_range_enabled: &mut self.audio_music_range_enabled,
                audio_music_start_s: &mut self.audio_music_start_s,
                audio_music_end_s: &mut self.audio_music_end_s,
                audio_music_track_duration_s: self.audio.music_track_duration_s(),
                audio_music_pos_s: self.audio.music_position_s(),
                audio_music_seek_s: &mut self.audio_music_seek_s,
                haptics_options: &mut self.haptics_options,
                color_wheel_hsva: &mut self.color_wheel_hsva,
                color_wheel_hex: &mut self.color_wheel_hex,
                show_help: &mut self.show_help,
                show_exit_confirm: self.show_exit_confirm,
                show_first_launch_confirm: self.show_first_launch_confirm,
                first_launch_preset: &mut self.first_launch_preset,
                first_run: self.first_run,
                show_save_dialog: self.show_save_dialog,
                save_match_name: &mut self.save_match_name,
                show_load_dialog: self.show_load_dialog,
                saved_match_names: &self.saved_match_names,
                move_speed_pct: &mut self.move_speed_pct,
                rot_speed_pct: &mut self.rot_speed_pct,
                auto_yaw_enabled: &mut self.auto_yaw_enabled,
                auto_yaw_deg_per_sec: &mut self.auto_yaw_deg_per_sec,
                auto_yaw_paused: &mut self.auto_yaw_paused,
                mouse_sens_pct: &mut self.mouse_sens_pct,
                stick_sens_pct: &mut self.stick_sens_pct,
                game_cursor_mode: &mut self.game_cursor_mode,
                mouse_lock_in_game: &mut self.mouse_lock_in_game,
                sphere_alpha_pct: &mut self.sphere_alpha_pct,
                hud_alpha_pct: &mut self.hud_alpha_pct,
                hud_bg_pct: &mut self.hud_bg_pct,
                nose_alpha_pct: &mut self.nose_alpha_pct,
                turret_scale: &mut self.turret_scale,
                use_turret_mesh: &mut self.use_turret_mesh,
                turret_mesh_mh: &mut self.turret_mesh_mh,
                turret_dark_color: &mut self.turret_dark_color,
                last_save_status: &self.last_save_status,
            };
            let prev_continuous = *ui_state.continuous_mode;
            ui_actions = draw_hud_ui(ctx, &mut ui_state);
            hud_alpha_now = self.hud_alpha_pct.clamp(10.0, 100.0) / 100.0;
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

        macos_window::set_hud_window_alpha(&gpu.hud_window, hud_alpha_now);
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
        let mut cursor_in_game_area = false;
        let mut edge_turn_x = 0.0_f32;
        let game_overlay = {
            let game_raw_input = gpu.game_egui_state.take_egui_input(&gpu.game_window);
            let game_full_output = gpu.game_egui_ctx.run(game_raw_input, |ctx| {
                let lower_fire_blocked = !self.camera.first_person
                    && self.player_enabled[0]
                    && self
                        .player
                        .lower_fire_upper_cannon_hit(self.player_enabled[1])
                        .is_some();
                let char_fire_blocked_full = if self.block_fire_on_character {
                    [
                        if active_slots[0] {
                            Self::character_blocking_fire_for(
                                &self.player,
                                &self.camera,
                                self.player_enabled[0],
                                &self.characters,
                                &self.character_options,
                                &self.enemies,
                                0,
                            )
                        } else {
                            None
                        },
                        if active_slots[1] {
                            Self::character_blocking_fire_for(
                                &self.player,
                                &self.camera,
                                self.player_enabled[1],
                                &self.characters,
                                &self.character_options,
                                &self.enemies,
                                1,
                            )
                        } else {
                            None
                        },
                    ]
                } else {
                    [None, None]
                };
                let char_fire_blocked_kinds =
                    char_fire_blocked_full.map(|o| o.map(|(kind, _, _)| kind));
                let scores_bottom_y = if self.show_game_scores
                    || self.show_game_bottom_hud
                    || self.match_phase == MatchPhase::Finished
                    || self.paused
                {
                    draw_game_scores_overlay(
                        ctx,
                        self.show_game_scores,
                        self.show_game_bottom_hud,
                        self.player_enabled,
                        self.player_auto,
                        self.player_devices,
                        self.player_scores,
                        self.player_kills,
                        self.player_shots_fired,
                        self.player_misses,
                        centered_idx,
                        lower_fire_blocked,
                        char_fire_blocked_kinds,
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
                        self.character_stats,
                    )
                } else {
                    14.0
                };
                if self.game_cursor_locked {
                    egui::Area::new(egui::Id::new("mouse_lock_badge_overlay"))
                        .anchor(egui::Align2::LEFT_TOP, egui::vec2(14.0, scores_bottom_y))
                        .interactable(false)
                        .show(ctx, |ui| {
                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgba_unmultiplied(10, 22, 34, 210))
                                .stroke(egui::Stroke::new(
                                    1.2_f32,
                                    egui::Color32::from_rgba_unmultiplied(85, 220, 255, 195),
                                ))
                                .corner_radius(6.0)
                                .inner_margin(egui::Margin::symmetric(10, 5))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(
                                            "🔒 Mouse confinato  ·  N Opzioni  ·  ESC sblocca",
                                        )
                                        .strong()
                                        .size(12.5)
                                        .color(egui::Color32::from_rgb(155, 240, 255)),
                                    );
                                });
                        });
                }
                if draw_game_clock_overlay(
                    ctx,
                    &self.app_start_label,
                    self.app_start_instant.elapsed().as_secs(),
                    self.hud_on_top,
                    self.show_game_clock,
                    self.show_game_options_btn,
                ) {
                    toggle_hud_clicked = true;
                }
                let path_left_x = draw_loaded_match_path_overlay(ctx, &self.loaded_match_path);
                if self.camera.first_person {
                    let (fps_eye, fps_fwd, fps_up) = self.camera.fps_eye_and_basis(&self.player);
                    let fps_right = fps_fwd.cross(fps_up).normalize_or_zero();
                    let recoil_frac = (self.cannon_recoil_timer[fps_slot] / 0.065)
                        .max(self.camera.fps_recoil_kick)
                        .clamp(0.0, 1.0);
                    let fps_crosshair_screen = if self.camera.fps_is_pulled_back() {
                        let c_base = self.camera.effective_cannon_base(&self.player, fps_slot);
                        let c_dir = self.player.cannon_dir(fps_slot);
                        let aim_pt = c_base + c_dir * self.camera.fps_pullback.max(24.0);
                        let clip = view_proj * aim_pt.extend(1.0);
                        if clip.w > 1e-4 {
                            let ndc = clip.truncate() / clip.w;
                            let sr = ctx.screen_rect();
                            Some(egui::pos2(
                                sr.left() + (ndc.x * 0.5 + 0.5) * sr.width(),
                                sr.top() + (0.5 - ndc.y * 0.5) * sr.height(),
                            ))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let scope_hud = scope_viewport.zip(scope_view_proj).map(
                        |((vxi, vyi, vwi, vhi), s_vp)| {
                            let sr = ctx.screen_rect();
                            let phys_w = gpu.game_config.width.max(1) as f32;
                            let phys_h = gpu.game_config.height.max(1) as f32;
                            let rect = egui::Rect::from_min_size(
                                egui::pos2(
                                    sr.left() + (vxi as f32 / phys_w) * sr.width(),
                                    sr.top() + (vyi as f32 / phys_h) * sr.height(),
                                ),
                                egui::vec2(
                                    (vwi as f32 / phys_w) * sr.width(),
                                    (vhi as f32 / phys_h) * sr.height(),
                                ),
                            );
                            (rect, s_vp, self.camera.fps_scope_magnification())
                        },
                    );
                    let fps_deadzone_rect = if self.camera.fps_is_pulled_back()
                        && self.camera.fps_deadzone_box_visible
                    {
                        let (max_yaw, max_pitch_up, max_pitch_down) =
                            self.camera.fps_pullback_cone_limits();
                        if max_yaw > 1e-3 && (max_pitch_up + max_pitch_down) > 1e-3 {
                            let c_base = self.camera.effective_cannon_base(&self.player, fps_slot);
                            let dist = self.camera.fps_pullback.max(24.0);
                            let sr = ctx.screen_rect();
                            let project_ang = |yaw: f32, pitch: f32| -> Option<egui::Pos2> {
                                let d = Self::dir_from_yaw_pitch(yaw, pitch);
                                let pt = c_base + d * dist;
                                let clip = view_proj * pt.extend(1.0);
                                if clip.w > 1e-4 {
                                    let ndc = clip.truncate() / clip.w;
                                    Some(egui::pos2(
                                        sr.left() + (ndc.x * 0.5 + 0.5) * sr.width(),
                                        sr.top() + (0.5 - ndc.y * 0.5) * sr.height(),
                                    ))
                                } else {
                                    None
                                }
                            };
                            let vy = self.camera.fps_view_yaw;
                            let vp = self.camera.fps_view_pitch;
                            if let (Some(p_l), Some(p_r), Some(p_t), Some(p_b)) = (
                                project_ang(vy - max_yaw, vp),
                                project_ang(vy + max_yaw, vp),
                                project_ang(vy, vp + max_pitch_up),
                                project_ang(vy, vp - max_pitch_down),
                            ) {
                                let x0 = p_l.x.min(p_r.x).clamp(sr.left() + 4.0, sr.right() - 4.0);
                                let x1 = p_l.x.max(p_r.x).clamp(sr.left() + 4.0, sr.right() - 4.0);
                                let y0 = p_t.y.min(p_b.y).clamp(sr.top() + 4.0, sr.bottom() - 4.0);
                                let y1 = p_t.y.max(p_b.y).clamp(sr.top() + 4.0, sr.bottom() - 4.0);
                                if x1 - x0 >= 12.0 && y1 - y0 >= 12.0 {
                                    Some(egui::Rect::from_min_max(
                                        egui::pos2(x0, y0),
                                        egui::pos2(x1, y1),
                                    ))
                                } else {
                                    None
                                }
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    draw_fps_hud_overlay(
                        ctx,
                        fps_slot,
                        self.player.cannon_yaw(fps_slot),
                        self.player.cannon_pitch(fps_slot),
                        self.camera.fps_zoom,
                        self.camera.fps_pullback,
                        fps_crosshair_screen,
                        fps_deadzone_rect,
                        scope_hud,
                        recoil_frac,
                        view_proj,
                        fps_eye,
                        fps_fwd,
                        fps_right,
                        fps_up,
                        &self.enemies,
                        locked_idx[fps_slot],
                        centered_idx[fps_slot],
                        char_fire_blocked_full[fps_slot],
                        self.close_threat_present,
                        self.prealarm_threat_present,
                        path_left_x,
                    );
                } else if !self.paused
                    && (char_fire_blocked_full[0].is_some() || char_fire_blocked_full[1].is_some())
                {
                    // Avviso visibile anche in 3ª persona quando una linea di tiro intercetta un personaggio
                    let sr = ctx.screen_rect();
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::new("char_fire_block_banner_3p"),
                    ));
                    let mut parts = Vec::new();
                    for (slot, tag) in [(0, "G1"), (1, "G2")] {
                        if let Some((kind, dist, ch_world)) = char_fire_blocked_full[slot] {
                            parts.push(format!(
                                "{tag}: {} ({dist:.0}m)",
                                kind.label().to_uppercase()
                            ));
                            let clip = view_proj * ch_world.extend(1.0);
                            if clip.w > 1e-4 {
                                let ndc = clip.truncate() / clip.w;
                                if ndc.x.abs() <= 1.05 && ndc.y.abs() <= 1.05 {
                                    let sx = sr.left() + (ndc.x * 0.5 + 0.5) * sr.width();
                                    let sy = sr.top() + (0.5 - ndc.y * 0.5) * sr.height();
                                    painter.circle_stroke(
                                        egui::pos2(sx, sy),
                                        22.0,
                                        egui::Stroke::new(
                                            2.2_f32,
                                            egui::Color32::from_rgb(255, 165, 35),
                                        ),
                                    );
                                }
                            }
                        }
                    }
                    let text = format!("⚠ FUOCO BLOCCATO (PERSONAGGIO) · {}", parts.join("  |  "));
                    let col = egui::Color32::from_rgb(255, 220, 120);
                    let border = egui::Color32::from_rgb(255, 165, 35);
                    let galley =
                        painter.layout_no_wrap(text, egui::FontId::monospace(13.5), col);
                    let pill = egui::Rect::from_center_size(
                        egui::pos2(sr.center().x, sr.top() + 28.0),
                        galley.size() + egui::vec2(18.0, 8.0),
                    );
                    painter.rect_filled(
                        pill,
                        5.0,
                        egui::Color32::from_rgba_unmultiplied(45, 22, 5, 210),
                    );
                    painter.rect_stroke(
                        pill,
                        5.0,
                        egui::Stroke::new(1.5_f32, border),
                        egui::StrokeKind::Outside,
                    );
                    painter.galley(
                        egui::pos2(
                            pill.center().x - galley.size().x * 0.5,
                            pill.center().y - galley.size().y * 0.5,
                        ),
                        galley,
                        col,
                    );
                }
                if self.show_minimap {
                    let active_origins: &[[f32; 3]] = if self.enemy_options.use_spawn_origins {
                        &self.enemy_options.spawn_origins
                    } else {
                        &[]
                    };
                    let fwd_local = road_inv_rot * forward_dir;
                    let minimap_cam_yaw = if fwd_local.x.hypot(fwd_local.z) > 1e-4 {
                        fwd_local.x.atan2(-fwd_local.z)
                    } else {
                        self.camera.yaw
                    };
                    let mut pyramid_half_angles = [0.0_f32; 2];
                    for slot in 0..2 {
                        if !active_slots[slot] {
                            continue;
                        }
                        let raw = self.player_scan_scale[slot];
                        if !is_no_pyramid_mode(raw) {
                            let eff_scale = self.camera.effective_scan_scale(slot, raw);
                            let dist_to_dome = DOME_RADIUS_XZ
                                + if self.camera.fps_is_pulled_back() && slot == fps_slot {
                                    self.camera.fps_pullback
                                } else {
                                    0.0
                                };
                            let half_w =
                                crate::state::scan_pyramid_half_side(dist_to_dome, eff_scale);
                            pyramid_half_angles[slot] = (half_w / DOME_RADIUS_XZ)
                                .atan()
                                .min(std::f32::consts::FRAC_PI_2);
                        }
                    }
                    draw_game_minimap_overlay(
                        ctx,
                        &self.player,
                        minimap_cam_yaw,
                        self.radar_angle,
                        &self.enemies,
                        &self.lasers,
                        active_slots,
                        locked_idx,
                        centered_idx,
                        &in_pyramid_mask,
                        &multishot_cand_mask,
                        &toxic_carrier_mask,
                        self.show_alarm_rings && self.close_threat_present,
                        self.show_alarm_rings && self.prealarm_threat_present,
                        self.show_barrier_dome,
                        crosshair_world_pos,
                        active_origins,
                        pyramid_half_angles,
                    );
                }
                {
                    // Numero di avversari nella cupola, in basso a sinistra poco sopra i riquadri egui
                    let n_in = self.enemies.iter().filter(|e| e.is_inside_dome()).count();
                    let sr = ctx.screen_rect();
                    let pos = egui::pos2(sr.left() + 18.0, sr.bottom() - 88.0);
                    ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::new("dome_enemy_count"),
                    ))
                    .text(
                        pos,
                        egui::Align2::LEFT_BOTTOM,
                        n_in.to_string(),
                        egui::FontId::proportional(24.0),
                        egui::Color32::from_rgb(120, 230, 255),
                    );
                }
                if !facing_expr_labels.is_empty() {
                    let sr = ctx.screen_rect();
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::new("character_facing_expr_labels"),
                    ));
                    let font = egui::FontId::proportional(16.0);
                    let text_col = egui::Color32::from_rgb(255, 235, 46);
                    let shadow_col = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 200);
                    for &(world_end, expr_num) in &facing_expr_labels {
                        let clip = view_proj * world_end.extend(1.0);
                        if clip.w > 1e-4 {
                            let ndc = clip.truncate() / clip.w;
                            if (0.0..=1.0).contains(&ndc.z)
                                && ndc.x.abs() <= 1.15
                                && ndc.y.abs() <= 1.15
                            {
                                let sx = sr.left() + (ndc.x * 0.5 + 0.5) * sr.width() + 6.0;
                                let sy = sr.top() + (0.5 - ndc.y * 0.5) * sr.height();
                                let label = expr_num.to_string();
                                painter.text(
                                    egui::pos2(sx + 1.0, sy + 1.0),
                                    egui::Align2::LEFT_CENTER,
                                    &label,
                                    font.clone(),
                                    shadow_col,
                                );
                                painter.text(
                                    egui::pos2(sx, sy),
                                    egui::Align2::LEFT_CENTER,
                                    &label,
                                    font.clone(),
                                    text_col,
                                );
                            }
                        }
                    }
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
                let over_ui = ctx.is_pointer_over_area() || ctx.wants_pointer_input();
                cursor_in_game_area =
                    self.game_cursor_inside && !modal_open && !over_ui;
                let edge_cursor_pos = if !modal_open && !self.paused {
                    if self.game_cursor_locked {
                        self.locked_cursor_logical
                    } else if cursor_in_game_area {
                        ctx.pointer_latest_pos()
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(pos) = edge_cursor_pos {
                    {
                        let sr = ctx.screen_rect();
                        let band = crate::state::MOUSE_EDGE_BAND_PX
                            .min(sr.width() * 0.16)
                            .min(sr.height() * 0.16)
                            .max(24.0);
                        let left_t = ((sr.left() + band - pos.x) / band).clamp(0.0, 1.0);
                        let right_t = ((pos.x - (sr.right() - band)) / band).clamp(0.0, 1.0);
                        let top_t = ((sr.top() + band - pos.y) / band).clamp(0.0, 1.0);
                        let bottom_t = ((pos.y - (sr.bottom() - band)) / band).clamp(0.0, 1.0);

                        if left_t > 0.0 {
                            edge_turn_x = -(0.35 + 0.65 * left_t);
                        } else if right_t > 0.0 {
                            edge_turn_x = 0.35 + 0.65 * right_t;
                        }

                        if left_t > 0.0 || right_t > 0.0 || top_t > 0.0 || bottom_t > 0.0 {
                            let painter = ctx.layer_painter(egui::LayerId::new(
                                egui::Order::Foreground,
                                egui::Id::new("game_mouse_edge_bands"),
                            ));
                            // Lampeggio netto (~3 Hz) basato sul clock reale (indipendente dallo scintillio stelle)
                            let t_sec = self.app_start_instant.elapsed().as_secs_f32();
                            let blink = if (t_sec * 3.0).fract() < 0.55 {
                                1.0_f32
                            } else {
                                0.10_f32
                            };
                            if left_t > 0.0 {
                                let alpha = ((52.0 + 88.0 * left_t) * blink) as u8;
                                let rect = egui::Rect::from_min_max(
                                    sr.left_top(),
                                    egui::pos2(sr.left() + band, sr.bottom()),
                                );
                                painter.rect_filled(
                                    rect,
                                    0.0,
                                    egui::Color32::from_rgba_unmultiplied(70, 215, 255, alpha),
                                );
                                painter.line_segment(
                                    [
                                        egui::pos2(sr.left() + band, sr.top()),
                                        egui::pos2(sr.left() + band, sr.bottom()),
                                    ],
                                    egui::Stroke::new(
                                        2.0_f32,
                                        egui::Color32::from_rgba_unmultiplied(
                                            130,
                                            240,
                                            255,
                                            ((alpha as f32 + 95.0 * blink).min(245.0)) as u8,
                                        ),
                                    ),
                                );
                                let cy = pos.y.clamp(sr.top() + 24.0, sr.bottom() - 24.0);
                                let cx = sr.left() + band * 0.5;
                                painter.text(
                                    egui::pos2(cx, cy),
                                    egui::Align2::CENTER_CENTER,
                                    "◀",
                                    egui::FontId::proportional(22.0),
                                    egui::Color32::from_rgba_unmultiplied(
                                        225,
                                        252,
                                        255,
                                        (80.0 + 175.0 * blink) as u8,
                                    ),
                                );
                            }
                            if right_t > 0.0 {
                                let alpha = ((52.0 + 88.0 * right_t) * blink) as u8;
                                let rect = egui::Rect::from_min_max(
                                    egui::pos2(sr.right() - band, sr.top()),
                                    sr.right_bottom(),
                                );
                                painter.rect_filled(
                                    rect,
                                    0.0,
                                    egui::Color32::from_rgba_unmultiplied(70, 215, 255, alpha),
                                );
                                painter.line_segment(
                                    [
                                        egui::pos2(sr.right() - band, sr.top()),
                                        egui::pos2(sr.right() - band, sr.bottom()),
                                    ],
                                    egui::Stroke::new(
                                        2.0_f32,
                                        egui::Color32::from_rgba_unmultiplied(
                                            130,
                                            240,
                                            255,
                                            ((alpha as f32 + 95.0 * blink).min(245.0)) as u8,
                                        ),
                                    ),
                                );
                                let cy = pos.y.clamp(sr.top() + 24.0, sr.bottom() - 24.0);
                                let cx = sr.right() - band * 0.5;
                                painter.text(
                                    egui::pos2(cx, cy),
                                    egui::Align2::CENTER_CENTER,
                                    "▶",
                                    egui::FontId::proportional(22.0),
                                    egui::Color32::from_rgba_unmultiplied(
                                        225,
                                        252,
                                        255,
                                        (80.0 + 175.0 * blink) as u8,
                                    ),
                                );
                            }
                            if top_t > 0.0 {
                                let alpha = ((46.0 + 82.0 * top_t) * blink) as u8;
                                let rect = egui::Rect::from_min_max(
                                    sr.left_top(),
                                    egui::pos2(sr.right(), sr.top() + band),
                                );
                                painter.rect_filled(
                                    rect,
                                    0.0,
                                    egui::Color32::from_rgba_unmultiplied(255, 200, 90, alpha),
                                );
                                painter.line_segment(
                                    [
                                        egui::pos2(sr.left(), sr.top() + band),
                                        egui::pos2(sr.right(), sr.top() + band),
                                    ],
                                    egui::Stroke::new(
                                        1.8_f32,
                                        egui::Color32::from_rgba_unmultiplied(
                                            255,
                                            225,
                                            135,
                                            ((alpha as f32 + 90.0 * blink).min(235.0)) as u8,
                                        ),
                                    ),
                                );
                            }
                            if bottom_t > 0.0 {
                                let alpha = ((46.0 + 82.0 * bottom_t) * blink) as u8;
                                let rect = egui::Rect::from_min_max(
                                    egui::pos2(sr.left(), sr.bottom() - band),
                                    sr.right_bottom(),
                                );
                                painter.rect_filled(
                                    rect,
                                    0.0,
                                    egui::Color32::from_rgba_unmultiplied(255, 200, 90, alpha),
                                );
                                painter.line_segment(
                                    [
                                        egui::pos2(sr.left(), sr.bottom() - band),
                                        egui::pos2(sr.right(), sr.bottom() - band),
                                    ],
                                    egui::Stroke::new(
                                        1.8_f32,
                                        egui::Color32::from_rgba_unmultiplied(
                                            255,
                                            225,
                                            135,
                                            ((alpha as f32 + 90.0 * blink).min(235.0)) as u8,
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                }
                let fps_hide_mouse_cursor = self.camera.first_person && !self.paused;
                if !fps_hide_mouse_cursor && (cursor_in_game_area || self.game_cursor_locked) {
                    match self.game_cursor_mode {
                        GameCursorMode::Default | GameCursorMode::CustomOs => {
                            if self.game_cursor_locked {
                                if let Some(pos) = self.locked_cursor_logical {
                                    // Durante il confinamento (CursorGrabMode::Locked) il cursore OS è congelato:
                                    // disegna una freccetta nitida nella posizione virtuale così si vede sempre dov'è rispetto alle bande.
                                    let painter = ctx.layer_painter(egui::LayerId::new(
                                        egui::Order::Foreground,
                                        egui::Id::new("locked_virtual_cursor_arrow"),
                                    ));
                                    // Freccetta composta da due poligoni convessi (punta + coda) nitidi e senza artefatti
                                    let fill =
                                        egui::Color32::from_rgba_unmultiplied(245, 250, 255, 235);
                                    let border = egui::Stroke::new(
                                        1.4_f32,
                                        egui::Color32::from_rgba_unmultiplied(12, 16, 24, 230),
                                    );
                                    let head = vec![
                                        pos,
                                        pos + egui::vec2(0.0, 15.5),
                                        pos + egui::vec2(11.5, 11.0),
                                    ];
                                    let tail = vec![
                                        pos + egui::vec2(3.6, 11.2),
                                        pos + egui::vec2(6.4, 10.2),
                                        pos + egui::vec2(9.6, 16.5),
                                        pos + egui::vec2(7.0, 17.8),
                                    ];
                                    painter.add(egui::Shape::convex_polygon(tail, fill, border));
                                    painter.add(egui::Shape::convex_polygon(head, fill, border));
                                }
                            }
                        }
                        GameCursorMode::CrosshairOs => {
                            if self.game_cursor_locked {
                                if let Some(pos) = self.locked_cursor_logical {
                                    let painter = ctx.layer_painter(egui::LayerId::new(
                                        egui::Order::Foreground,
                                        egui::Id::new("locked_virtual_cursor_cross"),
                                    ));
                                    let bg = egui::Stroke::new(
                                        3.0_f32,
                                        egui::Color32::from_rgba_unmultiplied(10, 14, 22, 200),
                                    );
                                    let fg = egui::Stroke::new(1.5_f32, egui::Color32::WHITE);
                                    let arm = 9.0_f32;
                                    for (a, b) in [
                                        (pos + egui::vec2(-arm, 0.0), pos + egui::vec2(arm, 0.0)),
                                        (pos + egui::vec2(0.0, -arm), pos + egui::vec2(0.0, arm)),
                                    ] {
                                        painter.line_segment([a, b], bg);
                                        painter.line_segment([a, b], fg);
                                    }
                                }
                            } else {
                                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
                            }
                        }
                        GameCursorMode::InGame => {
                            let reticle_pos = if self.game_cursor_locked {
                                self.locked_cursor_logical
                            } else {
                                ctx.pointer_latest_pos()
                            };
                            if let Some(pos) = reticle_pos {
                                let firing = self.input.mouse_left_down;
                                let aiming = self.input.mouse_right_down;
                                let color = if firing {
                                    egui::Color32::from_rgb(255, 110, 70)
                                } else if aiming {
                                    egui::Color32::from_rgb(255, 220, 80)
                                } else {
                                    egui::Color32::from_rgb(90, 235, 255)
                                };
                                let r = if firing { 10.0 } else { 12.0 };
                                let inner = 4.0;
                                let outer = r + 5.0;
                                let painter = ctx.layer_painter(egui::LayerId::new(
                                    egui::Order::Foreground,
                                    egui::Id::new("in_game_cursor_reticle"),
                                ));
                                let bg_stroke = egui::Stroke::new(
                                    3.0_f32,
                                    egui::Color32::from_rgba_unmultiplied(8, 12, 20, 180),
                                );
                                let fg_stroke = egui::Stroke::new(1.5_f32, color);
                                painter.circle_stroke(pos, r, bg_stroke);
                                painter.circle_stroke(pos, r, fg_stroke);
                                for dir in [
                                    egui::vec2(1.0, 0.0),
                                    egui::vec2(-1.0, 0.0),
                                    egui::vec2(0.0, 1.0),
                                    egui::vec2(0.0, -1.0),
                                ] {
                                    let p0 = pos + dir * inner;
                                    let p1 = pos + dir * outer;
                                    painter.line_segment([p0, p1], bg_stroke);
                                    painter.line_segment([p0, p1], fg_stroke);
                                }
                                painter.circle_filled(pos, 2.0, egui::Color32::WHITE);
                            }
                        }
                    }
                }
            });
            gpu.game_egui_state
                .handle_platform_output(&gpu.game_window, game_full_output.platform_output);
            self.input.mouse_edge_turn_x = edge_turn_x;
            let fps_hide_os_cursor =
                self.camera.first_person && !self.paused && cursor_in_game_area;
            let want_hidden = self.game_cursor_locked
                || fps_hide_os_cursor
                || (cursor_in_game_area && self.game_cursor_mode == GameCursorMode::InGame);
            if want_hidden != self.game_cursor_hidden {
                gpu.game_window.set_cursor_visible(!want_hidden);
                self.game_cursor_hidden = want_hidden;
            }
            if !want_hidden
                && cursor_in_game_area
                && self.game_cursor_mode == GameCursorMode::CustomOs
            {
                if let Some(ref custom) = self.custom_game_cursor {
                    gpu.game_window.set_cursor(custom.clone());
                }
            }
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

        // Helper condiviso per disegnare la scena 3D sia nel pass principale sia nel cannocchiale PiP
        let draw_3d_scene = |pass: &mut wgpu::RenderPass<'_>, is_scope: bool| {
            let (cam_bg, uni_bg) = if is_scope {
                (&gpu.scope_camera_bind_group, &gpu.scope_universe_camera_bind_group)
            } else {
                (&gpu.camera_bind_group, &gpu.universe_camera_bind_group)
            };
            pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);

            // -1. Sfera universo esterna (nera, vista dall'interno) + stelle puntiformi ancorate al Nord del piano
            if self.show_universe || is_scope {
                pass.set_pipeline(&gpu.universe_sphere_pipeline);
                pass.set_bind_group(0, uni_bg, &[]);
                pass.set_vertex_buffer(0, gpu.universe_sphere_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.universe_sphere_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.universe_sphere_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..gpu.universe_sphere_index_count, 0, 0..1);
            }
            if self.show_universe {
                let deepsky_count = self.universe_deepsky.len().min(MAX_UNIVERSE_DEEPSKY) as u32;
                if deepsky_count > 0 {
                    pass.set_pipeline(&gpu.universe_deepsky_pipeline);
                    pass.set_bind_group(0, uni_bg, &[]);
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
                    pass.set_bind_group(0, uni_bg, &[]);
                    pass.set_vertex_buffer(0, gpu.universe_star_vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, gpu.universe_star_instance_buffer.slice(..));
                    pass.set_index_buffer(
                        gpu.universe_star_index_buffer.slice(..),
                        wgpu::IndexFormat::Uint16,
                    );
                    pass.draw_indexed(0..6, 0, 0..star_count);
                }
            }

            // 0. Piano terreno texturizzato 128×128 (0: nessuno, 1: erba, 2: sabbia, 3: terriccio, 4: vetro)
            if self.ground_terrain >= 1 && self.ground_terrain <= 4 {
                let bg = &gpu.ground_bind_groups[(self.ground_terrain - 1) as usize];
                if self.ground_terrain == 4 {
                    pass.set_pipeline(&gpu.ground_glass_pipeline);
                } else {
                    pass.set_pipeline(&gpu.ground_pipeline);
                }
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, bg, &[]);
                pass.set_vertex_buffer(0, gpu.ground_vertex_buffer.slice(..));
                pass.draw(0..6, 0..1);
            }

            // 0b. Linee guida alzo e arco cupola esterna (#808000F0, priorità minima nel disegno)
            if !aim_guide_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.aim_guide_vertex_buffer.slice(..));
                pass.draw(0..aim_guide_verts.len() as u32, 0..1);
            }

            // 0c. Linee gestione avversari (es. avversario -> torretta #80808080)
            if !enemy_line_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.enemy_line_vertex_buffer.slice(..));
                pass.draw(0..enemy_line_verts.len() as u32, 0..1);
            }

            // 1. Griglia 3D (tondo irregolare con bordi sfumati coerente coi terreni)
            if self.show_grid {
                pass.set_pipeline(&gpu.grid_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.grid_vertex_buffer.slice(..));
                pass.draw(0..gpu.grid_vertex_count, 0..1);
            }

            // 2. Freccia direzionale e bussola 3D
            if !arrow_verts.is_empty() {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.arrow_vertex_buffer.slice(..));
                pass.draw(0..arrow_verts.len() as u32, 0..1);
            }

            // 3. Naso (parallelepipedo + piramide) e raggi laser
            if !cyl_instances.is_empty() {
                pass.set_pipeline(&gpu.cylinder_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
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

            // 3b. Torretta e cannoni 3D texturizzati (nascosti nel cannocchiale coassiale)
            if !is_scope {
                if !turret_mesh_instances.is_empty() {
                    let m = gpu.active_turret_mesh(draw_turret_mh);
                    pass.set_pipeline(&gpu.textured_mesh_pipeline);
                    pass.set_bind_group(0, cam_bg, &[]);
                    pass.set_bind_group(1, &m.texture_bind_group, &[]);
                    pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                    pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.index_count, 0, 0..turret_mesh_instances.len() as u32);
                }
                if !cannon_mesh_instances.is_empty() {
                    let m = gpu.active_cannon_mesh(draw_turret_mh);
                    pass.set_pipeline(&gpu.textured_mesh_pipeline);
                    pass.set_bind_group(0, cam_bg, &[]);
                    pass.set_bind_group(1, &m.texture_bind_group, &[]);
                    pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                    pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.index_count, 0, 0..cannon_mesh_instances.len() as u32);
                }
                if !cannon_recoil_mesh_instances.is_empty() {
                    let m = gpu.active_cannon_recoil_mesh(draw_turret_mh);
                    pass.set_pipeline(&gpu.textured_mesh_pipeline);
                    pass.set_bind_group(0, cam_bg, &[]);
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
            }

            // 4. Scafo cubo (con alpha blending) e marker origine
            pass.set_pipeline(&gpu.sphere_pipeline);
            pass.set_bind_group(0, cam_bg, &[]);
            pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
            pass.set_vertex_buffer(0, gpu.sphere_vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, gpu.sphere_instance_buffer.slice(..));
            pass.set_index_buffer(gpu.sphere_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..gpu.sphere_index_count, 0, 0..instances.len() as u32);

            // 5. Contorni spigoli + cerchi lock 3D (senza piramide nel cannocchiale)
            let outline_draw_count = if is_scope {
                outline_scope_count
            } else {
                outline_verts.len()
            };
            if outline_draw_count > 0 {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.outline_vertex_buffer.slice(..));
                pass.draw(0..outline_draw_count as u32, 0..1);
            }

            // 6. Cupola di protezione interna (opzionale, rosa chiarissimo trasparente) + cupola esterna
            if self.show_barrier_dome {
                if barrier_wire_draw_count > 0 {
                    pass.set_pipeline(&gpu.line_pipeline);
                    pass.set_bind_group(0, cam_bg, &[]);
                    pass.set_vertex_buffer(0, gpu.barrier_wire_vertex_buffer.slice(..));
                    pass.draw(0..barrier_wire_draw_count, 0..1);
                }

                pass.set_pipeline(&gpu.barrier_dome_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.barrier_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.barrier_instance_buffer.slice(..));
                pass.set_index_buffer(
                    gpu.barrier_index_buffer.slice(..),
                    wgpu::IndexFormat::Uint16,
                );
                pass.draw_indexed(0..gpu.barrier_index_count, 0, 0..1);
            }

            if self.show_outer_dome && dome_wire_draw_count > 0 {
                pass.set_pipeline(&gpu.line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.dome_wire_vertex_buffer.slice(..));
                pass.draw(0..dome_wire_draw_count, 0..1);
            }

            if self.show_outer_dome || self.outer_dome_flicker_timer > 0.0 {
                pass.set_pipeline(&gpu.dome_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.dome_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dome_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dome_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dome_index_count, 0, 0..1);
            }

            let hex_fill_draw_count = if is_scope {
                hex_fill_scope_count
            } else {
                hex_fill_verts.len()
            };
            if hex_fill_draw_count > 0 {
                pass.set_pipeline(&gpu.hex_fill_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.hex_fill_vertex_buffer.slice(..));
                pass.draw(0..hex_fill_draw_count as u32, 0..1);
            }

            // 7. Puntini/sfere (scintille, impatti cupola; fumo/fiamma cannone omessi nel cannocchiale) + nemici Sonda, Caccia, Corazzato, asteroidi e personaggi
            let dot_draw_count = if is_scope {
                dot_instances_scope_count
            } else {
                dot_instances.len()
            };
            if dot_draw_count > 0 {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
                pass.set_vertex_buffer(0, gpu.dot_vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, gpu.dot_instance_buffer.slice(..));
                pass.set_index_buffer(gpu.dot_index_buffer.slice(..), wgpu::IndexFormat::Uint16);
                pass.draw_indexed(0..gpu.dot_index_count, 0, 0..dot_draw_count as u32);
            }
            if !scout_mesh_instances.is_empty() {
                let m = gpu.active_scout_mesh(draw_scout_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..scout_mesh_instances.len() as u32);
            }
            if !asteroide1_mesh_instances.is_empty() {
                let m = &gpu.asteroide1_mesh;
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..asteroide1_mesh_instances.len() as u32);
            }
            if !asteroide2_mesh_instances.is_empty() {
                let m = &gpu.asteroide2_mesh;
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..asteroide2_mesh_instances.len() as u32);
            }
            for (mesh, instances) in [
                (&gpu.pachul_mesh, &pachul_mesh_instances),
                (&gpu.daryl_mesh, &daryl_mesh_instances),
                (&gpu.daryl_left_leg_mesh, &daryl_left_leg_mesh_instances),
                (&gpu.daryl_right_leg_mesh, &daryl_right_leg_mesh_instances),
                (&gpu.galatto_mesh, &galatto_mesh_instances),
                (&gpu.galatto_left_arm_mesh, &galatto_left_arm_mesh_instances),
            ] {
                if !instances.is_empty() {
                    pass.set_pipeline(&gpu.textured_mesh_pipeline);
                    pass.set_bind_group(0, cam_bg, &[]);
                    pass.set_bind_group(1, &mesh.texture_bind_group, &[]);
                    pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                    pass.set_vertex_buffer(1, mesh.instance_buffer.slice(..));
                    pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.index_count, 0, 0..instances.len() as u32);
                }
            }
            if !striker_mesh_instances.is_empty() {
                let m = gpu.active_striker_mesh(draw_striker_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..striker_mesh_instances.len() as u32);
            }
            if !heavy_mesh_instances.is_empty() {
                let m = gpu.active_heavy_mesh(draw_heavy_mh);
                pass.set_pipeline(&gpu.textured_mesh_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &m.texture_bind_group, &[]);
                pass.set_vertex_buffer(0, m.vertex_buffer.slice(..));
                pass.set_vertex_buffer(1, m.instance_buffer.slice(..));
                pass.set_index_buffer(m.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.index_count, 0, 0..heavy_mesh_instances.len() as u32);
            }
            if !enemy_frustum_instances.is_empty() {
                pass.set_pipeline(&gpu.sphere_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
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
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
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
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_bind_group(1, &gpu.asteroid_atlas_bind_group, &[]);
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
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.toxic_fill_vertex_buffer.slice(..));
                pass.draw(0..toxic_fill_verts.len() as u32, 0..1);
            }
            if !toxic_line_verts.is_empty() {
                pass.set_pipeline(&gpu.bg_line_pipeline);
                pass.set_bind_group(0, cam_bg, &[]);
                pass.set_vertex_buffer(0, gpu.toxic_line_vertex_buffer.slice(..));
                pass.draw(0..toxic_line_verts.len() as u32, 0..1);
            }
        };

        // Pass 1: Scena 3D principale con MSAA 4x
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu.msaa_view,
                    resolve_target: Some(&game_color_view),
                    ops: wgpu::Operations {
                        // Colore sfondo personalizzabile quando la sfera universo è disattiva (default #08102F)
                        load: wgpu::LoadOp::Clear({
                            let bg_lin =
                                crate::state::srgb_u8_to_linear_rgb(self.bg_color_no_universe);
                            wgpu::Color {
                                r: bg_lin[0] as f64,
                                g: bg_lin[1] as f64,
                                b: bg_lin[2] as f64,
                                a: 1.0,
                            }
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
            draw_3d_scene(&mut pass, false);
        }

        // Pass 1a: Cannocchiale ottico circolare 1ª persona (solo quando arretrato e abilitato)
        if let Some((vxi, vyi, vwi, vhi)) = scope_viewport {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fps_scope_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &gpu.msaa_view,
                    resolve_target: Some(&game_color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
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
            pass.set_viewport(vxi as f32, vyi as f32, vwi as f32, vhi as f32, 0.0, 1.0);
            pass.set_scissor_rect(vxi, vyi, vwi, vhi);
            // Maschera depth-only: blocca i 4 angoli fuori dal cerchio preservando la scena 3D sottostante
            pass.set_pipeline(&gpu.scope_mask_pipeline);
            pass.draw(0..3, 0..1);
            draw_3d_scene(&mut pass, true);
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
        if ui_actions.save_custom_first_launch_clicked {
            self.save_custom_first_launch();
        }
        if ui_actions.clear_custom_first_launch_clicked {
            self.clear_custom_first_launch();
        }
        if ui_actions.open_first_launch_confirm_clicked {
            if crate::state::has_custom_first_launch_json() {
                self.first_launch_preset = crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX;
            } else if self.first_launch_preset == crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX {
                self.first_launch_preset = 0;
            }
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
            self.player_fire_requests = [0, 0];
            self.player_hits = [0, 0];
            self.player_misses = [0, 0];
            self.character_stats = [CharacterStats::default(); 3];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.enemies_retreated = 0;
            self.enemies.clear();
            self.striker_gunfire.clear();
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
            self.sniffer_density_timer = [0.0, 0.0];
            self.sniffer_density_target_id = [None, None];
            self.sniffer_ignored_id = [None, None];
            self.sniffer_ignored_timer = [0.0, 0.0];
            self.red_lock_hold_id = [None, None];
            self.red_lock_hold_secs = [0.0, 0.0];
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
            self.player_fire_requests = [0, 0];
            self.player_hits = [0, 0];
            self.player_misses = [0, 0];
            self.character_stats = [CharacterStats::default(); 3];
            self.enemies_shot_down = 0;
            self.enemies_barrier_destroyed = 0;
            self.enemies_retreated = 0;
            self.enemies.clear();
            self.striker_gunfire.clear();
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
            self.sniffer_density_timer = [0.0, 0.0];
            self.sniffer_density_target_id = [None, None];
            self.sniffer_ignored_id = [None, None];
            self.sniffer_ignored_timer = [0.0, 0.0];
            self.red_lock_hold_id = [None, None];
            self.red_lock_hold_secs = [0.0, 0.0];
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
        if ui_actions.new_interstellar_dest_clicked {
            self.interstellar_dest_yaw =
                self.rng.range_f32(-std::f32::consts::PI, std::f32::consts::PI);
            self.interstellar_dest_pitch = self.rng.range_f32(0.04, 0.38);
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
        if let Some(seek_s) = ui_actions.seek_bg_music {
            self.audio.seek_background_music(
                self.audio_enabled,
                self.audio_music_enabled,
                self.audio_music_volume_pct,
                &self.audio_music_track,
                self.audio_music_range_enabled,
                self.audio_music_end_s,
                seek_s,
            );
        } else if ui_actions.restart_bg_music {
            self.audio.restart_background_music(
                self.audio_enabled,
                self.audio_volume_pct,
                self.audio_music_enabled,
                self.audio_music_volume_pct,
                &self.audio_music_track,
                self.audio_music_range_enabled,
                self.audio_music_start_s,
                self.audio_music_end_s,
            );
        } else {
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
}
