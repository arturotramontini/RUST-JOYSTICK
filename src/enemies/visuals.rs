use std::collections::VecDeque;

use glam::Vec3;

use crate::enemies::toxic_trails::{MAX_TOXIC_FILL_VERTICES, MAX_TOXIC_LINE_VERTICES};
use crate::enemies::EnemyOptions;
use crate::geometry::LineVertex;
use crate::state::{Enemy, EnemyKind};

/// Capacità del vertex buffer linee dedicato alla gestione avversari.
pub const MAX_ENEMY_LINE_VERTICES: usize = 2048;

/// Colore RGBA `#80808080` per la linea da ciascun avversario verso la torretta.
pub const ENEMY_TURRET_LINE_COLOR: [f32; 4] = [
    128.0 / 255.0,
    128.0 / 255.0,
    128.0 / 255.0,
    128.0 / 255.0,
];

/// Aggiunge al buffer linee un segmento `#80808080` da ogni avversario attivo verso la torretta.
pub fn append_enemy_turret_lines(
    enemies: &[Enemy],
    turret_center: Vec3,
    opts: &EnemyOptions,
    out_verts: &mut Vec<LineVertex>,
) {
    if !opts.show_turret_lines {
        return;
    }

    let target = turret_center.to_array();
    for enemy in enemies {
        if !enemy.is_inside_dome() {
            continue;
        }
        if out_verts.len() + 2 > MAX_ENEMY_LINE_VERTICES {
            break;
        }

        out_verts.push(LineVertex {
            world_pos: enemy.pos.to_array(),
            color: ENEMY_TURRET_LINE_COLOR,
        });
        out_verts.push(LineVertex {
            world_pos: target,
            color: ENEMY_TURRET_LINE_COLOR,
        });
    }
}

/// Aggiunge un getto reattore 3D multistrato (disco incandescente + nucleo bianco-ciano + piuma afterburner)
/// uscente da un singolo ugello posteriore del Caccia.
#[allow(clippy::too_many_arguments)]
fn append_single_thruster_plume(
    nozzle_pos: Vec3,
    right: Vec3,
    up: Vec3,
    back: Vec3,
    nozzle_radius: f32,
    flame_len: f32,
    intensity: f32,
    fill_verts: &mut Vec<LineVertex>,
) {
    const SIDES: usize = 8;
    // 8 tris disco + 8 tris nucleo + 16 tris tronco + 8 tris punta = 40 tris = 120 vertici
    if fill_verts.len() + SIDES * 15 > MAX_TOXIC_FILL_VERTICES {
        return;
    }

    let mut ring_dirs = [Vec3::ZERO; SIDES];
    for (i, d) in ring_dirs.iter_mut().enumerate() {
        let a = (i as f32 / SIDES as f32) * std::f32::consts::TAU;
        *d = right * a.cos() + up * a.sin();
    }

    let a_core = (0.94 * intensity).clamp(0.0, 0.96);
    let a_outer = (0.62 * intensity).clamp(0.0, 0.72);
    let a_mid = (0.42 * intensity).clamp(0.0, 0.52);

    let core_base_col = [1.0, 0.97, 0.88, a_core];
    let core_tip_col = [0.48, 0.88, 1.0, 0.0];
    let disc_rim_col = [0.35, 0.82, 1.0, a_outer * 0.65];

    let outer_base_col = [0.30, 0.80, 1.0, a_outer];
    let outer_mid_col = [1.0, 0.58, 0.16, a_mid];
    let outer_tip_col = [1.0, 0.22, 0.04, 0.0];

    let r_core = nozzle_radius * 0.68;
    let r_outer0 = nozzle_radius * 1.08;
    let r_outer1 = nozzle_radius * 0.74;

    let core_tip = nozzle_pos + back * (flame_len * 0.64);
    let mid_center = nozzle_pos + back * (flame_len * 0.38);
    let outer_tip = nozzle_pos + back * flame_len;

    let mut push_tri = |p0: Vec3, c0: [f32; 4], p1: Vec3, c1: [f32; 4], p2: Vec3, c2: [f32; 4]| {
        fill_verts.push(LineVertex {
            world_pos: p0.to_array(),
            color: c0,
        });
        fill_verts.push(LineVertex {
            world_pos: p1.to_array(),
            color: c1,
        });
        fill_verts.push(LineVertex {
            world_pos: p2.to_array(),
            color: c2,
        });
    };

    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let di = ring_dirs[i];
        let dj = ring_dirs[j];

        // 1. Disco caldo bocca ugello
        let c0 = nozzle_pos + di * r_core;
        let c1 = nozzle_pos + dj * r_core;
        push_tri(nozzle_pos, core_base_col, c0, disc_rim_col, c1, disc_rim_col);

        // 2. Cono interno incandescente
        push_tri(c0, core_base_col, c1, core_base_col, core_tip, core_tip_col);

        // 3. Piuma esterna a due stadi (azzurro-ciano -> onda d'urto ambra -> punta sfumata)
        let o0_i = nozzle_pos + di * r_outer0;
        let o0_j = nozzle_pos + dj * r_outer0;
        let o1_i = mid_center + di * r_outer1;
        let o1_j = mid_center + dj * r_outer1;

        push_tri(o0_i, outer_base_col, o0_j, outer_base_col, o1_j, outer_mid_col);
        push_tri(o0_i, outer_base_col, o1_j, outer_mid_col, o1_i, outer_mid_col);
        push_tri(o1_i, outer_mid_col, o1_j, outer_mid_col, outer_tip, outer_tip_col);
    }
}

/// Disegna le fiamme dei reattori posteriori per i soli Caccia (`EnemyKind::Striker`)
/// quando i propulsori sono accesi (raffiche casuali o scatti evasivi).
pub fn append_striker_thrusters(
    enemies: &[Enemy],
    opts: &EnemyOptions,
    fill_verts: &mut Vec<LineVertex>,
) {
    for enemy in enemies {
        if enemy.kind != EnemyKind::Striker || enemy.thruster_intensity <= 0.02 {
            continue;
        }
        if !opts.show_outside_dome && !enemy.is_inside_dome() {
            continue;
        }
        let (right, up, forward) = enemy.local_basis();
        let back = -forward;
        let intensity = enemy.thruster_intensity.clamp(0.0, 1.0);
        let flicker =
            0.88 + 0.12 * enemy.thruster_phase.sin() + 0.06 * (enemy.thruster_phase * 2.31).cos();

        if opts.use_striker_mesh {
            let scale = enemy.radius * opts.striker_mesh_scale.clamp(0.25, 3.0);
            let (nozzle_x, nozzle_y, nozzle_z, nozzle_r, base_len) = if opts.striker_mesh_mh {
                (0.21_f32, 0.08_f32, 1.19_f32, 0.120_f32, 1.24_f32)
            } else {
                (0.22_f32, 0.08_f32, 1.07_f32, 0.115_f32, 1.16_f32)
            };
            let r_noz = nozzle_r * scale;
            let flame_len = base_len * scale * (0.45 + 0.65 * intensity) * flicker;

            for sign in [-1.0_f32, 1.0_f32] {
                let noz_pos = enemy.pos
                    + (right * (sign * nozzle_x) + up * nozzle_y + back * nozzle_z) * scale;
                append_single_thruster_plume(
                    noz_pos,
                    right,
                    up,
                    back,
                    r_noz,
                    flame_len,
                    intensity,
                    fill_verts,
                );
            }
        } else {
            let noz_pos = enemy.pos + back * (enemy.radius * 0.85);
            let r_noz = enemy.radius * 0.28;
            let flame_len = enemy.radius * 1.65 * (0.45 + 0.65 * intensity) * flicker;
            append_single_thruster_plume(
                noz_pos,
                right,
                up,
                back,
                r_noz,
                flame_len,
                intensity,
                fill_verts,
            );
        }
    }
}

/// Aggiunge lo scarico dei sei ugelli posteriori della Corazzata, anche per la variante MH.
pub fn append_heavy_thrusters(
    enemies: &[Enemy],
    opts: &EnemyOptions,
    fill_verts: &mut Vec<LineVertex>,
) {
    for enemy in enemies {
        if enemy.kind != EnemyKind::Heavy || enemy.thruster_intensity <= 0.02 {
            continue;
        }
        if !opts.show_outside_dome && !enemy.is_inside_dome() {
            continue;
        }

        let (right, up, forward) = enemy.local_basis();
        let back = -forward;
        let intensity = enemy.thruster_intensity.clamp(0.0, 1.0);
        let flicker = 0.91 + 0.09 * enemy.thruster_phase.sin();
        let (scale, nozzle_z, nozzle_radius, base_len) = if opts.use_heavy_mesh {
            let scale = enemy.radius * opts.heavy_mesh_scale.clamp(0.25, 3.0);
            (
                scale,
                if opts.heavy_mesh_mh { 2.16 } else { 1.99 },
                if opts.heavy_mesh_mh { 0.105 } else { 0.095 },
                if opts.heavy_mesh_mh { 1.22 } else { 1.12 },
            )
        } else {
            (enemy.radius, 0.85, 0.16, 1.45)
        };
        let nozzle_layout = [
            (-0.46_f32, 0.0_f32),
            (-0.20, 0.30),
            (0.20, 0.30),
            (-0.20, -0.30),
            (0.20, -0.30),
            (0.46, 0.0),
        ];
        for (x, y) in nozzle_layout {
            let nozzle_pos = enemy.pos + (right * x + up * y + back * nozzle_z) * scale;
            append_single_thruster_plume(
                nozzle_pos,
                right,
                up,
                back,
                nozzle_radius * scale,
                base_len * scale * (0.72 + 0.38 * intensity) * flicker,
                intensity,
                fill_verts,
            );
        }
    }
}

/// Disegna un piccolo bagliore/puntino luminoso per gli avversari lontani nello spazio profondo
/// (`dist > 125 m` dalla camera), così risultano chiaramente visibili in arrivo da ~500..920 m
/// e sfumano dolcemente man mano che la mesh 3D diventa ben leggibile vicino alla cupola.
pub fn append_distant_enemy_glints(
    enemies: &[Enemy],
    eye: Vec3,
    fill_verts: &mut Vec<LineVertex>,
) {
    const SIDES: usize = 6;
    for enemy in enemies {
        if enemy.is_inside_dome() {
            continue;
        }
        let to_cam = eye - enemy.pos;
        let dist = to_cam.length();
        if dist < 115.0 {
            continue;
        }
        if fill_verts.len() + SIDES * 3 > MAX_TOXIC_FILL_VERTICES {
            break;
        }
        let fwd = to_cam / dist;
        let up_ref = if fwd.y.abs() > 0.94 { Vec3::Z } else { Vec3::Y };
        let right = up_ref.cross(fwd).normalize_or_zero();
        let up = fwd.cross(right).normalize_or_zero();

        // Entra dolcemente tra 115 m e 230 m; si attenua oltre 920 m prima della scomparsa
        let fade_in = ((dist - 115.0) / 115.0).clamp(0.0, 1.0);
        let fade_out = 1.0 - ((dist - 900.0) / 160.0).clamp(0.0, 1.0);
        let alpha = (fade_in * fade_out * 0.82).clamp(0.0, 0.85);
        if alpha <= 0.02 {
            continue;
        }

        let base_rgb = enemy.kind.primary_color();
        // Nucleo bianco-tinta molto leggibile come "puntino" tra le stelle
        let center_col = [
            (0.65 + 0.35 * base_rgb[0]).min(1.0),
            (0.65 + 0.35 * base_rgb[1]).min(1.0),
            (0.65 + 0.35 * base_rgb[2]).min(1.0),
            alpha,
        ];
        let rim_col = [base_rgb[0], base_rgb[1], base_rgb[2], 0.0];
        let rad = (dist * 0.0046).clamp(0.65, 4.6);

        for i in 0..SIDES {
            let a0 = (i as f32 / SIDES as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / SIDES as f32) * std::f32::consts::TAU;
            let p0 = enemy.pos + (right * a0.cos() + up * a0.sin()) * rad;
            let p1 = enemy.pos + (right * a1.cos() + up * a1.sin()) * rad;
            fill_verts.push(LineVertex {
                world_pos: enemy.pos.to_array(),
                color: center_col,
            });
            fill_verts.push(LineVertex {
                world_pos: p0.to_array(),
                color: rim_col,
            });
            fill_verts.push(LineVertex {
                world_pos: p1.to_array(),
                color: rim_col,
            });
        }
    }
}

struct EnemyTrajectory {
    enemy_id: u64,
    kind: EnemyKind,
    points: VecDeque<Vec3>,
}

/// Registra e disegna l'ultimo tratto di traiettoria percorsa dagli avversari
/// (attivabile indipendentemente per Sonde, Caccia e Corazzati).
pub struct HeavyTrailsState {
    trails: Vec<EnemyTrajectory>,
}

impl HeavyTrailsState {
    pub fn new() -> Self {
        Self { trails: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.trails.clear();
    }

    pub fn update(&mut self, enemies: &[Enemy], opts: &EnemyOptions) {
        self.trails
            .retain(|t| enemies.iter().any(|e| e.id == t.enemy_id));

        for enemy in enemies {
            let (_right, _up, forward) = enemy.local_basis();
            let tail_off = match enemy.kind {
                EnemyKind::Scout => {
                    if opts.use_scout_mesh {
                        0.82 * enemy.radius * opts.scout_mesh_scale.clamp(0.25, 3.0)
                    } else {
                        enemy.radius * 0.90
                    }
                }
                EnemyKind::Striker => {
                    if opts.use_striker_mesh {
                        1.05 * enemy.radius * opts.striker_mesh_scale.clamp(0.25, 3.0)
                    } else {
                        enemy.radius * 0.85
                    }
                }
                EnemyKind::Heavy => {
                    if opts.use_heavy_mesh {
                        2.05 * enemy.radius * opts.heavy_mesh_scale.clamp(0.25, 3.0)
                    } else {
                        enemy.radius * 0.85
                    }
                }
            };
            let anchor = enemy.pos - forward * tail_off;

            let dist = enemy.pos.length();
            let deep_t = ((dist - 45.0) / 260.0).clamp(0.0, 1.0);
            let (base_len, deep_extra) = match enemy.kind {
                EnemyKind::Scout => (15.0_f32, 85.0_f32),
                EnemyKind::Striker => (19.0_f32, 105.0_f32),
                EnemyKind::Heavy => (26.0_f32, 130.0_f32),
            };
            let max_len = base_len + deep_t * deep_extra;
            let min_step = 0.35 + deep_t * 2.0;

            let entry = if let Some(existing) =
                self.trails.iter_mut().find(|t| t.enemy_id == enemy.id)
            {
                existing.kind = enemy.kind;
                existing
            } else {
                let mut pts = VecDeque::with_capacity(80);
                pts.push_front(anchor);
                self.trails.push(EnemyTrajectory {
                    enemy_id: enemy.id,
                    kind: enemy.kind,
                    points: pts,
                });
                self.trails.last_mut().unwrap()
            };

            if entry.points.is_empty() {
                entry.points.push_front(anchor);
            } else if entry.points.len() == 1 {
                if (anchor - entry.points[0]).length() > 0.05 {
                    entry.points.push_front(anchor);
                }
            } else {
                entry.points[0] = anchor;
                if (anchor - entry.points[1]).length() >= min_step {
                    entry.points.push_front(anchor);
                }
            }

            let mut acc = 0.0_f32;
            for i in 1..entry.points.len() {
                let prev = entry.points[i - 1];
                let curr = entry.points[i];
                let seg = (curr - prev).length();
                if acc + seg >= max_len {
                    let rem = (max_len - acc).max(0.0);
                    let t = if seg > 1e-5 {
                        (rem / seg).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    entry.points[i] = prev.lerp(curr, t);
                    entry.points.truncate(i + 1);
                    break;
                }
                acc += seg;
            }
            if entry.points.len() > 110 {
                entry.points.truncate(110);
            }
        }
    }

    /// Aggiunge la polilinea sfumata dell'ultimo tratto di traiettoria per le categorie abilitate.
    pub fn append_geometry(&self, opts: &EnemyOptions, line_verts: &mut Vec<LineVertex>) {
        if !(opts.show_scout_trajectory
            || opts.show_striker_trajectory
            || opts.show_heavy_trajectory)
            || self.trails.is_empty()
        {
            return;
        }
        for trail in &self.trails {
            let enabled = match trail.kind {
                EnemyKind::Scout => opts.show_scout_trajectory,
                EnemyKind::Striker => opts.show_striker_trajectory,
                EnemyKind::Heavy => opts.show_heavy_trajectory,
            };
            if !enabled {
                continue;
            }
            let n = trail.points.len();
            if n < 2 {
                continue;
            }
            let mut total_len = 0.0_f32;
            for i in 1..n {
                total_len += (trail.points[i] - trail.points[i - 1]).length();
            }
            if total_len < 0.1 {
                continue;
            }
            let (head_rgb, tail_rgb) = match trail.kind {
                EnemyKind::Scout => ([1.00, 0.62, 0.18], [0.82, 0.28, 0.04]),
                EnemyKind::Striker => ([0.98, 0.44, 0.96], [0.52, 0.18, 0.88]),
                EnemyKind::Heavy => ([0.46, 0.82, 1.00], [0.20, 0.48, 1.00]),
            };
            let mut acc = 0.0_f32;
            let mut u0 = 0.0_f32;
            for i in 0..(n - 1) {
                if line_verts.len() + 2 > MAX_TOXIC_LINE_VERTICES {
                    return;
                }
                let seg = (trail.points[i + 1] - trail.points[i]).length();
                acc += seg;
                let u1 = (acc / total_len).clamp(0.0, 1.0);
                let a0 = (1.0 - u0).powf(1.35) * 0.86;
                let a1 = (1.0 - u1).powf(1.35) * 0.86;
                let col0 = [
                    head_rgb[0] + (tail_rgb[0] - head_rgb[0]) * u0,
                    head_rgb[1] + (tail_rgb[1] - head_rgb[1]) * u0,
                    head_rgb[2] + (tail_rgb[2] - head_rgb[2]) * u0,
                    a0,
                ];
                let col1 = [
                    head_rgb[0] + (tail_rgb[0] - head_rgb[0]) * u1,
                    head_rgb[1] + (tail_rgb[1] - head_rgb[1]) * u1,
                    head_rgb[2] + (tail_rgb[2] - head_rgb[2]) * u1,
                    a1,
                ];
                line_verts.push(LineVertex {
                    world_pos: trail.points[i].to_array(),
                    color: col0,
                });
                line_verts.push(LineVertex {
                    world_pos: trail.points[i + 1].to_array(),
                    color: col1,
                });
                u0 = u1;
            }
        }
    }
}

/// Disegna un simbolo ben visibile ("portale / radiofaro stellare") sui 1..=3 punti di generazione
/// avversari nello spazio profondo, scalato con la distanza così risulta sempre nitido anche
/// con lo zoom ampio sulla zona più larga.
pub fn append_spawn_origin_markers(
    opts: &EnemyOptions,
    eye: Vec3,
    time_s: f32,
    fill_verts: &mut Vec<LineVertex>,
    line_verts: &mut Vec<LineVertex>,
) {
    if !opts.use_spawn_origins || opts.spawn_origins.is_empty() {
        return;
    }
    const SIDES: usize = 16;
    for (idx, &raw_pos) in opts.spawn_origins.iter().take(1).enumerate() {
        let pos = Vec3::from_array(raw_pos);
        let to_cam = eye - pos;
        let dist = to_cam.length();
        if dist < 20.0 {
            continue;
        }
        let fwd = to_cam / dist;
        let up_ref = if fwd.y.abs() > 0.94 { Vec3::Z } else { Vec3::Y };
        let right = up_ref.cross(fwd).normalize_or_zero();
        let up = fwd.cross(right).normalize_or_zero();

        let phase = time_s * 2.4 + (idx as f32) * 2.1;
        let pulse = 0.90 + 0.10 * phase.sin();
        let spin = time_s * 0.55 * if idx % 2 == 0 { 1.0 } else { -1.0 };
        // Dimensione compatta (ridotta 5× rispetto a prima: ~0.72% della distanza)
        let rad = (dist * 0.0072 * pulse).clamp(2.4, 10.4);

        // 1. Nucleo luminoso caldo + alone ciano-viola morbido
        if fill_verts.len() + SIDES * 6 <= MAX_TOXIC_FILL_VERTICES {
            let core_center = [1.0, 0.96, 0.78, 0.92 * pulse];
            let core_rim = [0.25, 0.92, 1.0, 0.0];
            let halo_center = [0.35, 0.85, 1.0, 0.48 * pulse];
            let halo_rim = [0.65, 0.25, 1.0, 0.0];
            let core_r = rad * 0.44;
            for i in 0..SIDES {
                let a0 = (i as f32 / SIDES as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / SIDES as f32) * std::f32::consts::TAU;
                let d0 = right * a0.cos() + up * a0.sin();
                let d1 = right * a1.cos() + up * a1.sin();

                // Alone esterno
                fill_verts.push(LineVertex { world_pos: pos.to_array(), color: halo_center });
                fill_verts.push(LineVertex { world_pos: (pos + d0 * rad).to_array(), color: halo_rim });
                fill_verts.push(LineVertex { world_pos: (pos + d1 * rad).to_array(), color: halo_rim });

                // Nucleo brillante interno
                fill_verts.push(LineVertex { world_pos: pos.to_array(), color: core_center });
                fill_verts.push(LineVertex { world_pos: (pos + d0 * core_r).to_array(), color: core_rim });
                fill_verts.push(LineVertex { world_pos: (pos + d1 * core_r).to_array(), color: core_rim });
            }
        }

        // 2. Doppio anello nitido + rombo rotante + 4 punte mirino sporgenti (simbolo radiofaro ben riconoscibile)
        let needed_lines = (SIDES * 2 + 4 + 4) * 2;
        if line_verts.len() + needed_lines <= MAX_TOXIC_LINE_VERTICES {
            let outer_ring_col = [0.32, 0.96, 1.0, 0.95];
            let inner_ring_col = [1.0, 0.84, 0.28, 0.92];
            let spike_col = [1.0, 0.95, 0.72, 0.95];

            let r_out = rad * 0.88;
            let r_mid = rad * 0.56;
            for i in 0..SIDES {
                let a0 = spin + (i as f32 / SIDES as f32) * std::f32::consts::TAU;
                let a1 = spin + ((i + 1) as f32 / SIDES as f32) * std::f32::consts::TAU;
                let d0 = right * a0.cos() + up * a0.sin();
                let d1 = right * a1.cos() + up * a1.sin();
                line_verts.push(LineVertex { world_pos: (pos + d0 * r_out).to_array(), color: outer_ring_col });
                line_verts.push(LineVertex { world_pos: (pos + d1 * r_out).to_array(), color: outer_ring_col });

                line_verts.push(LineVertex { world_pos: (pos + d0 * r_mid).to_array(), color: inner_ring_col });
                line_verts.push(LineVertex { world_pos: (pos + d1 * r_mid).to_array(), color: inner_ring_col });
            }
            // Rombo rotante interno
            let r_dia = rad * 0.36;
            for i in 0..4 {
                let a0 = -spin * 1.4 + (i as f32) * std::f32::consts::FRAC_PI_2;
                let a1 = -spin * 1.4 + ((i + 1) as f32) * std::f32::consts::FRAC_PI_2;
                let p0 = pos + (right * a0.cos() + up * a0.sin()) * r_dia;
                let p1 = pos + (right * a1.cos() + up * a1.sin()) * r_dia;
                line_verts.push(LineVertex { world_pos: p0.to_array(), color: spike_col });
                line_verts.push(LineVertex { world_pos: p1.to_array(), color: spike_col });
            }
            // 4 punte cardinali sporgenti per renderlo inconfondibile da lontano
            let r_spike_in = rad * 0.62;
            let r_spike_out = rad * 1.42;
            for i in 0..4 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_2;
                let d = right * a.cos() + up * a.sin();
                line_verts.push(LineVertex {
                    world_pos: (pos + d * r_spike_in).to_array(),
                    color: spike_col,
                });
                line_verts.push(LineVertex {
                    world_pos: (pos + d * r_spike_out).to_array(),
                    color: outer_ring_col,
                });
            }
        }
    }
}
