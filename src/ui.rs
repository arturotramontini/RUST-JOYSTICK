use dualsense_mac::DualSenseState;
use glam::Vec3;

use crate::enemies::{
    draw_enemies_panel, toxic_carrier_minimap_captured_rgb, EnemyOptions,
    TOXIC_CARRIER_MINIMAP_RGB,
};
use crate::haptics::{HapticsOptions, HapticsTestAction};
use crate::state::{
    ray_hit_dome, sanitize_save_name, CameraState, ControlDevice, Enemy, EnemyKind,
    GameCursorMode, LaserShot, MatchPhase, PlayerState, ShotSound, APP_VERSION, BARRIER_RADIUS,
    NAMED_STATE_PREFIX, TARGET_FPS,
};
use crate::trackpad::TrackpadFinger;

#[derive(Clone, Debug, Default)]
pub struct TrackpadUiState {
    pub connected: bool,
    pub external_magic_trackpad: bool,
    pub device_count: usize,
    pub fingers: Vec<TrackpadFinger>,
    pub pressure: f32,
    pub stage: i64,
    pub left_down: bool,
    pub right_down: bool,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub pinch: f32,
    pub rotation: f32,
}

#[derive(Clone, Debug, Default)]
pub struct MagicMouseUiState {
    pub connected: bool,
    pub device_count: usize,
    pub fingers: Vec<TrackpadFinger>,
    pub left_down: bool,
    pub right_down: bool,
    pub scroll_x: f32,
    pub scroll_y: f32,
}

#[derive(Default)]
pub struct UiActions {
    pub open_save_dialog_clicked: bool,
    pub save_default_only_clicked: bool,
    pub save_with_name_clicked: bool,
    pub cancel_save_dialog: bool,
    pub open_load_dialog_clicked: bool,
    pub refresh_load_list_clicked: bool,
    pub load_default_clicked: bool,
    pub load_named_match: Option<String>,
    pub delete_named_match: Option<String>,
    pub cancel_load_dialog: bool,
    pub reset_clicked: bool,
    pub reset_view_clicked: bool,
    pub open_first_launch_confirm_clicked: bool,
    pub confirm_first_launch: bool,
    pub cancel_first_launch: bool,
    pub save_custom_first_launch_clicked: bool,
    pub clear_custom_first_launch_clicked: bool,
    pub reset_scores_clicked: bool,
    pub start_match_clicked: bool,
    pub stop_match_clicked: bool,
    pub toggle_pause_clicked: bool,
    pub change_universe_clicked: bool,
    pub new_interstellar_dest_clicked: bool,
    pub regenerate_spawn_origins_clicked: bool,
    pub test_shot_sound: Option<EnemyKind>,
    pub test_barrier_sound: bool,
    pub test_laser_sound: Option<usize>,
    pub restart_bg_music: bool,
    pub seek_bg_music: Option<f32>,
    pub test_haptics: Option<HapticsTestAction>,
    pub exit_action: Option<bool>,
    pub cancel_exit: bool,
}

pub struct UiStateMut<'a> {
    pub fps: f64,
    pub avg_calc_ms: f64,
    pub budget_ms: f64,
    pub pad_connected: bool,
    pub pad_usb_connected: bool,
    pub pad_bt_connected: bool,
    pub pad_output_io_return: i32,
    pub pad_output_sent_count: u64,
    pub raw_pad_state: &'a DualSenseState,
    pub sticks: ((f32, f32), (f32, f32)),
    pub player: &'a PlayerState,
    pub camera: &'a mut CameraState,
    pub active_lasers: usize,
    pub enemies: &'a [Enemy],
    pub player_enabled: &'a mut [bool; 2],
    pub player_auto: &'a mut [bool; 2],
    pub player_sniffer: &'a mut [bool; 2],
    pub player_sniffer_density: &'a mut [bool; 2],
    pub player_sniffer_density_radius: &'a mut [f32; 2],
    pub player_sniffer_density_min: &'a mut [u8; 2],
    pub player_auto_elevation: &'a mut [bool; 2],
    pub player_fire_only_centered: &'a mut [bool; 2],
    pub player_double_fire_rate: &'a mut [bool; 2],
    pub player_red_lock_fire_delay_ms: &'a mut [u16; 2],
    pub laser_instant_hit: &'a mut bool,
    pub laser_speed: &'a mut f32,
    pub player_devices: &'a mut [ControlDevice; 2],
    pub player_sight_on: &'a mut [bool; 2],
    pub player_burst_count: &'a mut [u16; 2],
    pub burst_remaining: [u16; 2],
    pub burst_exhausted: [bool; 2],
    pub player_scan_scale: &'a mut [u8; 2],
    pub player_multishot: &'a mut [u8; 2],
    pub player_scores: [u32; 2],
    pub player_kills: [u32; 2],
    pub player_shots_fired: [u32; 2],
    pub player_fire_requests: [u32; 2],
    pub player_hits: [u32; 2],
    pub player_misses: [u32; 2],
    pub match_phase: MatchPhase,
    pub paused: bool,
    pub match_duration_secs: &'a mut u32,
    pub continuous_mode: &'a mut bool,
    pub match_time_left: f32,
    pub match_elapsed_secs: f32,
    pub match_total_enemies: &'a mut u32,
    pub max_concurrent_enemies: &'a mut u32,
    pub enemy_speed_mult: &'a mut f32,
    pub enemies_remaining: u32,
    pub enemies_shot_down: u32,
    pub enemies_barrier_destroyed: u32,
    pub enemies_retreated: u32,
    pub swap_sticks: &'a mut bool,
    pub invert_cannon_y: &'a mut bool,
    pub rotate_turret_with_world: &'a mut bool,
    pub yaw_detent_ms: &'a mut u32,
    pub show_joystick_widget: &'a mut bool,
    pub show_trackpad_widget: &'a mut bool,
    pub trackpad_ui: &'a TrackpadUiState,
    pub show_magic_mouse_widget: &'a mut bool,
    pub magic_mouse_ui: &'a MagicMouseUiState,
    pub show_grid: &'a mut bool,
    pub show_compass: &'a mut bool,
    pub show_minimap: &'a mut bool,
    pub show_arrow: &'a mut bool,
    pub show_outer_dome: &'a mut bool,
    pub show_dome_breaches: &'a mut bool,
    pub show_alarm_rings: &'a mut bool,
    pub alarm_priority_target: &'a mut bool,
    pub block_fire_on_character: &'a mut bool,
    pub sniffer_aim_line: &'a mut bool,
    pub show_game_scores: &'a mut bool,
    pub show_game_bottom_hud: &'a mut bool,
    pub show_game_clock: &'a mut bool,
    pub show_game_options_btn: &'a mut bool,
    pub interstellar_travel: &'a mut bool,
    pub interstellar_ship_align: &'a mut bool,
    pub interstellar_speed: &'a mut f32,
    pub interstellar_route_markers: &'a mut bool,
    pub interstellar_route_ref_points: &'a mut bool,
    pub interstellar_ref_ns_pct: &'a mut f32,
    pub interstellar_ref_we_pct: &'a mut f32,
    pub interstellar_road_color: &'a mut String,
    pub interstellar_road_height: &'a mut f32,
    pub interstellar_asteroids_enabled: &'a mut bool,
    pub interstellar_geometric_asteroids: &'a mut bool,
    pub show_barrier_dome: &'a mut bool,
    pub show_universe: &'a mut bool,
    pub bg_color_no_universe: &'a mut [u8; 3],
    pub universe_twinkle: &'a mut bool,
    pub show_outer_wire: &'a mut bool,
    pub show_barrier_wire: &'a mut bool,
    pub cull_outer_wire_back: &'a mut bool,
    pub cull_barrier_wire_back: &'a mut bool,
    pub ground_terrain: &'a mut u8,
    pub ground_glass_alpha_pct: &'a mut f32,
    pub show_enemy_droplines: &'a mut bool,
    pub show_aim_arc_guides: &'a mut bool,
    pub character_options: &'a mut [crate::characters::CharacterOptions; 3],
    pub character_stats: [crate::characters::CharacterStats; 3],
    pub pachul_camera_follow: &'a mut bool,
    pub camera_follow_character: &'a mut crate::characters::CharacterKind,
    pub enemy_options: &'a mut EnemyOptions,
    pub active_striker_trails_count: usize,
    pub active_toxic_trails_count: usize,
    pub armed_toxic_carriers_count: usize,
    pub depth_lighting_fog: &'a mut bool,
    pub hide_scan_on_lock: &'a mut bool,
    pub show_scan_tunnel: &'a mut bool,
    pub show_scan_target_slice: &'a mut bool,
    pub audio_available: bool,
    pub audio_enabled: &'a mut bool,
    pub audio_laser_enabled: &'a mut bool,
    pub player_shot_sound: &'a mut [ShotSound; 2],
    pub audio_hit_enabled: &'a mut bool,
    pub audio_barrier_enabled: &'a mut bool,
    pub audio_volume_pct: &'a mut f32,
    pub audio_music_enabled: &'a mut bool,
    pub audio_music_volume_pct: &'a mut f32,
    pub audio_music_loop: &'a mut bool,
    pub audio_music_track: &'a mut String,
    pub available_music_tracks: &'a [crate::audio::AudioTrack],
    pub audio_music_range_enabled: &'a mut bool,
    pub audio_music_start_s: &'a mut f32,
    pub audio_music_end_s: &'a mut f32,
    pub audio_music_track_duration_s: Option<f32>,
    pub audio_music_pos_s: Option<f32>,
    pub audio_music_seek_s: &'a mut f32,
    pub haptics_options: &'a mut HapticsOptions,
    pub color_wheel_hsva: &'a mut [f32; 4],
    pub color_wheel_hex: &'a mut String,
    pub show_help: &'a mut bool,
    pub show_exit_confirm: bool,
    pub show_first_launch_confirm: bool,
    pub first_launch_preset: &'a mut usize,
    pub first_run: bool,
    pub show_save_dialog: bool,
    pub save_match_name: &'a mut String,
    pub show_load_dialog: bool,
    pub saved_match_names: &'a [String],
    pub move_speed_pct: &'a mut f32,
    pub rot_speed_pct: &'a mut f32,
    pub auto_yaw_enabled: &'a mut bool,
    pub auto_yaw_deg_per_sec: &'a mut f32,
    pub auto_yaw_paused: &'a mut bool,
    pub mouse_sens_pct: &'a mut f32,
    pub stick_sens_pct: &'a mut f32,
    pub game_cursor_mode: &'a mut GameCursorMode,
    pub mouse_lock_in_game: &'a mut bool,
    pub sphere_alpha_pct: &'a mut f32,
    pub hud_alpha_pct: &'a mut f32,
    pub hud_bg_pct: &'a mut f32,
    pub nose_alpha_pct: &'a mut f32,
    pub turret_scale: &'a mut f32,
    pub use_turret_mesh: &'a mut bool,
    pub turret_mesh_mh: &'a mut bool,
    pub turret_dark_color: &'a mut bool,
    pub last_save_status: &'a str,
}

#[inline]
pub(crate) fn hud_group_fill() -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(18, 22, 32, 76)
}

pub fn draw_hud_ui(ctx: &egui::Context, state: &mut UiStateMut<'_>) -> UiActions {
    let mut actions = UiActions::default();
    let ((lx, ly), (rx, ry)) = state.sticks;
    let calc_pct = (state.avg_calc_ms / state.budget_ms * 100.0).min(999.0);

    let bg_a = (*state.hud_bg_pct / 100.0 * 255.0).clamp(25.0, 255.0) as u8;
    ctx.style_mut(|s| {
        s.text_styles.insert(
            egui::TextStyle::Small,
            egui::FontId::proportional(11.5),
        );
        s.text_styles.insert(
            egui::TextStyle::Body,
            egui::FontId::proportional(14.0),
        );
        s.text_styles.insert(
            egui::TextStyle::Button,
            egui::FontId::proportional(14.0),
        );
        s.text_styles.insert(
            egui::TextStyle::Monospace,
            egui::FontId::monospace(13.5),
        );
        s.text_styles.insert(
            egui::TextStyle::Heading,
            egui::FontId::proportional(20.0),
        );
        s.visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(12, 14, 20, bg_a);
        // Menu a tendina (ComboBox) e tooltip restano ben leggibili sopra i controlli sottostanti
        s.visuals.window_fill = egui::Color32::from_rgba_unmultiplied(16, 20, 28, 220);
        s.visuals.extreme_bg_color = egui::Color32::from_rgba_unmultiplied(8, 10, 16, 96);
        s.visuals.faint_bg_color = egui::Color32::from_rgba_unmultiplied(16, 20, 28, 52);
        s.visuals.widgets.noninteractive.bg_fill =
            egui::Color32::from_rgba_unmultiplied(14, 17, 24, 68);
        s.visuals.widgets.inactive.bg_fill =
            egui::Color32::from_rgba_unmultiplied(28, 35, 48, 110);
        s.visuals.widgets.hovered.bg_fill =
            egui::Color32::from_rgba_unmultiplied(40, 50, 68, 150);
        s.visuals.widgets.active.bg_fill =
            egui::Color32::from_rgba_unmultiplied(52, 65, 88, 180);
    });
    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ctx.style())
                .fill(egui::Color32::from_rgba_unmultiplied(12, 14, 20, bg_a))
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ctx, |ui| {
            let mut force_panels_open: Option<bool> = None;
            ui.horizontal(|ui| {
                if ui
                    .button("Minimizza tutti")
                    .on_hover_text("Chiude tutti i sotto-riquadri delle opzioni.")
                    .clicked()
                {
                    force_panels_open = Some(false);
                }
                if ui
                    .button("Espandi tutti")
                    .on_hover_text("Espande tutti i sotto-riquadri delle opzioni.")
                    .clicked()
                {
                    force_panels_open = Some(true);
                }
            });
            ui.add_space(6.0);

            egui::ScrollArea::vertical().show(ui, |ui| {
                // Riquadro 1: FPS & Telemetria (minimizzabile)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new(format!(
                                "FPS & Telemetria ({:.1} / {})",
                                state.fps, TARGET_FPS
                            ))
                            .strong()
                            .color(egui::Color32::from_rgb(110, 235, 145)),
                        )
                        .id_salt("fps_telemetry_box")
                        .default_open(true)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "FPS: {:.1} / {} ({:.0} ms)",
                                    state.fps, TARGET_FPS, state.budget_ms
                                ))
                                .strong()
                                .size(16.0)
                                .color(egui::Color32::from_rgb(110, 235, 145)),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "Calcolo frame: {:.2} ms / {:.0} ms ({:.1}%)",
                                    state.avg_calc_ms, state.budget_ms, calc_pct
                                ))
                                .color(egui::Color32::from_rgb(200, 220, 245)),
                            );
                            ui.separator();

                            let pad_label = if state.pad_usb_connected {
                                egui::RichText::new("DualSense: Connesso (USB)")
                                    .color(egui::Color32::from_rgb(110, 220, 255))
                            } else if state.pad_connected {
                                egui::RichText::new("DualSense: Connesso (Bluetooth)")
                                    .color(egui::Color32::from_rgb(170, 210, 255))
                            } else {
                                egui::RichText::new("DualSense: Non connesso")
                                    .color(egui::Color32::from_rgb(230, 160, 90))
                            };
                            ui.label(pad_label);
                            if state.pad_connected {
                                let (bat_text, bat_col) = dualsense_battery_visual(
                                    state.raw_pad_state.battery_percent,
                                    true,
                                );
                                ui.label(
                                    egui::RichText::new(format!("Batteria DualSense: {bat_text}"))
                                        .color(bat_col),
                                );
                                ui.label(format!(
                                    "L: ({:+.2}, {:+.2})  R: ({:+.2}, {:+.2})",
                                    lx, ly, rx, ry
                                ));
                                ui.small(format!(
                                    "Gyro: ({}, {}, {})",
                                    state.raw_pad_state.motion.gyro[0],
                                    state.raw_pad_state.motion.gyro[1],
                                    state.raw_pad_state.motion.gyro[2]
                                ));
                            }

                            ui.label(format!(
                                "Pos: ({:.2}, {:.2}, {:.2}) | Accel: {:.2}x",
                                state.player.pos.x,
                                state.player.pos.y,
                                state.player.pos.z,
                                state.player.move_accel_mult
                            ));
                            ui.label(format!(
                                "Yaw: {:.1}° | Pitch: {:.1}° | Roll: {:.1}°",
                                state.camera.yaw.to_degrees(),
                                state.camera.pitch.to_degrees(),
                                state.camera.roll.to_degrees()
                            ));
                            ui.label(format!(
                                "Alzo G1: {:.1}° | Alzo G2: {:.1}° | Laser: {}",
                                state.player.nose_pitch.to_degrees(),
                                state.player.cannon2_pitch.to_degrees(),
                                state.active_lasers
                            ));
                            let dome_enemies_count =
                                state.enemies.iter().filter(|e| e.is_inside_dome()).count();
                            let enemy_info = if let Some(min_dist) = state
                                .enemies
                                .iter()
                                .filter(|e| e.is_inside_dome())
                                .map(|e| (e.pos - state.player.pos).length())
                                .reduce(f32::min)
                            {
                                if *state.continuous_mode {
                                    format!(
                                        "Nemici: {}/{} (in cupola: {}) | ∞ continuo (vicino: {:.1} m)",
                                        state.enemies.len(),
                                        *state.max_concurrent_enemies,
                                        dome_enemies_count,
                                        min_dist
                                    )
                                } else {
                                    format!(
                                        "Nemici: {}/{} (in cupola: {}) | rimasti {}/{} (vicino: {:.1} m)",
                                        state.enemies.len(),
                                        *state.max_concurrent_enemies,
                                        dome_enemies_count,
                                        state.enemies_remaining,
                                        *state.match_total_enemies,
                                        min_dist
                                    )
                                }
                            } else if *state.continuous_mode {
                                format!(
                                    "Nemici: {}/{} (in cupola: 0) | ∞ continuo",
                                    state.enemies.len(),
                                    *state.max_concurrent_enemies,
                                )
                            } else {
                                format!(
                                    "Nemici: {}/{} (in cupola: 0) | rimasti {}/{}",
                                    state.enemies.len(),
                                    *state.max_concurrent_enemies,
                                    state.enemies_remaining,
                                    *state.match_total_enemies
                                )
                            };
                            ui.label(enemy_info);
                            let total_fired =
                                state.player_shots_fired[0] + state.player_shots_fired[1];
                            let total_misses = state.player_misses[0] + state.player_misses[1];
                            let total_eff = if total_fired > 0 {
                                (state.enemies_shot_down as f32 / total_fired as f32) * 100.0
                            } else {
                                0.0
                            };
                            ui.label(format!(
                                "Colpi: {} sparati | {} abb. | {} vuoto ({:.1}%) | Cupola: {} | Dileguati: {}",
                                total_fired,
                                state.enemies_shot_down,
                                total_misses,
                                total_eff,
                                state.enemies_barrier_destroyed,
                                state.enemies_retreated
                            ));
                            if let Some((char_total, char_detail)) =
                                format_character_kills_summary(&state.character_stats)
                            {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Personaggi: {} abb. ({})",
                                        char_total, char_detail
                                    ))
                                    .color(egui::Color32::from_rgb(255, 195, 110)),
                                );
                            }
                            ui.add_space(4.0);
                            if ui.button("Azzera punteggi").clicked() {
                                actions.reset_scores_clicked = true;
                            }
                        });
                    });

                ui.add_space(6.0);

                // Riquadro Countdown / Partita (impostabile fino a 20000 s, modalità Continuo e minimizzabile)
                let is_continuous = *state.continuous_mode;
                let shown_secs = match state.match_phase {
                    MatchPhase::Idle => *state.match_duration_secs,
                    MatchPhase::Running => state.match_time_left.ceil().max(0.0) as u32,
                    MatchPhase::Finished => 0,
                };
                let shown_hms = format_hms(shown_secs);
                let countdown_hdr = if is_continuous {
                    if state.paused {
                        String::from("Countdown — ∞ Continuo (IN PAUSA)")
                    } else {
                        String::from("Countdown — ∞ Continuo")
                    }
                } else {
                    match state.match_phase {
                        MatchPhase::Idle if state.paused => {
                            format!("Countdown — {} (IN PAUSA)", shown_hms)
                        }
                        MatchPhase::Idle => format!("Countdown — {} (Pronto)", shown_hms),
                        MatchPhase::Running if state.paused => {
                            format!("Countdown — {} (IN PAUSA)", shown_hms)
                        }
                        MatchPhase::Running => format!("Countdown — {} (In corso)", shown_hms),
                        MatchPhase::Finished => String::from("Countdown — 00:00 (Terminato!)"),
                    }
                };
                let countdown_col = if state.paused && state.match_phase != MatchPhase::Finished {
                    egui::Color32::from_rgb(250, 200, 70)
                } else if is_continuous {
                    egui::Color32::from_rgb(100, 235, 210)
                } else {
                    match state.match_phase {
                        MatchPhase::Idle => egui::Color32::from_rgb(200, 215, 240),
                        MatchPhase::Running if shown_secs <= 5 => {
                            egui::Color32::from_rgb(255, 85, 85)
                        }
                        MatchPhase::Running if shown_secs <= 15 => {
                            egui::Color32::from_rgb(255, 195, 70)
                        }
                        MatchPhase::Running => egui::Color32::from_rgb(110, 235, 145),
                        MatchPhase::Finished => egui::Color32::from_rgb(250, 205, 55),
                    }
                };
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new(countdown_hdr)
                                .strong()
                                .color(countdown_col),
                        )
                        .id_salt("match_countdown_box")
                        .default_open(true)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            let big_clock = if is_continuous {
                                if state.paused {
                                    String::from("∞  CONTINUO  ⏸ PAUSA")
                                } else {
                                    String::from("∞  CONTINUO")
                                }
                            } else if state.paused && state.match_phase != MatchPhase::Finished {
                                format!("{}  ⏸ PAUSA", shown_hms)
                            } else {
                                shown_hms.clone()
                            };
                            ui.label(
                                egui::RichText::new(big_clock)
                                    .strong()
                                    .size(22.0)
                                    .color(countdown_col),
                            );
                            let el_s = state.match_elapsed_secs.max(0.0) as u32;
                            let el_hms = format_hms(el_s);
                            let el_label = if state.paused && state.match_phase != MatchPhase::Finished {
                                format!("Tempo di gioco: {} (in pausa)", el_hms)
                            } else {
                                format!("Tempo di gioco: {}", el_hms)
                            };
                            ui.small(
                                egui::RichText::new(el_label).color(
                                    if state.paused && state.match_phase != MatchPhase::Finished {
                                        egui::Color32::from_rgb(250, 200, 70)
                                    } else {
                                        egui::Color32::from_rgb(175, 190, 210)
                                    },
                                ),
                            );
                            ui.checkbox(
                                state.continuous_mode,
                                "Continuo (tempo e nemici illimitati)",
                            );
                            ui.add_enabled_ui(!*state.continuous_mode, |ui| {
                                let mut dur = *state.match_duration_secs;
                                ui.add(
                                    egui::Slider::new(&mut dur, 10..=20000)
                                        .logarithmic(true)
                                        .text("Durata")
                                        .suffix(" s"),
                                );
                                *state.match_duration_secs = dur;
                                ui.horizontal(|ui| {
                                    for (preset, lbl) in [
                                        (30_u32, "30s"),
                                        (60, "60s"),
                                        (120, "120s"),
                                        (600, "10m"),
                                        (3600, "1h"),
                                    ] {
                                        if ui.small_button(lbl).clicked() {
                                            *state.match_duration_secs = preset;
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("Nemici totali partita:");
                                    ui.add(
                                        egui::DragValue::new(state.match_total_enemies)
                                            .range(1..=5000)
                                            .speed(2.0),
                                    );
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.label("Max nemici insieme:");
                                ui.add(
                                    egui::DragValue::new(state.max_concurrent_enemies)
                                        .range(1..=100)
                                        .speed(0.5),
                                );
                            });
                            ui.add(
                                egui::Slider::new(state.enemy_speed_mult, 0.5..=3.0)
                                    .text("Velocità nemici")
                                    .prefix("x")
                                    .step_by(0.1)
                                    .fixed_decimals(1),
                            );
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button("Avvia / Nuova partita").clicked() {
                                    actions.start_match_clicked = true;
                                }
                                let pause_label = if state.paused {
                                    "Riprendi (P)"
                                } else {
                                    "Pausa (P)"
                                };
                                if ui
                                    .add_enabled(
                                        state.match_phase != MatchPhase::Finished,
                                        egui::Button::new(pause_label),
                                    )
                                    .clicked()
                                {
                                    actions.toggle_pause_clicked = true;
                                }
                                if ui
                                    .add_enabled(
                                        state.match_phase != MatchPhase::Idle,
                                        egui::Button::new("Stop"),
                                    )
                                    .clicked()
                                {
                                    actions.stop_match_clicked = true;
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // Riquadri Giocatore 1 (cannone inferiore) e Giocatore 2 (cannone superiore), minimizzabili
                let both_enabled = state.player_enabled[0] && state.player_enabled[1];
                let leader: Option<usize> = if !both_enabled {
                    None
                } else if state.player_scores[0] > state.player_scores[1] {
                    Some(0)
                } else if state.player_scores[1] > state.player_scores[0] {
                    Some(1)
                } else {
                    None
                };

                for slot in 0..2 {
                    let other_dev = state.player_devices[1 - slot];
                    let my_enabled = &mut state.player_enabled[slot];
                    let my_auto = &mut state.player_auto[slot];
                    let my_sniffer = &mut state.player_sniffer[slot];
                    let my_sniffer_density = &mut state.player_sniffer_density[slot];
                    let my_sniffer_density_radius = &mut state.player_sniffer_density_radius[slot];
                    let my_sniffer_density_min = &mut state.player_sniffer_density_min[slot];
                    let my_auto_elev = &mut state.player_auto_elevation[slot];
                    let my_fire_only_centered = &mut state.player_fire_only_centered[slot];
                    let my_double_fire_rate = &mut state.player_double_fire_rate[slot];
                    let my_red_lock_delay_ms = &mut state.player_red_lock_fire_delay_ms[slot];
                    let my_dev = &mut state.player_devices[slot];
                    let my_sight = &mut state.player_sight_on[slot];
                    let my_burst = &mut state.player_burst_count[slot];
                    let my_scan_scale = &mut state.player_scan_scale[slot];
                    let my_multishot = &mut state.player_multishot[slot];
                    let is_leader = leader == Some(slot);
                    let score = state.player_scores[slot];
                    let kills = state.player_kills[slot];
                    let shots = state.player_shots_fired[slot];
                    let fire_reqs = state.player_fire_requests[slot];
                    let hits = state.player_hits[slot];
                    let misses = state.player_misses[slot];
                    let eff_pct = if shots > 0 {
                        (kills as f32 / shots as f32) * 100.0
                    } else {
                        0.0
                    };
                    let hit_req_pct = if fire_reqs > 0 {
                        (hits as f32 / fire_reqs as f32) * 100.0
                    } else {
                        0.0
                    };
                    let (title_prefix, accent_col, cannon_note) = if slot == 0 {
                        (
                            "Giocatore 1",
                            egui::Color32::from_rgb(100, 240, 120),
                            "Cannone sotto (alzo max 65°) · Laser rosso / Mirino verde",
                        )
                    } else {
                        (
                            "Giocatore 2",
                            egui::Color32::from_rgb(80, 225, 255),
                            "Cannone sopra (alzo max 89°) · Laser ciano / Mirino ciano",
                        )
                    };
                    let hdr_col = if *my_enabled {
                        accent_col
                    } else {
                        egui::Color32::from_rgb(130, 138, 150)
                    };
                    let mode_tag = if *my_auto {
                        "AUTO"
                    } else {
                        my_dev.label()
                    };
                    let hdr_text = if !*my_enabled {
                        format!("{} — OFF", title_prefix)
                    } else if is_leader {
                        format!(
                            "{} — {} pt ({})  ★ IN TESTA",
                            title_prefix, score, mode_tag
                        )
                    } else {
                        format!("{} — {} pt ({})", title_prefix, score, mode_tag)
                    };

                    egui::Frame::group(ui.style())
                        .fill(hud_group_fill())
                        .show(ui, |ui| {
                            egui::CollapsingHeader::new(
                                egui::RichText::new(hdr_text).strong().color(hdr_col),
                            )
                            .id_salt(if slot == 0 {
                                "player1_box"
                            } else {
                                "player2_box"
                            })
                            .default_open(true)
                            .open(force_panels_open)
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.checkbox(my_enabled, "Giocatore attivo");
                                    let auto_label = if *my_enabled && *my_auto {
                                        egui::RichText::new("Automatico (AI)")
                                            .strong()
                                            .color(egui::Color32::from_rgb(255, 85, 85))
                                    } else {
                                        egui::RichText::new("Automatico (AI)")
                                    };
                                    ui.add_enabled(
                                        *my_enabled,
                                        egui::Checkbox::new(my_auto, auto_label),
                                    );
                                });
                                let enabled_now = *my_enabled;
                                let active_or_auto = *my_auto || *my_dev != ControlDevice::None;
                                ui.add_enabled_ui(enabled_now, |ui| {
                                    ui.small(cannon_note);
                                    ui.horizontal(|ui| {
                                        ui.label("Dispositivo:");
                                        egui::ComboBox::from_id_salt(if slot == 0 {
                                            "p1_device_combo"
                                        } else {
                                            "p2_device_combo"
                                        })
                                        .selected_text(my_dev.label())
                                        .show_ui(ui, |ui| {
                                            for dev in ControlDevice::ALL {
                                                let taken = dev != ControlDevice::None
                                                    && dev == other_dev;
                                                let label = if taken {
                                                    format!(
                                                        "{} (in uso da G{})",
                                                        dev.label(),
                                                        2 - slot
                                                    )
                                                } else {
                                                    dev.label().to_string()
                                                };
                                                ui.add_enabled_ui(!taken, |ui| {
                                                    ui.selectable_value(my_dev, dev, label);
                                                });
                                            }
                                        });
                                    });
                                    if *my_dev == ControlDevice::Joystick2 {
                                        ui.small(
                                            egui::RichText::new(
                                                "Nota: dualsense-mac gestisce 1 pad; Joystick 2 pronto per estensione multi-pad.",
                                            )
                                            .color(egui::Color32::from_rgb(235, 180, 95)),
                                        );
                                    }
                                    ui.label(format!(
                                        "Punti: {} | Spar.: {} | Abb.: {} | Vuoto: {} ({:.1}%)",
                                        score, shots, kills, misses, eff_pct
                                    ));
                                    ui.label(format!(
                                        "Rich. sparo: {} | Colpiti: {} ({:.1}%)",
                                        fire_reqs, hits, hit_req_pct
                                    ));
                                    ui.add_enabled_ui(active_or_auto, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.checkbox(my_sight, "Raggio mirino");
                                            let sniffer_label = if *my_auto {
                                                "Sniffer (attivo in Auto)"
                                            } else {
                                                "Sniffer"
                                            };
                                            ui.checkbox(my_sniffer, sniffer_label);
                                        });
                                        let sniffer_eff_on = *my_sniffer || *my_auto;
                                        ui.add_enabled(
                                            sniffer_eff_on,
                                            egui::Checkbox::new(
                                                my_sniffer_density,
                                                "Sniffer densità (sgancia esca)",
                                            ),
                                        )
                                        .on_hover_text(
                                            "Anti 'vittima sacrificale': se il bersaglio agganciato è isolato o in una zona poco densa, lo sgancia (con breve cooldown anti-riaggancio) e cerca un bersaglio nella zona a densità maggiore di avversari.",
                                        );
                                        ui.add_enabled_ui(
                                            sniffer_eff_on && *my_sniffer_density,
                                            |ui| {
                                                ui.indent(if slot == 0 {
                                                    "p1_sniffer_density_opts"
                                                } else {
                                                    "p2_sniffer_density_opts"
                                                }, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label("Ampiezza zona:");
                                                        ui.add(
                                                            egui::Slider::new(
                                                                my_sniffer_density_radius,
                                                                crate::state::SNIFFER_DENSITY_RADIUS_MIN
                                                                    ..=crate::state::SNIFFER_DENSITY_RADIUS_MAX,
                                                            )
                                                            .step_by(1.0)
                                                            .suffix(" m"),
                                                        )
                                                        .on_hover_text(
                                                            "Raggio della zona (in metri, cupola = 45 m) in cui contare gli avversari vicini.",
                                                        );
                                                    });
                                                    ui.horizontal(|ui| {
                                                        ui.label("Densità min.:");
                                                        ui.add(
                                                            egui::Slider::new(
                                                                my_sniffer_density_min,
                                                                crate::state::SNIFFER_DENSITY_MIN_COUNT
                                                                    ..=crate::state::SNIFFER_DENSITY_MAX_COUNT,
                                                            )
                                                            .suffix(" avv."),
                                                        )
                                                        .on_hover_text(
                                                            "Numero minimo di avversari presenti nella zona per sganciare il bersaglio attuale e spostarsi sul gruppo più denso.",
                                                        );
                                                    });
                                                });
                                            },
                                        );
                                        ui.add_enabled(
                                            !*my_auto,
                                            egui::Checkbox::new(
                                                my_auto_elev,
                                                "Alzo automatico (solo manuale)",
                                            ),
                                        );
                                        ui.checkbox(
                                            my_fire_only_centered,
                                            "Spara solo su bersaglio centrato",
                                        )
                                        .on_hover_text(
                                            "Se attivo, ignora la richiesta di sparo (senza contarla) quando nessun avversario in cupola è centrato dal mirino.",
                                        );
                                        ui.checkbox(
                                            my_double_fire_rate,
                                            "Velocità sparo doppia (2x)",
                                        )
                                        .on_hover_text(
                                            "Raddoppia la cadenza di fuoco del cannone (dimezza i tempi di attesa tra un colpo/raffica e l'altro).",
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label("Ritardo sparo (cerchio rosso):");
                                            ui.add(
                                                egui::Slider::new(
                                                    my_red_lock_delay_ms,
                                                    0..=crate::state::RED_LOCK_FIRE_DELAY_MAX_MS,
                                                )
                                                .suffix(" ms"),
                                            )
                                            .on_hover_text(
                                                "Tempo di attesa (0–100 ms) dall'attivazione del cerchio rosso di centratura prima che parta lo sparo in Automatico e Multisparo.",
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Colpi per sparo:");
                                            for n in 1_u16..=6 {
                                                ui.selectable_value(my_burst, n, format!("{n}"));
                                            }
                                            ui.selectable_value(my_burst, 1000_u16, "1K");
                                            if *my_burst >= 1000 {
                                                let rem = state.burst_remaining[slot];
                                                let shown = if rem > 0 {
                                                    rem
                                                } else if state.burst_exhausted[slot] {
                                                    0
                                                } else {
                                                    1000
                                                };
                                                ui.label(
                                                    egui::RichText::new(format!("({shown})"))
                                                        .small()
                                                        .monospace()
                                                        .color(egui::Color32::from_rgb(
                                                            175, 200, 225,
                                                        )),
                                                );
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Area intercettazione:");
                                            ui.selectable_value(my_scan_scale, 0_u8, "Nessuna")
                                                .on_hover_text(
                                                    "Nessuna area di intercettazione: mira totalmente manuale senza alcun automatismo di aggancio al bersaglio.",
                                                );
                                            ui.selectable_value(
                                                my_scan_scale,
                                                crate::state::SCAN_SCALE_TARGET_MODE,
                                                "Target",
                                            )
                                            .on_hover_text(
                                                "Ricerca totalmente manuale (nessuna piramide): appena il mirino magenta (raggio di cattura doppio) aggancia un bersaglio lo mantiene in mira finché non viene abbattuto, non rilasci il tasto di sparo o non esegui una brusca variazione di mira.",
                                            );
                                            for n in 1_u8..=4 {
                                                ui.selectable_value(
                                                    my_scan_scale,
                                                    n,
                                                    format!("x{n}"),
                                                );
                                            }
                                            ui.selectable_value(
                                                my_scan_scale,
                                                crate::state::SCAN_SCALE_X10_MODE,
                                                "x10",
                                            )
                                            .on_hover_text(
                                                "Area di intercettazione molto ampia (piramide x10).",
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Multi-bersaglio (zona):");
                                            ui.add(
                                                egui::DragValue::new(my_multishot)
                                                    .range(0..=100)
                                                    .speed(0.2),
                                            );
                                            if *my_multishot > 0 {
                                                ui.small(
                                                    egui::RichText::new(format!(
                                                        "({} bersagli nel cono dal più vicino)",
                                                        *my_multishot
                                                    ))
                                                    .color(egui::Color32::from_rgb(160, 215, 175)),
                                                );
                                            } else {
                                                ui.small(
                                                    egui::RichText::new("(0 = OFF)")
                                                        .color(egui::Color32::from_rgb(145, 155, 170)),
                                                );
                                            }
                                        });
                                    });
                                });
                            });
                        });
                    ui.add_space(4.0);
                }

                // Invariante di sicurezza anti-accavallamento
                if state.player_devices[0] != ControlDevice::None
                    && state.player_devices[0] == state.player_devices[1]
                {
                    state.player_devices[1] = ControlDevice::None;
                }

                // Opzione opzionale velocità proiettile (default OFF = laser immediato a velocità luce)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        let mut use_projectile_speed = !*state.laser_instant_hit;
                        let cb = ui
                            .checkbox(
                                &mut use_projectile_speed,
                                "Simula velocità proiettile (non laser immediato)",
                            )
                            .on_hover_text(
                                "Disattivo (default): sparo laser immediato (0 ms, velocità luce). Attivo: i colpi di cannoni G1/G2 e personaggi viaggiano fisicamente alla velocità impostata (se il bersaglio si sposta può mancarlo).",
                            );
                        if cb.changed() {
                            *state.laser_instant_hit = !use_projectile_speed;
                        }
                        if use_projectile_speed {
                            let spd = state.laser_speed.clamp(
                                crate::state::LASER_SPEED_MIN,
                                crate::state::LASER_SPEED_MAX,
                            );
                            let t45 = crate::state::DOME_RADIUS_XZ / spd;
                            ui.add(
                                egui::Slider::new(
                                    state.laser_speed,
                                    crate::state::LASER_SPEED_MIN..=crate::state::LASER_SPEED_MAX,
                                )
                                .text(format!("Velocità (~{t45:.2} s a 45 m)"))
                                .suffix(" m/s")
                                .step_by(2.0),
                            )
                            .on_hover_text(
                                "Velocità fisica dei proiettili per cannoni G1/G2 e personaggi (40..600 m/s).",
                            );
                        }
                    });

                ui.add_space(6.0);

                // Riquadro 2: Audio (separato e minimizzabile)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        let audio_hdr = if *state.audio_enabled && state.audio_available {
                            format!("Audio (ON — {:.0}%)", *state.audio_volume_pct)
                        } else if !state.audio_available {
                            String::from("Audio (Non disponibile)")
                        } else {
                            String::from("Audio (OFF)")
                        };
                        egui::CollapsingHeader::new(
                            egui::RichText::new(audio_hdr)
                                .strong()
                                .color(egui::Color32::from_rgb(130, 200, 255)),
                        )
                        .id_salt("audio_panel_box")
                        .default_open(true)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            if !state.audio_available {
                                ui.small(
                                    egui::RichText::new("Nessuna periferica audio trovata")
                                        .color(egui::Color32::from_rgb(230, 150, 90)),
                                );
                            }
                            ui.checkbox(state.audio_enabled, "Audio output (On/Off)");
                            ui.add_enabled_ui(
                                *state.audio_enabled && state.audio_available,
                                |ui| {
                                    ui.add(
                                        egui::Slider::new(state.audio_volume_pct, 0.0..=100.0)
                                            .text("Volume effetti")
                                            .suffix("%")
                                            .step_by(1.0),
                                    )
                                    .on_hover_text(
                                        "Controlla il volume degli effetti sonori (autonomo rispetto al Volume musica).",
                                    );
                                    ui.checkbox(state.audio_laser_enabled, "Emissione laser");
                                    ui.add_enabled_ui(*state.audio_laser_enabled, |ui| {
                                        for (slot, label, id_salt, col) in [
                                            (
                                                0usize,
                                                "Suono G1:",
                                                "shot_sound_p1",
                                                egui::Color32::from_rgb(130, 235, 130),
                                            ),
                                            (
                                                1usize,
                                                "Suono G2:",
                                                "shot_sound_p2",
                                                egui::Color32::from_rgb(120, 225, 255),
                                            ),
                                        ] {
                                            ui.horizontal(|ui| {
                                                ui.add_space(10.0);
                                                ui.label(egui::RichText::new(label).color(col));
                                                let prev = state.player_shot_sound[slot];
                                                egui::ComboBox::from_id_salt(id_salt)
                                                    .selected_text(
                                                        state.player_shot_sound[slot].label(),
                                                    )
                                                    .width(122.0)
                                                    .show_ui(ui, |ui| {
                                                        for opt in ShotSound::ALL {
                                                            ui.selectable_value(
                                                                &mut state.player_shot_sound[slot],
                                                                opt,
                                                                opt.label(),
                                                            );
                                                        }
                                                    });
                                                if state.player_shot_sound[slot] != prev {
                                                    actions.test_laser_sound = Some(slot);
                                                }
                                                if ui.small_button("Test").clicked() {
                                                    actions.test_laser_sound = Some(slot);
                                                }
                                            });
                                        }
                                    });
                                    ui.checkbox(state.audio_hit_enabled, "Bersaglio colpito");
                                    ui.checkbox(
                                        state.audio_barrier_enabled,
                                        "Schianto cupola interna",
                                    );
                                    ui.separator();
                                    ui.checkbox(
                                        state.audio_music_enabled,
                                        "Musica di sottofondo",
                                    );
                                    ui.add_enabled_ui(*state.audio_music_enabled, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            ui.label("Traccia:");
                                            let selected_label = state
                                                .available_music_tracks
                                                .iter()
                                                .find(|t| t.file_name == *state.audio_music_track)
                                                .map(|t| t.file_name.as_str())
                                                .unwrap_or_else(|| state.audio_music_track.as_str());
                                            egui::ComboBox::from_id_salt("bg_music_track_combo")
                                                .selected_text(selected_label)
                                                .width(220.0)
                                                .show_ui(ui, |ui| {
                                                    for track in state.available_music_tracks {
                                                        ui.selectable_value(
                                                            state.audio_music_track,
                                                            track.file_name.clone(),
                                                            &track.file_name,
                                                        );
                                                    }
                                                });
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            ui.add(
                                                egui::Slider::new(
                                                    state.audio_music_volume_pct,
                                                    0.0..=200.0,
                                                )
                                                .text("Volume musica")
                                                .suffix("%")
                                                .step_by(1.0),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            ui.checkbox(state.audio_music_loop, "Loop continuo");
                                            if ui.small_button("Riavvia").clicked() {
                                                actions.restart_bg_music = true;
                                            }
                                        });
                                        let fmt_pos_mmss = |secs: f32| -> String {
                                            let total = secs.max(0.0).round() as u32;
                                            format!("{:02}:{:02}", total / 60, total % 60)
                                        };
                                        let max_seek_dur = state
                                            .audio_music_track_duration_s
                                            .unwrap_or(3600.0)
                                            .max(10.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            let pos_txt = match state.audio_music_pos_s {
                                                Some(p) => {
                                                    let p_s = p.max(0.0);
                                                    match state.audio_music_track_duration_s {
                                                        Some(tot) => format!(
                                                            "Posizione: {:.0} s ({}) / {:.0} s ({})",
                                                            p_s,
                                                            fmt_pos_mmss(p_s),
                                                            tot,
                                                            fmt_pos_mmss(tot)
                                                        ),
                                                        None => format!(
                                                            "Posizione: {:.0} s ({})",
                                                            p_s,
                                                            fmt_pos_mmss(p_s)
                                                        ),
                                                    }
                                                }
                                                None => "Posizione: --".to_string(),
                                            };
                                            ui.small(pos_txt);
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            ui.label("Vai a:");
                                            let r_seek = ui.add(
                                                egui::DragValue::new(state.audio_music_seek_s)
                                                    .range(0.0..=max_seek_dur)
                                                    .speed(1.0)
                                                    .suffix(" s"),
                                            );
                                            if ui.small_button("Vai").clicked()
                                                || (r_seek.lost_focus()
                                                    && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                                            {
                                                actions.seek_bg_music =
                                                    Some((*state.audio_music_seek_s).max(0.0));
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            ui.add_space(10.0);
                                            ui.checkbox(
                                                state.audio_music_range_enabled,
                                                "Intervallo (Da → A)",
                                            )
                                            .on_hover_text(
                                                "Esegue il brano solo tra i due marcatori temporali (sia in Loop continuo che in riproduzione singola).",
                                            );
                                        });
                                        if *state.audio_music_range_enabled {
                                            let max_dur = state
                                                .audio_music_track_duration_s
                                                .unwrap_or(3600.0)
                                                .max(10.0);
                                            let fmt_mmss = |secs: f32| -> String {
                                                let total = secs.max(0.0).round() as u32;
                                                format!("{:02}:{:02}", total / 60, total % 60)
                                            };
                                            ui.horizontal(|ui| {
                                                ui.add_space(20.0);
                                                ui.label("Da:");
                                                let r_from = ui.add(
                                                    egui::DragValue::new(state.audio_music_start_s)
                                                        .range(0.0..=max_dur)
                                                        .speed(1.0)
                                                        .suffix(" s"),
                                                );
                                                ui.label("A:");
                                                let r_to = ui
                                                    .add(
                                                        egui::DragValue::new(
                                                            state.audio_music_end_s,
                                                        )
                                                        .range(0.0..=max_dur)
                                                        .speed(1.0)
                                                        .suffix(" s"),
                                                    )
                                                    .on_hover_text(
                                                        "0 s = fino alla fine del brano.",
                                                    );
                                                if ui.small_button("Applica").clicked()
                                                    || r_from.drag_stopped()
                                                    || r_to.drag_stopped()
                                                    || ((r_from.lost_focus() || r_to.lost_focus())
                                                        && ui.input(|i| {
                                                            i.key_pressed(egui::Key::Enter)
                                                        }))
                                                {
                                                    actions.restart_bg_music = true;
                                                }
                                            });
                                            let end_txt = if *state.audio_music_end_s
                                                > *state.audio_music_start_s + 0.05
                                            {
                                                fmt_mmss(*state.audio_music_end_s)
                                            } else {
                                                "Fine".to_string()
                                            };
                                            let tot_txt = state
                                                .audio_music_track_duration_s
                                                .map(|d| format!("  |  Tot: {}", fmt_mmss(d)))
                                                .unwrap_or_default();
                                            ui.horizontal(|ui| {
                                                ui.add_space(20.0);
                                                ui.small(format!(
                                                    "{} → {}{}",
                                                    fmt_mmss(*state.audio_music_start_s),
                                                    end_txt,
                                                    tot_txt
                                                ));
                                            });
                                        }
                                    });
                                },
                            );
                            ui.horizontal(|ui| {
                                ui.label("Test colpiti:");
                                if ui.small_button("Corazzato (grave)").clicked() {
                                    actions.test_shot_sound = Some(EnemyKind::Heavy);
                                }
                                if ui.small_button("Caccia (medio)").clicked() {
                                    actions.test_shot_sound = Some(EnemyKind::Striker);
                                }
                                if ui.small_button("Sonda (acuto)").clicked() {
                                    actions.test_shot_sound = Some(EnemyKind::Scout);
                                }
                            });
                            ui.horizontal(|ui| {
                                if ui.small_button("Test barriera").clicked() {
                                    actions.test_barrier_sound = true;
                                }
                            });
                        });
                    });

                ui.add_space(6.0);

                // Riquadro 2a: Feedback DualSense (USB + Bluetooth opzionale)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        let bt_ready =
                            state.pad_bt_connected && state.haptics_options.bluetooth_enabled;
                        let feedback_ready = state.pad_usb_connected || bt_ready;
                        let fb_status = if !state.haptics_options.enabled {
                            "OFF"
                        } else if state.pad_usb_connected && bt_ready {
                            "USB + BT"
                        } else if state.pad_usb_connected {
                            "USB"
                        } else if bt_ready {
                            "BT"
                        } else if state.pad_bt_connected {
                            "BT disattivo"
                        } else {
                            "In attesa"
                        };
                        egui::CollapsingHeader::new(
                            egui::RichText::new(format!(
                                "Feedback DualSense ({fb_status} — {:.0}%)",
                                state.haptics_options.intensity_pct
                            ))
                            .strong()
                            .color(egui::Color32::from_rgb(120, 220, 255)),
                        )
                        .id_salt("dualsense_feedback_box")
                        .default_open(true)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            if feedback_ready {
                                let transport = if state.pad_usb_connected && bt_ready {
                                    "USB + Bluetooth"
                                } else if state.pad_usb_connected {
                                    "USB"
                                } else {
                                    "Bluetooth"
                                };
                                let io_info = if state.pad_output_io_return == 0 {
                                    format!(
                                        "{transport} attivo — report inviati: {}",
                                        state.pad_output_sent_count
                                    )
                                } else {
                                    format!(
                                        "{transport} attivo — IOReturn: 0x{:08x} (pkt: {})",
                                        state.pad_output_io_return, state.pad_output_sent_count
                                    )
                                };
                                let col = if state.pad_output_io_return == 0 {
                                    egui::Color32::from_rgb(120, 235, 160)
                                } else {
                                    egui::Color32::from_rgb(245, 145, 95)
                                };
                                ui.small(egui::RichText::new(io_info).color(col));
                            } else if state.pad_bt_connected {
                                ui.small(
                                    egui::RichText::new(
                                        "Controller connesso via Bluetooth: attiva l'opzione Bluetooth qui sotto (o collega via USB).",
                                    )
                                    .color(egui::Color32::from_rgb(235, 180, 95)),
                                );
                            } else {
                                ui.small(
                                    egui::RichText::new(
                                        "Collega il DualSense via USB o Bluetooth per vibrazione e Lightbar RGB.",
                                    )
                                    .color(egui::Color32::from_rgb(175, 185, 200)),
                                );
                            }

                            ui.checkbox(
                                &mut state.haptics_options.enabled,
                                "Feedback DualSense (On/Off)",
                            );
                            ui.add_enabled_ui(state.haptics_options.enabled, |ui| {
                                ui.checkbox(
                                    &mut state.haptics_options.bluetooth_enabled,
                                    "Feedback anche via Bluetooth (On/Off)",
                                )
                                .on_hover_text(
                                    "Abilita l'invio degli Output Report DualSense (vibrazione e LED) anche su connessione Bluetooth.",
                                );
                                ui.add(
                                    egui::Slider::new(
                                        &mut state.haptics_options.intensity_pct,
                                        0.0..=100.0,
                                    )
                                    .text("Intensità")
                                    .suffix("%")
                                    .step_by(1.0),
                                );
                                ui.checkbox(
                                    &mut state.haptics_options.rumble_enabled,
                                    "Vibrazione motori (Rumble)",
                                );
                                ui.add_enabled_ui(state.haptics_options.rumble_enabled, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.add_space(10.0);
                                        ui.checkbox(
                                            &mut state.haptics_options.rumble_laser,
                                            "Sparo",
                                        );
                                        ui.checkbox(
                                            &mut state.haptics_options.rumble_hit,
                                            "Colpito",
                                        );
                                        ui.checkbox(
                                            &mut state.haptics_options.rumble_barrier,
                                            "Barriera",
                                        );
                                        ui.checkbox(
                                            &mut state.haptics_options.rumble_lock,
                                            "LOCK",
                                        );
                                    });
                                });
                                ui.checkbox(
                                    &mut state.haptics_options.lightbar_enabled,
                                    "Lightbar RGB + Player LEDs",
                                );
                                ui.checkbox(
                                    &mut state.haptics_options.r2_fire_enabled,
                                    "Sparo anche con R2",
                                )
                                .on_hover_text(
                                    "R1 resta sempre attivo. Con R2 dedicato allo sparo, usa D-Pad Su, L2 o rotellina per lo zoom.",
                                );
                            });

                            ui.separator();
                            ui.horizontal_wrapped(|ui| {
                                ui.label("Test:");
                                let can_test = feedback_ready && state.haptics_options.enabled;
                                ui.add_enabled_ui(can_test, |ui| {
                                    if ui.small_button("Leggera").clicked() {
                                        actions.test_haptics = Some(HapticsTestAction::RumbleLight);
                                    }
                                    if ui.small_button("Forte").clicked() {
                                        actions.test_haptics = Some(HapticsTestAction::RumbleHeavy);
                                    }
                                    if ui.small_button("Barriera").clicked() {
                                        actions.test_haptics =
                                            Some(HapticsTestAction::RumbleBarrier);
                                    }
                                    if ui.small_button("Lightbar").clicked() {
                                        actions.test_haptics =
                                            Some(HapticsTestAction::LightbarFlash);
                                    }
                                });
                            });
                        });
                    });

                ui.add_space(6.0);

                // Riquadro 2b: Gestione avversari (modulo dedicato src/enemies/)
                if draw_enemies_panel(
                    ui,
                    state.enemy_options,
                    state.enemies.len(),
                    state.active_striker_trails_count,
                    state.active_toxic_trails_count,
                    state.armed_toxic_carriers_count,
                    force_panels_open,
                ) {
                    actions.regenerate_spawn_origins_clicked = true;
                }

                ui.add_space(6.0);

                // Riquadro 2c: Personaggi alleati (con un riquadro dedicato per ciascun personaggio)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Personaggi")
                                .strong()
                                .color(egui::Color32::from_rgb(135, 255, 165)),
                        )
                        .id_salt("pachul_character_box")
                        .default_open(true)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.checkbox(
                                state.block_fire_on_character,
                                "Interrompi sparo se intercetta un personaggio",
                            )
                            .on_hover_text(
                                "Segnala e blocca/interrompe lo sparo di G1 e G2 (sia in 1ª che in 3ª persona) quando un personaggio visibile entra nella traiettoria del laser.",
                            );
                            ui.add_space(4.0);
                            let sub_fill = egui::Color32::from_rgba_unmultiplied(18, 28, 36, 175);
                            for kind in crate::characters::CharacterKind::ALL {
                                let idx = kind.index();
                                let opts = &mut state.character_options[idx];
                                let stats = state.character_stats[idx];
                                let title_col = match kind {
                                    crate::characters::CharacterKind::Pachul => {
                                        egui::Color32::from_rgb(140, 245, 175)
                                    }
                                    crate::characters::CharacterKind::Daryl => {
                                        egui::Color32::from_rgb(135, 215, 255)
                                    }
                                    crate::characters::CharacterKind::Galatto => {
                                        egui::Color32::from_rgb(255, 215, 130)
                                    }
                                };
                                let header_label = if opts.is_villain {
                                    format!("{} (Villain)", kind.label())
                                } else {
                                    kind.label().to_string()
                                };
                                egui::Frame::group(ui.style())
                                    .fill(sub_fill)
                                    .show(ui, |ui| {
                                        egui::CollapsingHeader::new(
                                            egui::RichText::new(header_label)
                                                .strong()
                                                .color(title_col),
                                        )
                                        .id_salt(("character_sub_box", idx))
                                        .default_open(true)
                                        .open(force_panels_open)
                                        .show(ui, |ui| {
                                            let mut follow_this = *state.pachul_camera_follow
                                                && *state.camera_follow_character == kind;
                                            ui.horizontal(|ui| {
                                                ui.checkbox(&mut opts.visible, "Mostra")
                                                    .on_hover_text(format!(
                                                        "Mostra {} sul piano interno alla cupola esterna.",
                                                        kind.label()
                                                    ));
                                                ui.add_enabled_ui(opts.visible, |ui| {
                                                    if ui
                                                        .checkbox(&mut follow_this, "Centra camera")
                                                        .on_hover_text(format!(
                                                            "Centra l'orbita della camera su {} (in terza persona).",
                                                            kind.label()
                                                        ))
                                                        .changed()
                                                    {
                                                        if follow_this {
                                                            *state.pachul_camera_follow = true;
                                                            *state.camera_follow_character = kind;
                                                        } else {
                                                            *state.pachul_camera_follow = false;
                                                        }
                                                    }
                                                });
                                                let villain_label_col = if opts.is_villain {
                                                    egui::Color32::from_rgb(95, 165, 255)
                                                } else {
                                                    ui.visuals().text_color()
                                                };
                                                ui.checkbox(
                                                    &mut opts.is_villain,
                                                    egui::RichText::new("Villain")
                                                        .color(villain_label_col),
                                                )
                                                .on_hover_text(
                                                    "Definisce il personaggio come 'villain': nemico delle navi spaziali (sonde, caccia, corazzate), emette un raggio blu invece che magenta. Per ora non spara ai personaggi 'buoni'.",
                                                );
                                            });
                                            ui.add_enabled_ui(opts.visible && follow_this, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.add_space(12.0);
                                                    ui.checkbox(
                                                        &mut opts.lock_camera_face,
                                                        "Blocca faccia a:",
                                                    )
                                                    .on_hover_text(
                                                        "Se centrato, mantiene la faccia sempre a questa angolazione rispetto alla camera (0° = frontale), facendo ruotare il mondo attorno.",
                                                    );
                                                    ui.add_enabled_ui(opts.lock_camera_face, |ui| {
                                                        ui.add(
                                                            egui::DragValue::new(
                                                                &mut opts.camera_face_angle_deg,
                                                            )
                                                            .range(-180.0..=180.0)
                                                            .speed(1.0)
                                                            .suffix("°"),
                                                        );
                                                    });
                                                });
                                            });
                                            ui.add_enabled_ui(opts.visible, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label("Dim.:");
                                                    ui.add(
                                                        egui::Slider::new(&mut opts.scale, 0.3..=5.0)
                                                            .fixed_decimals(1)
                                                            .suffix("x"),
                                                    );
                                                });
                                                ui.horizontal(|ui| {
                                                    ui.label("Espressione:");
                                                    egui::ComboBox::from_id_salt((
                                                        "character_expression_combo",
                                                        idx,
                                                    ))
                                                    .selected_text(
                                                        kind.expression_label(opts.expression_mode),
                                                    )
                                                    .width(126.0)
                                                    .show_ui(ui, |ui| {
                                                        for &(mode_id, label) in
                                                            kind.expression_choices()
                                                        {
                                                            ui.selectable_value(
                                                                &mut opts.expression_mode,
                                                                mode_id,
                                                                label,
                                                            );
                                                        }
                                                    });
                                                })
                                                .response
                                                .on_hover_text(
                                                    "0 = automatico (Galatto: Seriosa fuori schermo, cambia espressione in sequenza ogni volta che entra davanti allo schermo entro ±45°); 1.. = mantiene fissa l'espressione scelta.",
                                                );
                                                ui.checkbox(
                                                    &mut opts.can_shoot,
                                                    "Spara ogni tanto (mira infallibile, 2 colpi)",
                                                )
                                                .on_hover_text(if opts.is_villain {
                                                    "Villain: quando ne ha voglia, punta una nave nemica per ~1 s con un raggio blu; se non la perde spara 2 colpi infallibili (per ora non spara ai personaggi 'buoni')."
                                                } else {
                                                    "Quando ne ha voglia, punta il bersaglio per ~1 s con un laser magenta; se non lo perde spara 2 colpi infallibili."
                                                });
                                                ui.add_enabled_ui(opts.can_shoot, |ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.add_space(12.0);
                                                        ui.checkbox(
                                                            &mut opts.prefer_heavies,
                                                            "Predilige le Corazzate",
                                                        )
                                                        .on_hover_text(
                                                            "Sceglie prioritariamente le Corazzate dentro la cupola; se non ce ne sono punta solo raramente gli altri bersagli.",
                                                        );
                                                    });
                                                    ui.horizontal(|ui| {
                                                        ui.add_space(12.0);
                                                        ui.label("Frequenza media:");
                                                        ui.add(
                                                            egui::Slider::new(
                                                                &mut opts.shot_interval_s,
                                                                2.0..=25.0,
                                                            )
                                                            .fixed_decimals(1)
                                                            .suffix(" s"),
                                                        );
                                                    });
                                                });
                                            });
                                            ui.small(format!(
                                                "Colpi: {}  |  Abbattuti: {} (Corazzate: {})",
                                                stats.shots_fired,
                                                stats.kills,
                                                stats.heavies_killed
                                            ));
                                        });
                                    });
                                if idx + 1 < crate::characters::CharacterKind::ALL.len() {
                                    ui.add_space(4.0);
                                }
                            }
                        });
                    });

                ui.add_space(6.0);

                // Riquadro 3: Ruota Colore interattiva con codice RGBA #rrggbbaa
                draw_color_wheel_box(
                    ui,
                    state.color_wheel_hsva,
                    state.color_wheel_hex,
                    force_panels_open,
                );

                ui.add_space(4.0);
                // Sottoriquadro: Vista & 1ª Persona (FPS)
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        let fps_slot_tag = if state.camera.fps_slot() == 0 { "G1" } else { "G2" };
                        let view_hdr = if state.camera.first_person {
                            format!("Vista & 1ª Persona (FPS — {fps_slot_tag})")
                        } else {
                            "Vista & 1ª Persona (3ª Persona)".to_string()
                        };
                        egui::CollapsingHeader::new(
                            egui::RichText::new(view_hdr)
                                .strong()
                                .color(egui::Color32::from_rgb(130, 240, 175)),
                        )
                        .id_salt("view_fps_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            let (view_text, view_bg) = if state.camera.first_person {
                                (
                                    format!(" Vista: 1ª Persona (FPS — {fps_slot_tag}) "),
                                    egui::Color32::from_rgb(35, 130, 65),
                                )
                            } else {
                                (
                                    " Vista: 3ª Persona ".to_string(),
                                    egui::Color32::from_rgb(165, 45, 45),
                                )
                            };
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(view_text)
                                            .strong()
                                            .color(egui::Color32::WHITE),
                                    )
                                    .fill(view_bg),
                                )
                                .on_hover_text(
                                    "Passa tra 3ª Persona e 1ª Persona (First Person Shoot su Cannone 1 o Cannone 2). Scorciatoia: Triangolo o V/C.",
                                )
                                .clicked()
                            {
                                let slot = state.camera.fps_slot();
                                if !state.camera.first_person {
                                    state.player_enabled[slot] = true;
                                }
                                state
                                    .camera
                                    .set_first_person(!state.camera.first_person, state.player);
                            }
                            ui.horizontal(|ui| {
                                ui.label("Cannone 1ª persona (M):");
                                let mut selected = state.camera.fps_cannon_slot.min(1);
                                let c1 = ui.radio_value(&mut selected, 0, "Cannone 1 (G1)");
                                let c2 = ui.radio_value(&mut selected, 1, "Cannone 2 (G2)");
                                if c1.changed() || c2.changed() {
                                    state.camera.fps_cannon_slot = selected;
                                    if state.camera.first_person {
                                        state.player_enabled[selected as usize] = true;
                                        state.camera.sync_from_fps_cannon(state.player);
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                ui.label("Postazione 1ª persona:");
                                let mut pullback = state.camera.fps_pullback_enabled;
                                let m_center = ui
                                    .radio_value(&mut pullback, false, "Centro nave")
                                    .on_hover_text(
                                        "Modalità classica: cannone sempre al centro dell'astronave; la rotella fa zoom ottico.",
                                    );
                                let m_pull = ui
                                    .radio_value(&mut pullback, true, "Arretramento (fuori cupola)")
                                    .on_hover_text(
                                        "La rotella allontana la postazione di sparo fino a 4,5× il raggio della cupola, con sparo anche da fuori cupola e doppia rotazione.",
                                    );
                                if m_center.changed() || m_pull.changed() {
                                    state.camera.fps_pullback_enabled = pullback;
                                    if !pullback {
                                        state.camera.fps_pullback = 0.0;
                                        state.camera.fps_pullback_target = 0.0;
                                        if state.camera.first_person {
                                            state.camera.sync_from_fps_cannon(state.player);
                                        }
                                    } else {
                                        state.camera.fps_wheel_zoom = 0.0;
                                    }
                                }
                            });
                            ui.checkbox(
                                &mut state.camera.fps_scope_enabled,
                                "Cannocchiale 1ª persona (da arretrato)",
                            )
                            .on_hover_text(
                                "Quando il cannone è arretrato in 1ª persona, mostra a destra vicino alla minimappa la vista ingrandita nel cannocchiale circolare con bersagli e mirini.",
                            );
                            ui.checkbox(
                                &mut state.camera.fps_deadzone_box_visible,
                                "Riquadro limiti rotazione mondo (1ª pers. arretrata)",
                            )
                            .on_hover_text(
                                "Evidenzia con linee sobrie e trasparenti l'area rettangolare entro cui il puntatore si muove senza ruotare il mondo.",
                            );
                            ui.checkbox(
                                &mut state.camera.fps_deadzone_unlock_recenter,
                                "Sgancia ai limiti riquadro (cerca nel riquadro)",
                            )
                            .on_hover_text(
                                "In 1ª persona arretrata, quando un aggancio porta il cannone ai limiti del riquadro, sgancia il bersaglio e ne cerca un altro dentro il riquadro; se non ce ne sono, resta fermo in attesa senza cambiare visuale.",
                            );
                            let mut dz_changed = false;
                            ui.horizontal(|ui| {
                                ui.label("Limiti rotazione H (SX/DX):");
                                dz_changed |= ui
                                    .add(
                                        egui::Slider::new(
                                            &mut state.camera.fps_deadzone_h_pct,
                                            20.0..=150.0,
                                        )
                                        .fixed_decimals(0)
                                        .suffix("%"),
                                    )
                                    .on_hover_text(
                                        "Ampiezza orizzontale della zona libera prima che il mondo ruoti lateralmente.",
                                    )
                                    .changed();
                            });
                            ui.horizontal(|ui| {
                                ui.label("Limiti rotazione V (SU/GIÙ):");
                                dz_changed |= ui
                                    .add(
                                        egui::Slider::new(
                                            &mut state.camera.fps_deadzone_v_pct,
                                            20.0..=150.0,
                                        )
                                        .fixed_decimals(0)
                                        .suffix("%"),
                                    )
                                    .on_hover_text(
                                        "Ampiezza verticale della zona libera prima che la visuale si inclini.",
                                    )
                                    .changed();
                            });
                            if dz_changed && state.camera.fps_is_pulled_back() {
                                state.camera.sync_from_fps_cannon(state.player);
                            }
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                if ui.button("Reset Pos").clicked() {
                                    actions.reset_clicked = true;
                                }
                                if ui.button("Reset Vista").clicked() {
                                    actions.reset_view_clicked = true;
                                }
                            });
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Controlli, Sensibilità & Puntatore
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Controlli, Sensibilità & Puntatore")
                                .strong()
                                .color(egui::Color32::from_rgb(135, 220, 255)),
                        )
                        .id_salt("controls_sens_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.checkbox(state.swap_sticks, "Inverti stick (SX <-> DX)");
                            ui.checkbox(
                                state.invert_cannon_y,
                                "Inverti su/giù cannone (Stick DX / Mouse DX)",
                            );
                            ui.checkbox(
                                state.rotate_turret_with_world,
                                "Gira mondo ruota anche torretta",
                            );
                            ui.horizontal(|ui| {
                                ui.label("Pausa azimut 45°:");
                                ui.add(
                                    egui::DragValue::new(state.yaw_detent_ms)
                                        .range(0..=1000)
                                        .speed(2.0)
                                        .suffix(" ms"),
                                )
                                .on_hover_text(
                                    "Durata della breve pausa sui multipli di 45° durante la rotazione mondo (0 = OFF).",
                                );
                                if *state.yaw_detent_ms == 0 {
                                    ui.small("(OFF)");
                                }
                            });
                            ui.checkbox(
                                state.alarm_priority_target,
                                "Priorità bersagli in pre-allarme / allarme",
                            )
                            .on_hover_text(
                                "Se attivo, con Sniffer o Automatico i cannoni interrompono il bersaglio attuale per individuare e centrare subito l'avversario entrato nei cerchi giallo (pre-allarme) o rosso (allarme).",
                            );
                            ui.checkbox(
                                state.sniffer_aim_line,
                                "Sniffer: bersaglio più vicino alla linea di tiro",
                            )
                            .on_hover_text(
                                "Se attivo, lo Sniffer cerca il bersaglio più vicino alla linea di tiro attuale del cannone invece del più vicino alla torretta.",
                            );
                            ui.add_space(3.0);
                            ui.add(
                                egui::Slider::new(state.move_speed_pct, 10.0..=150.0)
                                    .text("Velocità")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.add(
                                egui::Slider::new(state.rot_speed_pct, 10.0..=150.0)
                                    .text("Rotazione")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.horizontal(|ui| {
                                ui.checkbox(state.auto_yaw_enabled, "Auto-rotazione azimut")
                                    .on_hover_text(
                                        "Ruota continuamente mondo e torretta insieme (0..360°), sommandosi alle altre rotazioni.",
                                    );
                                ui.add(
                                    egui::DragValue::new(state.auto_yaw_deg_per_sec)
                                        .range(-180.0..=180.0)
                                        .speed(0.5)
                                        .suffix(" °/s"),
                                );
                                ui.add_enabled(
                                    *state.auto_yaw_enabled,
                                    egui::Checkbox::new(state.auto_yaw_paused, "Pausa"),
                                )
                                .on_hover_text(
                                    "Mette in pausa temporanea la rotazione continua azimut.",
                                );
                            });
                            ui.add(
                                egui::Slider::new(state.mouse_sens_pct, 10.0..=200.0)
                                    .text("Sensibilità mouse")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.add(
                                egui::Slider::new(state.stick_sens_pct, 10.0..=200.0)
                                    .text("Sensibilità stick")
                                    .suffix("%")
                                    .step_by(1.0),
                            )
                            .on_hover_text(
                                "Regola la sensibilità degli stick analogici del joystick (mira e rotazione vista).",
                            );
                            ui.horizontal(|ui| {
                                ui.label("Puntatore gioco:");
                                let modes = [
                                    (
                                        GameCursorMode::Default,
                                        "Normale",
                                        "Puntatore di sistema standard anche nell'area di gioco.",
                                    ),
                                    (
                                        GameCursorMode::CrosshairOs,
                                        "Croce OS",
                                        "Cursore a croce standard di sistema sull'area di gioco.",
                                    ),
                                    (
                                        GameCursorMode::CustomOs,
                                        "Mirino OS",
                                        "Cursore personalizzato di sistema (mirino RGBA) sull'area di gioco.",
                                    ),
                                    (
                                        GameCursorMode::InGame,
                                        "Mirino In-Game",
                                        "Nasconde il cursore di sistema sull'area di gioco e disegna un mirino dinamico in-game.",
                                    ),
                                ];
                                for (mode, label, tip) in modes {
                                    if ui
                                        .selectable_label(*state.game_cursor_mode == mode, label)
                                        .on_hover_text(tip)
                                        .clicked()
                                    {
                                        *state.game_cursor_mode = mode;
                                    }
                                }
                            });
                            ui.checkbox(
                                state.mouse_lock_in_game,
                                "Blocca mouse in gioco (esci con N o ESC)",
                            )
                            .on_hover_text(
                                "Quando clicchi nell'area di gioco (o rientri con N), blocca il mouse dentro la finestra con rotazione libera a 360°; premi ESC per liberarlo o N per passare alle Opzioni.",
                            );
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Ambiente, Universo, Cupole & Rotta
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Ambiente, Universo, Cupole & Rotta")
                                .strong()
                                .color(egui::Color32::from_rgb(175, 200, 255)),
                        )
                        .id_salt("environment_universe_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(state.show_universe, "Sfera universo");
                                ui.add_enabled(
                                    *state.show_universe,
                                    egui::Checkbox::new(state.universe_twinkle, "Baluginio"),
                                );
                                if ui.button("Cambio universo").clicked() {
                                    actions.change_universe_clicked = true;
                                }
                            });
                            ui.add_enabled_ui(!*state.show_universe, |ui| {
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.label("Colore sfondo (senza universo):");
                                    ui.color_edit_button_srgb(state.bg_color_no_universe)
                                        .on_hover_text(
                                            "Scegli il colore di sfondo della finestra 3D e del cannocchiale quando 'Sfera universo' è disattiva.",
                                        );
                                    for (label, rgb) in [
                                        ("Notte", [8u8, 16, 47]),
                                        ("Nero", [0u8, 0, 0]),
                                        ("Grigio", [34u8, 38, 46]),
                                        ("Cielo", [22u8, 52, 92]),
                                    ] {
                                        let selected = *state.bg_color_no_universe == rgb;
                                        if ui.selectable_label(selected, label).clicked() {
                                            *state.bg_color_no_universe = rgb;
                                        }
                                    }
                                });
                            });
                            ui.horizontal(|ui| {
                                ui.checkbox(state.interstellar_travel, "Rotta interstellare");
                                ui.add_enabled_ui(*state.interstellar_travel, |ui| {
                                    ui.label("Velocità:");
                                    ui.add(
                                        egui::Slider::new(state.interstellar_speed, 0.0..=100.0)
                                            .fixed_decimals(0)
                                            .suffix("%"),
                                    );
                                    if ui.button("Nuova meta").clicked() {
                                        actions.new_interstellar_dest_clicked = true;
                                    }
                                });
                            });
                            if *state.interstellar_travel {
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.checkbox(
                                        state.interstellar_ship_align,
                                        "Adatta astronave alla rotta",
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.checkbox(
                                        state.interstellar_route_ref_points,
                                        "Punti riferimento rotta (N/E/S/O)",
                                    )
                                    .on_hover_text(
                                        "Mostra i 4 punti di riferimento (Nord blu, Est rosso, Sud giallo, Ovest verde) sul piano base e sulla strada visibile, con le 4 linee perpendicolari di collegamento.",
                                    );
                                });
                                if *state.interstellar_route_ref_points {
                                    ui.horizontal(|ui| {
                                        ui.add_space(24.0);
                                        ui.label("Distanza N–S:");
                                        ui.add(
                                            egui::Slider::new(
                                                state.interstellar_ref_ns_pct,
                                                10.0..=100.0,
                                            )
                                            .fixed_decimals(0)
                                            .suffix("%"),
                                        );
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add_space(24.0);
                                        ui.label("Distanza O–E:");
                                        ui.add(
                                            egui::Slider::new(
                                                state.interstellar_ref_we_pct,
                                                10.0..=100.0,
                                            )
                                            .fixed_decimals(0)
                                            .suffix("%"),
                                        );
                                    });
                                }
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.checkbox(state.interstellar_route_markers, "Strada e meta");
                                    ui.add_enabled_ui(*state.interstellar_route_markers, |ui| {
                                        ui.label("Col:");
                                        ui.add(
                                            egui::TextEdit::singleline(
                                                state.interstellar_road_color,
                                            )
                                            .desired_width(78.0)
                                            .hint_text("#383C4233"),
                                        );
                                    });
                                });
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.label("Altezza strada:");
                                    ui.add(
                                        egui::Slider::new(
                                            state.interstellar_road_height,
                                            1.0..=20.0,
                                        )
                                        .fixed_decimals(0)
                                        .suffix(" m"),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.checkbox(state.interstellar_asteroids_enabled, "Asteroidi");
                                    ui.add_enabled_ui(*state.interstellar_asteroids_enabled, |ui| {
                                        ui.checkbox(
                                            state.interstellar_geometric_asteroids,
                                            "Asteroidi poligonali geometrici",
                                        )
                                        .on_hover_text(
                                            "Se attivo, include anche i primi 4 solidi geometrici (ottaedro, tronco di piramide, cubo, sfera) oltre alle mesh asteroide.",
                                        );
                                    });
                                });
                            }
                            ui.horizontal(|ui| {
                                ui.checkbox(state.show_grid, "Griglia");
                                ui.checkbox(state.show_compass, "Bussola");
                                ui.checkbox(state.show_minimap, "Minimappa");
                                ui.checkbox(state.show_arrow, "Freccia");
                            });
                            ui.horizontal(|ui| {
                                ui.checkbox(state.show_outer_dome, "Cupola esterna");
                                ui.checkbox(state.show_barrier_dome, "Cupola protezione interna");
                            });
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    *state.show_outer_dome,
                                    egui::Checkbox::new(state.show_outer_wire, "Fili cupola est."),
                                );
                                ui.add_enabled(
                                    *state.show_outer_dome && *state.show_outer_wire,
                                    egui::Checkbox::new(
                                        state.cull_outer_wire_back,
                                        "Solo fronte est.",
                                    ),
                                );
                            });
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    *state.show_barrier_dome,
                                    egui::Checkbox::new(
                                        state.show_barrier_wire,
                                        "Fili cupola int.",
                                    ),
                                );
                                ui.add_enabled(
                                    *state.show_barrier_dome && *state.show_barrier_wire,
                                    egui::Checkbox::new(
                                        state.cull_barrier_wire_back,
                                        "Solo fronte int.",
                                    ),
                                );
                            });
                            ui.checkbox(state.show_dome_breaches, "Squarcio con alone su cupola")
                                .on_hover_text(
                                    "Mostra lo squarcio luminoso con alone sulla cupola esterna quando un avversario la attraversa.",
                                );
                            ui.checkbox(state.show_alarm_rings, "Cerchi pre-allarme / allarme")
                                .on_hover_text(
                                    "Mostra le circonferenze gialle (pre-allarme) e rossa (allarme) attorno alla torretta.",
                                );
                            ui.horizontal(|ui| {
                                ui.label("Terreno:");
                                for (val, label) in [
                                    (0_u8, "0:Nessuno"),
                                    (1_u8, "1:Erba"),
                                    (2_u8, "2:Sabbia"),
                                    (3_u8, "3:Terriccio"),
                                    (4_u8, "4:Vetro"),
                                ] {
                                    ui.selectable_value(state.ground_terrain, val, label);
                                }
                            });
                            if *state.ground_terrain == 4 {
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    ui.label("Vetro:");
                                    ui.add(
                                        egui::Slider::new(
                                            state.ground_glass_alpha_pct,
                                            1.0..=70.0,
                                        )
                                        .fixed_decimals(0)
                                        .suffix("%"),
                                    );
                                });
                            }
                            ui.checkbox(
                                state.show_enemy_droplines,
                                "Filo a piombo e ombra bersagli",
                            );
                            ui.checkbox(
                                state.show_aim_arc_guides,
                                "Linee alzo e arco cupola esterna",
                            );
                            ui.checkbox(
                                state.depth_lighting_fog,
                                "Luce camera + nebbia profondità",
                            );
                            ui.checkbox(state.hide_scan_on_lock, "Nascondi piramide");
                            ui.horizontal(|ui| {
                                ui.checkbox(state.show_scan_tunnel, "Sezioni tunnel (A)");
                                ui.checkbox(state.show_scan_target_slice, "Sezione bersaglio (B)");
                            });
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Torretta & Cannoni
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Torretta & Cannoni")
                                .strong()
                                .color(egui::Color32::from_rgb(255, 200, 125)),
                        )
                        .id_salt("turret_cannons_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label("Torretta e cannoni:");
                                if ui
                                    .selectable_label(!*state.use_turret_mesh, "Solido")
                                    .on_hover_text("Geometria classica originale (sfera/cilindri).")
                                    .clicked()
                                {
                                    *state.use_turret_mesh = false;
                                }
                                if ui
                                    .selectable_label(
                                        *state.use_turret_mesh && !*state.turret_mesh_mh,
                                        "Mesh Basso",
                                    )
                                    .on_hover_text("Mesh 3D texturizzata (torretta/cannone).")
                                    .clicked()
                                {
                                    *state.use_turret_mesh = true;
                                    *state.turret_mesh_mh = false;
                                }
                                if ui
                                    .selectable_label(
                                        *state.use_turret_mesh && *state.turret_mesh_mh,
                                        "Mesh MH",
                                    )
                                    .on_hover_text(
                                        "Mesh 3D texturizzata medio-alta (torretta_MH/cannone_MH).",
                                    )
                                    .clicked()
                                {
                                    *state.use_turret_mesh = true;
                                    *state.turret_mesh_mh = true;
                                }
                            });
                            ui.checkbox(state.turret_dark_color, "Torretta scura (antracite)");
                            ui.add(
                                egui::Slider::new(state.turret_scale, 1.0..=10.0)
                                    .text("Torretta e cannone")
                                    .suffix("x")
                                    .step_by(0.1),
                            );
                            ui.add(
                                egui::Slider::new(state.sphere_alpha_pct, 0.0..=100.0)
                                    .text("Opacità cubo")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.add(
                                egui::Slider::new(state.nose_alpha_pct, 10.0..=100.0)
                                    .text("Opacità naso")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Gioco senza distrazioni
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Gioco senza distrazioni")
                                .strong()
                                .color(egui::Color32::from_rgb(165, 225, 255)),
                        )
                        .id_salt("distraction_free_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.button("Nascondi tutto").clicked() {
                                    *state.show_game_scores = false;
                                    *state.show_game_bottom_hud = false;
                                    *state.show_minimap = false;
                                    *state.show_game_clock = false;
                                    *state.show_game_options_btn = false;
                                }
                                if ui.button("Mostra tutto").clicked() {
                                    *state.show_game_scores = true;
                                    *state.show_game_bottom_hud = true;
                                    *state.show_minimap = true;
                                    *state.show_game_clock = true;
                                    *state.show_game_options_btn = true;
                                }
                            });
                            ui.checkbox(
                                state.show_game_scores,
                                "Punteggi e stato partita (riquadro)",
                            );
                            ui.checkbox(
                                state.show_game_bottom_hud,
                                "Punteggi / stato in basso",
                            );
                            ui.checkbox(state.show_minimap, "Minimappa / Radar");
                            ui.checkbox(state.show_game_clock, "Orologio / Timer sessione");
                            ui.checkbox(
                                state.show_game_options_btn,
                                "Pulsante Opzioni (HUD)",
                            );
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Partite, Salvataggi & Primo avvio
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Partite, Salvataggi & Primo avvio")
                                .strong()
                                .color(egui::Color32::from_rgb(255, 210, 125)),
                        )
                        .id_salt("saves_first_launch_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .button("Salva JSON…")
                                    .on_hover_text(
                                        "Salva lo stato predefinito e (opzionale) una copia con nome partita.",
                                    )
                                    .clicked()
                                {
                                    actions.open_save_dialog_clicked = true;
                                }
                                if ui
                                    .button("Carica partita…")
                                    .on_hover_text(
                                        "Ricarica uno stato/partita JSON salvato in ~/Downloads.",
                                    )
                                    .clicked()
                                {
                                    actions.open_load_dialog_clicked = true;
                                }
                            });
                            ui.add_space(3.0);
                            let has_custom_fl = crate::state::has_custom_first_launch_json();
                            ui.horizontal(|ui| {
                                if ui
                                    .button(
                                        egui::RichText::new("Imposta come primo avvio")
                                            .color(egui::Color32::from_rgb(130, 240, 175)),
                                    )
                                    .on_hover_text(
                                        "Salva il setup corrente come 'primo avvio personalizzato' (~/Downloads/rust_joystick_first_launch.json), senza modificare il default di fabbrica nel .dmg.",
                                    )
                                    .clicked()
                                {
                                    actions.save_custom_first_launch_clicked = true;
                                }
                                if ui
                                    .add_enabled(
                                        has_custom_fl,
                                        egui::Button::new("Usa fabbrica"),
                                    )
                                    .on_hover_text(
                                        "Rimuove il setup di primo avvio personalizzato e torna al default di fabbrica incluso nel .dmg.",
                                    )
                                    .clicked()
                                {
                                    actions.clear_custom_first_launch_clicked = true;
                                }
                            });
                            ui.small(if has_custom_fl {
                                egui::RichText::new("Primo avvio attivo: Personalizzato (locale)")
                                    .color(egui::Color32::from_rgb(130, 240, 175))
                            } else {
                                egui::RichText::new("Primo avvio attivo: Default di fabbrica")
                                    .color(egui::Color32::from_rgb(165, 200, 220))
                            });
                            ui.add_space(3.0);
                            if ui
                                .button(
                                    egui::RichText::new("Simula primo avvio (ripristina default)")
                                        .color(egui::Color32::from_rgb(255, 205, 115)),
                                )
                                .on_hover_text(
                                    "Chiede conferma, poi elimina ~/Downloads/rust_joystick_state.json e riparte dal setup scelto (personalizzato o di fabbrica).",
                                )
                                .clicked()
                            {
                                actions.open_first_launch_confirm_clicked = true;
                            }
                            ui.small(state.last_save_status);
                        });
                    });

                ui.add_space(4.0);
                // Sottoriquadro: Aspetto HUD, Widget Dispositivi & Scorciatoie
                egui::Frame::group(ui.style())
                    .fill(hud_group_fill())
                    .show(ui, |ui| {
                        egui::CollapsingHeader::new(
                            egui::RichText::new("Aspetto HUD, Widget Dispositivi & Scorciatoie")
                                .strong()
                                .color(egui::Color32::from_rgb(185, 205, 225)),
                        )
                        .id_salt("hud_widgets_shortcuts_box")
                        .default_open(false)
                        .open(force_panels_open)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Slider::new(state.hud_alpha_pct, 10.0..=100.0)
                                    .text("Trasparenza finestra HUD")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.add(
                                egui::Slider::new(state.hud_bg_pct, 10.0..=100.0)
                                    .text("Opacità sfondo HUD")
                                    .suffix("%")
                                    .step_by(1.0),
                            );
                            ui.add_space(3.0);
                            ui.horizontal(|ui| {
                                ui.checkbox(state.show_joystick_widget, "Mostra joystick");
                                ui.checkbox(state.show_trackpad_widget, "Mostra trackpad");
                                ui.checkbox(state.show_magic_mouse_widget, "Mostra Magic Mouse");
                            });
                            if *state.show_joystick_widget {
                                ui.add_space(6.0);
                                ui.separator();
                                draw_stylized_joystick(ui, state.raw_pad_state, state.pad_connected);
                            }
                            if *state.show_trackpad_widget {
                                ui.add_space(6.0);
                                if !*state.show_joystick_widget {
                                    ui.separator();
                                }
                                draw_stylized_trackpad(ui, state.trackpad_ui);
                            }
                            if *state.show_magic_mouse_widget {
                                ui.add_space(6.0);
                                if !*state.show_joystick_widget && !*state.show_trackpad_widget {
                                    ui.separator();
                                }
                                draw_stylized_magic_mouse(ui, state.magic_mouse_ui);
                            }
                            ui.separator();
                            ui.small("Mouse SX / R1 / Spazio: Raffiche continue laser rosso");
                            ui.small("Mouse DX / Stick DX / WASD-Frecce: Ruota + Alzo (0°–89°)");
                            ui.small("Stick SX / Mouse Centrale / Shift+Frecce: Ruota e inclina mondo | △ / V-C: 1ª/3ª | H: Help");
                        });
                    });
            });
        });

    let any_modal_open = *state.show_help
        || state.show_exit_confirm
        || state.show_first_launch_confirm
        || state.show_save_dialog
        || state.show_load_dialog;
    if any_modal_open {
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("hud_modal_backdrop"),
        ))
        .rect_filled(screen, 0.0, egui::Color32::from_rgba_unmultiplied(4, 6, 12, 165));
    }

    draw_help_window(ctx, state.show_help);

    let confirm_frame = || {
        modal_window_frame(
            ctx,
            egui::Color32::from_rgb(102, 46, 22),
            egui::Color32::from_rgb(255, 195, 70),
        )
    };
    let io_dialog_frame = || {
        modal_window_frame(
            ctx,
            egui::Color32::from_rgb(22, 68, 58),
            egui::Color32::from_rgb(90, 230, 185),
        )
    };

    if state.show_exit_confirm {
        let (exit_act, cancel) = draw_exit_confirm_modal(ctx, false);
        if exit_act.is_some() {
            actions.exit_action = exit_act;
        }
        if cancel {
            actions.cancel_exit = true;
        }
    }

    if state.show_first_launch_confirm {
        egui::Window::new(
            egui::RichText::new("Conferma primo avvio")
                .strong()
                .color(egui::Color32::from_rgb(255, 215, 120)),
        )
            .id(egui::Id::new("modal_confirm_first_launch"))
            .order(egui::Order::Foreground)
            .frame(confirm_frame())
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(
                        if state.first_run {
                            "Primo avvio: scegli il setup di partenza"
                        } else {
                            "Vuoi davvero ripristinare il primo avvio e perdere il setup attuale?"
                        },
                    )
                    .strong()
                    .color(egui::Color32::from_rgb(255, 220, 130)),
                );
                ui.small("Elimina ~/Downloads/rust_joystick_state.json e carica il setup scelto:");
                if crate::state::has_custom_first_launch_json() {
                    ui.radio_value(
                        state.first_launch_preset,
                        crate::presets::CUSTOM_FIRST_LAUNCH_PRESET_IDX,
                        egui::RichText::new("Setup di primo avvio personalizzato (locale)")
                            .strong()
                            .color(egui::Color32::from_rgb(130, 240, 175)),
                    );
                }
                for (i, name) in crate::presets::preset_names().iter().enumerate() {
                    ui.radio_value(state.first_launch_preset, i, *name);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(
                            egui::RichText::new("Sì [S] (Ripristina)")
                                .color(egui::Color32::from_rgb(255, 130, 120)),
                        )
                        .clicked()
                    {
                        actions.confirm_first_launch = true;
                    }
                    if ui.button("No [N]").clicked() {
                        actions.cancel_first_launch = true;
                    }
                    if ui.button("Cancella [Esc]").clicked() {
                        actions.cancel_first_launch = true;
                    }
                });
            });
    }

    if state.show_save_dialog {
        egui::Window::new(
            egui::RichText::new("Salva stato JSON")
                .strong()
                .color(egui::Color32::from_rgb(130, 240, 200)),
        )
            .id(egui::Id::new("modal_save_json"))
            .order(egui::Order::Foreground)
            .frame(io_dialog_frame())
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("Salva lo stato predefinito (rust_joystick_state.json).");
                ui.add_space(6.0);
                ui.label("Vuoi salvarlo anche con un nome partita?");
                let resp = ui.add(
                    egui::TextEdit::singleline(state.save_match_name)
                        .hint_text("vuoto -> partita-AAAA-MM-GG-HH-MM-SS.json")
                        .desired_width(280.0),
                );
                let clean = sanitize_save_name(state.save_match_name);
                if clean.is_empty() {
                    ui.small("Senza nome usa: ~/Downloads/partita-AAAA-MM-GG-HH-MM-SS.json");
                } else if crate::state::is_timestamped_match_name(&clean) {
                    ui.small(format!("Copia partita: ~/Downloads/{clean}.json"));
                } else {
                    ui.small(format!(
                        "Copia partita: ~/Downloads/{NAMED_STATE_PREFIX}{clean}.json"
                    ));
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    actions.save_with_name_clicked = true;
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Solo default").clicked() {
                        actions.save_default_only_clicked = true;
                    }
                    if ui.button("Salva default + partita").clicked() {
                        actions.save_with_name_clicked = true;
                    }
                    if ui.button("Annulla [Esc]").clicked() {
                        actions.cancel_save_dialog = true;
                    }
                });
            });
    }

    if state.show_load_dialog {
        egui::Window::new(
            egui::RichText::new("Carica partita salvata")
                .strong()
                .color(egui::Color32::from_rgb(130, 240, 200)),
        )
            .id(egui::Id::new("modal_load_json"))
            .order(egui::Order::Foreground)
            .frame(io_dialog_frame())
            .collapsible(false)
            .resizable(true)
            .default_width(340.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .button("Carica stato default")
                        .on_hover_text("Ricarica ~/Downloads/rust_joystick_state.json")
                        .clicked()
                    {
                        actions.load_default_clicked = true;
                    }
                    if ui.button("Aggiorna").clicked() {
                        actions.refresh_load_list_clicked = true;
                    }
                });
                ui.separator();
                ui.label("Partite salvate con nome (~/Downloads):");
                ui.add_space(4.0);
                if state.saved_match_names.is_empty() {
                    ui.small("Nessuna partita con nome trovata. Usa \"Salva JSON…\" per crearne una.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for name in state.saved_match_names {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(name).strong());
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if ui
                                                .small_button("×")
                                                .on_hover_text("Elimina questo salvataggio")
                                                .clicked()
                                            {
                                                actions.delete_named_match = Some(name.clone());
                                            }
                                            if ui.button("Carica").clicked() {
                                                actions.load_named_match = Some(name.clone());
                                            }
                                        },
                                    );
                                });
                            }
                        });
                }
                ui.add_space(8.0);
                if ui.button("Chiudi [Esc]").clicked() {
                    actions.cancel_load_dialog = true;
                }
            });
    }

    actions
}

pub struct HelpSection {
    pub title: &'static str,
    pub lines: &'static [&'static str],
}

pub const HELP_SECTIONS: &[HelpSection] = &[
    HelpSection {
        title: "Torretta 1 / 2 Giocatori",
        lines: &[
            "Due cannoni sovrapposti sul tubo verticale centrale:",
            "  - Giocatore 1 (sotto, alzo max 65°): laser rosso, mirino verde.",
            "  - Giocatore 2 (sopra, alzo max 89°): laser e mirino ciano.",
            "Scegli un dispositivo nei riquadri Giocatore 1 / 2 (Nessuno, Joystick 1/2, Mouse, Tastiera, Magic Trackpad, Magic Mouse) con controllo anti-accavallamento.",
            "Raggio mirino: On/Off dalla checkbox nel riquadro del giocatore. Quando aggancia un nemico (LOCK), la torretta lo insegue automaticamente con doppio cerchio 3D.",
            "Modalità Sniffer, Automatico (AI) e Multisparo (0–100) configurabili separatamente per G1 e G2.",
            "Torretta e cannoni: mesh 3D (Basso / Medio-Alto MH) con animazione di rinculo e opzione colore scuro (antracite).",
        ],
    },
    HelpSection {
        title: "Nemici, Barriera e Partita",
        lines: &[
            "Gli avversari arrivano dallo spazio profondo (anche da sotto il piano, aggirando il terreno per entrare dalla cupola esterna superiore) e possono dileguarsi spontaneamente:",
            "  - Sonda (mesh 3D sonda_aliena, veloce, 1 colpo, ~64%): 150 pt",
            "  - Caccia (mesh 3D caccia_alieno, medio, 2 colpi, reattori e scie luminose, ~33%): 100 pt",
            "  - Corazzato (mesh 3D corazzato_alieno, lento, 4 colpi, scie tossiche, ~3%): 200 pt",
            "Massimo 2 Corazzate contemporaneamente dentro la cupola esterna: le eccedenti orbitano a distanza doppia (~90 m) ed entrano man mano che si libera uno slot.",
            "Gestione avversari: scie ultimo tratto di traiettoria (Sonde, Caccia, Corazzati), origine di generazione fissa visibile a zoom massimo, linee avversario -> torretta e scala/dettaglio mesh.",
            "Cupola protezione interna (4.5 m): disintegra chi si avvicina troppo, con zone di pre-allarme (4x, arancione) e allarme (2x, rosso) sul piano e sulla minimappa.",
            "Countdown / Continuo: premi \"Avvia / Nuova partita\" per partire da zero; allo 00:00 appare il vincitore nella finestra 3D. Modalità Continuo per partita senza scadenza.",
        ],
    },
    HelpSection {
        title: "Comandi Cannone (per dispositivo)",
        lines: &[
            "Mouse: DX premuto + movimento = rotazione/alzo diretto (come Stick DX / R3) | SX = sparo continuo.",
            "Magic Trackpad: scorrimento 2 dita = rotazione/alzo | Click/Tap o Force Click = sparo | Pinch = zoom | Rotazione 2 dita = ruota mondo.",
            "Magic Mouse: tocco/scorrimento superficie o DX+movimento = rotazione/alzo | Click SX (o 2 dita se Mouse attivo) = sparo.",
            "Tastiera: A/D o ←/→ = rotazione | W/S, ↑/↓, Q/E = alzo | Spazio / F = sparo continuo.",
            "DualSense (Joystick 1): Stick DX = rotazione + alzo (invertibile) | R1 / R2 = sparo | D-Pad Giù = salto | X = scambia dispositivi G1/G2.",
            "Feedback DualSense (USB): vibrazione doppio motore, Lightbar RGB/LED e grilletti adattivi configurabili dal pannello dedicato.",
        ],
    },
    HelpSection {
        title: "Vista Mondo & Scorciatoie",
        lines: &[
            "Stick SX: laterale = ruota mondo e minimappa | verticale = inclina il piano (da leggermente sotto fino a verticale dall'alto).",
            "□ (Quadrato) + Stick SX: sposta il centro torretta/griglia/terreno nella finestra GPU (Reset Vista lo ricentra).",
            "Mouse Centrale premuto + movimento: ruota mondo, minimappa e inclina il piano (come Stick SX / L3); con Ctrl premuto: sposta il centro scena (Pan, come □ + Stick SX).",
            "Shift + Frecce / WASD: ruota e inclina la vista del mondo.",
            "Rotellina Mouse / L2–R2: Zoom in 3ª persona (0.5 m – 500 m).",
            "1ª Persona (FPS, G1 o G2): Mira con Stick DualSense, movimento Mouse (senza tasto DX) o Tastiera (WASD/Frecce/Q-E) | Zoom con L2 (allontana) / R2 (avvicina, o D-Pad Su se R2 spara), Rotellina, Mouse DX o Shift | Fuoco con R1/R2, Mouse SX o Spazio/F.",
            "V / C / △: 1ª/3ª Persona | M: Cambia cannone 1ª pers. | Create: Reset Vista | R / ○: Reset Posizione | P: Pausa/Riprendi.",
            "H: apri/chiudi Help e salva la guida in ~/Downloads/rust_joystick_help.md | Esc: conferma uscita (S salva, N esci, Esc annulla).",
        ],
    },
    HelpSection {
        title: "Pannelli, Salvataggi, Minimappa & Audio",
        lines: &[
            "Riquadri minimizzabili: FPS & Telemetria, Countdown, Giocatore 1/2, Gestione avversari, Audio, Feedback DualSense, Ruota Colore.",
            "Salvataggi JSON in ~/Downloads: salvataggio default (rust_joystick_state.json), partite con nome (Salva JSON… / Carica partita…) e Simula primo avvio con conferma.",
            "Audio: on/off, volume 0–100%, musica di sottofondo con volume e loop, 6 suoni di sparo indipendenti per G1/G2, esplosioni dedicate per categoria, scarica barriera e pulsanti Test.",
            "In fondo alla finestra HUD: slider \"Trasparenza finestra HUD\" (10–100%, intera finestra) e \"Opacità sfondo HUD\" (10–100%, solo sfondo dei pannelli); entrambi salvati nei salvataggi JSON.",
            "Finestra GPU 3D: punteggi/countdown/dileguati in alto a SX, pulsante Opzioni in basso a SX e minimappa radar rotante in basso a DX.",
        ],
    },
];

/// Genera il contenuto Markdown completo della guida Help (allineato alla finestra Help).
pub fn build_help_markdown() -> String {
    let mut md = String::with_capacity(2048);
    md.push_str(&format!("# RustJoystick — Guida completa ({APP_VERSION})\n"));
    for section in HELP_SECTIONS {
        md.push('\n');
        md.push_str("## ");
        md.push_str(section.title);
        md.push('\n');
        for line in section.lines {
            if line.starts_with("  - ") {
                md.push_str(line);
            } else {
                md.push_str("- ");
                md.push_str(line);
            }
            md.push('\n');
        }
    }
    md
}

/// Scrive la guida Help in formato Markdown nel percorso indicato (creando la cartella se necessario).
pub fn write_help_markdown(path: &std::path::Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, build_help_markdown())
}

fn modal_window_frame(
    ctx: &egui::Context,
    fill: egui::Color32,
    border: egui::Color32,
) -> egui::Frame {
    egui::Frame::window(&ctx.style())
        .fill(fill)
        .stroke(egui::Stroke::new(2.5_f32, border))
        .corner_radius(10.0)
        .inner_margin(egui::Margin::same(14))
        .shadow(egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 5,
            color: egui::Color32::from_rgba_unmultiplied(0, 0, 0, 225),
        })
}

/// Finestra modale ad alto contrasto per la conferma di uscita dal programma
/// (con salvataggio opzionale in `~/Downloads/rust_joystick_state.json`), utilizzabile
/// sia nella finestra HUD/Opzioni sia direttamente in primo piano sulla finestra GPU 3D.
pub fn draw_exit_confirm_modal(ctx: &egui::Context, with_backdrop: bool) -> (Option<bool>, bool) {
    let mut exit_action = None;
    let mut cancel_exit = false;
    if with_backdrop {
        let screen = ctx.screen_rect();
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("exit_confirm_backdrop"),
        ))
        .rect_filled(
            screen,
            0.0,
            egui::Color32::from_rgba_unmultiplied(4, 6, 14, 175),
        );
    }
    egui::Window::new(
        egui::RichText::new("⚠ Conferma uscita")
            .strong()
            .size(16.0)
            .color(egui::Color32::from_rgb(255, 225, 115)),
    )
    .id(egui::Id::new("modal_confirm_exit"))
    .order(egui::Order::Foreground)
    .frame(modal_window_frame(
        ctx,
        egui::Color32::from_rgb(108, 28, 34),
        egui::Color32::from_rgb(255, 205, 65),
    ))
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
    .show(ctx, |ui| {
        ui.label(
            egui::RichText::new("Vuoi salvare lo stato prima di uscire?")
                .strong()
                .size(15.0)
                .color(egui::Color32::from_rgb(255, 248, 236)),
        );
        ui.label(
            egui::RichText::new("~/Downloads/rust_joystick_state.json")
                .size(12.0)
                .color(egui::Color32::from_rgb(255, 222, 160)),
        );
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Sì [S] — Salva ed esci")
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(28, 128, 74)),
                )
                .clicked()
            {
                exit_action = Some(true);
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("No [N] — Esci senza salvare")
                            .strong()
                            .color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(182, 54, 46)),
                )
                .clicked()
            {
                exit_action = Some(false);
            }
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new("Cancella [Esc]").color(egui::Color32::WHITE),
                    )
                    .fill(egui::Color32::from_rgb(58, 74, 102)),
                )
                .clicked()
            {
                cancel_exit = true;
            }
        });
    });
    (exit_action, cancel_exit)
}

fn copy_text_to_clipboard(ctx: &egui::Context, text: &str) {
    #[cfg(target_os = "macos")]
    {
        use std::io::Write;
        use std::process::{Command, Stdio};
        if let Ok(mut child) = Command::new("pbcopy")
            .env("LC_CTYPE", "UTF-8")
            .env("LANG", "en_US.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            let wrote = child
                .stdin
                .take()
                .is_some_and(|mut stdin| stdin.write_all(text.as_bytes()).is_ok());
            if wrote && child.wait().is_ok_and(|status| status.success()) {
                return;
            }
            let _ = child.wait();
        }
    }
    ctx.copy_text(text.to_owned());
}

fn draw_help_window(ctx: &egui::Context, show_help: &mut bool) {
    if !*show_help {
        return;
    }
    let mut open = *show_help;
    egui::Window::new(
        egui::RichText::new(format!("Help — Guida completa {} (H)", APP_VERSION))
            .strong()
            .color(egui::Color32::from_rgb(145, 220, 255)),
    )
        .id(egui::Id::new("modal_help_window"))
        .order(egui::Order::Foreground)
        .frame(modal_window_frame(
            ctx,
            egui::Color32::from_rgb(30, 62, 102),
            egui::Color32::from_rgb(95, 205, 255),
        ))
        .open(&mut open)
        .resizable(true)
        .default_width(390.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // Testo completo in Markdown (identico al file esportato in ~/Downloads).
            let md = build_help_markdown();
            let copied_until_id = egui::Id::new("help_copied_until_time");
            let now = ctx.input(|i| i.time);
            ui.horizontal(|ui| {
                if ui.button("Copia tutto").clicked() {
                    copy_text_to_clipboard(ctx, &md);
                    ctx.data_mut(|d| d.insert_temp(copied_until_id, now + 2.5));
                }
                let copied_until: f64 =
                    ctx.data(|d| d.get_temp(copied_until_id).unwrap_or(0.0));
                if now < copied_until {
                    let line_count = md.lines().count();
                    let char_count = md.chars().count();
                    ui.colored_label(
                        egui::Color32::from_rgb(120, 235, 155),
                        format!("Copiato tutto ({line_count} righe, {char_count} car.)"),
                    );
                    ctx.request_repaint();
                }
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(500.0)
                .show(ui, |ui| {
                    // Testo selezionabile (Cmd+A / Cmd+C) in sola lettura.
                    let mut ro: &str = md.as_str();
                    ui.add(
                        egui::TextEdit::multiline(&mut ro)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .frame(false),
                    );
                    ui.add_space(8.0);
                    ui.separator();
                    ui.small("File Markdown salvato in ~/Downloads/rust_joystick_help.md");
                });
        });
    *show_help = open;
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
fn dualsense_battery_visual(battery_percent: Option<u8>, connected: bool) -> (String, egui::Color32) {
    if !connected {
        return ("N/D".to_string(), egui::Color32::from_rgb(130, 140, 155));
    }
    match battery_percent {
        Some(pct) => {
            let pct = pct.min(100);
            let col = if pct >= 50 {
                egui::Color32::from_rgb(110, 235, 145)
            } else if pct >= 20 {
                egui::Color32::from_rgb(245, 200, 80)
            } else {
                egui::Color32::from_rgb(240, 100, 100)
            };
            (format!("{pct}%"), col)
        }
        None => ("N/D".to_string(), egui::Color32::from_rgb(165, 175, 190)),
    }
}

//--------------------------------------
pub fn draw_stylized_joystick(ui: &mut egui::Ui, st: &DualSenseState, connected: bool) {
    let size = egui::vec2(244.0, 146.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let ox = rect.left() + 8.0;
    let oy = rect.top() + 2.0;

    let label_font = egui::FontId::proportional(8.5);
    let mono_font = egui::FontId::monospace(8.0);
    let label_col = egui::Color32::from_rgb(148, 160, 178);
    let val_col = egui::Color32::from_rgb(125, 200, 225);

    let stroke_col = if connected {
        egui::Color32::from_rgb(95, 135, 180)
    } else {
        egui::Color32::from_rgb(80, 85, 95)
    };
    let body_fill = egui::Color32::from_rgba_unmultiplied(20, 25, 34, 115);
    let off_fill = egui::Color32::from_rgba_unmultiplied(42, 48, 60, 145);
    let dim_stroke = egui::Stroke::new(1.0_f32, stroke_col);

    // Sagoma stilizzata DualSense (corpo + impugnature)
    let left_grip =
        egui::Rect::from_min_size(egui::pos2(ox + 16.0, oy + 52.0), egui::vec2(42.0, 68.0));
    let right_grip =
        egui::Rect::from_min_size(egui::pos2(ox + 170.0, oy + 52.0), egui::vec2(42.0, 68.0));
    let body = egui::Rect::from_min_size(egui::pos2(ox + 22.0, oy + 26.0), egui::vec2(184.0, 66.0));
    p.rect_filled(left_grip, 14.0, body_fill);
    p.rect_stroke(left_grip, 14.0, dim_stroke, egui::StrokeKind::Inside);
    p.rect_filled(right_grip, 14.0, body_fill);
    p.rect_stroke(right_grip, 14.0, dim_stroke, egui::StrokeKind::Inside);
    p.rect_filled(body, 18.0, body_fill);
    p.rect_stroke(body, 18.0, dim_stroke, egui::StrokeKind::Inside);

    // Helper per quadratino pulsante on/off
    let draw_sq = |cx: f32, cy: f32, half: f32, active: bool, active_col: egui::Color32| {
        let r = egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(half * 2.0, half * 2.0));
        p.rect_filled(r, 1.5, if active { active_col } else { off_fill });
        p.rect_stroke(
            r,
            1.5,
            egui::Stroke::new(1.0_f32, if active { active_col } else { stroke_col }),
            egui::StrokeKind::Inside,
        );
    };

    // Grilletti analogici L2 / R2
    let draw_trigger = |x: f32, val: f32| {
        let bg = egui::Rect::from_min_size(egui::pos2(x, oy + 6.0), egui::vec2(34.0, 6.0));
        p.rect_filled(bg, 2.0, off_fill);
        if val > 0.02 {
            let fg = egui::Rect::from_min_size(
                egui::pos2(x, oy + 6.0),
                egui::vec2(34.0 * val.clamp(0.0, 1.0), 6.0),
            );
            p.rect_filled(fg, 2.0, egui::Color32::from_rgb(100, 210, 255));
        }
    };
    draw_trigger(ox + 34.0, st.l2_analog);
    draw_trigger(ox + 160.0, st.r2_analog);
    p.text(
        egui::pos2(ox + 30.0, oy + 9.0),
        egui::Align2::RIGHT_CENTER,
        format!("L2 {:.0}%", st.l2_analog * 100.0),
        mono_font.clone(),
        label_col,
    );
    p.text(
        egui::pos2(ox + 198.0, oy + 9.0),
        egui::Align2::LEFT_CENTER,
        format!("R2 {:.0}%", st.r2_analog * 100.0),
        mono_font.clone(),
        label_col,
    );

    // Dorsali L1 / R1 (on/off)
    let l1_rect = egui::Rect::from_min_size(egui::pos2(ox + 34.0, oy + 15.0), egui::vec2(34.0, 7.0));
    let r1_rect =
        egui::Rect::from_min_size(egui::pos2(ox + 160.0, oy + 15.0), egui::vec2(34.0, 7.0));
    let bumper_on = egui::Color32::from_rgb(110, 235, 145);
    p.rect_filled(l1_rect, 2.0, if st.l1 { bumper_on } else { off_fill });
    p.rect_filled(r1_rect, 2.0, if st.r1 { bumper_on } else { off_fill });
    p.text(
        egui::pos2(ox + 30.0, oy + 18.5),
        egui::Align2::RIGHT_CENTER,
        "L1",
        label_font.clone(),
        label_col,
    );
    p.text(
        egui::pos2(ox + 198.0, oy + 18.5),
        egui::Align2::LEFT_CENTER,
        "R1",
        label_font.clone(),
        label_col,
    );

    // Indicatore batteria al centro in alto (sopra il touchpad)
    let (bat_text, bat_col) = dualsense_battery_visual(st.battery_percent, connected);
    let bat_rect = egui::Rect::from_min_size(egui::pos2(ox + 101.0, oy + 6.5), egui::vec2(24.0, 9.0));
    let bat_nub = egui::Rect::from_min_size(egui::pos2(ox + 125.0, oy + 9.0), egui::vec2(2.0, 4.0));
    p.rect_filled(bat_rect, 1.5, off_fill);
    p.rect_stroke(bat_rect, 1.5, dim_stroke, egui::StrokeKind::Inside);
    p.rect_filled(bat_nub, 0.5, stroke_col);
    if connected {
        if let Some(pct) = st.battery_percent {
            let fill_w = (20.0 * (pct.min(100) as f32 / 100.0)).max(if pct > 0 { 2.0 } else { 0.0 });
            if fill_w > 0.0 {
                let fill_rect = egui::Rect::from_min_size(
                    egui::pos2(bat_rect.left() + 2.0, bat_rect.top() + 2.0),
                    egui::vec2(fill_w, 5.0),
                );
                p.rect_filled(fill_rect, 1.0, bat_col);
            }
        }
    }
    p.text(
        egui::pos2(ox + 114.0, oy + 17.5),
        egui::Align2::CENTER_TOP,
        format!("BAT {bat_text}"),
        mono_font.clone(),
        bat_col,
    );

    // Touchpad centrale + Create / Options / PS
    let tp_rect =
        egui::Rect::from_min_size(egui::pos2(ox + 86.0, oy + 31.0), egui::vec2(56.0, 24.0));
    p.rect_filled(
        tp_rect,
        4.0,
        if st.touchpad_click {
            egui::Color32::from_rgb(90, 170, 230)
        } else {
            egui::Color32::from_rgb(32, 38, 48)
        },
    );
    p.rect_stroke(tp_rect, 4.0, dim_stroke, egui::StrokeKind::Inside);
    p.text(
        tp_rect.center(),
        egui::Align2::CENTER_CENTER,
        "TP",
        label_font,
        label_col,
    );
    draw_sq(ox + 77.0, oy + 38.0, 3.0, st.create_button, egui::Color32::WHITE);
    draw_sq(ox + 151.0, oy + 38.0, 3.0, st.options_button, egui::Color32::WHITE);
    p.text(
        egui::pos2(ox + 77.0, oy + 46.0),
        egui::Align2::CENTER_TOP,
        "CR",
        egui::FontId::proportional(7.5),
        label_col,
    );
    p.text(
        egui::pos2(ox + 151.0, oy + 46.0),
        egui::Align2::CENTER_TOP,
        "OP",
        egui::FontId::proportional(7.5),
        label_col,
    );
    draw_sq(
        ox + 114.0,
        oy + 68.0,
        4.0,
        st.ps_button,
        egui::Color32::from_rgb(110, 200, 255),
    );
    p.text(
        egui::pos2(ox + 114.0, oy + 75.0),
        egui::Align2::CENTER_TOP,
        "PS",
        egui::FontId::proportional(7.5),
        label_col,
    );

    // D-Pad (4 quadratini a croce a sinistra)
    let dcx = ox + 52.0;
    let dcy = oy + 52.0;
    let dp_col = egui::Color32::from_rgb(245, 210, 90);
    draw_sq(dcx, dcy - 10.0, 4.0, st.dpad_up, dp_col);
    draw_sq(dcx, dcy + 10.0, 4.0, st.dpad_down, dp_col);
    draw_sq(dcx - 10.0, dcy, 4.0, st.dpad_left, dp_col);
    draw_sq(dcx + 10.0, dcy, 4.0, st.dpad_right, dp_col);
    p.text(
        egui::pos2(dcx, dcy + 17.0),
        egui::Align2::CENTER_TOP,
        "D-PAD",
        egui::FontId::proportional(7.5),
        label_col,
    );

    // Tasti azione (4 quadratini a diamante a destra)
    let fcx = ox + 176.0;
    let fcy = oy + 52.0;
    draw_sq(fcx, fcy - 10.0, 4.0, st.triangle, egui::Color32::from_rgb(90, 225, 140));
    draw_sq(fcx + 10.0, fcy, 4.0, st.circle, egui::Color32::from_rgb(240, 100, 100));
    draw_sq(fcx, fcy + 10.0, 4.0, st.cross, egui::Color32::from_rgb(100, 175, 250));
    draw_sq(fcx - 10.0, fcy, 4.0, st.square, egui::Color32::from_rgb(225, 130, 220));
    p.text(
        egui::pos2(fcx, fcy - 17.0),
        egui::Align2::CENTER_BOTTOM,
        "△",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx + 17.0, fcy),
        egui::Align2::LEFT_CENTER,
        "○",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx, fcy + 17.0),
        egui::Align2::CENTER_TOP,
        "✕",
        egui::FontId::proportional(8.0),
        label_col,
    );
    p.text(
        egui::pos2(fcx - 17.0, fcy),
        egui::Align2::RIGHT_CENTER,
        "□",
        egui::FontId::proportional(8.0),
        label_col,
    );

    // Stick analogici L & R con quadratino mobile
    let (lx, ly) = st.left_stick(0.04);
    let (rx, ry) = st.right_stick(0.04);
    let draw_stick = |cx: f32, cy: f32, sx: f32, sy: f32, clicked: bool| {
        let center = egui::pos2(cx, cy);
        let well_r = 16.0;
        p.circle_filled(center, well_r, egui::Color32::from_rgb(18, 22, 28));
        p.circle_stroke(
            center,
            well_r,
            egui::Stroke::new(
                if clicked { 2.0_f32 } else { 1.0_f32 },
                if clicked {
                    egui::Color32::from_rgb(255, 195, 70)
                } else {
                    stroke_col
                },
            ),
        );
        p.line_segment(
            [egui::pos2(cx - well_r + 2.0, cy), egui::pos2(cx + well_r - 2.0, cy)],
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(45, 52, 64)),
        );
        p.line_segment(
            [egui::pos2(cx, cy - well_r + 2.0), egui::pos2(cx, cy + well_r - 2.0)],
            egui::Stroke::new(0.7_f32, egui::Color32::from_rgb(45, 52, 64)),
        );
        let travel = 11.0;
        let knob_pos = egui::pos2(cx + sx * travel, cy + sy * travel);
        let knob = egui::Rect::from_center_size(knob_pos, egui::vec2(8.0, 8.0));
        let moving = sx.abs() > 0.01 || sy.abs() > 0.01;
        let knob_col = if clicked {
            egui::Color32::from_rgb(255, 195, 70)
        } else if moving {
            egui::Color32::from_rgb(65, 225, 245)
        } else {
            egui::Color32::from_rgb(175, 190, 210)
        };
        p.rect_filled(knob, 1.5, knob_col);
    };

    draw_stick(ox + 82.0, oy + 84.0, lx, ly, st.l3);
    draw_stick(ox + 146.0, oy + 84.0, rx, ry, st.r3);

    p.text(
        egui::pos2(ox + 64.0, oy + 123.0),
        egui::Align2::CENTER_TOP,
        format!("L3({:+.2},{:+.2})", lx, ly),
        mono_font.clone(),
        val_col,
    );
    p.text(
        egui::pos2(ox + 164.0, oy + 123.0),
        egui::Align2::CENTER_TOP,
        format!("R3({:+.2},{:+.2})", rx, ry),
        mono_font,
        val_col,
    );
}

//--------------------------------------
// Visualizzazione stilizzata Apple Magic Trackpad
//--------------------------------------
pub fn draw_stylized_trackpad(ui: &mut egui::Ui, tp: &TrackpadUiState) {
    let size = egui::vec2(244.0, 146.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let ox = rect.left() + 8.0;
    let oy = rect.top() + 2.0;
    let w = 228.0_f32;

    let label_font = egui::FontId::proportional(8.5);
    let mono_font = egui::FontId::monospace(8.0);
    let label_col = egui::Color32::from_rgb(148, 160, 178);
    let val_col = egui::Color32::from_rgb(125, 200, 225);

    let stroke_col = if tp.external_magic_trackpad {
        egui::Color32::from_rgb(100, 210, 165)
    } else if tp.connected {
        egui::Color32::from_rgb(95, 135, 180)
    } else {
        egui::Color32::from_rgb(80, 85, 95)
    };
    let body_fill = egui::Color32::from_rgba_unmultiplied(18, 23, 32, 130);
    let off_fill = egui::Color32::from_rgba_unmultiplied(42, 48, 60, 145);

    // Intestazione stato Magic Trackpad
    let status_dot_col = if tp.external_magic_trackpad {
        egui::Color32::from_rgb(90, 235, 150)
    } else if tp.connected {
        egui::Color32::from_rgb(95, 185, 240)
    } else {
        egui::Color32::from_rgb(120, 125, 135)
    };
    p.circle_filled(egui::pos2(ox + 6.0, oy + 7.0), 3.5, status_dot_col);
    let title = if tp.external_magic_trackpad {
        "Magic Trackpad (Esterno)"
    } else if tp.connected {
        "Trackpad (Integrato)"
    } else {
        "Trackpad (Non rilevato)"
    };
    p.text(
        egui::pos2(ox + 14.0, oy + 7.0),
        egui::Align2::LEFT_CENTER,
        title,
        label_font.clone(),
        if tp.connected {
            egui::Color32::from_rgb(205, 220, 235)
        } else {
            label_col
        },
    );
    let n_fingers = tp.fingers.len();
    let finger_txt = if n_fingers == 1 {
        "1 dito".to_string()
    } else {
        format!("{n_fingers} dita")
    };
    p.text(
        egui::pos2(ox + w - 2.0, oy + 7.0),
        egui::Align2::RIGHT_CENTER,
        finger_txt,
        mono_font.clone(),
        if n_fingers > 0 { val_col } else { label_col },
    );

    // Superficie vetro/alluminio Magic Trackpad
    let pad_rect = egui::Rect::from_min_size(egui::pos2(ox + 6.0, oy + 16.0), egui::vec2(w - 12.0, 96.0));
    p.rect_filled(pad_rect, 10.0, body_fill);
    p.rect_stroke(
        pad_rect,
        10.0,
        egui::Stroke::new(1.2_f32, stroke_col),
        egui::StrokeKind::Inside,
    );

    // Griglia sottile di riferimento sulla superficie
    let grid_col = egui::Color32::from_rgba_unmultiplied(110, 130, 155, 40);
    let cx = pad_rect.center().x;
    let cy = pad_rect.center().y;
    p.line_segment(
        [egui::pos2(pad_rect.left() + 8.0, cy), egui::pos2(pad_rect.right() - 8.0, cy)],
        egui::Stroke::new(0.8_f32, grid_col),
    );
    p.line_segment(
        [egui::pos2(cx, pad_rect.top() + 8.0), egui::pos2(cx, pad_rect.bottom() - 8.0)],
        egui::Stroke::new(0.8_f32, grid_col),
    );

    // Dita attive in tempo reale (coordinate normalizzate MT: y=0 in basso, y=1 in alto)
    let pad_inner = pad_rect.shrink(6.0);
    for (idx, f) in tp.fingers.iter().enumerate() {
        let fx = pad_inner.left() + f.x.clamp(0.0, 1.0) * pad_inner.width();
        let fy = pad_inner.bottom() - f.y.clamp(0.0, 1.0) * pad_inner.height();
        let radius = (4.5 + f.size * 2.2).clamp(5.0, 13.0);
        let pos = egui::pos2(fx, fy);
        let glow_col = if tp.stage >= 2 {
            egui::Color32::from_rgba_unmultiplied(255, 165, 65, 85)
        } else if tp.left_down || tp.stage >= 1 {
            egui::Color32::from_rgba_unmultiplied(110, 235, 145, 85)
        } else {
            egui::Color32::from_rgba_unmultiplied(70, 210, 250, 75)
        };
        let core_col = if tp.stage >= 2 {
            egui::Color32::from_rgb(255, 185, 85)
        } else if tp.left_down || tp.stage >= 1 {
            egui::Color32::from_rgb(125, 245, 160)
        } else {
            egui::Color32::from_rgb(90, 225, 255)
        };
        p.circle_filled(pos, radius, glow_col);
        p.circle_stroke(pos, radius, egui::Stroke::new(1.0_f32, core_col));
        p.circle_filled(pos, 2.5, core_col);
        p.text(
            egui::pos2(fx, fy - radius - 2.0),
            egui::Align2::CENTER_BOTTOM,
            format!("{}", idx + 1),
            mono_font.clone(),
            core_col,
        );
    }

    // Indicatore vettoriale scroll 2 dita al centro del pad
    if tp.scroll_x.abs() > 0.03 || tp.scroll_y.abs() > 0.03 {
        let tip = egui::pos2(
            (cx + tp.scroll_x * 26.0).clamp(pad_inner.left(), pad_inner.right()),
            (cy - tp.scroll_y * 22.0).clamp(pad_inner.top(), pad_inner.bottom()),
        );
        p.line_segment(
            [egui::pos2(cx, cy), tip],
            egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(255, 205, 90)),
        );
        p.circle_filled(tip, 2.5, egui::Color32::from_rgb(255, 205, 90));
    }

    // Barra inferiore: Force Touch + Click SX/DX + Pinch/Rot
    let by = oy + 118.0;
    let press_bg = egui::Rect::from_min_size(egui::pos2(ox + 6.0, by), egui::vec2(72.0, 8.0));
    p.rect_filled(press_bg, 2.5, off_fill);
    if tp.pressure > 0.01 {
        let fill_w = 72.0 * tp.pressure.clamp(0.0, 1.0);
        let p_col = if tp.stage >= 2 {
            egui::Color32::from_rgb(255, 165, 65)
        } else {
            egui::Color32::from_rgb(95, 215, 255)
        };
        p.rect_filled(
            egui::Rect::from_min_size(egui::pos2(ox + 6.0, by), egui::vec2(fill_w, 8.0)),
            2.5,
            p_col,
        );
    }
    let stage_txt = match tp.stage {
        2.. => format!("Force {:.0}%", tp.pressure * 100.0),
        1 => format!("Click {:.0}%", tp.pressure * 100.0),
        _ => format!("Press {:.0}%", tp.pressure * 100.0),
    };
    p.text(
        egui::pos2(ox + 6.0, by + 11.0),
        egui::Align2::LEFT_TOP,
        stage_txt,
        mono_font.clone(),
        label_col,
    );

    let draw_pill = |x: f32, txt: &str, active: bool, col: egui::Color32| {
        let r = egui::Rect::from_min_size(egui::pos2(x, by - 1.0), egui::vec2(28.0, 12.0));
        p.rect_filled(r, 3.0, if active { col } else { off_fill });
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            txt,
            mono_font.clone(),
            if active {
                egui::Color32::from_rgb(15, 20, 28)
            } else {
                label_col
            },
        );
    };
    draw_pill(
        ox + 86.0,
        "SX",
        tp.left_down || tp.stage >= 1,
        egui::Color32::from_rgb(110, 235, 145),
    );
    draw_pill(
        ox + 118.0,
        "DX",
        tp.right_down,
        egui::Color32::from_rgb(100, 205, 255),
    );
    draw_pill(
        ox + 150.0,
        "PIN",
        tp.pinch.abs() > 0.04,
        egui::Color32::from_rgb(245, 195, 85),
    );
    draw_pill(
        ox + 182.0,
        "ROT",
        tp.rotation.abs() > 0.04,
        egui::Color32::from_rgb(215, 145, 255),
    );

    let dev_note = if tp.device_count > 1 {
        format!("{} trackpad attivi", tp.device_count)
    } else if tp.connected {
        "2 dita: mira | Pinch: zoom | Click: sparo".to_string()
    } else {
        "Collega Magic Trackpad via Bluetooth/USB".to_string()
    };
    p.text(
        egui::pos2(ox + w - 2.0, by + 11.0),
        egui::Align2::RIGHT_TOP,
        dev_note,
        mono_font,
        label_col,
    );
}

//--------------------------------------
// Visualizzazione stilizzata Apple Magic Mouse
//--------------------------------------
pub fn draw_stylized_magic_mouse(ui: &mut egui::Ui, mm: &MagicMouseUiState) {
    let size = egui::vec2(244.0, 146.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let ox = rect.left() + 8.0;
    let oy = rect.top() + 2.0;
    let w = 228.0_f32;

    let label_font = egui::FontId::proportional(8.5);
    let mono_font = egui::FontId::monospace(8.0);
    let label_col = egui::Color32::from_rgb(148, 160, 178);
    let val_col = egui::Color32::from_rgb(125, 200, 225);

    let stroke_col = if mm.connected {
        egui::Color32::from_rgb(100, 210, 165)
    } else {
        egui::Color32::from_rgb(80, 85, 95)
    };
    let body_fill = egui::Color32::from_rgba_unmultiplied(18, 23, 32, 130);
    let off_fill = egui::Color32::from_rgba_unmultiplied(42, 48, 60, 145);

    // Intestazione stato Magic Mouse
    let status_dot_col = if mm.connected {
        egui::Color32::from_rgb(90, 235, 150)
    } else {
        egui::Color32::from_rgb(120, 125, 135)
    };
    p.circle_filled(egui::pos2(ox + 6.0, oy + 7.0), 3.5, status_dot_col);
    let title = if mm.connected {
        "Magic Mouse (Connesso)"
    } else {
        "Magic Mouse (Non rilevato)"
    };
    p.text(
        egui::pos2(ox + 14.0, oy + 7.0),
        egui::Align2::LEFT_CENTER,
        title,
        label_font,
        if mm.connected {
            egui::Color32::from_rgb(205, 220, 235)
        } else {
            label_col
        },
    );
    let n_fingers = mm.fingers.len();
    let finger_txt = if n_fingers == 1 {
        "1 dito".to_string()
    } else {
        format!("{n_fingers} dita")
    };
    p.text(
        egui::pos2(ox + w - 2.0, oy + 7.0),
        egui::Align2::RIGHT_CENTER,
        finger_txt,
        mono_font.clone(),
        if n_fingers > 0 { val_col } else { label_col },
    );

    // Sagoma capsula Apple Magic Mouse centrata (più stretta e allungata)
    let mouse_w = 74.0_f32;
    let mouse_h = 104.0_f32;
    let mouse_rect = egui::Rect::from_min_size(
        egui::pos2(ox + (w - mouse_w) * 0.5, oy + 16.0),
        egui::vec2(mouse_w, mouse_h),
    );
    p.rect_filled(mouse_rect, 34.0, body_fill);
    p.rect_stroke(
        mouse_rect,
        34.0,
        egui::Stroke::new(1.2_f32, stroke_col),
        egui::StrokeKind::Inside,
    );

    // Zone click SX / DX nella parte alta del Magic Mouse
    let click_h = 26.0_f32;
    let left_zone = egui::Rect::from_min_size(
        egui::pos2(mouse_rect.left() + 6.0, mouse_rect.top() + 6.0),
        egui::vec2(mouse_w * 0.5 - 7.0, click_h),
    );
    let right_zone = egui::Rect::from_min_size(
        egui::pos2(mouse_rect.center().x + 1.0, mouse_rect.top() + 6.0),
        egui::vec2(mouse_w * 0.5 - 7.0, click_h),
    );
    if mm.left_down {
        p.rect_filled(
            left_zone,
            10.0,
            egui::Color32::from_rgba_unmultiplied(110, 235, 145, 95),
        );
    }
    if mm.right_down {
        p.rect_filled(
            right_zone,
            10.0,
            egui::Color32::from_rgba_unmultiplied(100, 205, 255, 95),
        );
    }

    // Linea sottile divisoria zona touch superiore
    let grid_col = egui::Color32::from_rgba_unmultiplied(110, 130, 155, 45);
    p.line_segment(
        [
            egui::pos2(mouse_rect.left() + 10.0, mouse_rect.top() + 36.0),
            egui::pos2(mouse_rect.right() - 10.0, mouse_rect.top() + 36.0),
        ],
        egui::Stroke::new(0.8_f32, grid_col),
    );
    p.line_segment(
        [
            egui::pos2(mouse_rect.center().x, mouse_rect.top() + 8.0),
            egui::pos2(mouse_rect.center().x, mouse_rect.bottom() - 10.0),
        ],
        egui::Stroke::new(0.8_f32, grid_col),
    );

    // Dita attive sulla superficie touch del Magic Mouse
    let inner = mouse_rect.shrink2(egui::vec2(8.0, 10.0));
    for (idx, f) in mm.fingers.iter().enumerate() {
        let fx = inner.left() + f.x.clamp(0.0, 1.0) * inner.width();
        let fy = inner.bottom() - f.y.clamp(0.0, 1.0) * inner.height();
        let radius = (4.2 + f.size * 2.0).clamp(4.5, 11.5);
        let pos = egui::pos2(fx, fy);
        let core_col = if mm.left_down {
            egui::Color32::from_rgb(125, 245, 160)
        } else if mm.right_down {
            egui::Color32::from_rgb(100, 205, 255)
        } else {
            egui::Color32::from_rgb(90, 225, 255)
        };
        let glow_col = egui::Color32::from_rgba_unmultiplied(core_col.r(), core_col.g(), core_col.b(), 80);
        p.circle_filled(pos, radius, glow_col);
        p.circle_stroke(pos, radius, egui::Stroke::new(1.0_f32, core_col));
        p.circle_filled(pos, 2.2, core_col);
        p.text(
            egui::pos2(fx, fy - radius - 1.5),
            egui::Align2::CENTER_BOTTOM,
            format!("{}", idx + 1),
            mono_font.clone(),
            core_col,
        );
    }

    // Vettore scroll superficie al centro del Magic Mouse
    if mm.scroll_x.abs() > 0.03 || mm.scroll_y.abs() > 0.03 {
        let cx = mouse_rect.center().x;
        let cy = mouse_rect.center().y;
        let tip = egui::pos2(
            (cx + mm.scroll_x * 22.0).clamp(inner.left(), inner.right()),
            (cy - mm.scroll_y * 26.0).clamp(inner.top(), inner.bottom()),
        );
        p.line_segment(
            [egui::pos2(cx, cy), tip],
            egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(255, 205, 90)),
        );
        p.circle_filled(tip, 2.5, egui::Color32::from_rgb(255, 205, 90));
    }

    // Indicatori laterali SX / DX / Scroll
    let draw_pill = |x: f32, y: f32, txt: &str, active: bool, col: egui::Color32| {
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(32.0, 14.0));
        p.rect_filled(r, 3.0, if active { col } else { off_fill });
        p.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            txt,
            mono_font.clone(),
            if active {
                egui::Color32::from_rgb(15, 20, 28)
            } else {
                label_col
            },
        );
    };
    draw_pill(
        ox + 10.0,
        oy + 38.0,
        "SX",
        mm.left_down,
        egui::Color32::from_rgb(110, 235, 145),
    );
    draw_pill(
        ox + w - 42.0,
        oy + 38.0,
        "DX",
        mm.right_down,
        egui::Color32::from_rgb(100, 205, 255),
    );
    draw_pill(
        ox + 10.0,
        oy + 60.0,
        "SCR",
        mm.scroll_x.abs() > 0.04 || mm.scroll_y.abs() > 0.04,
        egui::Color32::from_rgb(255, 205, 90),
    );
    draw_pill(
        ox + w - 42.0,
        oy + 60.0,
        "TCH",
        n_fingers > 0,
        egui::Color32::from_rgb(90, 225, 255),
    );

    let dev_note = if mm.device_count > 1 {
        format!("{} Magic Mouse attivi", mm.device_count)
    } else if mm.connected {
        "Superficie touch / DX: mira | SX: sparo".to_string()
    } else {
        "Collega Magic Mouse via Bluetooth".to_string()
    };
    p.text(
        egui::pos2(ox + w * 0.5, oy + 127.0),
        egui::Align2::CENTER_TOP,
        dev_note,
        mono_font,
        label_col,
    );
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
fn format_character_kills_summary(
    character_stats: &[crate::characters::CharacterStats; 3],
) -> Option<(u32, String)> {
    let total: u32 = character_stats.iter().map(|s| s.kills).sum();
    if total == 0 {
        return None;
    }
    let parts: Vec<String> = crate::CharacterKind::ALL
        .iter()
        .filter_map(|&kind| {
            let k = character_stats[kind.index()].kills;
            if k > 0 {
                Some(format!("{}: {}", kind.label(), k))
            } else {
                None
            }
        })
        .collect();
    Some((total, parts.join(" · ")))
}

#[allow(clippy::too_many_arguments)]
pub fn draw_game_scores_overlay(
    ctx: &egui::Context,
    show_top_panel: bool,
    show_bottom_hud: bool,
    player_enabled: [bool; 2],
    player_auto: [bool; 2],
    player_devices: [ControlDevice; 2],
    player_scores: [u32; 2],
    player_kills: [u32; 2],
    player_shots_fired: [u32; 2],
    player_misses: [u32; 2],
    locked_enemy_idx: [Option<usize>; 2],
    lower_fire_blocked: bool,
    char_fire_blocked: [Option<crate::CharacterKind>; 2],
    barrier_destroyed: u32,
    enemies_retreated: u32,
    match_phase: MatchPhase,
    continuous_mode: bool,
    match_ended_by_timeout: bool,
    paused: bool,
    match_time_left: f32,
    match_elapsed_secs: f32,
    match_total_enemies: u32,
    enemies_remaining: u32,
    match_end_enemies_remaining: u32,
    active_enemies: usize,
    character_stats: [crate::characters::CharacterStats; 3],
) -> f32 {
    let eff_for = |slot: usize| -> f32 {
        let shots = player_shots_fired[slot];
        if shots > 0 {
            (player_kills[slot] as f32 / shots as f32) * 100.0
        } else {
            0.0
        }
    };
    let both_enabled = player_enabled[0] && player_enabled[1];
    let leader: Option<usize> = if !both_enabled {
        if player_enabled[0] {
            Some(0)
        } else if player_enabled[1] {
            Some(1)
        } else {
            None
        }
    } else if player_scores[0] > player_scores[1] {
        Some(0)
    } else if player_scores[1] > player_scores[0] {
        Some(1)
    } else {
        None
    };

    let mut top_panel_bottom = 14.0_f32;
    if show_top_panel {
        let resp = egui::Area::new(egui::Id::new("game_scores_overlay"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(14.0, 14.0))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(egui::Color32::from_rgba_unmultiplied(10, 14, 22, 185))
                .stroke(egui::Stroke::new(
                    1.1_f32,
                    egui::Color32::from_rgba_unmultiplied(95, 115, 145, 175),
                ))
                .corner_radius(6.0)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    let (t_text, t_col) = if continuous_mode {
                        let el_s = match_elapsed_secs.max(0.0) as u32;
                        let hms = format_hms(el_s);
                        if paused {
                            (
                                format!("∞ CONTINUO  {}  ⏸ PAUSA", hms),
                                egui::Color32::from_rgb(250, 200, 70),
                            )
                        } else {
                            (
                                format!("∞ CONTINUO  {}", hms),
                                egui::Color32::from_rgb(100, 235, 210),
                            )
                        }
                    } else {
                        match match_phase {
                            MatchPhase::Finished => {
                                if match_ended_by_timeout {
                                    (
                                        String::from("⏱ TEMPO SCADUTO!"),
                                        egui::Color32::from_rgb(255, 80, 75),
                                    )
                                } else {
                                    (
                                        String::from("★ PARTITA COMPLETATA"),
                                        egui::Color32::from_rgb(100, 240, 120),
                                    )
                                }
                            }
                            MatchPhase::Running => {
                                let secs = match_time_left.ceil().max(0.0) as u32;
                                let hms = format_hms(secs);
                                if paused {
                                    (
                                        format!("TEMPO {}  ⏸ PAUSA", hms),
                                        egui::Color32::from_rgb(250, 200, 70),
                                    )
                                } else {
                                    let col = if secs <= 5 {
                                        egui::Color32::from_rgb(255, 85, 85)
                                    } else if secs <= 15 {
                                        egui::Color32::from_rgb(255, 195, 70)
                                    } else {
                                        egui::Color32::from_rgb(230, 240, 255)
                                    };
                                    (format!("TEMPO {}", hms), col)
                                }
                            }
                            MatchPhase::Idle => {
                                let el_s = match_elapsed_secs.max(0.0) as u32;
                                let hms = format_hms(el_s);
                                if paused {
                                    (
                                        format!("GIOCO {}  ⏸ PAUSA", hms),
                                        egui::Color32::from_rgb(250, 200, 70),
                                    )
                                } else {
                                    (
                                        format!("GIOCO {}", hms),
                                        egui::Color32::from_rgb(200, 215, 235),
                                    )
                                }
                            }
                        }
                    };
                    ui.label(egui::RichText::new(t_text).strong().size(15.5).color(t_col));
                    ui.separator();

                    let palette = [
                        (
                            "G1",
                            egui::Color32::from_rgb(100, 240, 120),
                            egui::Color32::from_rgb(255, 85, 85),
                        ),
                        (
                            "G2",
                            egui::Color32::from_rgb(75, 225, 255),
                            egui::Color32::from_rgb(75, 225, 255),
                        ),
                    ];
                    for slot in 0..2 {
                        if !player_enabled[slot] {
                            continue;
                        }
                        let active = player_auto[slot] || player_devices[slot] != ControlDevice::None;
                        let (tag, name_col, score_col) = palette[slot];
                        let dev_text = if player_auto[slot] {
                            "AUTO"
                        } else {
                            player_devices[slot].label()
                        };
                        let row_name_col = if active {
                            name_col
                        } else {
                            egui::Color32::from_rgb(120, 128, 140)
                        };
                        let row_score_col = if active {
                            score_col
                        } else {
                            egui::Color32::from_rgb(120, 128, 140)
                        };
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!("{} ({})", tag, dev_text))
                                    .strong()
                                    .size(13.5)
                                    .color(row_name_col),
                            );
                            ui.label(
                                egui::RichText::new(format!("{} pt", player_scores[slot]))
                                    .strong()
                                    .size(15.5)
                                    .color(row_score_col),
                            );
                            ui.label(
                                egui::RichText::new(format!(
                                    "({} spar., {} abb., {} vuoto · {:.1}%)",
                                    player_shots_fired[slot],
                                    player_kills[slot],
                                    player_misses[slot],
                                    eff_for(slot)
                                ))
                                .size(11.5)
                                .color(egui::Color32::from_rgb(170, 180, 195)),
                            );
                            if both_enabled && leader == Some(slot) {
                                ui.label(
                                    egui::RichText::new(" ★ IN TESTA ")
                                        .strong()
                                        .size(11.0)
                                        .color(egui::Color32::BLACK)
                                        .background_color(egui::Color32::from_rgb(250, 205, 55)),
                                );
                            }
                        });
                    }
                    ui.separator();
                    let (rem_text, rem_col) = if continuous_mode {
                        (
                            format!("Nemici: ∞ continuo  (in cupola: {})", active_enemies),
                            egui::Color32::from_rgb(100, 235, 210),
                        )
                    } else {
                        let c = if enemies_remaining == 0 {
                            egui::Color32::from_rgb(100, 240, 120)
                        } else {
                            egui::Color32::from_rgb(255, 210, 95)
                        };
                        (
                            format!(
                                "Nemici rimasti: {} / {}  (in cupola: {})",
                                enemies_remaining, match_total_enemies, active_enemies
                            ),
                            c,
                        )
                    };
                    ui.label(
                        egui::RichText::new(rem_text)
                            .strong()
                            .size(12.5)
                            .color(rem_col),
                    );
                    if let Some((char_total, char_detail)) =
                        format_character_kills_summary(&character_stats)
                    {
                        ui.label(
                            egui::RichText::new(format!(
                                "Personaggi: {} ({})",
                                char_total, char_detail
                            ))
                            .strong()
                            .size(12.5)
                            .color(egui::Color32::from_rgb(255, 195, 110)),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!(
                            "Schiantati su cupola interna: {}",
                            barrier_destroyed
                        ))
                        .strong()
                        .size(12.5)
                        .color(egui::Color32::from_rgb(245, 165, 200)),
                    );
                    ui.label(
                        egui::RichText::new(format!("Dileguati: {}", enemies_retreated))
                            .strong()
                            .size(12.5)
                            .color(egui::Color32::from_rgb(165, 215, 245)),
                    );
                });
        });
        top_panel_bottom = resp.response.rect.bottom() + 8.0;
    }

    // Fascia inferiore centrale (senza riquadri né sfondi):
    // [G1: X pt]   [LOCKED]   |   [LOCKED]   [G2: Y pt]
    // con "★ IN TESTA" sopra il punteggio del giocatore in vantaggio
    if show_bottom_hud {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("game_bottom_hud_text"),
        ));
        let screen = ctx.screen_rect();
        let cx = screen.center().x;
        let bottom_y = screen.bottom() - 24.0;
        let font_main = egui::FontId::proportional(19.5);
        let font_leader = egui::FontId::proportional(13.0);
        let locked_col = egui::Color32::from_rgba_unmultiplied(255, 0, 0, 255);
        let leader_col = egui::Color32::from_rgb(255, 210, 60);

        let locked_width = painter
            .layout_no_wrap(String::from("LOCKED"), font_main.clone(), locked_col)
            .size()
            .x;
        let half_center_gap = 18.0_f32;
        let score_gap = 26.0_f32;
        let score_x_off = half_center_gap + locked_width + score_gap;

        let bottom_players = [
            (
                0usize,
                "G1",
                egui::Color32::from_rgb(100, 240, 120),
                cx - half_center_gap,
                cx - score_x_off,
                egui::Align2::RIGHT_BOTTOM,
            ),
            (
                1usize,
                "G2",
                egui::Color32::from_rgb(75, 225, 255),
                cx + half_center_gap,
                cx + score_x_off,
                egui::Align2::LEFT_BOTTOM,
            ),
        ];

        for (slot, tag, player_col, lock_x, score_x, align) in bottom_players {
            if !player_enabled[slot] {
                continue;
            }
            if !paused {
                if let Some(ch_kind) = char_fire_blocked[slot] {
                    painter.text(
                        egui::pos2(lock_x, bottom_y),
                        align,
                        format!("⚠ BLOCCO: {}", ch_kind.label().to_uppercase()),
                        font_main.clone(),
                        egui::Color32::from_rgb(255, 165, 35),
                    );
                } else if slot == 0 && lower_fire_blocked {
                    painter.text(
                        egui::pos2(lock_x, bottom_y),
                        align,
                        "BLOCCATO",
                        font_main.clone(),
                        egui::Color32::from_rgb(255, 175, 40),
                    );
                } else if locked_enemy_idx[slot].is_some() {
                    painter.text(
                        egui::pos2(lock_x, bottom_y),
                        align,
                        "LOCKED",
                        font_main.clone(),
                        locked_col,
                    );
                }
            }
            let score_rect = painter.text(
                egui::pos2(score_x, bottom_y),
                align,
                format!("{}: {} pt", tag, player_scores[slot]),
                font_main.clone(),
                player_col,
            );
            if both_enabled && leader == Some(slot) {
                painter.text(
                    egui::pos2(score_rect.center().x, score_rect.top() - 2.0),
                    egui::Align2::CENTER_BOTTOM,
                    "★ IN TESTA",
                    font_leader.clone(),
                    leader_col,
                );
            }
        }
    }

    // Notifica di fine partita in alto a destra nella finestra GPU (sempre visibile,
    // anche in 1ª persona o con pannello punteggi nascosto, compatta e traslucida
    // per lasciare libero il centro della cupola e vedere eventuali nemici residui)
    if match_phase == MatchPhase::Finished {
        let time_expired = match_ended_by_timeout;
        let (headline, accent) = match leader {
            Some(0) => (
                "★ GIOCATORE 1 VINCE! ★",
                egui::Color32::from_rgb(100, 240, 120),
            ),
            Some(1) => (
                "★ GIOCATORE 2 VINCE! ★",
                egui::Color32::from_rgb(75, 225, 255),
            ),
            None => ("PAREGGIO!", egui::Color32::from_rgb(250, 205, 55)),
            _ => ("PARTITA TERMINATA", egui::Color32::WHITE),
        };
        let elapsed_tenths = (match_elapsed_secs.max(0.0) * 10.0).round() as u32;
        let el_secs_total = elapsed_tenths / 10;
        let el_dec = elapsed_tenths % 10;
        let el_hms_dec = format!("{}.{}", format_hms(el_secs_total), el_dec);

        let (frame_fill, frame_stroke) = if time_expired {
            (
                egui::Color32::from_rgba_unmultiplied(30, 10, 14, 172),
                egui::Stroke::new(2.4_f32, egui::Color32::from_rgba_unmultiplied(255, 72, 68, 220)),
            )
        } else {
            (
                egui::Color32::from_rgba_unmultiplied(8, 12, 20, 168),
                egui::Stroke::new(
                    2.0_f32,
                    egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 220),
                ),
            )
        };

        egui::Area::new(egui::Id::new("game_winner_banner"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-14.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(frame_fill)
                    .stroke(frame_stroke)
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(22, 14))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            if time_expired {
                                egui::Frame::NONE
                                    .fill(egui::Color32::from_rgba_unmultiplied(215, 38, 42, 215))
                                    .corner_radius(7.0)
                                    .inner_margin(egui::Margin::symmetric(14, 5))
                                    .show(ui, |ui| {
                                        ui.label(
                                            egui::RichText::new("⏱  TEMPO SCADUTO!  ⏱")
                                                .strong()
                                                .size(24.0)
                                                .color(egui::Color32::WHITE),
                                        );
                                    });
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Countdown esaurito ({} nemici rimasti allo scadere)",
                                        match_end_enemies_remaining
                                    ))
                                    .strong()
                                    .size(13.5)
                                    .color(egui::Color32::from_rgb(255, 145, 130)),
                                );
                                ui.add_space(5.0);
                                ui.label(
                                    egui::RichText::new(headline)
                                        .strong()
                                        .size(23.0)
                                        .color(accent),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new("★  TUTTI I NEMICI ELIMINATI!  ★")
                                        .strong()
                                        .size(16.5)
                                        .color(egui::Color32::from_rgb(110, 245, 135)),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(headline)
                                        .strong()
                                        .size(26.0)
                                        .color(accent),
                                );
                            }
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Nemici totali nella partita: {}",
                                    match_total_enemies
                                ))
                                .strong()
                                .size(16.0)
                                .color(egui::Color32::from_rgb(225, 235, 250)),
                            );
                            ui.add_space(3.0);
                            if let Some(w) = leader {
                                let w_eff = eff_for(w);
                                let eff_col = if w_eff >= 70.0 {
                                    egui::Color32::from_rgb(100, 240, 120)
                                } else if w_eff >= 40.0 {
                                    egui::Color32::from_rgb(255, 210, 95)
                                } else {
                                    egui::Color32::from_rgb(255, 130, 110)
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Abbattuti (G{}): {} / {}  ({} pt)",
                                        w + 1,
                                        player_kills[w],
                                        match_total_enemies,
                                        player_scores[w]
                                    ))
                                    .strong()
                                    .size(16.0)
                                    .color(accent),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Colpi (G{}): {} spar. | {} vuoto — Eff.: {:.1}%",
                                        w + 1,
                                        player_shots_fired[w],
                                        player_misses[w],
                                        w_eff
                                    ))
                                    .strong()
                                    .size(15.5)
                                    .color(eff_col),
                                );
                            } else {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Abbattuti — G1: {} ({} pt) | G2: {} ({} pt)",
                                        player_kills[0],
                                        player_scores[0],
                                        player_kills[1],
                                        player_scores[1]
                                    ))
                                    .strong()
                                    .size(15.5)
                                    .color(egui::Color32::WHITE),
                                );
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Colpi — G1: {}/{} ({:.1}%) | G2: {}/{} ({:.1}%)",
                                        player_shots_fired[0],
                                        player_misses[0],
                                        eff_for(0),
                                        player_shots_fired[1],
                                        player_misses[1],
                                        eff_for(1)
                                    ))
                                    .strong()
                                    .size(14.5)
                                    .color(egui::Color32::from_rgb(255, 210, 95)),
                                );
                            }
                            if let Some((char_total, char_detail)) =
                                format_character_kills_summary(&character_stats)
                            {
                                ui.add_space(3.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Abbattuti da personaggi: {}  ({})",
                                        char_total, char_detail
                                    ))
                                    .strong()
                                    .size(15.5)
                                    .color(egui::Color32::from_rgb(255, 195, 110)),
                                );
                            }
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Schiantati su cupola interna: {}  |  Dileguati: {}",
                                    barrier_destroyed, enemies_retreated
                                ))
                                .strong()
                                .size(15.5)
                                .color(egui::Color32::from_rgb(245, 165, 200)),
                            );
                            ui.add_space(3.0);
                            ui.label(
                                egui::RichText::new(format!("Tempo impiegato: {}", el_hms_dec))
                                    .strong()
                                    .size(16.0)
                                    .color(egui::Color32::from_rgb(255, 220, 110)),
                            );
                            ui.add_space(6.0);
                            if both_enabled {
                                for slot in 0..2 {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "G{}: {} pt ({} spar., {} abb., {} vuoto · {:.1}%)",
                                            slot + 1,
                                            player_scores[slot],
                                            player_shots_fired[slot],
                                            player_kills[slot],
                                            player_misses[slot],
                                            eff_for(slot)
                                        ))
                                        .size(12.5)
                                        .color(egui::Color32::from_rgb(200, 212, 230)),
                                    );
                                }
                            }
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(
                                    "Premi \"Azzera punteggi\" o \"Avvia / Nuova partita\"",
                                )
                                .size(12.0)
                                .color(egui::Color32::from_rgb(175, 190, 210)),
                            );
                        });
                    });
            });
    } else if paused {
        let pause_accent = egui::Color32::from_rgb(250, 200, 70);
        egui::Area::new(egui::Id::new("game_pause_banner"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(8, 12, 20, 225))
                    .stroke(egui::Stroke::new(2.0_f32, pause_accent))
                    .corner_radius(10.0)
                    .inner_margin(egui::Margin::symmetric(22, 12))
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new("⏸  GIOCO IN PAUSA")
                                    .strong()
                                    .size(24.0)
                                    .color(pause_accent),
                            );
                            ui.add_space(5.0);
                            ui.label(
                                egui::RichText::new(
                                    "Premi P, Options (DualSense) o clicca \"Riprendi (P)\" per continuare",
                                )
                                .size(12.5)
                                .color(egui::Color32::from_rgb(205, 215, 230)),
                            );
                        });
                    });
            });
    }
    top_panel_bottom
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
#[allow(clippy::too_many_arguments)]
pub fn draw_game_minimap_overlay(
    ctx: &egui::Context,
    player: &PlayerState,
    camera_yaw: f32,
    radar_angle: f32,
    enemies: &[Enemy],
    lasers: &[LaserShot],
    active_slots: [bool; 2],
    locked_enemy_idx: [Option<usize>; 2],
    centered_enemy_idx: [Option<usize>; 2],
    in_pyramid_mask: &[u8],
    multishot_cand_mask: &[u8],
    toxic_carrier_mask: &[bool],
    close_threat_present: bool,
    prealarm_threat_present: bool,
    show_barrier_dome: bool,
    crosshair_world_pos: [Option<Vec3>; 2],
    spawn_origins: &[[f32; 3]],
    pyramid_half_angles: [f32; 2],
) {
    egui::Area::new(egui::Id::new("game_minimap_overlay"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -30.0))
        .interactable(false)
        .show(ctx, |ui| {
            draw_minimap_square(
                ui,
                player,
                camera_yaw,
                radar_angle,
                enemies,
                lasers,
                active_slots,
                locked_enemy_idx,
                centered_enemy_idx,
                in_pyramid_mask,
                multishot_cand_mask,
                toxic_carrier_mask,
                close_threat_present,
                prealarm_threat_present,
                show_barrier_dome,
                crosshair_world_pos,
                spawn_origins,
                pyramid_half_angles,
            );
        });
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
#[allow(clippy::too_many_arguments)]
pub fn draw_minimap_square(
    ui: &mut egui::Ui,
    player: &PlayerState,
    camera_yaw: f32,
    radar_angle: f32,
    enemies: &[Enemy],
    lasers: &[LaserShot],
    active_slots: [bool; 2],
    locked_enemy_idx: [Option<usize>; 2],
    centered_enemy_idx: [Option<usize>; 2],
    in_pyramid_mask: &[u8],
    multishot_cand_mask: &[u8],
    toxic_carrier_mask: &[bool],
    close_threat_present: bool,
    prealarm_threat_present: bool,
    show_barrier_dome: bool,
    crosshair_world_pos: [Option<Vec3>; 2],
    spawn_origins: &[[f32; 3]],
    pyramid_half_angles: [f32; 2],
) {
    let size = egui::vec2(320.0, 320.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let half = 100.0_f32;

    // Proiezione mondo (X, Z) -> minimappa ruotata solidalmente con camera_yaw
    let cos_y = camera_yaw.cos();
    let sin_y = camera_yaw.sin();
    let world_to_map = |wx: f32, wz: f32| -> egui::Pos2 {
        let nx = wx / 50.0;
        let nz = wz / 50.0;
        let u = nx * cos_y + nz * sin_y;
        let v = -nx * sin_y + nz * cos_y;
        egui::pos2(center.x + u * half, center.y + v * half)
    };

    // Sfondo radar circolare fisso (contiene comodamente il quadrato ruotato + N/E/S/O)
    let outer_r = half * 1.50;
    p.circle_filled(
        center,
        outer_r,
        egui::Color32::from_rgba_unmultiplied(10, 14, 22, 185),
    );
    p.circle_stroke(
        center,
        outer_r,
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgba_unmultiplied(90, 110, 140, 160)),
    );
    // Tacca in alto (ore 12) che indica la direzione frontale della vista camera
    p.line_segment(
        [
            egui::pos2(center.x, center.y - outer_r + 1.0),
            egui::pos2(center.x, center.y - outer_r + 7.0),
        ],
        egui::Stroke::new(1.8_f32, egui::Color32::from_rgba_unmultiplied(150, 210, 255, 210)),
    );

    // Simboli direzionali sul bordo radar per i 1..=3 punti di generazione fissi nello spazio profondo
    for &orig in spawn_origins.iter().take(3) {
        let len_xz = (orig[0] * orig[0] + orig[2] * orig[2]).sqrt();
        if len_xz < 1e-3 {
            continue;
        }
        let nx = orig[0] / len_xz;
        let nz = orig[2] / len_xz;
        let u = nx * cos_y + nz * sin_y;
        let v = -nx * sin_y + nz * cos_y;
        let rim_pos = egui::pos2(center.x + u * (outer_r - 2.0), center.y + v * (outer_r - 2.0));
        let d = 5.2_f32;
        let diamond = vec![
            egui::pos2(rim_pos.x, rim_pos.y - d),
            egui::pos2(rim_pos.x + d, rim_pos.y),
            egui::pos2(rim_pos.x, rim_pos.y + d),
            egui::pos2(rim_pos.x - d, rim_pos.y),
        ];
        let fill = if orig[1] < 0.0 {
            egui::Color32::from_rgba_unmultiplied(195, 115, 255, 235)
        } else {
            egui::Color32::from_rgba_unmultiplied(80, 240, 255, 235)
        };
        p.add(egui::Shape::convex_polygon(
            diamond,
            fill,
            egui::Stroke::new(1.3_f32, egui::Color32::from_rgb(255, 225, 110)),
        ));
    }

    // Quadrato del piano (±50 m) ruotato insieme al mondo
    let corners = vec![
        world_to_map(-50.0, -50.0),
        world_to_map(50.0, -50.0),
        world_to_map(50.0, 50.0),
        world_to_map(-50.0, 50.0),
    ];
    p.add(egui::Shape::convex_polygon(
        corners,
        egui::Color32::from_rgba_unmultiplied(16, 22, 32, 175),
        egui::Stroke::new(1.2_f32, egui::Color32::from_rgba_unmultiplied(110, 130, 160, 210)),
    ));

    // Assi X e Z ruotati con il piano
    p.line_segment(
        [world_to_map(-50.0, 0.0), world_to_map(50.0, 0.0)],
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgba_unmultiplied(180, 70, 70, 105)),
    );
    p.line_segment(
        [world_to_map(0.0, -50.0), world_to_map(0.0, 50.0)],
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgba_unmultiplied(70, 135, 220, 105)),
    );

    // Etichette cardinali N / E / S / O che ruotano attorno al piano
    let lbl_font = egui::FontId::proportional(12.5);
    p.text(
        world_to_map(0.0, -58.5),
        egui::Align2::CENTER_CENTER,
        "N",
        lbl_font.clone(),
        egui::Color32::from_rgb(80, 175, 255),
    );
    p.text(
        world_to_map(0.0, 58.5),
        egui::Align2::CENTER_CENTER,
        "S",
        lbl_font.clone(),
        egui::Color32::from_rgb(175, 185, 200),
    );
    p.text(
        world_to_map(58.5, 0.0),
        egui::Align2::CENTER_CENTER,
        "E",
        lbl_font.clone(),
        egui::Color32::from_rgb(235, 95, 95),
    );
    p.text(
        world_to_map(-58.5, 0.0),
        egui::Align2::CENTER_CENTER,
        "O",
        lbl_font,
        egui::Color32::from_rgb(175, 185, 200),
    );

    // Cerchio della cupola in scala (90% del lato del piano) e barriera invisibile
    p.circle_stroke(
        center,
        half * 0.90,
        egui::Stroke::new(1.1_f32, egui::Color32::from_rgba_unmultiplied(65, 170, 170, 145)),
    );
    // Evidenzia in verde sulla circonferenza della cupola l'arco relativo all'angolo della piramide (se attiva)
    let pyramid_arc_stroke =
        egui::Stroke::new(3.0_f32, egui::Color32::from_rgba_unmultiplied(40, 255, 90, 235));
    for slot in 0..2 {
        let half_ang = pyramid_half_angles[slot];
        if !active_slots[slot] || half_ang <= 1e-4 {
            continue;
        }
        let yaw = player.cannon_yaw(slot);
        const ARC_SEGS: usize = 24;
        let mut pts = Vec::with_capacity(ARC_SEGS + 1);
        for i in 0..=ARC_SEGS {
            let t = i as f32 / ARC_SEGS as f32;
            let a = yaw - half_ang + (2.0 * half_ang) * t;
            pts.push(world_to_map(45.0 * a.sin(), -45.0 * a.cos()));
        }
        p.add(egui::Shape::line(pts, pyramid_arc_stroke));
    }
    p.circle_stroke(
        center,
        half * (BARRIER_RADIUS / 50.0),
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(80, 215, 255, 130)),
    );
    if prealarm_threat_present || show_barrier_dome {
        let (stroke_w, col) = if prealarm_threat_present {
            (1.3_f32, egui::Color32::from_rgba_unmultiplied(255, 136, 0, 85))
        } else {
            (1.0_f32, egui::Color32::from_rgba_unmultiplied(64, 64, 64, 64))
        };
        p.circle_stroke(
            center,
            half * ((BARRIER_RADIUS * 4.0) / 50.0),
            egui::Stroke::new(stroke_w, col),
        );
    }
    if close_threat_present || show_barrier_dome {
        let (stroke_w, col) = if close_threat_present {
            (1.4_f32, egui::Color32::from_rgba_unmultiplied(255, 0, 0, 105))
        } else {
            (1.0_f32, egui::Color32::from_rgba_unmultiplied(64, 64, 64, 64))
        };
        p.circle_stroke(
            center,
            half * ((BARRIER_RADIUS * 2.0) / 50.0),
            egui::Stroke::new(stroke_w, col),
        );
    }

    // Scia (alone fosforescente) + riga radar rotante (#00800080, 2 giri/sec)
    const TRAIL_STEPS: usize = 14;
    const TRAIL_ARC: f32 = 1.15; // ~66° di alone dietro la lancetta
    let radar_world_r = 45.0_f32;
    for i in 0..TRAIL_STEPS {
        let f0 = i as f32 / TRAIL_STEPS as f32;
        let f1 = (i + 1) as f32 / TRAIL_STEPS as f32;
        let a0 = radar_angle - TRAIL_ARC * (1.0 - f0);
        let a1 = radar_angle - TRAIL_ARC * (1.0 - f1);
        let p0 = world_to_map(radar_world_r * a0.sin(), -radar_world_r * a0.cos());
        let p1 = world_to_map(radar_world_r * a1.sin(), -radar_world_r * a1.cos());
        let alpha = (f1 * f1 * 82.0) as u8;
        p.add(egui::Shape::convex_polygon(
            vec![center, p0, p1],
            egui::Color32::from_rgba_unmultiplied(0, 128, 0, alpha),
            egui::Stroke::NONE,
        ));
    }
    let sweep_tip = world_to_map(
        radar_world_r * radar_angle.sin(),
        -radar_world_r * radar_angle.cos(),
    );
    p.line_segment(
        [center, sweep_tip],
        egui::Stroke::new(2.2_f32, egui::Color32::from_rgba_unmultiplied(0, 128, 0, 128)),
    );

    // Burst dei raggi laser in volo (G1 rosso, G2 ciano, Pachul verde)
    for laser in lasers {
        let laser_col = if laser.owner == 0 {
            egui::Color32::from_rgb(255, 35, 35)
        } else if crate::characters::is_character_laser_owner(laser.owner) {
            egui::Color32::from_rgb(65, 255, 90)
        } else {
            egui::Color32::from_rgb(35, 220, 255)
        };
        let laser_stroke = egui::Stroke::new(2.0_f32, laser_col);
        let p0 = world_to_map(laser.pos.x.clamp(-50.0, 50.0), laser.pos.z.clamp(-50.0, 50.0));
        let head = laser.pos + laser.dir * (laser.length * 2.2);
        let p1 = world_to_map(head.x.clamp(-50.0, 50.0), head.z.clamp(-50.0, 50.0));
        p.line_segment([p0, p1], laser_stroke);
        p.circle_filled(p1, 2.0, laser_col);
    }

    // Bersagli nemici: visibili su radar/minimappa solo quando si trovano dentro la cupola esterna
    for (idx, enemy) in enemies.iter().enumerate() {
        if !enemy.is_inside_dome() || enemy.radar_blip_alpha <= 0.02 {
            continue;
        }
        let a = (enemy.radar_blip_alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let epos = world_to_map(
            enemy.radar_blip_pos.x.clamp(-50.0, 50.0),
            enemy.radar_blip_pos.z.clamp(-50.0, 50.0),
        );
        let is_carrier = toxic_carrier_mask.get(idx).copied().unwrap_or(false);
        let (r, g, b) = if is_carrier {
            TOXIC_CARRIER_MINIMAP_RGB
        } else {
            enemy.kind.minimap_rgb()
        };
        let dot_r = match enemy.kind {
            EnemyKind::Scout => 4.5,
            EnemyKind::Striker => 5.3,
            EnemyKind::Heavy => 6.2,
        };
        // Breve bagliore di "ping" verde appena intercettato
        if enemy.radar_blip_alpha > 0.72 {
            let ping_t = (enemy.radar_blip_alpha - 0.72) / 0.28;
            p.circle_stroke(
                epos,
                dot_r + (1.0 - ping_t) * 7.5 + 1.5,
                egui::Stroke::new(
                    1.3_f32,
                    egui::Color32::from_rgba_unmultiplied(40, 230, 80, (ping_t * 190.0) as u8),
                ),
            );
        }
        let locked_p1 = locked_enemy_idx[0] == Some(idx);
        let locked_p2 = locked_enemy_idx[1] == Some(idx);
        let is_centered = centered_enemy_idx[0] == Some(idx) || centered_enemy_idx[1] == Some(idx);
        let mask = in_pyramid_mask.get(idx).copied().unwrap_or(0);
        let cand_mask = multishot_cand_mask.get(idx).copied().unwrap_or(0);
        let in_p1 = (mask & 1) != 0;
        let in_p2 = (mask & 2) != 0;
        let cand_p1 = (cand_mask & 1) != 0;
        let cand_p2 = (cand_mask & 2) != 0;

        let scorch = enemy.scorch_factor();
        let tint_scorch = |(cr, cg, cb): (u8, u8, u8)| -> (u8, u8, u8) {
            if scorch <= 0.001 {
                (cr, cg, cb)
            } else {
                // Sfumatura "bruciacchiata" (marrone scuro / fuliggine) proporzionale ai colpi subiti
                let t = (scorch * 0.58).clamp(0.0, 0.60);
                let blend = |c: u8, dst: f32| -> u8 {
                    ((c as f32) * (1.0 - t) + dst * t).round().clamp(0.0, 255.0) as u8
                };
                (blend(cr, 52.0), blend(cg, 26.0), blend(cb, 14.0))
            }
        };

        if locked_p1 || locked_p2 {
            // Bersaglio primario: cerchio + 4 tacche (#FF0000FF se centrato dal laser-mirino, altrimenti colore giocatore)
            let (pr, pg, pb, tr, tg, tb) = if is_centered {
                (255_u8, 0_u8, 0_u8, 255_u8, 0_u8, 0_u8)
            } else if locked_p1 {
                (0_u8, 250_u8, 0_u8, 210_u8, 255_u8, 210_u8)
            } else {
                (40_u8, 240_u8, 255_u8, 210_u8, 250_u8, 255_u8)
            };
            let ring_r = dot_r + 4.5;
            p.circle_stroke(
                epos,
                ring_r,
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgba_unmultiplied(pr, pg, pb, a)),
            );
            let tick_stroke = egui::Stroke::new(
                1.5_f32,
                egui::Color32::from_rgba_unmultiplied(tr, tg, tb, a),
            );
            let t_in = ring_r - 1.5;
            let t_out = ring_r + 3.0;
            for (dx, dy) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                p.line_segment(
                    [
                        egui::pos2(epos.x + dx * t_in, epos.y + dy * t_in),
                        egui::pos2(epos.x + dx * t_out, epos.y + dy * t_out),
                    ],
                    tick_stroke,
                );
            }
            let (br, bg, bb) = tint_scorch(if is_carrier {
                toxic_carrier_minimap_captured_rgb(true)
            } else {
                enemy.kind.minimap_captured_rgb(true)
            });
            p.circle_filled(
                epos,
                dot_r,
                egui::Color32::from_rgba_unmultiplied(br, bg, bb, a),
            );
            p.circle_filled(
                epos,
                1.8,
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, a),
            );
        } else if in_p1 || in_p2 {
            // Bersaglio dentro la piramide: colore normale più luminoso; singolo cerchio se potenziale obiettivo multisparo
            if cand_p1 || cand_p2 {
                let cand_a = (a as f32 * 0.85) as u8;
                if cand_p1 {
                    p.circle_stroke(
                        epos,
                        dot_r + 3.2,
                        egui::Stroke::new(
                            1.2_f32,
                            egui::Color32::from_rgba_unmultiplied(0, 240, 0, cand_a),
                        ),
                    );
                }
                if cand_p2 {
                    p.circle_stroke(
                        epos,
                        dot_r + if cand_p1 { 5.4 } else { 3.2 },
                        egui::Stroke::new(
                            1.2_f32,
                            egui::Color32::from_rgba_unmultiplied(40, 235, 255, cand_a),
                        ),
                    );
                }
            }
            let (br, bg, bb) = tint_scorch(if is_carrier {
                toxic_carrier_minimap_captured_rgb(false)
            } else {
                enemy.kind.minimap_captured_rgb(false)
            });
            p.circle_filled(
                epos,
                dot_r,
                egui::Color32::from_rgba_unmultiplied(br, bg, bb, a),
            );
        } else {
            let (sr, sg, sb) = tint_scorch((r, g, b));
            p.circle_filled(
                epos,
                dot_r,
                egui::Color32::from_rgba_unmultiplied(sr, sg, sb, a),
            );
        }
    }

    // Crocette di mira per G1 (verde) e G2 (ciano)
    let dot_pos = world_to_map(player.pos.x.clamp(-50.0, 50.0), player.pos.z.clamp(-50.0, 50.0));
    let cross_cols = [
        egui::Color32::from_rgb(0, 240, 0),
        egui::Color32::from_rgb(40, 235, 255),
    ];
    for slot in 0..2 {
        if !active_slots[slot] {
            continue;
        }
        let aim_pos = if let Some(wp) = crosshair_world_pos[slot] {
            world_to_map(wp.x.clamp(-50.0, 50.0), wp.z.clamp(-50.0, 50.0))
        } else if let Some((_, hit)) =
            ray_hit_dome(player.cannon_base(slot), player.cannon_dir(slot))
        {
            world_to_map(hit.x.clamp(-50.0, 50.0), hit.z.clamp(-50.0, 50.0))
        } else {
            let yaw = player.cannon_yaw(slot);
            world_to_map(
                player.pos.x + yaw.sin() * 45.0,
                player.pos.z - yaw.cos() * 45.0,
            )
        };
        let cross_arm = 8.5_f32;
        let cross_stroke = egui::Stroke::new(2.2_f32, cross_cols[slot]);
        p.line_segment(
            [
                egui::pos2(aim_pos.x - cross_arm, aim_pos.y),
                egui::pos2(aim_pos.x + cross_arm, aim_pos.y),
            ],
            cross_stroke,
        );
        p.line_segment(
            [
                egui::pos2(aim_pos.x, aim_pos.y - cross_arm),
                egui::pos2(aim_pos.x, aim_pos.y + cross_arm),
            ],
            cross_stroke,
        );
    }

    // Personaggio al centro
    p.circle_filled(dot_pos, 3.8, egui::Color32::from_rgb(40, 215, 245));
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
/// Riquadro discreto in basso a sinistra sulla finestra GPU con data/ora di avvio e durata sessione,
/// affiancato dal pulsante cliccabile per portare in primo piano / mandare dietro la finestra Opzioni.
/// Ritorna `true` se il pulsante Opzioni è stato cliccato in questo frame.
pub fn draw_game_clock_overlay(
    ctx: &egui::Context,
    app_start_label: &str,
    session_elapsed_secs: u64,
    hud_on_top: bool,
    show_clock: bool,
    show_options_btn: bool,
) -> bool {
    let hh = session_elapsed_secs / 3600;
    let mm = (session_elapsed_secs % 3600) / 60;
    let ss = session_elapsed_secs % 60;

    let clock_rect = if show_clock {
        let clock_resp = egui::Area::new(egui::Id::new("game_clock_overlay"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0, -14.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(egui::Color32::from_rgba_unmultiplied(10, 14, 22, 165))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        egui::Color32::from_rgba_unmultiplied(95, 115, 145, 150),
                    ))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(format!("Avvio: {}", app_start_label))
                                .size(11.5)
                                .color(egui::Color32::from_rgb(175, 190, 210)),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "In gioco da: {:02}:{:02}:{:02}",
                                hh, mm, ss
                            ))
                            .strong()
                            .size(13.0)
                            .color(egui::Color32::from_rgb(225, 238, 255)),
                        );
                    });
            });
        Some(clock_resp.response.rect)
    } else {
        None
    };

    let mut toggle_clicked = false;
    if !show_options_btn {
        return false;
    }

    let options_area = if let Some(rect) = clock_rect {
        egui::Area::new(egui::Id::new("game_options_toggle_overlay"))
            .fixed_pos(egui::pos2(rect.right() + 8.0, rect.top()))
    } else {
        egui::Area::new(egui::Id::new("game_options_toggle_overlay"))
            .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(14.0, -14.0))
    };

    options_area
        .interactable(true)
        .show(ctx, |ui| {
            let (fill_col, stroke_col, title_col, sub_text) = if hud_on_top {
                (
                    egui::Color32::from_rgba_unmultiplied(18, 48, 72, 215),
                    egui::Color32::from_rgba_unmultiplied(95, 225, 255, 220),
                    egui::Color32::from_rgb(155, 240, 255),
                    "▼ Dietro",
                )
            } else {
                (
                    egui::Color32::from_rgba_unmultiplied(10, 14, 22, 185),
                    egui::Color32::from_rgba_unmultiplied(95, 115, 145, 170),
                    egui::Color32::from_rgb(215, 230, 250),
                    "▲ 1° piano",
                )
            };

            let btn_h = clock_rect.map_or(40.0, |r| r.height()).max(40.0);
            let btn = egui::Button::new(
                egui::RichText::new(format!("Opzioni\n{sub_text}"))
                    .size(11.5)
                    .strong()
                    .color(title_col),
            )
            .fill(fill_col)
            .stroke(egui::Stroke::new(1.2_f32, stroke_col))
            .corner_radius(6.0)
            .min_size(egui::vec2(84.0, btn_h));

            let resp = ui.add(btn).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.clicked() {
                toggle_clicked = true;
            }
        });

    toggle_clicked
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
fn format_hms(total_secs: u32) -> String {
    if total_secs >= 3600 {
        let h = total_secs / 3600;
        let m = (total_secs % 3600) / 60;
        let s = total_secs % 60;
        format!("{:02}:{:02}:{:02}", h, m, s)
    } else {
        format!("{:02}:{:02}", total_secs / 60, total_secs % 60)
    }
}

//--------------------------------------
//
//blk
//--------------------------------------
fn hsv_to_rgb_u8(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(1.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let i = (h * 6.0).floor() as i32;
    let f = h * 6.0 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    (
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn rgb_u8_to_hsv(r: u8, g: u8, b: u8, fallback_h: f32) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let d = max - min;
    let v = max;
    let s = if max > 1e-6 { d / max } else { 0.0 };
    let h = if d <= 1e-6 {
        fallback_h
    } else if (max - rf).abs() <= 1e-6 {
        ((gf - bf) / d).rem_euclid(6.0) / 6.0
    } else if (max - gf).abs() <= 1e-6 {
        ((bf - rf) / d + 2.0) / 6.0
    } else {
        ((rf - gf) / d + 4.0) / 6.0
    };
    (h.rem_euclid(1.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0))
}

fn parse_rgba_hex(raw: &str) -> Option<(u8, u8, u8, u8)> {
    let s = raw.trim().trim_start_matches('#');
    match s.len() {
        6 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            Some((r, g, b, 255))
        }
        8 => {
            let r = u8::from_str_radix(&s[0..2], 16).ok()?;
            let g = u8::from_str_radix(&s[2..4], 16).ok()?;
            let b = u8::from_str_radix(&s[4..6], 16).ok()?;
            let a = u8::from_str_radix(&s[6..8], 16).ok()?;
            Some((r, g, b, a))
        }
        _ => None,
    }
}

fn draw_color_wheel_box(
    ui: &mut egui::Ui,
    hsva: &mut [f32; 4],
    hex_buf: &mut String,
    force_open: Option<bool>,
) {
    let (mut r, mut g, mut b) = hsv_to_rgb_u8(hsva[0], hsva[1], hsva[2]);
    let mut a = (hsva[3].clamp(0.0, 1.0) * 255.0).round() as u8;
    let hdr_hex = format!("#{r:02x}{g:02x}{b:02x}{a:02x}");

    egui::Frame::group(ui.style())
        .fill(hud_group_fill())
        .show(ui, |ui| {
            egui::CollapsingHeader::new(
                egui::RichText::new(format!("Ruota Colore ({hdr_hex})"))
                    .strong()
                    .color(egui::Color32::from_rgb(235, 195, 120)),
            )
            .id_salt("color_wheel_panel_box")
            .default_open(true)
            .open(force_open)
            .show(ui, |ui| {
                let mut changed_from_controls = false;
                ui.horizontal(|ui| {
                    // Ruota cromatica HSV interattiva (angolo = tonalità H, raggio = saturazione S)
                    let wheel_size = 156.0_f32;
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(wheel_size, wheel_size),
                        egui::Sense::click_and_drag(),
                    );
                    let center = rect.center();
                    let radius = wheel_size * 0.5 - 4.0;

                    if resp.clicked() || resp.dragged() {
                        if let Some(pos) = resp.interact_pointer_pos() {
                            let d = pos - center;
                            let dist = d.length();
                            let s_new = (dist / radius).clamp(0.0, 1.0);
                            let h_new = (d.y.atan2(d.x) / std::f32::consts::TAU).rem_euclid(1.0);
                            hsva[0] = h_new;
                            hsva[1] = s_new;
                            changed_from_controls = true;
                        }
                    }

                    // Disegna la ruota tramite mesh a settori e anelli concentrici
                    let p = ui.painter();
                    const SEGS: usize = 64;
                    const RINGS: usize = 8;
                    let v_cur = hsva[2].clamp(0.0, 1.0);
                    let mut mesh = egui::Mesh::default();
                    let (cr, cg, cb) = hsv_to_rgb_u8(0.0, 0.0, v_cur);
                    mesh.colored_vertex(center, egui::Color32::from_rgb(cr, cg, cb));

                    for ring in 1..=RINGS {
                        let s_frac = ring as f32 / RINGS as f32;
                        let rad = radius * s_frac;
                        for seg in 0..SEGS {
                            let h_frac = seg as f32 / SEGS as f32;
                            let ang = h_frac * std::f32::consts::TAU;
                            let pt = egui::pos2(
                                center.x + ang.cos() * rad,
                                center.y + ang.sin() * rad,
                            );
                            let (vr, vg, vb) = hsv_to_rgb_u8(h_frac, s_frac, v_cur);
                            mesh.colored_vertex(pt, egui::Color32::from_rgb(vr, vg, vb));
                        }
                    }

                    // Triangoli dal centro al primo anello
                    for seg in 0..SEGS {
                        let next = (seg + 1) % SEGS;
                        mesh.add_triangle(0, (1 + seg) as u32, (1 + next) as u32);
                    }
                    // Anelli successivi
                    for ring in 1..RINGS {
                        let base0 = 1 + (ring - 1) * SEGS;
                        let base1 = 1 + ring * SEGS;
                        for seg in 0..SEGS {
                            let next = (seg + 1) % SEGS;
                            let i0 = (base0 + seg) as u32;
                            let i1 = (base0 + next) as u32;
                            let o0 = (base1 + seg) as u32;
                            let o1 = (base1 + next) as u32;
                            mesh.add_triangle(i0, o0, o1);
                            mesh.add_triangle(i0, o1, i1);
                        }
                    }
                    p.add(egui::Shape::mesh(mesh));
                    p.circle_stroke(
                        center,
                        radius,
                        egui::Stroke::new(1.2_f32, egui::Color32::from_rgb(80, 90, 110)),
                    );

                    // Cursore del colore selezionato sulla ruota
                    let sel_ang = hsva[0] * std::f32::consts::TAU;
                    let sel_r = hsva[1].clamp(0.0, 1.0) * radius;
                    let sel_pos = egui::pos2(
                        center.x + sel_ang.cos() * sel_r,
                        center.y + sel_ang.sin() * sel_r,
                    );
                    p.circle_stroke(
                        sel_pos,
                        6.0,
                        egui::Stroke::new(2.0_f32, egui::Color32::BLACK),
                    );
                    p.circle_stroke(
                        sel_pos,
                        4.5,
                        egui::Stroke::new(1.6_f32, egui::Color32::WHITE),
                    );

                    ui.add_space(6.0);

                    // Colonna destra: anteprima con scacchiera + slider Luminosità / Opacità + canali R/G/B/A
                    ui.vertical(|ui| {
                        let (pr, pg, pb) = hsv_to_rgb_u8(hsva[0], hsva[1], hsva[2]);
                        let pa = (hsva[3].clamp(0.0, 1.0) * 255.0).round() as u8;

                        // Anteprima colore con sfondo a scacchiera per vedere l'alpha
                        let (sw_rect, _) = ui.allocate_exact_size(
                            egui::vec2(148.0, 32.0),
                            egui::Sense::hover(),
                        );
                        let sp = ui.painter();
                        let cell = 8.0_f32;
                        let cols = (sw_rect.width() / cell).ceil() as i32;
                        let rows = (sw_rect.height() / cell).ceil() as i32;
                        for ry in 0..rows {
                            for cx in 0..cols {
                                let x0 = sw_rect.left() + cx as f32 * cell;
                                let y0 = sw_rect.top() + ry as f32 * cell;
                                let x1 = (x0 + cell).min(sw_rect.right());
                                let y1 = (y0 + cell).min(sw_rect.bottom());
                                let c = if (cx + ry) % 2 == 0 {
                                    egui::Color32::from_rgb(72, 76, 86)
                                } else {
                                    egui::Color32::from_rgb(122, 128, 140)
                                };
                                sp.rect_filled(
                                    egui::Rect::from_min_max(
                                        egui::pos2(x0, y0),
                                        egui::pos2(x1, y1),
                                    ),
                                    0.0,
                                    c,
                                );
                            }
                        }
                        sp.rect_filled(
                            sw_rect,
                            3.0,
                            egui::Color32::from_rgba_unmultiplied(pr, pg, pb, pa),
                        );
                        sp.rect_stroke(
                            sw_rect,
                            3.0,
                            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(120, 130, 150)),
                            egui::StrokeKind::Middle,
                        );

                        ui.add_space(4.0);
                        let mut val_pct = hsva[2] * 100.0;
                        if ui
                            .add(
                                egui::Slider::new(&mut val_pct, 0.0..=100.0)
                                    .text("Lum.")
                                    .suffix("%")
                                    .step_by(1.0),
                            )
                            .changed()
                        {
                            hsva[2] = (val_pct / 100.0).clamp(0.0, 1.0);
                            changed_from_controls = true;
                        }
                        let mut alpha_pct = hsva[3] * 100.0;
                        if ui
                            .add(
                                egui::Slider::new(&mut alpha_pct, 0.0..=100.0)
                                    .text("Alpha")
                                    .suffix("%")
                                    .step_by(1.0),
                            )
                            .changed()
                        {
                            hsva[3] = (alpha_pct / 100.0).clamp(0.0, 1.0);
                            changed_from_controls = true;
                        }

                        ui.add_space(2.0);
                        let (nr, ng, nb) = hsv_to_rgb_u8(hsva[0], hsva[1], hsva[2]);
                        let na = (hsva[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                        r = nr;
                        g = ng;
                        b = nb;
                        a = na;
                        let mut rgba_edited = false;
                        ui.horizontal(|ui| {
                            ui.label("R");
                            rgba_edited |= ui
                                .add(egui::DragValue::new(&mut r).range(0..=255))
                                .changed();
                            ui.label("G");
                            rgba_edited |= ui
                                .add(egui::DragValue::new(&mut g).range(0..=255))
                                .changed();
                        });
                        ui.horizontal(|ui| {
                            ui.label("B");
                            rgba_edited |= ui
                                .add(egui::DragValue::new(&mut b).range(0..=255))
                                .changed();
                            ui.label("A");
                            rgba_edited |= ui
                                .add(egui::DragValue::new(&mut a).range(0..=255))
                                .changed();
                        });
                        if rgba_edited {
                            let (nh, ns, nv) = rgb_u8_to_hsv(r, g, b, hsva[0]);
                            hsva[0] = nh;
                            hsva[1] = ns;
                            hsva[2] = nv;
                            hsva[3] = a as f32 / 255.0;
                            changed_from_controls = true;
                        }
                    });
                });

                let (fr, fg, fb) = hsv_to_rgb_u8(hsva[0], hsva[1], hsva[2]);
                let fa = (hsva[3].clamp(0.0, 1.0) * 255.0).round() as u8;
                let formatted_hex = format!("#{fr:02x}{fg:02x}{fb:02x}{fa:02x}");
                if changed_from_controls {
                    *hex_buf = formatted_hex.clone();
                }

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("RGBA (#rrggbbaa):");
                    let edit_resp = ui.add(
                        egui::TextEdit::singleline(hex_buf)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(92.0),
                    );
                    if edit_resp.changed() {
                        if let Some((pr, pg, pb, pa)) = parse_rgba_hex(hex_buf) {
                            let (nh, ns, nv) = rgb_u8_to_hsv(pr, pg, pb, hsva[0]);
                            hsva[0] = nh;
                            hsva[1] = ns;
                            hsva[2] = nv;
                            hsva[3] = pa as f32 / 255.0;
                        }
                    } else if !edit_resp.has_focus() && *hex_buf != formatted_hex {
                        *hex_buf = formatted_hex.clone();
                    }
                    if ui.small_button("Copia").clicked() {
                        ui.ctx().copy_text(formatted_hex);
                    }
                });
            });
        });
}

/// Disegna in basso a destra il percorso completo della partita caricata/in esecuzione,
/// senza sovrapporsi alla minimappa né agli altri elementi HUD (sia in 1ª che in 3ª persona).
/// Restituisce la coordinata X sinistra del riquadro disegnato.
pub fn draw_loaded_match_path_overlay(ctx: &egui::Context, loaded_match_path: &str) -> f32 {
    let sr = ctx.screen_rect();
    if loaded_match_path.is_empty() {
        return sr.right();
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("game_loaded_match_path_overlay"),
    ));
    let text_col = egui::Color32::from_rgba_unmultiplied(195, 225, 240, 215);
    let galley = painter.layout_no_wrap(
        loaded_match_path.to_string(),
        egui::FontId::monospace(10.5),
        text_col,
    );
    let pad = egui::vec2(10.0, 4.0);
    let size = galley.size() + pad;
    let right_x = sr.right() - 10.0;
    let bottom_y = sr.bottom() - 3.0;
    let pill = egui::Rect::from_min_max(
        egui::pos2(right_x - size.x, bottom_y - size.y),
        egui::pos2(right_x, bottom_y),
    );
    painter.rect_filled(
        pill,
        4.0,
        egui::Color32::from_rgba_unmultiplied(8, 14, 22, 150),
    );
    painter.galley(
        egui::pos2(
            pill.center().x - galley.size().x * 0.5,
            pill.center().y - galley.size().y * 0.5,
        ),
        galley,
        text_col,
    );
    pill.left()
}

/// Disegna l'HUD in soggettiva per la modalità First Person Shoot (G1 o G2, DualSense / Mouse / Tastiera):
/// cornice cockpit leggera, bussola azimut, scala elevazione, mirino centrale dinamico,
/// riquadro lock sul bersaglio agganciato e frecce direzionali per nemici fuori campo.
#[allow(clippy::too_many_arguments)]
pub fn draw_fps_hud_overlay(
    ctx: &egui::Context,
    fps_slot: usize,
    yaw_rad: f32,
    pitch_rad: f32,
    fps_zoom: f32,
    fps_pullback: f32,
    crosshair_screen: Option<egui::Pos2>,
    deadzone_rect: Option<egui::Rect>,
    scope_hud: Option<(egui::Rect, glam::Mat4, f32)>,
    recoil_frac: f32,
    view_proj: glam::Mat4,
    cam_eye: glam::Vec3,
    cam_fwd: glam::Vec3,
    cam_right: glam::Vec3,
    cam_up: glam::Vec3,
    enemies: &[Enemy],
    locked_idx: Option<usize>,
    centered_idx: Option<usize>,
    blocked_char: Option<(crate::CharacterKind, f32, glam::Vec3)>,
    close_threat: bool,
    prealarm_threat: bool,
    right_reserved_x: f32,
) {
    let sr = ctx.screen_rect();
    let center = sr.center();
    let min_dim = sr.width().min(sr.height()).max(200.0);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("fps_cockpit_hud_overlay"),
    ));

    let zoom = fps_zoom.clamp(0.0, 1.0);
    let recoil = recoil_frac.clamp(0.0, 1.0);

    // Colore base cornice cockpit (vira verso arancione/rosso in pre-allarme o allarme)
    let hud_base = if close_threat {
        egui::Color32::from_rgba_unmultiplied(255, 85, 75, 115)
    } else if prealarm_threat {
        egui::Color32::from_rgba_unmultiplied(255, 175, 65, 105)
    } else {
        egui::Color32::from_rgba_unmultiplied(95, 235, 255, 95)
    };
    let hud_dim = egui::Color32::from_rgba_unmultiplied(
        hud_base.r(),
        hud_base.g(),
        hud_base.b(),
        55,
    );
    let hud_bright = egui::Color32::from_rgba_unmultiplied(
        hud_base.r(),
        hud_base.g(),
        hud_base.b(),
        210,
    );

    // 1) Cornice cockpit: due archi curvi laterali + parentesi angolari leggere
    // 0b) Riquadro sobrio e trasparente dei 4 limiti di rotazione mondo (1ª persona arretrata)
    if let Some(dz) = deadzone_rect {
        let base_col = egui::Color32::from_rgba_unmultiplied(165, 225, 245, 58);
        let corner_col = egui::Color32::from_rgba_unmultiplied(185, 238, 255, 115);
        let active_col = egui::Color32::from_rgba_unmultiplied(140, 245, 255, 155);
        let tol = 4.0_f32;
        let hit_l = crosshair_screen.is_some_and(|p| p.x <= dz.left() + tol);
        let hit_r = crosshair_screen.is_some_and(|p| p.x >= dz.right() - tol);
        let hit_t = crosshair_screen.is_some_and(|p| p.y <= dz.top() + tol);
        let hit_b = crosshair_screen.is_some_and(|p| p.y >= dz.bottom() - tol);

        let sides = [
            (dz.left_top(), dz.left_bottom(), hit_l),
            (dz.right_top(), dz.right_bottom(), hit_r),
            (dz.left_top(), dz.right_top(), hit_t),
            (dz.left_bottom(), dz.right_bottom(), hit_b),
        ];
        for (a, b, active) in sides {
            let stroke = if active {
                egui::Stroke::new(1.6_f32, active_col)
            } else {
                egui::Stroke::new(1.0_f32, base_col)
            };
            painter.line_segment([a, b], stroke);
        }
        let cl = 9.0_f32.min(dz.width() * 0.25).min(dz.height() * 0.25);
        let corners = [
            (dz.left_top(), egui::vec2(cl, 0.0), egui::vec2(0.0, cl)),
            (dz.right_top(), egui::vec2(-cl, 0.0), egui::vec2(0.0, cl)),
            (dz.left_bottom(), egui::vec2(cl, 0.0), egui::vec2(0.0, -cl)),
            (dz.right_bottom(), egui::vec2(-cl, 0.0), egui::vec2(0.0, -cl)),
        ];
        for (pt, dx, dy) in corners {
            painter.line_segment([pt, pt + dx], egui::Stroke::new(1.3_f32, corner_col));
            painter.line_segment([pt, pt + dy], egui::Stroke::new(1.3_f32, corner_col));
        }
    }
    let arc_r = min_dim * (0.37 - 0.05 * zoom);
    let arc_span = 0.52_f32; // radianti sopra/sotto l'orizzontale
    let arc_steps = 20;
    for side in [-1.0_f32, 1.0_f32] {
        let base_ang = if side > 0.0 { 0.0 } else { std::f32::consts::PI };
        let mut pts = Vec::with_capacity(arc_steps + 1);
        for i in 0..=arc_steps {
            let t = i as f32 / arc_steps as f32;
            let ang = base_ang + (t * 2.0 - 1.0) * arc_span;
            pts.push(egui::pos2(
                center.x + ang.cos() * arc_r,
                center.y + ang.sin() * arc_r,
            ));
        }
        painter.add(egui::Shape::line(pts, egui::Stroke::new(1.6_f32, hud_base)));
    }

    // Leggero anello ottico aggiuntivo quando lo zoom L2 è attivo
    if zoom > 0.03 {
        let optic_col = egui::Color32::from_rgba_unmultiplied(
            120,
            245,
            255,
            (zoom * 145.0) as u8,
        );
        let optic_r = min_dim * (0.28 - 0.06 * zoom);
        painter.circle_stroke(center, optic_r, egui::Stroke::new(1.2_f32, optic_col));
        let zoom_factor = 60.0 / (60.0 - 28.0 * zoom);
        painter.text(
            egui::pos2(center.x - arc_r + 14.0, center.y - 10.0),
            egui::Align2::LEFT_CENTER,
            format!("ZOOM {zoom_factor:.1}×"),
            egui::FontId::monospace(13.0),
            optic_col,
        );
    }
    if fps_pullback > 0.5 {
        let dist_r = fps_pullback / crate::DOME_RADIUS_XZ;
        let dist_y = if zoom > 0.03 {
            center.y + 10.0
        } else {
            center.y - 10.0
        };
        painter.text(
            egui::pos2(center.x - arc_r + 14.0, dist_y),
            egui::Align2::LEFT_CENTER,
            format!("DIST {fps_pullback:.0}m ({dist_r:.1}×R)"),
            egui::FontId::monospace(12.5),
            hud_bright,
        );
    }

    // 2) Barra bussola / azimut in alto al centro
    let compass_y = sr.top() + 34.0;
    let compass_half_w = (sr.width() * 0.20).clamp(110.0, 210.0);
    let px_per_deg = compass_half_w / 55.0; // ±55° visibili sulla barra
    let yaw_deg = yaw_rad.to_degrees().rem_euclid(360.0);
    painter.line_segment(
        [
            egui::pos2(center.x - compass_half_w, compass_y),
            egui::pos2(center.x + compass_half_w, compass_y),
        ],
        egui::Stroke::new(1.2_f32, hud_dim),
    );
    let start_tick = ((yaw_deg - 55.0) / 15.0).floor() as i32 * 15;
    let end_tick = ((yaw_deg + 55.0) / 15.0).ceil() as i32 * 15;
    for deg in (start_tick..=end_tick).step_by(15) {
        let diff = deg as f32 - yaw_deg;
        let x = center.x + diff * px_per_deg;
        if x < center.x - compass_half_w || x > center.x + compass_half_w {
            continue;
        }
        let norm_deg = deg.rem_euclid(360);
        let major = norm_deg % 45 == 0;
        let tick_h = if major { 9.0 } else { 5.0 };
        painter.line_segment(
            [
                egui::pos2(x, compass_y - tick_h),
                egui::pos2(x, compass_y),
            ],
            egui::Stroke::new(if major { 1.6_f32 } else { 1.0_f32 }, hud_base),
        );
        if major {
            let lbl = match norm_deg {
                0 => "N",
                45 => "NE",
                90 => "E",
                135 => "SE",
                180 => "S",
                225 => "SO",
                270 => "O",
                315 => "NO",
                _ => "",
            };
            painter.text(
                egui::pos2(x, compass_y - 14.0),
                egui::Align2::CENTER_BOTTOM,
                lbl,
                egui::FontId::monospace(12.0),
                hud_bright,
            );
        }
    }
    // Indicatore centrale azimut in gradi
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(center.x, compass_y + 2.0),
            egui::pos2(center.x - 5.0, compass_y + 9.0),
            egui::pos2(center.x + 5.0, compass_y + 9.0),
        ],
        hud_bright,
        egui::Stroke::NONE,
    ));
    painter.text(
        egui::pos2(center.x, compass_y + 12.0),
        egui::Align2::CENTER_TOP,
        format!("{:03.0}°", yaw_deg.round().rem_euclid(360.0)),
        egui::FontId::monospace(12.0),
        hud_bright,
    );

    // 3) Due scale verticali di elevazione (alzo) simmetriche ai lati del cannone
    // (stile analogo alla barra bussola in alto al centro, con tacche scorrevoli e puntatore)
    let pitch_deg = pitch_rad.to_degrees();
    let pitch_display = if pitch_deg.abs() < 0.5 { 0.0 } else { pitch_deg };
    let pitch_text = if pitch_display > 0.0 {
        format!("+{:.0}°", pitch_display.round())
    } else {
        format!("{:.0}°", pitch_display.round())
    };
    let pitch_offset_x = (arc_r * 0.56).clamp(115.0, 240.0);
    let pitch_half_h = (sr.height() * 0.20).clamp(95.0, 185.0);
    let pitch_span_deg = 35.0_f32; // ±35° visibili sulla scala verticale
    let px_per_pitch_deg = pitch_half_h / pitch_span_deg;
    let p_start_tick = (((pitch_deg - pitch_span_deg) / 5.0).floor() as i32 * 5).max(-15);
    let p_end_tick = (((pitch_deg + pitch_span_deg) / 5.0).ceil() as i32 * 5).min(90);

    for side in [-1.0_f32, 1.0_f32] {
        let bar_x = center.x + side * pitch_offset_x;
        // Linea verticale principale della scala alzo
        painter.line_segment(
            [
                egui::pos2(bar_x, center.y - pitch_half_h),
                egui::pos2(bar_x, center.y + pitch_half_h),
            ],
            egui::Stroke::new(1.2_f32, hud_dim),
        );
        // Tacche graduate ogni 5° (tacche principali ed etichette ogni 10°, orizzonte 0° evidenziato)
        for deg in (p_start_tick..=p_end_tick).step_by(5) {
            let diff = deg as f32 - pitch_deg;
            let y = center.y - diff * px_per_pitch_deg;
            if y < center.y - pitch_half_h || y > center.y + pitch_half_h {
                continue;
            }
            let is_horizon = deg == 0;
            let major = deg % 10 == 0;
            let tick_w = if is_horizon {
                11.0
            } else if major {
                8.5
            } else {
                4.5
            };
            painter.line_segment(
                [egui::pos2(bar_x, y), egui::pos2(bar_x + side * tick_w, y)],
                egui::Stroke::new(
                    if is_horizon {
                        2.0_f32
                    } else if major {
                        1.5_f32
                    } else {
                        1.0_f32
                    },
                    if is_horizon { hud_bright } else { hud_base },
                ),
            );
            if major {
                let align = if side < 0.0 {
                    egui::Align2::RIGHT_CENTER
                } else {
                    egui::Align2::LEFT_CENTER
                };
                painter.text(
                    egui::pos2(bar_x + side * (tick_w + 4.0), y),
                    align,
                    format!("{deg}°"),
                    egui::FontId::monospace(11.0),
                    hud_bright,
                );
            }
        }
        // Indicatore triangolare centrale rivolto verso la scala + lettura numerica dell'alzo
        let inner = -side;
        painter.add(egui::Shape::convex_polygon(
            vec![
                egui::pos2(bar_x + inner * 2.0, center.y),
                egui::pos2(bar_x + inner * 9.0, center.y - 5.0),
                egui::pos2(bar_x + inner * 9.0, center.y + 5.0),
            ],
            hud_bright,
            egui::Stroke::NONE,
        ));
        let val_align = if side < 0.0 {
            egui::Align2::LEFT_CENTER
        } else {
            egui::Align2::RIGHT_CENTER
        };
        painter.text(
            egui::pos2(bar_x + inner * 12.0, center.y),
            val_align,
            &pitch_text,
            egui::FontId::monospace(12.0),
            hud_bright,
        );
    }

    // 4) Mirino dinamico (Crosshair): centrato a distanza 0 m, segue l'asse del cannone quando arretrati
    let aim_center = crosshair_screen.unwrap_or(center);
    let is_char_blocked = blocked_char.is_some();
    let is_centered = !is_char_blocked && centered_idx.is_some();
    let is_locked = !is_char_blocked && locked_idx.is_some();
    let is_manual_hit = is_centered && !is_locked;
    let cross_col = if is_char_blocked {
        egui::Color32::from_rgb(255, 165, 35)
    } else if is_manual_hit {
        egui::Color32::from_rgb(255, 45, 235)
    } else if is_centered {
        egui::Color32::from_rgb(255, 55, 55)
    } else if is_locked {
        egui::Color32::from_rgb(255, 200, 60)
    } else {
        egui::Color32::from_rgba_unmultiplied(100, 242, 255, 230)
    };
    let shadow_col = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 140);
    let gap = (9.0 - 2.5 * zoom + recoil * 11.0).max(5.0);
    let arm = 12.0 + 3.0 * zoom;
    let ring_r = gap + 6.0;

    painter.circle_stroke(
        aim_center,
        ring_r + 1.0,
        egui::Stroke::new(2.2_f32, shadow_col),
    );
    painter.circle_stroke(
        aim_center,
        ring_r,
        egui::Stroke::new(
            if is_centered || is_char_blocked {
                2.2_f32
            } else {
                1.3_f32
            },
            cross_col,
        ),
    );
    let segs = [
        (
            egui::pos2(aim_center.x - gap - arm, aim_center.y),
            egui::pos2(aim_center.x - gap, aim_center.y),
        ),
        (
            egui::pos2(aim_center.x + gap, aim_center.y),
            egui::pos2(aim_center.x + gap + arm, aim_center.y),
        ),
        (
            egui::pos2(aim_center.x, aim_center.y - gap - arm),
            egui::pos2(aim_center.x, aim_center.y - gap),
        ),
        (
            egui::pos2(aim_center.x, aim_center.y + gap),
            egui::pos2(aim_center.x, aim_center.y + gap + arm),
        ),
    ];
    for (a, b) in segs {
        painter.line_segment([a, b], egui::Stroke::new(3.2_f32, shadow_col));
        painter.line_segment([a, b], egui::Stroke::new(1.8_f32, cross_col));
    }
    painter.circle_filled(
        aim_center,
        if is_centered { 2.6 } else { 2.0 },
        cross_col,
    );
    if let Some((ch_kind, ch_dist, ch_world)) = blocked_char {
        // Barra diagonale "divieto di fuoco" sul mirino + avviso sotto il reticolo
        let slash = ring_r * 0.78;
        let s_a = egui::pos2(aim_center.x - slash, aim_center.y - slash);
        let s_b = egui::pos2(aim_center.x + slash, aim_center.y + slash);
        painter.line_segment([s_a, s_b], egui::Stroke::new(4.0_f32, shadow_col));
        painter.line_segment([s_a, s_b], egui::Stroke::new(2.4_f32, cross_col));
        let warn_text = format!(
            "⚠ FUOCO BLOCCATO · {} ({ch_dist:.0}m)",
            ch_kind.label().to_uppercase()
        );
        let warn_pos = egui::pos2(aim_center.x, aim_center.y + ring_r + arm + 16.0);
        let galley = painter.layout_no_wrap(
            warn_text,
            egui::FontId::monospace(13.5),
            egui::Color32::from_rgb(255, 220, 120),
        );
        let pill = egui::Rect::from_center_size(
            egui::pos2(warn_pos.x, warn_pos.y + galley.size().y * 0.5),
            galley.size() + egui::vec2(16.0, 8.0),
        );
        painter.rect_filled(
            pill,
            5.0,
            egui::Color32::from_rgba_unmultiplied(45, 22, 5, 205),
        );
        painter.rect_stroke(
            pill,
            5.0,
            egui::Stroke::new(1.5_f32, cross_col),
            egui::StrokeKind::Outside,
        );
        painter.galley(
            egui::pos2(
                pill.center().x - galley.size().x * 0.5,
                pill.center().y - galley.size().y * 0.5,
            ),
            galley,
            egui::Color32::from_rgb(255, 220, 120),
        );
        // Riquadro di sicurezza proiettato sul personaggio intercettato
        let clip = view_proj * ch_world.extend(1.0);
        if clip.w > 1e-4 {
            let ndc = clip.truncate() / clip.w;
            if ndc.x.abs() <= 1.05 && ndc.y.abs() <= 1.05 {
                let sx = sr.left() + (ndc.x * 0.5 + 0.5) * sr.width();
                let sy = sr.top() + (0.5 - ndc.y * 0.5) * sr.height();
                let half = (min_dim * (1.2 / ch_dist.max(1.0))).clamp(18.0, 56.0);
                let corner = (half * 0.38).clamp(6.0, 14.0);
                let stroke = egui::Stroke::new(2.0_f32, cross_col);
                for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let cx = sx + dx * half;
                    let cy = sy + dy * half;
                    painter.line_segment(
                        [egui::pos2(cx, cy), egui::pos2(cx - dx * corner, cy)],
                        stroke,
                    );
                    painter.line_segment(
                        [egui::pos2(cx, cy), egui::pos2(cx, cy - dy * corner)],
                        stroke,
                    );
                }
            }
        }
    }

    // 5) Riquadro di aggancio (LOCK / FUOCO) proiettato sul bersaglio agganciato da G1
    if let Some(t_idx) = centered_idx.or(locked_idx) {
        if let Some(enemy) = enemies.get(t_idx) {
            let dist_m = (enemy.pos - cam_eye).length();
            let clip = view_proj * enemy.pos.extend(1.0);
            if clip.w > 1e-4 {
                let ndc = clip.truncate() / clip.w;
                if ndc.x.abs() <= 1.05 && ndc.y.abs() <= 1.05 {
                    let sx = sr.left() + (ndc.x * 0.5 + 0.5) * sr.width();
                    let sy = sr.top() + (0.5 - ndc.y * 0.5) * sr.height();
                    let half = if is_manual_hit {
                        let eff_r = crate::state::manual_effective_hit_radius(enemy.radius);
                        (min_dim * (eff_r / dist_m.max(1.0)) * 0.92).clamp(24.0, 96.0)
                    } else {
                        (min_dim * (enemy.radius / dist_m.max(1.0)) * 1.15).clamp(16.0, 52.0)
                    };
                    let corner = (half * 0.42).clamp(6.0, 20.0);
                    let lock_col = if is_manual_hit {
                        egui::Color32::from_rgb(255, 45, 235)
                    } else if is_centered {
                        egui::Color32::from_rgb(255, 60, 60)
                    } else {
                        egui::Color32::from_rgb(255, 205, 65)
                    };
                    let stroke = egui::Stroke::new(2.0_f32, lock_col);
                    for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                        let cx = sx + dx * half;
                        let cy = sy + dy * half;
                        painter.line_segment(
                            [egui::pos2(cx, cy), egui::pos2(cx - dx * corner, cy)],
                            stroke,
                        );
                        painter.line_segment(
                            [egui::pos2(cx, cy), egui::pos2(cx, cy - dy * corner)],
                            stroke,
                        );
                    }
                    let tag = if is_centered {
                        format!("FUOCO · {dist_m:.0}m")
                    } else {
                        format!("LOCK · {dist_m:.0}m")
                    };
                    painter.text(
                        egui::pos2(sx, sy + half + 6.0),
                        egui::Align2::CENTER_TOP,
                        tag,
                        egui::FontId::monospace(11.5),
                        lock_col,
                    );
                }
            }
        }
    }

    // 6) Frecce direzionali per nemici fuori campo (max 10 più vicini dentro la cupola)
    let mut offscreen: Vec<(f32, f32, f32)> = Vec::new(); // (dist_m, ang_2d, urgency: 0/1/2)
    for enemy in enemies.iter().filter(|e| e.is_inside_dome()) {
        let to_e = enemy.pos - cam_eye;
        let dist = to_e.length();
        if dist < 1e-3 {
            continue;
        }
        let dir = to_e / dist;
        let dz = dir.dot(cam_fwd);
        let is_on_screen = if dz > 0.05 {
            let clip = view_proj * enemy.pos.extend(1.0);
            if clip.w > 1e-4 {
                let ndc = clip.truncate() / clip.w;
                ndc.x.abs() <= 0.92 && ndc.y.abs() <= 0.92
            } else {
                false
            }
        } else {
            false
        };
        if !is_on_screen {
            let dx = dir.dot(cam_right);
            let dy = dir.dot(cam_up);
            let ang = (-dy).atan2(dx);
            let planar_r = enemy.pos.x.hypot(enemy.pos.z);
            let urgency = if planar_r <= BARRIER_RADIUS * 2.0 {
                2.0
            } else if planar_r <= BARRIER_RADIUS * 4.0 {
                1.0
            } else {
                0.0
            };
            offscreen.push((dist, ang, urgency));
        }
    }
    offscreen.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ind_r = min_dim * 0.31;
    for &(dist, ang, urgency) in offscreen.iter().take(10) {
        let (col, size) = if urgency >= 1.5 {
            (egui::Color32::from_rgba_unmultiplied(255, 55, 55, 230), 10.5)
        } else if urgency >= 0.5 {
            (egui::Color32::from_rgba_unmultiplied(255, 165, 45, 200), 8.5)
        } else {
            let alpha = ((1.0 - (dist / crate::DOME_RADIUS_XZ).clamp(0.0, 1.0)) * 140.0 + 55.0) as u8;
            (egui::Color32::from_rgba_unmultiplied(100, 225, 255, alpha), 7.0)
        };
        let ca = ang.cos();
        let sa = ang.sin();
        let tip = egui::pos2(center.x + ca * (ind_r + size), center.y + sa * (ind_r + size));
        let base_c = egui::pos2(center.x + ca * (ind_r - size * 0.6), center.y + sa * (ind_r - size * 0.6));
        let perp_x = -sa * size * 0.65;
        let perp_y = ca * size * 0.65;
        let p1 = egui::pos2(base_c.x + perp_x, base_c.y + perp_y);
        let p2 = egui::pos2(base_c.x - perp_x, base_c.y - perp_y);
        painter.add(egui::Shape::convex_polygon(
            vec![tip, p1, p2],
            col,
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 120)),
        ));
    }

    // 6b) Cannocchiale ottico circolare 1ª persona (solo quando arretrato e abilitato)
    if let Some((srect, scope_vp, scope_mag)) = scope_hud {
        let sc = srect.center();
        let sr_rad = srect.width().min(srect.height()) * 0.5;
        let sp = painter.with_clip_rect(srect);
        let scope_accent = if is_char_blocked {
            egui::Color32::from_rgb(255, 165, 35)
        } else if is_centered {
            egui::Color32::from_rgb(255, 75, 110)
        } else if is_locked {
            egui::Color32::from_rgb(95, 255, 140)
        } else {
            egui::Color32::from_rgb(95, 230, 255)
        };
        let scope_dim = egui::Color32::from_rgba_unmultiplied(
            scope_accent.r(),
            scope_accent.g(),
            scope_accent.b(),
            90,
        );
        let scope_shadow = egui::Color32::from_rgba_unmultiplied(0, 0, 0, 185);

        // Reticolo ottico coassiale (stadia orizzontale/verticale + tacche mil-dot + anello centrale)
        let c_gap = 7.0_f32;
        let line_lim = (sr_rad - 6.0).max(c_gap + 4.0);
        let h_segs = [
            (egui::pos2(sc.x - line_lim, sc.y), egui::pos2(sc.x - c_gap, sc.y)),
            (egui::pos2(sc.x + c_gap, sc.y), egui::pos2(sc.x + line_lim, sc.y)),
            (egui::pos2(sc.x, sc.y - line_lim), egui::pos2(sc.x, sc.y - c_gap)),
            (egui::pos2(sc.x, sc.y + c_gap), egui::pos2(sc.x, sc.y + line_lim)),
        ];
        for (a, b) in h_segs {
            sp.line_segment([a, b], egui::Stroke::new(2.0_f32, scope_shadow));
            sp.line_segment([a, b], egui::Stroke::new(1.0_f32, scope_dim));
        }
        // Tacche graduate lungo gli assi
        let tick_step = (sr_rad * 0.22).clamp(12.0, 28.0);
        for k in 1..=3 {
            let off = tick_step * k as f32;
            if off >= line_lim - 4.0 {
                break;
            }
            let len = if k == 2 { 5.5 } else { 3.2 };
            for sgn in [-1.0_f32, 1.0_f32] {
                sp.line_segment(
                    [
                        egui::pos2(sc.x + sgn * off, sc.y - len),
                        egui::pos2(sc.x + sgn * off, sc.y + len),
                    ],
                    egui::Stroke::new(1.0_f32, scope_dim),
                );
                sp.line_segment(
                    [
                        egui::pos2(sc.x - len, sc.y + sgn * off),
                        egui::pos2(sc.x + len, sc.y + sgn * off),
                    ],
                    egui::Stroke::new(1.0_f32, scope_dim),
                );
            }
        }
        let c_ring_r = (sr_rad * 0.24).clamp(12.0, 26.0);
        sp.circle_stroke(sc, c_ring_r, egui::Stroke::new(1.3_f32, scope_accent));
        sp.circle_filled(sc, 2.0_f32, scope_accent);

        // Marcatori bersagli proiettati dentro la lente circolare del cannocchiale
        let mut locked_dist_m: Option<f32> = None;
        for (idx, enemy) in enemies.iter().enumerate() {
            if !enemy.is_inside_dome() {
                continue;
            }
            let clip = scope_vp * enemy.pos.extend(1.0);
            if clip.w <= 0.1 {
                continue;
            }
            let ndc = clip.truncate() / clip.w;
            if ndc.x * ndc.x + ndc.y * ndc.y > 0.96 {
                continue;
            }
            let px = srect.left() + (ndc.x * 0.5 + 0.5) * srect.width();
            let py = srect.top() + (0.5 - ndc.y * 0.5) * srect.height();
            if (egui::pos2(px, py) - sc).length() > sr_rad - 8.0 {
                continue;
            }
            let is_c = centered_idx == Some(idx);
            let is_l = locked_idx == Some(idx);
            if is_c || is_l {
                locked_dist_m = Some((enemy.pos - cam_eye).length());
            }
            let (b_col, half, stroke_w) = if is_c {
                (egui::Color32::from_rgb(255, 70, 115), 11.0_f32, 1.8_f32)
            } else if is_l {
                (egui::Color32::from_rgb(95, 255, 140), 10.0_f32, 1.5_f32)
            } else {
                (
                    egui::Color32::from_rgba_unmultiplied(120, 225, 255, 145),
                    6.5_f32,
                    1.0_f32,
                )
            };
            let leg = (half * 0.48).max(3.0);
            let corners = [
                (
                    egui::pos2(px - half, py - half),
                    egui::pos2(px - half + leg, py - half),
                    egui::pos2(px - half, py - half + leg),
                ),
                (
                    egui::pos2(px + half, py - half),
                    egui::pos2(px + half - leg, py - half),
                    egui::pos2(px + half, py - half + leg),
                ),
                (
                    egui::pos2(px - half, py + half),
                    egui::pos2(px - half + leg, py + half),
                    egui::pos2(px - half, py + half - leg),
                ),
                (
                    egui::pos2(px + half, py + half),
                    egui::pos2(px + half - leg, py + half),
                    egui::pos2(px + half, py + half - leg),
                ),
            ];
            for (c, hx, vy) in corners {
                sp.line_segment([c, hx], egui::Stroke::new(stroke_w, b_col));
                sp.line_segment([c, vy], egui::Stroke::new(stroke_w, b_col));
            }
        }

        // Leggera vignettatura ottica interna sul bordo della lente
        painter.circle_stroke(
            sc,
            (sr_rad - 3.5).max(1.0),
            egui::Stroke::new(7.0_f32, egui::Color32::from_rgba_unmultiplied(0, 0, 0, 95)),
        );

        // Etichette ottiche arrotondate in alto (ingrandimento) e in basso (stato aggancio)
        let mag_text = format!("CANNOCCHIALE {scope_mag:.1}×");
        let mag_galley = painter.layout_no_wrap(
            mag_text,
            egui::FontId::monospace(10.5),
            egui::Color32::from_rgb(185, 240, 255),
        );
        let mag_pill = egui::Rect::from_center_size(
            egui::pos2(sc.x, sc.y - sr_rad + 20.0),
            mag_galley.size() + egui::vec2(12.0, 5.0),
        );
        painter.rect_filled(
            mag_pill,
            6.0,
            egui::Color32::from_rgba_unmultiplied(5, 12, 20, 175),
        );
        painter.galley(
            egui::pos2(
                mag_pill.center().x - mag_galley.size().x * 0.5,
                mag_pill.center().y - mag_galley.size().y * 0.5,
            ),
            mag_galley,
            egui::Color32::from_rgb(185, 240, 255),
        );

        let status_txt = if is_char_blocked {
            "BLOCCO".to_string()
        } else if let Some(dm) = locked_dist_m {
            if is_centered {
                format!("CENTRATO {dm:.0}m")
            } else {
                format!("LOCK {dm:.0}m")
            }
        } else {
            "RICERCA".to_string()
        };
        let st_galley =
            painter.layout_no_wrap(status_txt, egui::FontId::monospace(10.5), scope_accent);
        let st_pill = egui::Rect::from_center_size(
            egui::pos2(sc.x, sc.y + sr_rad - 20.0),
            st_galley.size() + egui::vec2(12.0, 5.0),
        );
        painter.rect_filled(
            st_pill,
            6.0,
            egui::Color32::from_rgba_unmultiplied(5, 12, 20, 175),
        );
        painter.galley(
            egui::pos2(
                st_pill.center().x - st_galley.size().x * 0.5,
                st_pill.center().y - st_galley.size().y * 0.5,
            ),
            st_galley,
            scope_accent,
        );

        // Ghiera circolare esterna del cannocchiale + 4 tacche cardinali
        painter.circle_stroke(
            sc,
            sr_rad + 2.5,
            egui::Stroke::new(5.5_f32, egui::Color32::from_rgba_unmultiplied(8, 12, 16, 230)),
        );
        painter.circle_stroke(sc, sr_rad, egui::Stroke::new(2.0_f32, scope_accent));
        let tick_in = sr_rad - 5.0;
        let tick_out = sr_rad + 5.5;
        for (dx, dy) in [(1.0_f32, 0.0_f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            painter.line_segment(
                [
                    egui::pos2(sc.x + dx * tick_in, sc.y + dy * tick_in),
                    egui::pos2(sc.x + dx * tick_out, sc.y + dy * tick_out),
                ],
                egui::Stroke::new(2.4_f32, scope_accent),
            );
        }
    }

    // 7) Promemoria comandi discreto sul bordo inferiore (sotto i punteggi, senza sovrapposizioni)
    let slot_tag = if fps_slot == 0 { "G1" } else { "G2" };
    let hint_text = format!(
        "FPS {slot_tag}  ·  Mira: Stick/Mouse/WASD  ·  Zoom: L2-R2/Mouse DX/Rotella/Shift  ·  Fuoco: R1-R2/SX/Spazio  ·  △/V/C: 3ª"
    );
    let hint_col = egui::Color32::from_rgba_unmultiplied(195, 240, 250, 210);
    let hint_galley = painter.layout_no_wrap(
        hint_text.to_string(),
        egui::FontId::monospace(11.0),
        hint_col,
    );
    let half_w = (hint_galley.size().x + 14.0) * 0.5;
    let max_cx = (right_reserved_x - 10.0 - half_w).max(sr.left() + half_w + 10.0);
    let hint_cx = center.x.min(max_cx);
    let hint_pos = egui::pos2(hint_cx, sr.bottom() - 3.0);
    let hint_rect = egui::Rect::from_center_size(
        egui::pos2(hint_pos.x, hint_pos.y - hint_galley.size().y * 0.5),
        hint_galley.size() + egui::vec2(14.0, 4.0),
    );
    painter.rect_filled(
        hint_rect,
        4.0,
        egui::Color32::from_rgba_unmultiplied(6, 12, 18, 135),
    );
    painter.galley(
        egui::pos2(
            hint_rect.center().x - hint_galley.size().x * 0.5,
            hint_rect.center().y - hint_galley.size().y * 0.5,
        ),
        hint_galley,
        hint_col,
    );
}
