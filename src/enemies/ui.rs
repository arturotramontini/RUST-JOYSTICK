use crate::enemies::EnemyOptions;

/// Riquadro `egui` minimizzabile per le opzioni dedicate alla gestione degli avversari.
pub fn draw_enemies_panel(
    ui: &mut egui::Ui,
    opts: &mut EnemyOptions,
    active_enemies_count: usize,
    active_toxic_trails_count: usize,
    armed_toxic_carriers_count: usize,
) {
    egui::Frame::group(ui.style())
        .fill(egui::Color32::from_rgb(20, 24, 33))
        .show(ui, |ui| {
            let hdr = format!("Gestione avversari ({} attivi)", active_enemies_count);
            egui::CollapsingHeader::new(
                egui::RichText::new(hdr)
                    .strong()
                    .color(egui::Color32::from_rgb(255, 185, 105)),
            )
            .id_salt("enemies_manager_box")
            .default_open(true)
            .show(ui, |ui| {
                ui.checkbox(
                    &mut opts.show_turret_lines,
                    "Linea avversario → torretta (#80808080)",
                );
                ui.separator();
                ui.checkbox(
                    &mut opts.toxic_trails_enabled,
                    "Scie tossiche (arma Corazzati)",
                );
                ui.add_enabled_ui(opts.toxic_trails_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Max Corazzati (1–5):");
                        ui.add(
                            egui::DragValue::new(&mut opts.toxic_trails_max_emitters)
                                .range(1..=5)
                                .speed(0.1),
                        );
                        ui.label(
                            egui::RichText::new(format!(
                                "({} scie, {} pronti)",
                                active_toxic_trails_count, armed_toxic_carriers_count
                            ))
                            .small()
                            .color(egui::Color32::from_rgb(176, 212, 24)),
                        );
                    });
                });
            });
        });
}
