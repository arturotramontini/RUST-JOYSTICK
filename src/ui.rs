use dualsense_mac::DualSenseState;
use glam::Vec3;

use crate::state::{
    ray_hit_dome, CameraState, Enemy, PlayerState, BARRIER_RADIUS, TARGET_FPS,
};

#[derive(Default)]
pub struct UiActions {
    pub save_clicked: bool,
    pub reset_clicked: bool,
    pub reset_view_clicked: bool,
    pub exit_action: Option<bool>,
    pub cancel_exit: bool,
}

pub struct UiStateMut<'a> {
    pub fps: f64,
    pub avg_calc_ms: f64,
    pub budget_ms: f64,
    pub pad_connected: bool,
    pub raw_pad_state: &'a DualSenseState,
    pub sticks: ((f32, f32), (f32, f32)),
    pub player: &'a PlayerState,
    pub camera: &'a CameraState,
    pub active_lasers: usize,
    pub enemies: &'a [Enemy],
    pub enemy_locked: bool,
    pub enemies_shot_down: u32,
    pub enemies_barrier_destroyed: u32,
    pub swap_sticks: &'a mut bool,
    pub invert_cannon_y: &'a mut bool,
    pub show_joystick_widget: &'a mut bool,
    pub show_grid: &'a mut bool,
    pub show_compass: &'a mut bool,
    pub show_arrow: &'a mut bool,
    pub show_help: &'a mut bool,
    pub show_exit_confirm: bool,
    pub move_speed_pct: &'a mut f32,
    pub rot_speed_pct: &'a mut f32,
    pub sphere_alpha_pct: &'a mut f32,
    pub nose_alpha_pct: &'a mut f32,
    pub last_save_status: &'a str,
}

pub fn draw_hud_ui(ctx: &egui::Context, state: &mut UiStateMut<'_>) -> UiActions {
    let mut actions = UiActions::default();
    let ((lx, ly), (rx, ry)) = state.sticks;
    let calc_pct = (state.avg_calc_ms / state.budget_ms * 100.0).min(999.0);

    egui::CentralPanel::default()
        .frame(
            egui::Frame::central_panel(&ctx.style())
                .fill(egui::Color32::from_rgb(16, 19, 26))
                .inner_margin(egui::Margin::same(12)),
        )
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "FPS: {:.1} / {} ({:.0} ms)",
                        state.fps, TARGET_FPS, state.budget_ms
                    ))
                    .strong()
                    .size(18.0)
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

                let pad_label = if state.pad_connected {
                    egui::RichText::new("DualSense: Connesso")
                        .color(egui::Color32::from_rgb(110, 220, 255))
                } else {
                    egui::RichText::new("DualSense: Non connesso")
                        .color(egui::Color32::from_rgb(230, 160, 90))
                };
                ui.label(pad_label);
                if state.pad_connected {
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
                    "Alzo naso: {:.1}° | Laser attivi: {}",
                    state.player.nose_pitch.to_degrees(),
                    state.active_lasers
                ));
                let enemy_info = if let Some(e) = state.enemies.first() {
                    let dist = (e.pos - state.player.pos).length();
                    format!("Nemico: {:.1} m", dist)
                } else {
                    String::from("Nemico: in arrivo...")
                };
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} | Abbattuti: {} | Barriera: {}",
                        enemy_info, state.enemies_shot_down, state.enemies_barrier_destroyed
                    ));
                    if state.enemy_locked {
                        ui.label(
                            egui::RichText::new(" LOCK ")
                                .strong()
                                .color(egui::Color32::BLACK)
                                .background_color(egui::Color32::from_rgb(40, 240, 90)),
                        );
                    }
                });

                ui.add_space(4.0);
                ui.checkbox(state.swap_sticks, "Inverti stick (SX <-> DX)");
                ui.checkbox(state.invert_cannon_y, "Inverti su/giù cannone (Stick DX)");
                ui.checkbox(state.show_joystick_widget, "Mostra joystick");
                ui.horizontal(|ui| {
                    ui.checkbox(state.show_grid, "Griglia");
                    ui.checkbox(state.show_compass, "Bussola");
                    ui.checkbox(state.show_arrow, "Freccia");
                });

                ui.add_space(4.0);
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

                ui.add_space(4.0);
                let (view_text, view_bg) = if state.camera.first_person {
                    (
                        " Vista: 1ª Persona (FPS) ",
                        egui::Color32::from_rgb(35, 130, 65),
                    )
                } else {
                    (
                        " Vista: 3ª Persona ",
                        egui::Color32::from_rgb(165, 45, 45),
                    )
                };
                ui.label(
                    egui::RichText::new(view_text)
                        .strong()
                        .color(egui::Color32::WHITE)
                        .background_color(view_bg),
                );

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Salva JSON").clicked() {
                        actions.save_clicked = true;
                    }
                    if ui.button("Reset Pos").clicked() {
                        actions.reset_clicked = true;
                    }
                    if ui.button("Reset Vista").clicked() {
                        actions.reset_view_clicked = true;
                    }
                });
                ui.small(state.last_save_status);

                ui.separator();
                ui.small("Mouse SX / R1 / Spazio: Raffiche continue laser rosso");
                ui.small("Mouse DX / L1 / Z: On/Off mirino verde | Stick DX / WASD-Frecce: Ruota + Alzo");
                ui.small("Stick SX / Mouse Centrale: Ruota mondo | △ / V: 1ª/3ª | H: Help");

                if *state.show_joystick_widget {
                    ui.add_space(8.0);
                    ui.separator();
                    draw_stylized_joystick(ui, state.raw_pad_state, state.pad_connected);
                }
            });
        });

    if *state.show_help {
        let mut open = *state.show_help;
        egui::Window::new("Help — Comandi e HUD (H)")
            .open(&mut open)
            .resizable(true)
            .default_width(350.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(460.0)
                    .show(ui, |ui| {
                        ui.heading("Comandi DualSense");
                        ui.label("• Stick SX (laterale): ruota la visione del mondo (piano, cupola, personaggio).");
                        ui.label("• Stick DX: laterale ruota il personaggio, su/giù regola l'alzo cannone (0°–89°, invertibile dal pannello).");
                        ui.label("• R1: raffiche continue di laser rosso (#ff0000ff).");
                        ui.label("• L1: accende/spegne il mirino laser verde (#00f000ff) + aggancio nemici.");
                        ui.label("• L2 / R2: Zoom avanti/indietro in 3ª persona (0.5 m – 60 m).");
                        ui.label("• X (Croce): Salto verticale | △ (Triangolo): 1ª/3ª Persona.");
                        ui.label("• Create: Reset Vista | O (Cerchio): Reset Posizione.");
                        ui.add_space(6.0);

                        ui.heading("Tastiera e Mouse (finestra 3D)");
                        ui.label("• Mouse SX / Spazio (tenuto premuto): raffiche continue laser rosso.");
                        ui.label("• Mouse Centrale (premuto + laterale): ruota la visione del mondo.");
                        ui.label("• Mouse DX (clic): on/off mirino verde | (premuto + movimento): rotazione + alzo.");
                        ui.label("• Z: accende/spegne il mirino laser verde.");
                        ui.label("• W/S o ↑/↓ (e Q/E): pitch cannone (0°–89°) | A/D o ←/→: rotazione personaggio.");
                        ui.label("• Rotellina Mouse: Zoom | V: 1ª/3ª | R: Reset | H: Help | Esc: Esci.");
                        ui.add_space(6.0);

                        ui.heading("Pannello Controlli");
                        ui.label("• FPS & Calcolo frame: 25 Hz fissi (budget 40 ms) e tempo di calcolo.");
                        ui.label("• Opacità cubo (0%–100%) / Opacità naso (10%–100%).");
                        ui.label("• Griglia / Bussola / Freccia / Mostra joystick: on/off separati.");
                    });
            });
        *state.show_help = open;
    }

    if state.show_exit_confirm {
        egui::Window::new("Conferma uscita")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("Vuoi salvare lo stato prima di uscire?");
                ui.small("~/Downloads/rust_joystick_state.json");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Sì [S] (Salva ed esci)").clicked() {
                        actions.exit_action = Some(true);
                    }
                    if ui.button("No [N] (Esci senza salvare)").clicked() {
                        actions.exit_action = Some(false);
                    }
                    if ui.button("Cancella [Esc]").clicked() {
                        actions.cancel_exit = true;
                    }
                });
            });
    }

    actions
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
    let body_fill = egui::Color32::from_rgba_unmultiplied(24, 29, 38, 225);
    let off_fill = egui::Color32::from_rgb(42, 48, 60);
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
//
//
//
//
//
//
//
//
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
pub fn draw_game_minimap_overlay(
    ctx: &egui::Context,
    player: &PlayerState,
    enemies: &[Enemy],
    enemy_locked: bool,
    crosshair_world_pos: Option<Vec3>,
) {
    egui::Area::new(egui::Id::new("game_minimap_overlay"))
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-14.0, -14.0))
        .interactable(false)
        .show(ctx, |ui| {
            draw_minimap_square(ui, player, enemies, enemy_locked, crosshair_world_pos);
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
pub fn draw_minimap_square(
    ui: &mut egui::Ui,
    player: &PlayerState,
    enemies: &[Enemy],
    enemy_locked: bool,
    crosshair_world_pos: Option<Vec3>,
) {
    let size = egui::vec2(184.0, 184.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let p = ui.painter();
    let center = rect.center();
    let half = 70.0_f32;

    let sq_rect = egui::Rect::from_center_size(center, egui::vec2(half * 2.0, half * 2.0));
    p.rect_filled(
        sq_rect,
        4.0,
        egui::Color32::from_rgba_unmultiplied(12, 16, 24, 195),
    );
    p.rect_stroke(
        sq_rect,
        4.0,
        egui::Stroke::new(1.2_f32, egui::Color32::from_rgba_unmultiplied(110, 130, 160, 210)),
        egui::StrokeKind::Inside,
    );

    // Assi X e Z tenui al centro
    p.line_segment(
        [egui::pos2(center.x - half, center.y), egui::pos2(center.x + half, center.y)],
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgba_unmultiplied(180, 70, 70, 95)),
    );
    p.line_segment(
        [egui::pos2(center.x, center.y - half), egui::pos2(center.x, center.y + half)],
        egui::Stroke::new(0.8_f32, egui::Color32::from_rgba_unmultiplied(70, 135, 220, 95)),
    );

    // Etichette cardinali N / E / S / O
    let lbl_font = egui::FontId::proportional(10.5);
    p.text(
        egui::pos2(center.x, center.y - half - 4.0),
        egui::Align2::CENTER_BOTTOM,
        "N",
        lbl_font.clone(),
        egui::Color32::from_rgb(80, 175, 255),
    );
    p.text(
        egui::pos2(center.x, center.y + half + 4.0),
        egui::Align2::CENTER_TOP,
        "S",
        lbl_font.clone(),
        egui::Color32::from_rgb(175, 185, 200),
    );
    p.text(
        egui::pos2(center.x + half + 5.0, center.y),
        egui::Align2::LEFT_CENTER,
        "E",
        lbl_font.clone(),
        egui::Color32::from_rgb(235, 95, 95),
    );
    p.text(
        egui::pos2(center.x - half - 5.0, center.y),
        egui::Align2::RIGHT_CENTER,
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
    p.circle_stroke(
        center,
        half * (BARRIER_RADIUS / 50.0),
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(80, 215, 255, 130)),
    );

    // Posizione proporzionale sul piano (±50 m)
    let nx = (player.pos.x / 50.0).clamp(-1.0, 1.0);
    let nz = (player.pos.z / 50.0).clamp(-1.0, 1.0);
    let px = center.x + nx * half;
    let py = center.y + nz * half;

    // 4 tacchette verdi proporzionali sui lati del quadrato
    let tick = 5.5_f32;
    let tick_stroke = egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(65, 240, 155));
    p.line_segment(
        [egui::pos2(px, center.y - half - tick), egui::pos2(px, center.y - half + tick)],
        tick_stroke,
    );
    p.line_segment(
        [egui::pos2(px, center.y + half - tick), egui::pos2(px, center.y + half + tick)],
        tick_stroke,
    );
    p.line_segment(
        [egui::pos2(center.x + half - tick, py), egui::pos2(center.x + half + tick, py)],
        tick_stroke,
    );
    p.line_segment(
        [egui::pos2(center.x - half - tick, py), egui::pos2(center.x - half + tick, py)],
        tick_stroke,
    );

    // Posizione dei nemici (punti arancioni; gialli con cerchietto verde se agganciati)
    for enemy in enemies {
        let ex = center.x + (enemy.pos.x / 50.0).clamp(-1.0, 1.0) * half;
        let ey = center.y + (enemy.pos.z / 50.0).clamp(-1.0, 1.0) * half;
        let epos = egui::pos2(ex, ey);
        if enemy_locked {
            p.circle_stroke(
                epos,
                7.0,
                egui::Stroke::new(1.4_f32, egui::Color32::from_rgb(0, 240, 0)),
            );
            p.circle_filled(epos, 4.2, egui::Color32::from_rgb(255, 245, 50));
        } else {
            p.circle_filled(epos, 4.0, egui::Color32::from_rgb(255, 140, 20));
        }
    }

    // Crocetta verde sulla posizione di mira (senza linea del laser)
    let dot_pos = egui::pos2(px, py);
    let aim_pos = if let Some(wp) = crosshair_world_pos {
        egui::pos2(
            center.x + (wp.x / 50.0).clamp(-1.0, 1.0) * half,
            center.y + (wp.z / 50.0).clamp(-1.0, 1.0) * half,
        )
    } else if let Some((_, hit)) = ray_hit_dome(player.nose_base(), player.nose_dir()) {
        egui::pos2(
            center.x + (hit.x / 50.0).clamp(-1.0, 1.0) * half,
            center.y + (hit.z / 50.0).clamp(-1.0, 1.0) * half,
        )
    } else {
        let dir2d = egui::vec2(player.facing_yaw.sin(), -player.facing_yaw.cos());
        dot_pos + dir2d * (half * 0.90)
    };
    let cross_arm = 6.0_f32;
    let cross_stroke = egui::Stroke::new(1.8_f32, egui::Color32::from_rgb(0, 240, 0));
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

    // Personaggio al centro
    p.circle_filled(dot_pos, 3.8, egui::Color32::from_rgb(40, 215, 245));
}
