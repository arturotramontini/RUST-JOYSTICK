use glam::Vec3;

use crate::enemies::toxic_trails::{MAX_TOXIC_FILL_VERTICES, MAX_TOXIC_LINE_VERTICES};
use crate::enemies::EnemyOptions;
use crate::geometry::LineVertex;
use crate::state::{Enemy, EnemyKind, SimpleRng};

/// Numero massimo di proiettili traccianti attivi contemporaneamente.
const MAX_STRIKER_BULLETS: usize = 240;

/// Numero massimo di lampi di volata attivi contemporaneamente.
const MAX_MUZZLE_FLASHES: usize = 64;

/// Velocità base dei colpi di mitragliatrice (m/s) in aggiunta alla componente in avanti del Caccia.
const BULLET_BASE_SPEED: f32 = 110.0;

/// Durata massima di volo di un tracciante (secondi).
const BULLET_MAX_AGE: f32 = 1.35;

/// Durata visiva del lampo di volata sulle due canne (secondi).
const MUZZLE_FLASH_DURATION: f32 = 0.060;

/// Cadenza fra due colpi consecutivi nella stessa raffica (secondi).
const BURST_ROUND_INTERVAL_MIN: f32 = 0.070;
const BURST_ROUND_INTERVAL_MAX: f32 = 0.095;

/// Pausa casuale tra una raffica saltuaria e la successiva (secondi).
const BURST_COOLDOWN_MIN: f32 = 2.2;
const BURST_COOLDOWN_MAX: f32 = 5.6;

/// Numero di colpi (doppi, uno per canna) in una singola raffica.
const BURST_ROUNDS_MIN: u8 = 4;
const BURST_ROUNDS_MAX: u8 = 8;

/// Piccola dispersione angolare naturale della mitragliatrice (radianti).
const GUN_SPREAD_RAD: f32 = 0.014;

/// Distanza massima dal centro scena entro cui un Caccia può aprire il fuoco.
const MAX_FIRE_DISTANCE_FROM_CENTER: f32 = 85.0;

/// Calcola le posizioni mondo delle due bocche da fuoco laterali `(sinistra, destra)` del Caccia
/// e la scala visiva di riferimento.
pub fn striker_gun_muzzles(enemy: &Enemy, opts: &EnemyOptions) -> ([Vec3; 2], f32) {
    let (right, up, forward) = enemy.local_basis();
    if opts.use_striker_mesh {
        let scale = enemy.radius * opts.striker_mesh_scale.clamp(0.25, 3.0);
        // Coordinate locali esatte delle due canne laterali dai rispettivi mesh.obj
        let (x, y, z) = if opts.striker_mesh_mh {
            (1.650_f32, -0.380_f32, 1.080_f32)
        } else {
            (1.540_f32, -0.330_f32, 0.940_f32)
        };
        let left = enemy.pos + (-right * x + up * y + forward * z) * scale;
        let right_pos = enemy.pos + (right * x + up * y + forward * z) * scale;
        ([left, right_pos], scale)
    } else {
        let scale = enemy.radius;
        let left = enemy.pos + (-right * 0.85 + forward * 0.45) * scale;
        let right_pos = enemy.pos + (right * 0.85 + forward * 0.45) * scale;
        ([left, right_pos], scale)
    }
}

struct StrikerGunner {
    enemy_id: u64,
    cooldown: f32,
    burst_rounds_left: u8,
    round_timer: f32,
}

struct StrikerBullet {
    pos: Vec3,
    dir: Vec3,
    speed: f32,
    age: f32,
    max_age: f32,
    tracer_len: f32,
    half_width: f32,
}

struct MuzzleFlash {
    pos: Vec3,
    forward: Vec3,
    age: f32,
    duration: f32,
    size: f32,
}

/// Gestore runtime del mitragliamento visivo saltuario dalle due mitragliatrici laterali dei Caccia.
/// Fase 1: puramente visivo (nessun danno, punteggio o conteggio).
pub struct StrikerGunfireState {
    gunners: Vec<StrikerGunner>,
    bullets: Vec<StrikerBullet>,
    flashes: Vec<MuzzleFlash>,
}

impl StrikerGunfireState {
    pub fn new() -> Self {
        Self {
            gunners: Vec::new(),
            bullets: Vec::new(),
            flashes: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.gunners.clear();
        self.bullets.clear();
        self.flashes.clear();
    }

    pub fn update(
        &mut self,
        dt: f32,
        enemies: &[Enemy],
        opts: &EnemyOptions,
        rng: &mut SimpleRng,
    ) {
        let dt = dt.clamp(0.0, 0.1);
        if !opts.striker_gunfire_enabled || !opts.striker_enabled {
            self.clear();
            return;
        }

        // 1. Avanzamento traccianti esistenti
        for b in &mut self.bullets {
            b.pos += b.dir * (b.speed * dt);
            b.age += dt;
        }
        self.bullets
            .retain(|b| b.age < b.max_age && b.pos.length_squared() < 260.0 * 260.0);

        // 2. Avanzamento lampi di volata
        for f in &mut self.flashes {
            f.age += dt;
        }
        self.flashes.retain(|f| f.age < f.duration);

        // 3. Rimuovi i gunner relativi a Caccia non più presenti
        self.gunners.retain(|g| {
            enemies
                .iter()
                .any(|e| e.id == g.enemy_id && e.kind == EnemyKind::Striker)
        });

        // 4. Aggiorna / aggiungi gunner per ogni Caccia attivo
        for enemy in enemies {
            if enemy.kind != EnemyKind::Striker {
                continue;
            }

            let gunner = if let Some(existing) =
                self.gunners.iter_mut().find(|g| g.enemy_id == enemy.id)
            {
                existing
            } else {
                self.gunners.push(StrikerGunner {
                    enemy_id: enemy.id,
                    cooldown: rng.range_f32(0.8, 4.0),
                    burst_rounds_left: 0,
                    round_timer: 0.0,
                });
                self.gunners.last_mut().unwrap()
            };

            let visible_to_fire = enemy.is_inside_dome()
                || (opts.show_outside_dome && enemy.pos.length() <= MAX_FIRE_DISTANCE_FROM_CENTER);
            if !visible_to_fire {
                gunner.burst_rounds_left = 0;
                continue;
            }

            if gunner.burst_rounds_left > 0 {
                gunner.round_timer -= dt;
                if gunner.round_timer <= 0.0 {
                    Self::fire_twin_round(
                        enemy,
                        opts,
                        rng,
                        &mut self.bullets,
                        &mut self.flashes,
                    );
                    gunner.burst_rounds_left -= 1;
                    if gunner.burst_rounds_left > 0 {
                        gunner.round_timer =
                            rng.range_f32(BURST_ROUND_INTERVAL_MIN, BURST_ROUND_INTERVAL_MAX);
                    } else {
                        gunner.cooldown = rng.range_f32(BURST_COOLDOWN_MIN, BURST_COOLDOWN_MAX);
                    }
                }
            } else {
                gunner.cooldown -= dt;
                if gunner.cooldown <= 0.0 {
                    let span = (BURST_ROUNDS_MAX - BURST_ROUNDS_MIN + 1) as u64;
                    gunner.burst_rounds_left =
                        BURST_ROUNDS_MIN + (rng.next_u64() % span) as u8;
                    gunner.round_timer = 0.0;
                }
            }
        }
    }

    fn fire_twin_round(
        enemy: &Enemy,
        opts: &EnemyOptions,
        rng: &mut SimpleRng,
        bullets: &mut Vec<StrikerBullet>,
        flashes: &mut Vec<MuzzleFlash>,
    ) {
        let (right, up, forward) = enemy.local_basis();
        let (muzzles, scale) = striker_gun_muzzles(enemy, opts);
        let forward_vel = enemy.vel.dot(forward).max(0.0);
        let bullet_speed = BULLET_BASE_SPEED + forward_vel;
        let tracer_len = (1.6 + scale * 0.95).clamp(1.8, 3.6);
        let half_width = (0.045 + scale * 0.032).clamp(0.055, 0.125);
        let flash_size = (0.28 * scale).clamp(0.22, 0.65);

        for muzzle_pos in muzzles {
            // Micro-dispersione naturale lungo la direzione di volo del Caccia
            let sx = rng.range_f32(-GUN_SPREAD_RAD, GUN_SPREAD_RAD);
            let sy = rng.range_f32(-GUN_SPREAD_RAD, GUN_SPREAD_RAD);
            let dir = (forward + right * sx + up * sy).normalize_or_zero();
            if dir.length_squared() < 1e-6 {
                continue;
            }

            if bullets.len() >= MAX_STRIKER_BULLETS {
                bullets.remove(0);
            }
            bullets.push(StrikerBullet {
                pos: muzzle_pos,
                dir,
                speed: bullet_speed,
                age: 0.0,
                max_age: BULLET_MAX_AGE,
                tracer_len,
                half_width,
            });

            if flashes.len() >= MAX_MUZZLE_FLASHES {
                flashes.remove(0);
            }
            flashes.push(MuzzleFlash {
                pos: muzzle_pos,
                forward,
                age: 0.0,
                duration: MUZZLE_FLASH_DURATION,
                size: flash_size,
            });
        }
    }

    /// Aggiunge la geometria 3D di traccianti e lampi di volata ai buffer di rendering traslucidi.
    pub fn append_geometry(
        &self,
        eye: Vec3,
        fill_verts: &mut Vec<LineVertex>,
        line_verts: &mut Vec<LineVertex>,
    ) {
        // 1. Traccianti in volo (nastro billboard luminoso + nucleo lineare caldo)
        for b in &self.bullets {
            let life_t = (b.age / b.max_age).clamp(0.0, 1.0);
            let fade = if life_t < 0.70 {
                1.0
            } else {
                ((1.0 - life_t) / 0.30).clamp(0.0, 1.0)
            };
            if fade <= 0.02 {
                continue;
            }

            // Il tracciante cresce rapidamente uscendo dalla canna per non sporgere dietro la volata
            let travelled = b.speed * b.age;
            let eff_len = b.tracer_len.min(travelled.max(0.35));
            let head = b.pos;
            let tail = b.pos - b.dir * eff_len;

            let mid = (head + tail) * 0.5;
            let to_cam = (eye - mid).normalize_or_zero();
            let mut side = b.dir.cross(to_cam);
            if side.length_squared() < 1e-6 {
                let fallback = if b.dir.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
                side = b.dir.cross(fallback);
            }
            let side = side.normalize_or_zero();

            let w_head = b.half_width;
            let w_tail = b.half_width * 0.25;

            let col_head = [1.0, 0.96, 0.72, 0.95 * fade];
            let col_mid = [1.0, 0.58, 0.14, 0.78 * fade];
            let col_tail = [1.0, 0.22, 0.04, 0.0];

            // Quad rastremato in due segmenti (testa bianco-oro -> corpo ambra -> coda sfumata)
            if fill_verts.len() + 12 <= MAX_TOXIC_FILL_VERTICES {
                let h_l = head - side * w_head;
                let h_r = head + side * w_head;
                let m_pos = head - b.dir * (eff_len * 0.35);
                let m_w = w_head * 0.85;
                let m_l = m_pos - side * m_w;
                let m_r = m_pos + side * m_w;
                let t_l = tail - side * w_tail;
                let t_r = tail + side * w_tail;

                let mut push_tri =
                    |p0: Vec3, c0: [f32; 4], p1: Vec3, c1: [f32; 4], p2: Vec3, c2: [f32; 4]| {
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

                push_tri(h_l, col_head, h_r, col_head, m_r, col_mid);
                push_tri(h_l, col_head, m_r, col_mid, m_l, col_mid);
                push_tri(m_l, col_mid, m_r, col_mid, t_r, col_tail);
                push_tri(m_l, col_mid, t_r, col_tail, t_l, col_tail);
            }

            // Linea centrale nitida (garantisce leggibilità anche da lontano)
            if line_verts.len() + 2 <= MAX_TOXIC_LINE_VERTICES {
                line_verts.push(LineVertex {
                    world_pos: head.to_array(),
                    color: [1.0, 0.98, 0.85, 0.98 * fade],
                });
                line_verts.push(LineVertex {
                    world_pos: tail.to_array(),
                    color: [1.0, 0.42, 0.08, 0.0],
                });
            }
        }

        // 2. Lampi di volata (disco caldo billboard + breve fiammata direzionale in avanti)
        const FLASH_SIDES: usize = 6;
        for f in &self.flashes {
            let t = (f.age / f.duration).clamp(0.0, 1.0);
            let intensity = (1.0 - t) * (1.0 - t);
            if intensity <= 0.02 {
                continue;
            }
            if fill_verts.len() + FLASH_SIDES * 3 + 6 > MAX_TOXIC_FILL_VERTICES {
                break;
            }

            let to_cam = (eye - f.pos).normalize_or_zero();
            let up_ref = if to_cam.y.abs() > 0.94 {
                Vec3::Z
            } else {
                Vec3::Y
            };
            let cam_right = up_ref.cross(to_cam).normalize_or_zero();
            let cam_up = to_cam.cross(cam_right).normalize_or_zero();

            let rad = f.size * (0.65 + 0.55 * (1.0 - t));
            let center_col = [1.0, 0.98, 0.82, 0.95 * intensity];
            let rim_col = [1.0, 0.50, 0.10, 0.0];

            for i in 0..FLASH_SIDES {
                let a0 = (i as f32 / FLASH_SIDES as f32) * std::f32::consts::TAU;
                let a1 = ((i + 1) as f32 / FLASH_SIDES as f32) * std::f32::consts::TAU;
                let p0 = f.pos + (cam_right * a0.cos() + cam_up * a0.sin()) * rad;
                let p1 = f.pos + (cam_right * a1.cos() + cam_up * a1.sin()) * rad;
                fill_verts.push(LineVertex {
                    world_pos: f.pos.to_array(),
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

            // Breve lingua di fuoco in avanti lungo la canna
            let mut side = f.forward.cross(to_cam);
            if side.length_squared() < 1e-6 {
                side = cam_right;
            } else {
                side = side.normalize_or_zero();
            }
            let tip = f.pos + f.forward * (rad * 2.2);
            let b_l = f.pos - side * (rad * 0.45);
            let b_r = f.pos + side * (rad * 0.45);
            fill_verts.push(LineVertex {
                world_pos: b_l.to_array(),
                color: center_col,
            });
            fill_verts.push(LineVertex {
                world_pos: b_r.to_array(),
                color: center_col,
            });
            fill_verts.push(LineVertex {
                world_pos: tip.to_array(),
                color: rim_col,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::spawn_enemy_on_dome_with_kind;

    #[test]
    fn striker_muzzles_are_symmetric_left_and_right() {
        let mut rng = SimpleRng::from_time();
        let mut opts = EnemyOptions::default();
        opts.use_striker_mesh = true;
        opts.striker_mesh_mh = true;
        opts.striker_mesh_scale = 2.0;

        let mut enemy = spawn_enemy_on_dome_with_kind(&mut rng, Vec3::ZERO, 1, EnemyKind::Striker);
        enemy.pos = Vec3::new(0.0, 10.0, 0.0);
        enemy.heading = Vec3::NEG_Z;

        let ([left, right], _scale) = striker_gun_muzzles(&enemy, &opts);
        // Simmetrici rispetto al centro lungo l'asse X
        assert!((left.x + right.x).abs() < 1e-4);
        assert!(right.x > left.x);
        assert!((left.y - right.y).abs() < 1e-4);
        assert!((left.z - right.z).abs() < 1e-4);
        // Davanti al centro del Caccia lungo forward = -Z
        assert!(left.z < enemy.pos.z);
    }

    #[test]
    fn disabled_option_emits_no_bullets_and_enabled_fires_twin_rounds() {
        let mut rng = SimpleRng::from_time();
        let mut opts = EnemyOptions::default();
        opts.striker_enabled = true;
        opts.striker_gunfire_enabled = false;

        let mut enemy = spawn_enemy_on_dome_with_kind(&mut rng, Vec3::ZERO, 1, EnemyKind::Striker);
        enemy.pos = Vec3::new(0.0, 12.0, -25.0);
        enemy.heading = Vec3::Z;
        enemy.vel = Vec3::Z * 10.0;

        let mut state = StrikerGunfireState::new();
        for _ in 0..60 {
            state.update(0.1, std::slice::from_ref(&enemy), &opts, &mut rng);
        }
        assert!(state.bullets.is_empty());

        opts.striker_gunfire_enabled = true;
        let mut fired_any = false;
        for _ in 0..80 {
            state.update(0.1, std::slice::from_ref(&enemy), &opts, &mut rng);
            if !state.bullets.is_empty() {
                fired_any = true;
                // Ogni colpo della raffica è doppio (sinistra + destra)
                assert_eq!(state.bullets.len() % 2, 0);
                break;
            }
        }
        assert!(fired_any, "Il Caccia dovrebbe sparare almeno una raffica entro 8s");
    }
}
