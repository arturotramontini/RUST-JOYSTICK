use crate::enemies::EnemyOptions;

fn cardinal_label(pos: [f32; 3]) -> &'static str {
    // Convenzione mondo: Nord = -Z, Est = +X
    let deg = pos[0].atan2(-pos[2]).to_degrees().rem_euclid(360.0);
    let idx = (((deg + 22.5) / 45.0).floor() as usize) % 8;
    ["N", "NE", "E", "SE", "S", "SO", "O", "NO"][idx]
}

/// Riquadro `egui` minimizzabile per le opzioni dedicate alla gestione degli avversari.
/// Restituisce `true` se l'utente ha cliccato il pulsante per rigenerare i 1..=3 punti di partenza.
pub fn draw_enemies_panel(
    ui: &mut egui::Ui,
    opts: &mut EnemyOptions,
    active_enemies_count: usize,
    active_striker_trails_count: usize,
    active_toxic_trails_count: usize,
    armed_toxic_carriers_count: usize,
) -> bool {
    let mut regenerate_origins_clicked = false;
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
                ui.label("Ultimo tratto traiettoria:");
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.checkbox(&mut opts.show_scout_trajectory, "Sonde");
                    ui.checkbox(&mut opts.show_striker_trajectory, "Caccia");
                    ui.checkbox(&mut opts.show_heavy_trajectory, "Corazzati");
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut opts.use_spawn_origins, "Origine fissa");
                    if ui
                        .button("Definisci origine")
                        .on_hover_text(
                            "Estrae a caso 1 punto nello spazio profondo, sempre visibile alla massima ampiezza di visione, da cui partiranno tutti gli avversari.",
                        )
                        .clicked()
                    {
                        regenerate_origins_clicked = true;
                    }
                });
                if opts.use_spawn_origins && !opts.spawn_origins.is_empty() {
                    let p = opts.spawn_origins[0];
                    let dist = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
                    let hem = if p[1] < 0.0 { "↓" } else { "↑" };
                    let label = format!("  Origine attiva: {}{} {:.0}m", cardinal_label(p), hem, dist);
                    ui.label(
                        egui::RichText::new(label)
                            .small()
                            .color(egui::Color32::from_rgb(135, 220, 255)),
                    );
                }
                ui.separator();
                let scout_label = if opts.scout_mesh_mh {
                    "Sonda: mesh 3D (sonda_aliena_MH)"
                } else {
                    "Sonda: mesh 3D (sonda_aliena)"
                };
                ui.checkbox(&mut opts.use_scout_mesh, scout_label);
                ui.add_enabled_ui(opts.use_scout_mesh, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Dettaglio:");
                        ui.selectable_value(&mut opts.scout_mesh_mh, false, "Basso");
                        ui.selectable_value(&mut opts.scout_mesh_mh, true, "Medio-Alto (MH)");
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Scala Sonda:");
                        ui.add(
                            egui::Slider::new(&mut opts.scout_mesh_scale, 0.25..=3.0)
                                .fixed_decimals(2)
                                .suffix("x"),
                        );
                    });
                });

                let striker_label = if opts.striker_mesh_mh {
                    "Caccia: mesh 3D (caccia_alieno_MH)"
                } else {
                    "Caccia: mesh 3D (caccia_alieno)"
                };
                ui.checkbox(&mut opts.use_striker_mesh, striker_label);
                ui.add_enabled_ui(opts.use_striker_mesh, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Dettaglio:");
                        ui.selectable_value(&mut opts.striker_mesh_mh, false, "Basso");
                        ui.selectable_value(&mut opts.striker_mesh_mh, true, "Medio-Alto (MH)");
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Scala Caccia:");
                        ui.add(
                            egui::Slider::new(&mut opts.striker_mesh_scale, 0.25..=3.0)
                                .fixed_decimals(2)
                                .suffix("x"),
                        );
                    });
                });

                let heavy_label = if opts.heavy_mesh_mh {
                    "Corazzato: mesh 3D (corazzato_alieno_MH)"
                } else {
                    "Corazzato: mesh 3D (corazzato_alieno)"
                };
                ui.checkbox(&mut opts.use_heavy_mesh, heavy_label);
                ui.add_enabled_ui(opts.use_heavy_mesh, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Dettaglio:");
                        ui.selectable_value(&mut opts.heavy_mesh_mh, false, "Basso");
                        ui.selectable_value(&mut opts.heavy_mesh_mh, true, "Medio-Alto (MH)");
                    });
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Scala Corazzato:");
                        ui.add(
                            egui::Slider::new(&mut opts.heavy_mesh_scale, 0.25..=3.0)
                                .fixed_decimals(2)
                                .suffix("x"),
                        );
                    });
                });
                ui.separator();
                ui.checkbox(
                    &mut opts.striker_trails_enabled,
                    "Scie Caccia (~3× lunghezza)",
                );
                ui.add_enabled_ui(opts.striker_trails_enabled, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label("Max Caccia (1–5):");
                        ui.add(
                            egui::DragValue::new(&mut opts.striker_trails_max_emitters)
                                .range(1..=5)
                                .speed(0.1),
                        );
                        ui.label(
                            egui::RichText::new(format!("({} attive)", active_striker_trails_count))
                                .small()
                                .color(egui::Color32::from_rgb(224, 128, 255)),
                        );
                    });
                });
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
    regenerate_origins_clicked
}
