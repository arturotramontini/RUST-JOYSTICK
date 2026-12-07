use glam::Vec3;

use crate::enemies::EnemyOptions;
use crate::geometry::LineVertex;
use crate::state::Enemy;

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
