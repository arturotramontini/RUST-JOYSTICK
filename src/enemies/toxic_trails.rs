use std::collections::HashMap;

use glam::Vec3;

use crate::enemies::EnemyOptions;
use crate::geometry::LineVertex;
use crate::state::{Enemy, EnemyKind, SimpleRng, DOME_RADIUS_XZ};

/// Capacità del buffer triangoli per le nubi tossiche (scie chimiche degli avversari).
pub const MAX_TOXIC_FILL_VERTICES: usize = 12_288;

/// Capacità del buffer linee per filamenti curvilinei di ragnatela tossica e spore/insetti nelle scie.
pub const MAX_TOXIC_LINE_VERTICES: usize = 16_384;

/// Colore base della Corazzata designata/attiva per emettere la scia tossica (giallo-verde acido).
pub const TOXIC_CARRIER_BASE_COLOR: [f32; 4] = [0.66, 0.80, 0.08, 1.0];

/// Colore della Corazzata portatrice quando intercettata nel cono.
pub const TOXIC_CARRIER_CAPTURED_COLOR: [f32; 4] = [0.78, 0.92, 0.14, 1.0];

/// Colore della Corazzata portatrice quando bersaglio primario.
pub const TOXIC_CARRIER_PRIMARY_COLOR: [f32; 4] = [0.88, 1.00, 0.22, 1.0];

/// Colore minimappa / filo a piombo base della Corazzata portatrice di scia tossica.
pub const TOXIC_CARRIER_MINIMAP_RGB: (u8, u8, u8) = (176, 212, 24);

const MAX_NODES_PER_TRAIL: usize = 48;
const GROUND_Y: f32 = 0.055;

/// Colore minimappa evidenziato della Corazzata portatrice quando nel cono / primaria.
pub fn toxic_carrier_minimap_captured_rgb(is_primary: bool) -> (u8, u8, u8) {
    if is_primary {
        (224, 255, 56)
    } else {
        (202, 236, 38)
    }
}

/// Singolo tratto/sbuffo di una scia tossica rilasciata da un Corazzato.
pub struct ToxicTrailNode {
    pub pos: Vec3,
    pub radius: f32,
    pub expand_rate: f32,
    pub max_radius: f32,
    pub fall_speed: f32,
    pub drift_xz: Vec3,
    pub phase: f32,
    pub tint_kind: u8,
    pub age: f32,
    pub grounded: bool,
    pub grounded_age: f32,
}

/// Scia tossica emessa da un singolo avversario grande (`EnemyKind::Heavy`).
pub struct ToxicTrail {
    pub emitter_id: Option<u64>,
    pub emit_time_left: f32,
    pub next_node_timer: f32,
    pub last_emit_pos: Vec3,
    pub nodes: Vec<ToxicTrailNode>,
}

/// Corazzato già scelto/designato a emettere una scia tossica in un momento casuale della sua traiettoria.
struct ArmedEmitter {
    enemy_id: u64,
    time_until_emit: f32,
}

/// Gestore runtime delle scie chimiche tossiche (prima arma offensiva degli avversari).
pub struct ToxicTrailsState {
    pub trails: Vec<ToxicTrail>,
    armed_emitters: Vec<ArmedEmitter>,
    rearm_cooldowns: HashMap<u64, f32>,
    next_select_timer: f32,
}

impl ToxicTrailsState {
    pub fn new() -> Self {
        Self {
            trails: Vec::new(),
            armed_emitters: Vec::new(),
            rearm_cooldowns: HashMap::new(),
            next_select_timer: 0.4,
        }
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
    pub fn clear(&mut self) {
        self.trails.clear();
        self.armed_emitters.clear();
        self.rearm_cooldowns.clear();
        self.next_select_timer = 0.4;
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
    pub fn active_count(&self) -> usize {
        self.trails.len()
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
    pub fn armed_count(&self) -> usize {
        self.armed_emitters.len()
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
    /// Vero se questo avversario è una Corazzata designata a emettere (o che sta emettendo) una scia tossica.
    pub fn is_toxic_carrier(&self, enemy_id: u64) -> bool {
        self.armed_emitters.iter().any(|a| a.enemy_id == enemy_id)
            || self.trails.iter().any(|t| t.emitter_id == Some(enemy_id))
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
    pub fn update(
        &mut self,
        dt: f32,
        enemies: &[Enemy],
        opts: &EnemyOptions,
        enemy_speed_mult: f32,
        rng: &mut SimpleRng,
    ) {
        if !opts.toxic_trails_enabled {
            if !self.trails.is_empty()
                || !self.armed_emitters.is_empty()
                || !self.rearm_cooldowns.is_empty()
            {
                self.clear();
            }
            return;
        }

        let max_trails = (opts.toxic_trails_max_emitters as usize).clamp(1, 5);
        let speed_factor = (0.5 + 0.5 * enemy_speed_mult).clamp(0.6, 2.2);
        let delay_scale = 1.0 / enemy_speed_mult.clamp(0.5, 3.0);
        let max_horiz_r = (DOME_RADIUS_XZ - 0.6).max(5.0);

        // 0. Ripulisci designati/cooldown di Corazzati non più presenti
        self.armed_emitters.retain(|a| {
            enemies
                .iter()
                .any(|e| e.id == a.enemy_id && e.kind == EnemyKind::Heavy)
        });
        self.rearm_cooldowns.retain(|id, rem| {
            *rem -= dt;
            *rem > 0.0 && enemies.iter().any(|e| e.id == *id && e.kind == EnemyKind::Heavy)
        });

        // Se il giocatore abbassa il massimo di emettitori, rilascia gli armati in eccesso
        while self.trails.len() + self.armed_emitters.len() > max_trails {
            if self.armed_emitters.pop().is_none() {
                break;
            }
        }

        // 1. Aggiorna emissione e fisica (espansione casuale + discesa a velocità differenziata) delle scie esistenti
        for trail in &mut self.trails {
            if let Some(eid) = trail.emitter_id {
                if let Some(enemy) = enemies.iter().find(|e| e.id == eid) {
                    trail.emit_time_left -= dt;
                    trail.next_node_timer -= dt;
                    let moved = (enemy.pos - trail.last_emit_pos).length();

                    if trail.emit_time_left <= 0.0
                        || enemy.pos.y <= 1.0
                        || !enemy.is_inside_dome()
                        || trail.nodes.len() >= MAX_NODES_PER_TRAIL
                    {
                        trail.emitter_id = None;
                        self.rearm_cooldowns
                            .insert(eid, rng.range_f32(10.0, 22.0) * delay_scale);
                    } else if trail.next_node_timer <= 0.0 || moved >= 0.95 {
                        let node = create_trail_node(enemy.pos, rng);
                        trail.last_emit_pos = enemy.pos;
                        trail.nodes.push(node);
                        trail.next_node_timer = rng.range_f32(0.55, 0.85);
                    }
                } else {
                    // Il Corazzato è stato abbattuto o disintegrato sulla barriera: la scia resta in aria finché cade tutta
                    trail.emitter_id = None;
                }
            }

            for node in &mut trail.nodes {
                node.age += dt;
                node.radius = (node.radius + node.expand_rate * dt).min(node.max_radius);

                if !node.grounded {
                    // Oscillazione organica orizzontale + deriva casuale (espansione della scia)
                    let sway_x = (node.age * 1.15 + node.phase).sin() * 0.14;
                    let sway_z = (node.age * 0.92 + node.phase * 1.7).cos() * 0.14;
                    let drift_damp = (1.0 / (1.0 + node.age * 0.045)).max(0.35);

                    node.pos.x += (node.drift_xz.x * drift_damp + sway_x) * dt;
                    node.pos.z += (node.drift_xz.z * drift_damp + sway_z) * dt;
                    node.pos.y -= node.fall_speed * speed_factor * dt;

                    let horiz_r = node.pos.x.hypot(node.pos.z);
                    if horiz_r > max_horiz_r {
                        let k = max_horiz_r / horiz_r;
                        node.pos.x *= k;
                        node.pos.z *= k;
                    }

                    if node.pos.y <= GROUND_Y {
                        node.pos.y = GROUND_Y;
                        node.grounded = true;
                        node.grounded_age = 0.0;
                    }
                } else {
                    node.grounded_age += dt;
                }
            }
        }

        // 2. Elimina ogni scia i cui tratti sono TUTTI arrivati al terreno (e non sta più emettendo)
        self.trails.retain(|trail| {
            if trail.emitter_id.is_some() {
                return true;
            }
            if trail.nodes.is_empty() {
                return false;
            }
            !trail.nodes.iter().all(|n| n.grounded)
        });

        // 3. Avanza il conto alla rovescia casuale delle Corazzate già designate (colore diverso):
        // allo scadere aprono il rilascio della scia lungo la propria traiettoria.
        let mut still_armed: Vec<ArmedEmitter> = Vec::with_capacity(self.armed_emitters.len());
        for mut armed in self.armed_emitters.drain(..) {
            armed.time_until_emit -= dt;
            if armed.time_until_emit <= 0.0 {
                if let Some(enemy) = enemies.iter().find(|e| e.id == armed.enemy_id) {
                    if enemy.pos.y > 1.3 && enemy.is_inside_dome() {
                        let first_node = create_trail_node(enemy.pos, rng);
                        self.trails.push(ToxicTrail {
                            emitter_id: Some(enemy.id),
                            emit_time_left: rng.range_f32(20.0, 34.0),
                            next_node_timer: rng.range_f32(0.50, 0.78),
                            last_emit_pos: enemy.pos,
                            nodes: vec![first_node],
                        });
                    }
                }
            } else {
                still_armed.push(armed);
            }
        }
        self.armed_emitters = still_armed;

        // 4. Se ci sono slot liberi (scie attive + Corazzate designate < max_trails),
        // designa man mano a caso una nuova Corazzata (che cambia subito colore) con ritardo casuale.
        if self.trails.len() + self.armed_emitters.len() < max_trails {
            self.next_select_timer -= dt;
            if self.next_select_timer <= 0.0 {
                let candidates: Vec<&Enemy> = enemies
                    .iter()
                    .filter(|e| {
                        e.kind == EnemyKind::Heavy
                            && e.is_inside_dome()
                            && e.pos.y > 1.3
                            && !self.is_toxic_carrier(e.id)
                            && !self.rearm_cooldowns.contains_key(&e.id)
                    })
                    .collect();

                if !candidates.is_empty() {
                    let pick = (rng.next_u64() as usize) % candidates.len();
                    let chosen = candidates[pick];
                    self.armed_emitters.push(ArmedEmitter {
                        enemy_id: chosen.id,
                        time_until_emit: rng.range_f32(3.5, 24.0) * delay_scale,
                    });
                    self.next_select_timer = rng.range_f32(0.55, 1.85);
                } else {
                    self.next_select_timer = 0.30;
                }
            }
        }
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
    pub fn append_geometry(
        &self,
        eye: Vec3,
        opts: &EnemyOptions,
        fill_verts: &mut Vec<LineVertex>,
        line_verts: &mut Vec<LineVertex>,
    ) {
        if !opts.toxic_trails_enabled || self.trails.is_empty() {
            return;
        }

        const PUFF_SIDES: usize = 10;
        const BRIDGE_WEB_SEGS: usize = 5;
        const TENDRIL_WEB_SEGS: usize = 4;

        for trail in &self.trails {
            // 1. Nubi tossiche morbide (billboard verso la camera + chiazza al suolo se atterrate)
            for (idx, node) in trail.nodes.iter().enumerate() {
                if fill_verts.len() + PUFF_SIDES * 3 > MAX_TOXIC_FILL_VERTICES {
                    break;
                }

                let base_rgb = toxic_tint_rgb(node.tint_kind);
                let is_fresh_emitter_head =
                    trail.emitter_id.is_some() && idx + 1 == trail.nodes.len();

                let expand_t = ((node.radius - 0.35) / (node.max_radius - 0.35).max(0.2))
                    .clamp(0.0, 1.0);
                let center_alpha = if node.grounded {
                    (0.24 - node.grounded_age * 0.008).clamp(0.10, 0.24)
                } else if is_fresh_emitter_head {
                    0.46
                } else {
                    0.36 - 0.16 * expand_t
                };

                let center_col = [base_rgb[0], base_rgb[1], base_rgb[2], center_alpha];
                let edge_col = [base_rgb[0] * 0.72, base_rgb[1] * 0.75, base_rgb[2] * 0.72, 0.0];

                let (right_v, up_v) = if node.grounded {
                    (Vec3::X, Vec3::Z)
                } else {
                    let to_cam = (eye - node.pos).normalize_or_zero();
                    let up_ref = if to_cam.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
                    let r = to_cam.cross(up_ref).normalize_or_zero();
                    let u = r.cross(to_cam).normalize_or_zero();
                    (r, u)
                };

                let draw_r = if node.grounded {
                    node.radius * 1.15
                } else {
                    node.radius
                };
                let center_pos = if node.grounded {
                    Vec3::new(node.pos.x, 0.042, node.pos.z)
                } else {
                    node.pos
                };

                for s in 0..PUFF_SIDES {
                    let a0 = (s as f32 / PUFF_SIDES as f32) * std::f32::consts::TAU;
                    let a1 = ((s + 1) as f32 / PUFF_SIDES as f32) * std::f32::consts::TAU;

                    // Contorno irregolare/frastagliato per aspetto organico da scia chimica tossica
                    let j0 = 1.0 + 0.22 * (a0 * 3.0 + node.phase).sin()
                        + 0.10 * (a0 * 5.0 - node.phase * 1.3).cos();
                    let j1 = 1.0 + 0.22 * (a1 * 3.0 + node.phase).sin()
                        + 0.10 * (a1 * 5.0 - node.phase * 1.3).cos();

                    let p0 = center_pos + (right_v * a0.cos() + up_v * a0.sin()) * (draw_r * j0);
                    let p1 = center_pos + (right_v * a1.cos() + up_v * a1.sin()) * (draw_r * j1);

                    fill_verts.push(LineVertex {
                        world_pos: center_pos.to_array(),
                        color: center_col,
                    });
                    fill_verts.push(LineVertex {
                        world_pos: p0.to_array(),
                        color: edge_col,
                    });
                    fill_verts.push(LineVertex {
                        world_pos: p1.to_array(),
                        color: edge_col,
                    });
                }
            }

            // 2. Filamenti CURVILINEI di ragnatela tossica tra tratti consecutivi (catenarie morbide)
            for pair in trail.nodes.windows(2) {
                if line_verts.len() + BRIDGE_WEB_SEGS * 4 > MAX_TOXIC_LINE_VERTICES {
                    break;
                }
                let a = &pair[0];
                let b = &pair[1];
                let seg_vec = b.pos - a.pos;
                let seg_len = seg_vec.length();
                if !(0.05..=14.0).contains(&seg_len) {
                    continue;
                }

                let stretch_alpha = (1.0 - seg_len / 14.0).clamp(0.20, 0.78);
                let web_col = [0.76, 0.88, 0.56, 0.48 * stretch_alpha];
                let strand_col = [0.64, 0.42, 0.72, 0.38 * stretch_alpha];

                let horiz = Vec3::new(seg_vec.x, 0.0, seg_vec.z);
                let perp = if horiz.length_squared() > 1e-4 {
                    let h = horiz.normalize();
                    Vec3::new(-h.z, 0.0, h.x)
                } else {
                    Vec3::X
                };
                let sag = (seg_len * 0.28).clamp(0.22, 2.35);
                let bow = (a.phase + a.age * 0.75).sin() * (seg_len * 0.20).clamp(0.14, 1.15);

                // Filamento principale a catenaria morbida tra i due tratti
                let mid_main = (a.pos + b.pos) * 0.5;
                let ctrl_main = mid_main - Vec3::Y * sag + perp * bow;
                append_quad_bezier_line(
                    a.pos,
                    ctrl_main,
                    b.pos,
                    web_col,
                    web_col,
                    BRIDGE_WEB_SEGS,
                    line_verts,
                );

                // Secondo filamento curvilineo sfalsato con pancia più ampia e verso opposto
                let off_a = Vec3::new(
                    a.phase.cos() * a.radius * 0.36,
                    (a.phase * 1.9).sin() * a.radius * 0.24,
                    a.phase.sin() * a.radius * 0.36,
                );
                let off_b = Vec3::new(
                    -b.phase.sin() * b.radius * 0.36,
                    (b.phase * 1.4).cos() * b.radius * 0.24,
                    b.phase.cos() * b.radius * 0.36,
                );
                let pa = Vec3::new(a.pos.x + off_a.x, (a.pos.y + off_a.y).max(0.045), a.pos.z + off_a.z);
                let pb = Vec3::new(b.pos.x + off_b.x, (b.pos.y + off_b.y).max(0.045), b.pos.z + off_b.z);
                let ctrl_sec = (pa + pb) * 0.5
                    - Vec3::Y * (sag * 1.45)
                    - perp * (bow * 0.85 + 0.18);
                append_quad_bezier_line(
                    pa,
                    ctrl_sec,
                    pb,
                    strand_col,
                    strand_col,
                    BRIDGE_WEB_SEGS,
                    line_verts,
                );
            }

            // 3. Ragnatele curvilinee pendenti/interne + micro-spore / virus / insetti dentro la nube
            for node in &trail.nodes {
                if line_verts.len() + TENDRIL_WEB_SEGS * 4 + 8 > MAX_TOXIC_LINE_VERTICES {
                    break;
                }

                let web_alpha = if node.grounded { 0.22 } else { 0.46 };
                let web_col = [0.80, 0.90, 0.68, web_alpha];
                let r = node.radius;

                // Filo curvilineo pendente verso il basso (bava/ragnatela mossa dall'aria)
                if !node.grounded && node.pos.y > 0.35 {
                    let drop_len = (r * 1.10).min(node.pos.y - 0.05);
                    let sway_x = (node.age * 1.85 + node.phase).sin() * r * 0.38;
                    let sway_z = (node.age * 1.45 + node.phase * 1.6).cos() * r * 0.38;
                    let tip = Vec3::new(
                        node.pos.x + sway_x,
                        (node.pos.y - drop_len).max(0.05),
                        node.pos.z + sway_z,
                    );
                    let ctrl = Vec3::new(
                        node.pos.x - sway_x * 0.60,
                        (node.pos.y - drop_len * 0.52).max(0.05),
                        node.pos.z + sway_z * 0.65,
                    );
                    let tip_col = [web_col[0], web_col[1], web_col[2], web_alpha * 0.18];
                    append_quad_bezier_line(
                        node.pos,
                        ctrl,
                        tip,
                        web_col,
                        tip_col,
                        TENDRIL_WEB_SEGS,
                        line_verts,
                    );
                }

                // Arco curvilineo interno di ragnatela avvolto nel volume del tratto
                let a_ang = node.phase + node.age * 0.35;
                let b_ang = a_ang + 2.25;
                let arc_r = r * 0.62;
                let y_scale = if node.grounded { 0.12 } else { 0.45 };
                let p_start = Vec3::new(
                    node.pos.x + a_ang.cos() * arc_r,
                    (node.pos.y + (a_ang * 1.5).sin() * arc_r * y_scale).max(0.05),
                    node.pos.z + a_ang.sin() * arc_r,
                );
                let p_end = Vec3::new(
                    node.pos.x + b_ang.cos() * arc_r,
                    (node.pos.y + (b_ang * 1.5).cos() * arc_r * y_scale).max(0.05),
                    node.pos.z + b_ang.sin() * arc_r,
                );
                let p_ctrl = (p_start + p_end) * 0.5 - Vec3::Y * (r * if node.grounded { 0.04 } else { 0.36 });
                let inner_web_col = [0.74, 0.86, 0.60, web_alpha * 0.72];
                append_quad_bezier_line(
                    p_start,
                    p_ctrl,
                    p_end,
                    inner_web_col,
                    inner_web_col,
                    TENDRIL_WEB_SEGS,
                    line_verts,
                );

                // Due micro-croci luminose (spore/virus/insetti) in movimento dentro il volume del tratto
                for k in 0..2 {
                    let fk = k as f32;
                    let ang = node.phase * (1.7 + fk * 1.1) + node.age * (1.4 + fk * 0.9);
                    let elev = (node.phase * 2.3 - node.age * (1.1 + fk * 0.5)).sin();
                    let orbit_r = r * (0.34 + 0.28 * fk);
                    let sp_pos = Vec3::new(
                        node.pos.x + ang.cos() * orbit_r,
                        (node.pos.y + elev * orbit_r * if node.grounded { 0.15 } else { 0.65 })
                            .max(0.06),
                        node.pos.z + ang.sin() * orbit_r,
                    );
                    let sp_col = if k == 0 {
                        [0.74, 1.0, 0.18, if node.grounded { 0.45 } else { 0.85 }] // Spore verde acido
                    } else {
                        [0.92, 0.28, 0.86, if node.grounded { 0.40 } else { 0.78 }] // Virus/insetti viola
                    };
                    let sz = (0.065 + r * 0.025).clamp(0.065, 0.13);

                    line_verts.push(LineVertex {
                        world_pos: [sp_pos.x - sz, sp_pos.y, sp_pos.z],
                        color: sp_col,
                    });
                    line_verts.push(LineVertex {
                        world_pos: [sp_pos.x + sz, sp_pos.y, sp_pos.z],
                        color: sp_col,
                    });
                    line_verts.push(LineVertex {
                        world_pos: [sp_pos.x, sp_pos.y - sz, sp_pos.z],
                        color: sp_col,
                    });
                    line_verts.push(LineVertex {
                        world_pos: [sp_pos.x, sp_pos.y + sz, sp_pos.z],
                        color: sp_col,
                    });
                }
            }
        }
    }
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
/// Disegna una curva di Bézier quadratica (`p0 -> ctrl -> p1`) suddivisa in `segs` segmenti.
fn append_quad_bezier_line(
    p0: Vec3,
    ctrl: Vec3,
    p1: Vec3,
    col0: [f32; 4],
    col1: [f32; 4],
    segs: usize,
    out_verts: &mut Vec<LineVertex>,
) {
    let segs = segs.max(2);
    let mut prev_pt = Vec3::new(p0.x, p0.y.max(0.035), p0.z);
    let mut prev_col = col0;

    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let omt = 1.0 - t;
        let pt_raw = p0 * (omt * omt) + ctrl * (2.0 * omt * t) + p1 * (t * t);
        let pt = Vec3::new(pt_raw.x, pt_raw.y.max(0.035), pt_raw.z);
        let col = [
            col0[0] + (col1[0] - col0[0]) * t,
            col0[1] + (col1[1] - col0[1]) * t,
            col0[2] + (col1[2] - col0[2]) * t,
            col0[3] + (col1[3] - col0[3]) * t,
        ];

        out_verts.push(LineVertex {
            world_pos: prev_pt.to_array(),
            color: prev_col,
        });
        out_verts.push(LineVertex {
            world_pos: pt.to_array(),
            color: col,
        });

        prev_pt = pt;
        prev_col = col;
    }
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
fn create_trail_node(origin: Vec3, rng: &mut SimpleRng) -> ToxicTrailNode {
    // Circa il 38% dei tratti scende molto più velocemente (grumi pesanti/bozzoli),
    // mentre il resto rimane più a lungo in quota espandendosi come una scia chimica densa.
    let is_fast_clump = (rng.next_u64() % 100) < 38;
    let (fall_speed, expand_rate, max_radius) = if is_fast_clump {
        (
            rng.range_f32(0.72, 1.35),
            rng.range_f32(0.10, 0.22),
            rng.range_f32(1.25, 2.35),
        )
    } else {
        (
            rng.range_f32(0.20, 0.46),
            rng.range_f32(0.16, 0.34),
            rng.range_f32(1.85, 3.45),
        )
    };

    let jitter = Vec3::new(
        rng.range_f32(-0.18, 0.18),
        rng.range_f32(-0.14, 0.14),
        rng.range_f32(-0.18, 0.18),
    );
    let pos = Vec3::new(
        origin.x + jitter.x,
        (origin.y + jitter.y).max(GROUND_Y + 0.1),
        origin.z + jitter.z,
    );

    ToxicTrailNode {
        pos,
        radius: rng.range_f32(0.34, 0.52),
        expand_rate,
        max_radius,
        fall_speed,
        drift_xz: Vec3::new(
            rng.range_f32(-0.28, 0.28),
            0.0,
            rng.range_f32(-0.28, 0.28),
        ),
        phase: rng.range_f32(0.0, std::f32::consts::TAU),
        tint_kind: (rng.next_u64() % 4) as u8,
        age: 0.0,
        grounded: false,
        grounded_age: 0.0,
    }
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
fn toxic_tint_rgb(kind: u8) -> [f32; 3] {
    match kind {
        0 => [0.54, 0.80, 0.14], // Verde acido / gas tossico
        1 => [0.40, 0.58, 0.32], // Miasma virale grigio-verde
        2 => [0.56, 0.24, 0.62], // Spore/batteri viola livido
        _ => [0.76, 0.68, 0.18], // Zolfo / polline infetto
    }
}
