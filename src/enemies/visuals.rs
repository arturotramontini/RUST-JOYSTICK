use glam::Vec3;

use crate::enemies::toxic_trails::MAX_TOXIC_FILL_VERTICES;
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
