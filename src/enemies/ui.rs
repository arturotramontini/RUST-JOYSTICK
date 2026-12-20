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
    force_open: Option<bool>,
) -> bool {
    let mut regenerate_origins_clicked = false;
    egui::Frame::group(ui.style())
        .fill(crate::ui::hud_group_fill())
        .show(ui, |ui| {
            let hdr = format!("Gestione avversari ({} attivi)", active_enemies_count);
            egui::CollapsingHeader::new(
                egui::RichText::new(hdr)
                    .strong()
                    .color(egui::Color32::from_rgb(255, 185, 105)),
            )
            .id_salt("enemies_manager_box")
            .default_open(true)
            .open(force_open)
            .show(ui, |ui| {
                ui.checkbox(
                    &mut opts.show_turret_lines,
                    "Linea avversario → torretta (#80808080)",
                );
                ui.checkbox(
                    &mut opts.show_outside_dome,
                    "Mostra avversari fuori dalla cupola esterna",
                )
                .on_hover_text(
                    "Se disattivato, nasconde gli avversari (e i loro bagliori/propulsori) finché non entrano nella cupola esterna.",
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
                let all_none =
                    !opts.scout_enabled && !opts.striker_enabled && !opts.heavy_enabled;
                let all_enabled =
                    opts.scout_enabled && opts.striker_enabled && opts.heavy_enabled;
                let all_solids = all_enabled
                    && !opts.use_scout_mesh
                    && !opts.use_striker_mesh
                    && !opts.use_heavy_mesh;
                let all_meshes = all_enabled
                    && opts.use_scout_mesh
                    && opts.use_striker_mesh
                    && opts.use_heavy_mesh;
                ui.horizontal(|ui| {
                    ui.label("Aspetto:");
                    if ui
                        .selectable_label(all_none, "Nessuno")
                        .on_hover_text(
                            "Disabilita tutti i tipi di avversario (nessuno generato, visualizzato o conteggiato).",
                        )
                        .clicked()
                    {
                        opts.scout_enabled = false;
                        opts.striker_enabled = false;
                        opts.heavy_enabled = false;
                    }
                    if ui
                        .selectable_label(all_solids, "Solidi geometrici")
                        .on_hover_text(
                            "Abilita tutti gli avversari con i solidi geometrici originali (tronco di piramide, ottaedro, cubo).",
                        )
                        .clicked()
                    {
                        opts.scout_enabled = true;
                        opts.striker_enabled = true;
                        opts.heavy_enabled = true;
                        opts.use_scout_mesh = false;
                        opts.use_striker_mesh = false;
                        opts.use_heavy_mesh = false;
                    }
                    if ui
                        .selectable_label(all_meshes, "Mesh 3D")
                        .on_hover_text("Abilita tutti gli avversari con i modelli 3D texturizzati.")
                        .clicked()
                    {
                        opts.scout_enabled = true;
                        opts.striker_enabled = true;
                        opts.heavy_enabled = true;
                        opts.use_scout_mesh = true;
                        opts.use_striker_mesh = true;
                        opts.use_heavy_mesh = true;
                    }
                });

                let draw_enemy_mode_row = |ui: &mut egui::Ui,
                                           name: &str,
                                           solid_hint: &str,
                                           mesh_hint: &str,
                                           enabled: &mut bool,
                                           use_mesh: &mut bool,
                                           mesh_mh: &mut bool,
                                           scale_label: &str,
                                           scale: &mut f32,
                                           dome_traj_pct: &mut u8,
                                           dome_random_spline: &mut bool| {
                    ui.horizontal(|ui| {
                        ui.label(format!("{name}:"));
                        if ui
                            .selectable_label(!*enabled, "Nessuno")
                            .on_hover_text(format!(
                                "Non genera, non visualizza e non conteggia gli avversari di tipo {name}."
                            ))
                            .clicked()
                        {
                            *enabled = false;
                        }
                        if ui
                            .selectable_label(*enabled && !*use_mesh, "Solido")
                            .on_hover_text(solid_hint)
                            .clicked()
                        {
                            *enabled = true;
                            *use_mesh = false;
                        }
                        if ui
                            .selectable_label(*enabled && *use_mesh && !*mesh_mh, "Mesh Basso")
                            .on_hover_text(format!("{mesh_hint} (dettaglio basso)"))
                            .clicked()
                        {
                            *enabled = true;
                            *use_mesh = true;
                            *mesh_mh = false;
                        }
                        if ui
                            .selectable_label(*enabled && *use_mesh && *mesh_mh, "Mesh MH")
                            .on_hover_text(format!("{mesh_hint}_MH (dettaglio medio-alto)"))
                            .clicked()
                        {
                            *enabled = true;
                            *use_mesh = true;
                            *mesh_mh = true;
                        }
                    });
                    if *enabled && *use_mesh {
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label(scale_label);
                            ui.add(
                                egui::Slider::new(scale, 0.25..=3.0)
                                    .fixed_decimals(2)
                                    .suffix("x"),
                            );
                        });
                    }
                    if *enabled {
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.label("Traiettoria cupola:");
                            ui.add(egui::Slider::new(dome_traj_pct, 0..=100).suffix("%"))
                                .on_hover_text(
                                    "0% = traiettoria dritta verso la torretta; 100% = ampiezza spline completa + movimento in circolo.",
                                );
                        });
                        ui.horizontal(|ui| {
                            ui.add_space(12.0);
                            ui.checkbox(
                                dome_random_spline,
                                "Spline casuale in cupola (prioritaria)",
                            )
                            .on_hover_text(
                                "Prioritaria sulla traiettoria standard in cupola: sceglie 3 punti 3D casuali nella cupola, li percorre lungo una spline fluida a velocità variabile e ripete il ciclo in prossimità del 3° punto.",
                            );
                        });
                    }
                };

                draw_enemy_mode_row(
                    ui,
                    "Sonda",
                    "Solido geometrico originale: tronco di piramide",
                    "sonda_aliena",
                    &mut opts.scout_enabled,
                    &mut opts.use_scout_mesh,
                    &mut opts.scout_mesh_mh,
                    "Scala Sonda:",
                    &mut opts.scout_mesh_scale,
                    &mut opts.scout_dome_trajectory_pct,
                    &mut opts.scout_dome_random_spline,
                );
                draw_enemy_mode_row(
                    ui,
                    "Caccia",
                    "Solido geometrico originale: ottaedro",
                    "caccia_alieno",
                    &mut opts.striker_enabled,
                    &mut opts.use_striker_mesh,
                    &mut opts.striker_mesh_mh,
                    "Scala Caccia:",
                    &mut opts.striker_mesh_scale,
                    &mut opts.striker_dome_trajectory_pct,
                    &mut opts.striker_dome_random_spline,
                );
                draw_enemy_mode_row(
                    ui,
                    "Corazzato",
                    "Solido geometrico originale: cubo",
                    "corazzato_alieno",
                    &mut opts.heavy_enabled,
                    &mut opts.use_heavy_mesh,
                    &mut opts.heavy_mesh_mh,
                    "Scala Corazzato:",
                    &mut opts.heavy_mesh_scale,
                    &mut opts.heavy_dome_trajectory_pct,
                    &mut opts.heavy_dome_random_spline,
                );
                ui.separator();
                ui.checkbox(
                    &mut opts.striker_gunfire_enabled,
                    "Mitragliamento Caccia (doppie mitragliatrici)",
                )
                .on_hover_text(
                    "I Caccia sparano saltuariamente raffiche visive dalle due mitragliatrici laterali lungo la propria direzione di volo.",
                );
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
