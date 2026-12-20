use std::collections::VecDeque;

use glam::Vec3;

use crate::enemies::toxic_trails::{MAX_TOXIC_FILL_VERTICES, MAX_TOXIC_LINE_VERTICES};
use crate::enemies::EnemyOptions;
use crate::geometry::LineVertex;
use crate::state::{Enemy, EnemyKind, SimpleRng};

/// Lunghezza della scia rispetto alla lunghezza visiva del Caccia (~3×).
pub const STRIKER_TRAIL_LENGTH_MULT: f32 = 3.0;

/// Lunghezza locale (muso `-1.04` .. coda `+1.08`) della mesh 3D `caccia_alieno`.
const STRIKER_MESH_LOCAL_LEN: f32 = 2.12;

/// Distanza lungo `+Z` (poppa) dal centro del Caccia fino all'ugello posteriore della mesh 3D.
const STRIKER_MESH_TAIL_OFFSET: f32 = 0.96;

/// Durata della dissolvenza quando il Caccia viene abbattuto o la scia viene staccata.
const DETACH_FADE_SECS: f32 = 0.65;

/// Lunghezza visiva reale del Caccia nello spazio 3D (in metri di scena).
pub fn striker_visual_length(opts: &EnemyOptions) -> f32 {
    let r = EnemyKind::Striker.radius();
    if opts.use_striker_mesh {
        let scale = r * opts.striker_mesh_scale.clamp(0.25, 3.0);
        STRIKER_MESH_LOCAL_LEN * scale
    } else {
        2.0 * r
    }
}

/// Posizione nello spazio mondo dell'ugello posteriore del Caccia (allineato alla traiettoria `enemy.heading`).
fn striker_tail_pos(enemy: &Enemy, _turret_center: Vec3, opts: &EnemyOptions) -> Vec3 {
    let (_right, up, forward) = enemy.local_basis();
    if opts.use_striker_mesh {
        let scale = enemy.radius * opts.striker_mesh_scale.clamp(0.25, 3.0);
        let z_off = if opts.striker_mesh_mh {
            STRIKER_MESH_TAIL_OFFSET + 0.14
        } else {
            STRIKER_MESH_TAIL_OFFSET
        };
        enemy.pos + (up * 0.08 - forward * z_off) * scale
    } else {
        enemy.pos - forward * (enemy.radius * 0.85)
    }
}

/// Taglia la coda della polilinea alla lunghezza d'arco esatta `max_len`,
/// interpolando l'ultimo vertice per evitare scatti visivi.
fn trim_polyline_to_length(points: &mut VecDeque<Vec3>, max_len: f32) {
    if points.len() < 2 || max_len <= 0.001 {
        return;
    }
    let mut acc = 0.0_f32;
    for i in 1..points.len() {
        let prev = points[i - 1];
        let curr = points[i];
        let seg = (curr - prev).length();
        if acc + seg >= max_len {
            let rem = (max_len - acc).max(0.0);
            let t = if seg > 1e-5 {
                (rem / seg).clamp(0.0, 1.0)
            } else {
                0.0
            };
            points[i] = prev.lerp(curr, t);
            points.truncate(i + 1);
            return;
        }
        acc += seg;
    }
}

/// Calcola la lunghezza d'arco complessiva di una polilinea.
pub fn polyline_arc_length(points: &VecDeque<Vec3>) -> f32 {
    let mut total = 0.0_f32;
    for i in 1..points.len() {
        total += (points[i] - points[i - 1]).length();
    }
    total
}

struct StrikerTrail {
    emitter_id: Option<u64>,
    points: VecDeque<Vec3>,
    fade: f32,
    age: f32,
    phase: f32,
}

/// Gestore runtime delle scie luminose emesse da alcuni Caccia (1..=5),
/// ciascuna lunga circa il triplo della lunghezza del Caccia.
pub struct StrikerTrailsState {
    trails: Vec<StrikerTrail>,
    next_select_timer: f32,
}

impl StrikerTrailsState {
    pub fn new() -> Self {
        Self {
            trails: Vec::new(),
            next_select_timer: 0.20,
        }
    }

    pub fn clear(&mut self) {
        self.trails.clear();
        self.next_select_timer = 0.20;
    }

    /// Numero di Caccia che stanno attualmente emettendo la scia.
    pub fn active_count(&self) -> usize {
        self.trails.iter().filter(|t| t.emitter_id.is_some()).count()
    }

    pub fn update(
        &mut self,
        dt: f32,
        enemies: &[Enemy],
        turret_center: Vec3,
        opts: &EnemyOptions,
        rng: &mut SimpleRng,
    ) {
        let dt = dt.clamp(0.0, 0.1);
        let target_len = (striker_visual_length(opts) * STRIKER_TRAIL_LENGTH_MULT).max(0.4);
        let min_step = (target_len / 28.0).clamp(0.06, 0.30);
        let max_emitters = (opts.striker_trails_max_emitters as usize).clamp(1, 5);

        if !opts.striker_trails_enabled {
            for t in &mut self.trails {
                t.emitter_id = None;
            }
        }

        // 1. Aggiorna le scie esistenti (agganciate ai Caccia o in dissolvenza)
        let mut active_seen = 0_usize;
        for trail in &mut self.trails {
            trail.age += dt;
            if let Some(eid) = trail.emitter_id {
                if let Some(enemy) = enemies
                    .iter()
                    .find(|e| e.id == eid && e.kind == EnemyKind::Striker)
                {
                    active_seen += 1;
                    if active_seen > max_emitters {
                        // L'utente ha ridotto il numero massimo di emettitori: stacca dolcemente gli eccedenti
                        trail.emitter_id = None;
                        continue;
                    }
                    let tail_pos = striker_tail_pos(enemy, turret_center, opts);
                    if trail.points.is_empty() {
                        trail.points.push_front(tail_pos);
                    } else if trail.points.len() == 1 {
                        if (tail_pos - trail.points[0]).length() > 1e-4 {
                            trail.points.push_front(tail_pos);
                        }
                    } else {
                        // Mantiene points[0] incollato all'ugello e inserisce un nuovo nodo quando avanza di min_step
                        trail.points[0] = tail_pos;
                        if (tail_pos - trail.points[1]).length() >= min_step {
                            trail.points.push_front(tail_pos);
                        }
                    }
                    trim_polyline_to_length(&mut trail.points, target_len);
                } else {
                    // Caccia abbattuto o disintegrato sulla barriera: avvia dissolvenza
                    trail.emitter_id = None;
                }
            } else {
                trail.fade -= dt / DETACH_FADE_SECS;
            }
        }
        self.trails.retain(|t| t.emitter_id.is_some() || t.fade > 0.01);

        // 2. Se c'è spazio sotto la quota (1..=5), seleziona casualmente nuovi Caccia attivi
        if opts.striker_trails_enabled {
            let active_now = self.active_count();
            if active_now < max_emitters {
                self.next_select_timer -= dt;
                if self.next_select_timer <= 0.0 {
                    let candidates: Vec<&Enemy> = enemies
                        .iter()
                        .filter(|e| {
                            e.kind == EnemyKind::Striker
                                && !self.trails.iter().any(|t| t.emitter_id == Some(e.id))
                        })
                        .collect();
                    if !candidates.is_empty() {
                        let pick = (rng.next_u64() as usize) % candidates.len();
                        let chosen = candidates[pick];
                        let tail = striker_tail_pos(chosen, turret_center, opts);
                        let mut pts = VecDeque::with_capacity(40);
                        pts.push_front(tail);
                        self.trails.push(StrikerTrail {
                            emitter_id: Some(chosen.id),
                            points: pts,
                            fade: 1.0,
                            age: 0.0,
                            phase: rng.range_f32(0.0, std::f32::consts::TAU),
                        });
                        self.next_select_timer = rng.range_f32(0.10, 0.38);
                    } else {
                        self.next_select_timer = 0.25;
                    }
                }
            }
        }
    }

    /// Costruisce la geometria 3D delle scie dei Caccia:
    /// nastro volumetrico billboard morbido (bordo alfa 0 → nucleo luminoso) + sottile filo interno incandescente.
    pub fn append_geometry(
        &self,
        eye: Vec3,
        opts: &EnemyOptions,
        fill_verts: &mut Vec<LineVertex>,
        line_verts: &mut Vec<LineVertex>,
    ) {
        if self.trails.is_empty() {
            return;
        }
        let striker_len = striker_visual_length(opts);
        let base_half_w = (striker_len * 0.135).clamp(0.08, 0.56);

        for trail in &self.trails {
            let n = trail.points.len();
            if n < 2 {
                continue;
            }
            let total_len = polyline_arc_length(&trail.points);
            if total_len < 0.04 {
                continue;
            }
            let fade = trail.fade.clamp(0.0, 1.0);
            if fade <= 0.01 {
                continue;
            }

            // Sottile pulsazione del propulsore
            let pulse = 0.92 + 0.08 * (trail.age * 16.0 + trail.phase).sin();

            // Calcola parametro normalizzato u in [0, 1] lungo l'arco
            let mut u_vals: Vec<f32> = Vec::with_capacity(n);
            u_vals.push(0.0);
            let mut acc = 0.0_f32;
            for i in 1..n {
                acc += (trail.points[i] - trail.points[i - 1]).length();
                u_vals.push((acc / total_len).clamp(0.0, 1.0));
            }

            // Precalcola la sezione trasversale (sinistra, centro, destra) per ogni nodo
            let mut left_pts: Vec<Vec3> = Vec::with_capacity(n);
            let mut right_pts: Vec<Vec3> = Vec::with_capacity(n);
            let mut center_cols: Vec<[f32; 4]> = Vec::with_capacity(n);
            let mut edge_cols: Vec<[f32; 4]> = Vec::with_capacity(n);

            #[allow(clippy::needless_range_loop)]
            for i in 0..n {
                let p = trail.points[i];
                let u = u_vals[i];

                let tang = if i == 0 {
                    (trail.points[0] - trail.points[1]).normalize_or_zero()
                } else if i + 1 == n {
                    (trail.points[i - 1] - trail.points[i]).normalize_or_zero()
                } else {
                    (trail.points[i - 1] - trail.points[i + 1]).normalize_or_zero()
                };

                let to_cam = (eye - p).normalize_or_zero();
                let mut side = tang.cross(to_cam);
                if side.length_squared() < 1e-5 {
                    let up_ref = if tang.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
                    side = tang.cross(up_ref);
                }
                side = side.normalize_or_zero();

                // Larghezza affusolata: piena vicino all'ugello, si assottiglia dolcemente fino alla punta
                let taper = (1.0 - u).powf(0.72);
                let hw = base_half_w * taper * pulse;

                left_pts.push(p - side * hw);
                right_pts.push(p + side * hw);

                // Gradiente cromatico: bianco-lavanda caldo all'ugello -> fuchsia-viola elettrico -> indaco-ciano evanescente
                let rgb = if u < 0.30 {
                    let k = u / 0.30;
                    [
                        0.98 + (0.86 - 0.98) * k,
                        0.86 + (0.34 - 0.86) * k,
                        1.00,
                    ]
                } else {
                    let k = (u - 0.30) / 0.70;
                    [
                        0.86 + (0.38 - 0.86) * k,
                        0.34 + (0.54 - 0.34) * k,
                        1.00 + (0.98 - 1.00) * k,
                    ]
                };
                let alpha = (1.0 - u).powf(1.35) * 0.78 * fade * pulse;
                center_cols.push([rgb[0], rgb[1], rgb[2], alpha]);
                edge_cols.push([rgb[0], rgb[1], rgb[2], 0.0]);
            }

            // 1. Nastro volumetrico (4 triangoli per segmento: lato SX + lato DX)
            for i in 0..(n - 1) {
                if fill_verts.len() + 12 > MAX_TOXIC_FILL_VERTICES {
                    break;
                }
                let c0 = trail.points[i].to_array();
                let c1 = trail.points[i + 1].to_array();
                let l0 = left_pts[i].to_array();
                let l1 = left_pts[i + 1].to_array();
                let r0 = right_pts[i].to_array();
                let r1 = right_pts[i + 1].to_array();

                let cc0 = center_cols[i];
                let cc1 = center_cols[i + 1];
                let ec0 = edge_cols[i];
                let ec1 = edge_cols[i + 1];

                // Metà sinistra
                fill_verts.push(LineVertex { world_pos: l0, color: ec0 });
                fill_verts.push(LineVertex { world_pos: c0, color: cc0 });
                fill_verts.push(LineVertex { world_pos: c1, color: cc1 });

                fill_verts.push(LineVertex { world_pos: l0, color: ec0 });
                fill_verts.push(LineVertex { world_pos: c1, color: cc1 });
                fill_verts.push(LineVertex { world_pos: l1, color: ec1 });

                // Metà destra
                fill_verts.push(LineVertex { world_pos: c0, color: cc0 });
                fill_verts.push(LineVertex { world_pos: r0, color: ec0 });
                fill_verts.push(LineVertex { world_pos: r1, color: ec1 });

                fill_verts.push(LineVertex { world_pos: c0, color: cc0 });
                fill_verts.push(LineVertex { world_pos: r1, color: ec1 });
                fill_verts.push(LineVertex { world_pos: c1, color: cc1 });
            }

            // 2. Nucleo lineare sottile e nitido nella parte iniziale (0..68%) per leggibilità anche a distanza
            for i in 0..(n - 1) {
                let u0 = u_vals[i];
                if u0 > 0.72 {
                    break;
                }
                if line_verts.len() + 2 > MAX_TOXIC_LINE_VERTICES {
                    break;
                }
                let u1 = u_vals[i + 1];
                let a0 = ((1.0 - u0 / 0.72).max(0.0)).powf(1.2) * 0.90 * fade;
                let a1 = ((1.0 - u1 / 0.72).max(0.0)).powf(1.2) * 0.90 * fade;
                line_verts.push(LineVertex {
                    world_pos: trail.points[i].to_array(),
                    color: [1.0, 0.92, 1.0, a0],
                });
                line_verts.push(LineVertex {
                    world_pos: trail.points[i + 1].to_array(),
                    color: [0.95, 0.72, 1.0, a1],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_enemy(id: u64, kind: EnemyKind, pos: Vec3) -> Enemy {
        Enemy {
            id,
            kind,
            pos,
            vel: Vec3::Z,
            heading: Vec3::Z,
            radius: kind.radius(),
            speed: kind.speed(),
            value: kind.value(),
            hp: kind.max_hp(),
            hit_flash: 0.0,
            spin_yaw: 0.0,
            weave_time: 0.0,
            weave_phase_h: 0.0,
            weave_phase_v: 0.0,
            weave_freq_h: 0.0,
            weave_freq_v: 0.0,
            weave_amp_h: 0.0,
            weave_amp_v: 0.0,
            radar_blip_alpha: 0.0,
            radar_blip_pos: pos,
            thruster_on: false,
            thruster_timer: 1.0,
            thruster_intensity: 0.0,
            thruster_phase: 0.0,
            flight_phase: crate::state::EnemyFlightPhase::InsideDome,
            approach_style: crate::state::ApproachStyle::Direct,
            approach_progress: 1.0,
            approach_duration: 8.0,
            approach_start: pos,
            approach_entry: pos,
            approach_ctrl1: pos,
            approach_ctrl2: pos,
            approach_spiral_turns: 0.0,
            approach_spiral_radius: 0.0,
            retreat_plan: crate::state::RetreatPlan::None,
            retreat_dir: Vec3::new(0.0, 0.5, -0.866),
            retreat_time: 0.0,
            recon_turns_total: 0.0,
            recon_angle_accum: 0.0,
            recon_start_radius: 95.0,
            recon_dir_sign: 1.0,
            dome_random_spline: None,
        }
    }

    #[test]
    fn selects_between_1_and_5_strikers_only() {
        let mut state = StrikerTrailsState::new();
        let mut rng = SimpleRng::from_time();
        let mut opts = EnemyOptions::default();
        opts.striker_trails_enabled = true;
        opts.striker_trails_max_emitters = 4;

        let mut enemies: Vec<Enemy> = Vec::new();
        for i in 1..=6 {
            enemies.push(make_enemy(i, EnemyKind::Scout, Vec3::new(i as f32, 10.0, -30.0)));
        }
        for i in 10..=18 {
            enemies.push(make_enemy(i, EnemyKind::Striker, Vec3::new(i as f32, 12.0, -35.0)));
        }
        for i in 30..=33 {
            enemies.push(make_enemy(i, EnemyKind::Heavy, Vec3::new(i as f32, 14.0, -40.0)));
        }

        let turret = Vec3::new(0.0, 0.15, 0.0);
        for _ in 0..80 {
            state.update(0.05, &enemies, turret, &opts, &mut rng);
        }

        assert_eq!(state.active_count(), 4);
        for t in &state.trails {
            let eid = t.emitter_id.expect("emettitore attivo atteso");
            let e = enemies.iter().find(|e| e.id == eid).unwrap();
            assert_eq!(e.kind, EnemyKind::Striker);
        }
    }

    #[test]
    fn trail_length_tracks_three_times_striker_length() {
        let mut state = StrikerTrailsState::new();
        let mut rng = SimpleRng::from_time();
        let mut opts = EnemyOptions::default();
        opts.striker_trails_enabled = true;
        opts.striker_trails_max_emitters = 1;
        opts.use_striker_mesh = true;
        opts.striker_mesh_scale = 3.0;

        let expected_len = striker_visual_length(&opts) * STRIKER_TRAIL_LENGTH_MULT;
        let turret = Vec3::new(0.0, 0.15, 0.0);
        let mut enemies = vec![make_enemy(1, EnemyKind::Striker, Vec3::new(0.0, 12.0, -44.0))];

        // Avanza il Caccia lungo +Z per ~20 metri (molto oltre i ~9.54 m attesi)
        for _ in 0..200 {
            enemies[0].pos.z += 0.10;
            state.update(0.03, &enemies, turret, &opts, &mut rng);
        }

        assert_eq!(state.active_count(), 1);
        let actual_len = polyline_arc_length(&state.trails[0].points);
        assert!(
            (actual_len - expected_len).abs() < 0.05,
            "lunghezza scia {actual_len:.3} m attesa ~{expected_len:.3} m (3x lunghezza Caccia)"
        );

        // Verifica generazione geometria non vuota
        let mut fill_verts = Vec::new();
        let mut line_verts = Vec::new();
        state.append_geometry(Vec3::new(0.0, 5.0, 10.0), &opts, &mut fill_verts, &mut line_verts);
        assert!(!fill_verts.is_empty());
        assert!(!line_verts.is_empty());
    }

    #[test]
    fn detached_trail_fades_out_after_striker_destroyed() {
        let mut state = StrikerTrailsState::new();
        let mut rng = SimpleRng::from_time();
        let mut opts = EnemyOptions::default();
        opts.striker_trails_enabled = true;
        opts.striker_trails_max_emitters = 1;

        let turret = Vec3::new(0.0, 0.15, 0.0);
        let mut enemies = vec![make_enemy(7, EnemyKind::Striker, Vec3::new(0.0, 10.0, -30.0))];
        for _ in 0..30 {
            enemies[0].pos.z += 0.12;
            state.update(0.03, &enemies, turret, &opts, &mut rng);
        }
        assert_eq!(state.active_count(), 1);

        // Abbatti il Caccia
        enemies.clear();
        state.update(0.05, &enemies, turret, &opts, &mut rng);
        assert_eq!(state.active_count(), 0);
        assert_eq!(state.trails.len(), 1); // Ancora in dissolvenza

        for _ in 0..20 {
            state.update(0.05, &enemies, turret, &opts, &mut rng);
        }
        assert!(state.trails.is_empty());
    }
}
