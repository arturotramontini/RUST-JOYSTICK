use glam::Vec3;

use crate::state::{Enemy, EnemyKind, SimpleRng, BARRIER_RADIUS, DOME_RADIUS_XZ, LASER_SPEED};

pub const MAX_CHARACTER_INSTANCES: usize = 16;
pub const PACHUL_LASER_OWNER: u8 = 2;

const PACHUL_MIN_RADIUS: f32 = BARRIER_RADIUS + 2.0;
const PACHUL_MAX_RADIUS: f32 = DOME_RADIUS_XZ - 3.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CharacterKind {
    #[default]
    Pachul,
    Daryl,
    Galatto,
}

impl CharacterKind {
    pub const ALL: [Self; 3] = [Self::Pachul, Self::Daryl, Self::Galatto];

    pub const fn index(self) -> usize {
        match self {
            Self::Pachul => 0,
            Self::Daryl => 1,
            Self::Galatto => 2,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pachul => "Pachul",
            Self::Daryl => "Daryl",
            Self::Galatto => "Galatto",
        }
    }

    /// Offset locale `(y_up, z_forward)` del punto di sparo a scala 1.0.
    pub const fn muzzle_offset(self) -> (f32, f32) {
        match self {
            Self::Pachul => (0.99, 0.35),
            Self::Daryl => (1.24, 0.27),
            Self::Galatto => (1.81, 0.28),
        }
    }

    /// Altezza locale del bersaglio camera in terza persona a scala 1.0.
    pub const fn camera_focus_y(self) -> f32 {
        match self {
            Self::Pachul => 0.75,
            Self::Daryl => 1.05,
            Self::Galatto => 1.35,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum CharacterBehavior {
    Idle { remaining: f32 },
    Wandering { target: Vec3, speed: f32 },
}

#[derive(Clone, Copy, Debug)]
pub enum PachulAttackState {
    None,
    Aiming {
        target_id: u64,
        remaining: f32,
        beam_origin: Vec3,
        beam_end: Vec3,
    },
    FiringBurst {
        target_id: u64,
        shots_left: u8,
        shot_delay: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Character {
    pub kind: CharacterKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub behavior: CharacterBehavior,
    pub walk_phase: f32,
    pub shoot_cooldown: f32,
    pub attack_state: PachulAttackState,
}

#[derive(Clone, Copy, Debug)]
pub struct PachulShotRequest {
    pub origin: Vec3,
    pub dir: Vec3,
    pub target_id: u64,
}

impl Character {
    pub fn new(kind: CharacterKind, pos: Vec3, yaw: f32, shoot_cooldown: f32) -> Self {
        Self {
            kind,
            pos: Vec3::new(pos.x, 0.0, pos.z),
            yaw,
            behavior: CharacterBehavior::Idle { remaining: 2.0 },
            walk_phase: 0.0,
            shoot_cooldown,
            attack_state: PachulAttackState::None,
        }
    }

    pub fn aim_laser_segment(&self) -> Option<(Vec3, Vec3)> {
        match self.attack_state {
            PachulAttackState::Aiming {
                beam_origin,
                beam_end,
                ..
            } => Some((beam_origin, beam_end)),
            _ => None,
        }
    }

    /// Fattore `[0.0, 1.0]` di accorciamento delle zampette durante il saltino di camminata.
    pub fn leg_tuck(&self) -> f32 {
        if self.kind == CharacterKind::Galatto {
            return 0.0;
        }
        match self.behavior {
            CharacterBehavior::Wandering { .. } if self.pos.y > 0.0 => {
                self.walk_phase.sin().abs().clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }
}

pub fn default_characters() -> Vec<Character> {
    vec![
        Character::new(CharacterKind::Pachul, Vec3::new(10.0, 0.0, -12.0), 0.4, 4.0),
        Character::new(CharacterKind::Daryl, Vec3::new(-12.0, 0.0, -9.0), -0.5, 5.5),
        Character::new(CharacterKind::Galatto, Vec3::new(3.0, 0.0, 14.0), 2.4, 7.0),
    ]
}

fn sample_dome_plane_target(rng: &mut SimpleRng, current: Vec3) -> Vec3 {
    for _ in 0..8 {
        let angle = rng.range_f32(0.0, std::f32::consts::TAU);
        let r_min_sq = PACHUL_MIN_RADIUS * PACHUL_MIN_RADIUS;
        let r_max_sq = PACHUL_MAX_RADIUS * PACHUL_MAX_RADIUS;
        let r = rng.range_f32(r_min_sq, r_max_sq).sqrt();
        let candidate = Vec3::new(angle.cos() * r, 0.0, angle.sin() * r);
        if candidate.distance(Vec3::new(current.x, 0.0, current.z)) >= 6.0 {
            return candidate;
        }
    }
    let angle = rng.range_f32(0.0, std::f32::consts::TAU);
    let r = (PACHUL_MIN_RADIUS + PACHUL_MAX_RADIUS) * 0.5;
    Vec3::new(angle.cos() * r, 0.0, angle.sin() * r)
}

fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn pick_pachul_target<'a>(
    enemies: &'a [Enemy],
    prefer_heavies: bool,
    rng: &mut SimpleRng,
) -> Option<&'a Enemy> {
    if prefer_heavies {
        let heavies: Vec<&Enemy> = enemies
            .iter()
            .filter(|e| e.is_inside_dome() && e.kind == EnemyKind::Heavy)
            .collect();
        if !heavies.is_empty() {
            let idx = (rng.next_u64() as usize) % heavies.len();
            return Some(heavies[idx]);
        }
        // Nessuna Corazzata dentro la cupola: solo ogni tanto (30%) punta un altro bersaglio
        if rng.range_f32(0.0, 1.0) >= 0.30 {
            return None;
        }
    }
    let others: Vec<&Enemy> = enemies.iter().filter(|e| e.is_inside_dome()).collect();
    if others.is_empty() {
        return None;
    }
    let idx = (rng.next_u64() as usize) % others.len();
    Some(others[idx])
}

fn character_muzzle_origin(ch: &Character, scale: f32) -> Vec3 {
    let (y_up, z_fwd) = ch.kind.muzzle_offset();
    let forward = Vec3::new(ch.yaw.sin(), 0.0, -ch.yaw.cos());
    ch.pos + Vec3::Y * (y_up * scale) + forward * (z_fwd * scale)
}

fn pachul_lead_dir(origin: Vec3, target: &Enemy) -> Vec3 {
    let dist = (target.pos - origin).length();
    let lead_t = (dist / LASER_SPEED).clamp(0.0, 0.45);
    let predicted = target.pos + target.vel * lead_t;
    (predicted - origin).normalize_or_zero()
}

fn face_target_xz(ch: &mut Character, target_pos: Vec3) {
    let horiz = Vec3::new(target_pos.x - ch.pos.x, 0.0, target_pos.z - ch.pos.z);
    if horiz.length_squared() > 1e-4 {
        ch.yaw = horiz.x.atan2(-horiz.z);
    }
}

pub fn update_characters(
    characters: &mut [Character],
    enabled_kinds: [bool; 3],
    dt: f32,
    scale: f32,
    enemies: &[Enemy],
    can_shoot: bool,
    prefer_heavies: bool,
    shot_interval_s: f32,
    rng: &mut SimpleRng,
) -> Vec<PachulShotRequest> {
    let dt = dt.clamp(0.0, 0.1);
    let scale = scale.max(0.1);
    let shot_interval_s = shot_interval_s.clamp(1.5, 30.0);
    let mut shots = Vec::new();

    for ch in characters {
        if !enabled_kinds[ch.kind.index()] {
            ch.attack_state = PachulAttackState::None;
            continue;
        }
        if !can_shoot {
            ch.attack_state = PachulAttackState::None;
        } else {
            match ch.attack_state {
                PachulAttackState::None => {
                    ch.shoot_cooldown -= dt;
                    if ch.shoot_cooldown <= 0.0 {
                        if let Some(target) = pick_pachul_target(enemies, prefer_heavies, rng) {
                            ch.pos.y = 0.0;
                            face_target_xz(ch, target.pos);
                            let aim_duration = rng.range_f32(0.92, 1.12);
                            ch.behavior = CharacterBehavior::Idle {
                                remaining: aim_duration + 0.45,
                            };
                            ch.attack_state = PachulAttackState::Aiming {
                                target_id: target.id,
                                remaining: aim_duration,
                                beam_origin: character_muzzle_origin(ch, scale),
                                beam_end: target.pos,
                            };
                        } else {
                            // Nessun bersaglio adatto al momento: riprova più tardi
                            ch.shoot_cooldown = rng.range_f32(1.2, 2.8);
                        }
                    }
                }
                PachulAttackState::Aiming {
                    target_id,
                    remaining,
                    ..
                } => {
                    if let Some(target) = enemies
                        .iter()
                        .find(|e| e.id == target_id && e.is_inside_dome())
                    {
                        ch.pos.y = 0.0;
                        face_target_xz(ch, target.pos);
                        let origin = character_muzzle_origin(ch, scale);
                        let next_rem = remaining - dt;
                        if next_rem <= 0.0 {
                            let dir = pachul_lead_dir(origin, target);
                            if dir.length_squared() > 0.5 {
                                // Primo dei 2 colpi subito al termine del puntamento rosso
                                shots.push(PachulShotRequest {
                                    origin,
                                    dir,
                                    target_id,
                                });
                                ch.behavior = CharacterBehavior::Idle { remaining: 0.55 };
                                ch.attack_state = PachulAttackState::FiringBurst {
                                    target_id,
                                    shots_left: 1,
                                    shot_delay: 0.16,
                                };
                            } else {
                                ch.attack_state = PachulAttackState::None;
                                ch.shoot_cooldown = rng.range_f32(1.2, 2.6);
                            }
                        } else {
                            ch.behavior = CharacterBehavior::Idle {
                                remaining: next_rem + 0.35,
                            };
                            ch.attack_state = PachulAttackState::Aiming {
                                target_id,
                                remaining: next_rem,
                                beam_origin: origin,
                                beam_end: target.pos,
                            };
                        }
                    } else {
                        // Bersaglio perso durante il puntamento: annulla lo sparo
                        ch.attack_state = PachulAttackState::None;
                        ch.shoot_cooldown = rng.range_f32(1.5, 3.0);
                    }
                }
                PachulAttackState::FiringBurst {
                    target_id,
                    shots_left,
                    shot_delay,
                } => {
                    if let Some(target) = enemies
                        .iter()
                        .find(|e| e.id == target_id && e.is_inside_dome())
                    {
                        ch.pos.y = 0.0;
                        face_target_xz(ch, target.pos);
                        let next_delay = shot_delay - dt;
                        if next_delay <= 0.0 {
                            let origin = character_muzzle_origin(ch, scale);
                            let dir = pachul_lead_dir(origin, target);
                            if dir.length_squared() > 0.5 {
                                shots.push(PachulShotRequest {
                                    origin,
                                    dir,
                                    target_id,
                                });
                            }
                            let rem_shots = shots_left.saturating_sub(1);
                            if rem_shots == 0 {
                                ch.attack_state = PachulAttackState::None;
                                ch.shoot_cooldown = shot_interval_s * rng.range_f32(0.60, 1.55);
                                ch.behavior = CharacterBehavior::Idle { remaining: 0.50 };
                            } else {
                                ch.attack_state = PachulAttackState::FiringBurst {
                                    target_id,
                                    shots_left: rem_shots,
                                    shot_delay: 0.16,
                                };
                            }
                        } else {
                            ch.behavior = CharacterBehavior::Idle { remaining: 0.45 };
                            ch.attack_state = PachulAttackState::FiringBurst {
                                target_id,
                                shots_left,
                                shot_delay: next_delay,
                            };
                        }
                    } else {
                        // Bersaglio già abbattuto/perso prima del secondo colpo
                        ch.attack_state = PachulAttackState::None;
                        ch.shoot_cooldown = shot_interval_s * rng.range_f32(0.60, 1.55);
                    }
                }
            }
        }
        match ch.behavior {
            CharacterBehavior::Idle { ref mut remaining } => {
                *remaining -= dt;
                // Piedi poggiati sul piano quando è fermo
                ch.pos.y = 0.0;
                if *remaining <= 0.0 {
                    let target = sample_dome_plane_target(rng, ch.pos);
                    let speed = rng.range_f32(1.8, 3.2);
                    ch.behavior = CharacterBehavior::Wandering { target, speed };
                }
            }
            CharacterBehavior::Wandering { target, speed } => {
                let pos_xz = Vec3::new(ch.pos.x, 0.0, ch.pos.z);
                let to_target = target - pos_xz;
                let dist = to_target.length();
                if dist <= 0.35 {
                    ch.pos.x = target.x;
                    ch.pos.z = target.z;
                    ch.pos.y = 0.0;
                    ch.behavior = CharacterBehavior::Idle {
                        remaining: rng.range_f32(2.0, 6.5),
                    };
                    continue;
                }

                let mut dir = to_target / dist;

                // Evita di attraversare il centro (torretta / cupola interna)
                let r_center = pos_xz.length();
                if r_center < PACHUL_MIN_RADIUS && r_center > 0.001 {
                    let away = pos_xz / r_center;
                    let push = ((PACHUL_MIN_RADIUS - r_center) / 2.0).clamp(0.0, 1.0);
                    dir = (dir + away * (1.2 * push)).normalize_or_zero();
                    if dir.length_squared() < 1e-4 {
                        dir = away;
                    }
                }

                let step = (speed * dt).min(dist);
                let mut next_xz = pos_xz + dir * step;

                // Mantieni comunque dentro la cupola esterna
                let next_r = next_xz.length();
                if next_r > PACHUL_MAX_RADIUS {
                    next_xz = next_xz * (PACHUL_MAX_RADIUS / next_r);
                }

                ch.pos.x = next_xz.x;
                ch.pos.z = next_xz.z;

                // Leggero rimbalzo di camminata proporzionato alla scala
                ch.walk_phase = (ch.walk_phase + dt * speed * 4.5) % std::f32::consts::TAU;
                ch.pos.y = 0.04 * scale * ch.walk_phase.sin().abs();

                // Rotazione fluida verso la direzione di marcia (-Z forward)
                let desired_yaw = dir.x.atan2(-dir.z);
                let diff = shortest_angle_diff(ch.yaw, desired_yaw);
                let max_turn = 5.5 * dt;
                ch.yaw += diff.clamp(-max_turn, max_turn);
            }
        }
    }

    shots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pachul_wanders_within_dome_plane() {
        let mut chars = default_characters();
        let mut rng = SimpleRng::from_time();
        for _ in 0..600 {
            update_characters(&mut chars, [true; 3], 0.04, 1.0, &[], false, true, 7.0, &mut rng);
            for ch in &chars {
                let p = &ch.pos;
                let r = Vec3::new(p.x, 0.0, p.z).length();
                assert!(r <= PACHUL_MAX_RADIUS + 1e-3, "{} fuori cupola: {r}", ch.kind.label());
                assert!(p.y >= 0.0, "{} sotto il piano: {}", ch.kind.label(), p.y);
            }
        }
    }

    #[test]
    fn pachul_prefers_heavies_aims_red_laser_then_fires_two_shots() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut striker = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 1);
        striker.kind = EnemyKind::Striker;
        striker.pos = Vec3::new(0.0, 10.0, -15.0);

        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 2);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(12.0, 12.0, -20.0);

        let enemies = vec![striker, heavy];
        let mut chars = vec![default_characters().into_iter().next().unwrap()];
        chars[0].shoot_cooldown = 0.01;

        // 1) Inizia il puntamento laser rosso (nessun colpo immediato)
        let s0 = update_characters(&mut chars, [true; 3], 0.04, 1.0, &enemies, true, true, 7.0, &mut rng);
        assert!(s0.is_empty(), "Prima deve puntare con il laser rosso ~1s");
        assert!(
            chars[0].aim_laser_segment().is_some(),
            "Il raggio di puntamento rosso deve essere attivo"
        );

        // 2) Simula ~1.6 s: deve sparare esattamente 2 colpi verso la Corazzata (id = 2)
        let mut total_shots = Vec::new();
        for _ in 0..40 {
            let s = update_characters(&mut chars, [true; 3], 0.04, 1.0, &enemies, true, true, 7.0, &mut rng);
            total_shots.extend(s);
        }
        assert_eq!(total_shots.len(), 2, "Pachul deve sparare 2 colpi");
        assert!(
            total_shots.iter().all(|s| s.target_id == 2),
            "Pachul deve scegliere la Corazzata"
        );
        assert!(
            chars[0].aim_laser_segment().is_none(),
            "Dopo lo sparo il laser di puntamento deve spegnersi"
        );
    }

    #[test]
    fn pachul_aborts_shot_if_target_lost_during_aiming() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 5);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(10.0, 12.0, -18.0);

        let mut chars = vec![default_characters().into_iter().next().unwrap()];
        chars[0].shoot_cooldown = 0.01;

        // Avvia il puntamento
        let _ = update_characters(&mut chars, [true; 3], 0.04, 1.0, &[heavy], true, true, 7.0, &mut rng);
        assert!(chars[0].aim_laser_segment().is_some());

        // Bersaglio perso prima del termine del secondo di puntamento
        let shots = update_characters(&mut chars, [true; 3], 0.04, 1.0, &[], true, true, 7.0, &mut rng);
        assert!(shots.is_empty(), "Se perde il bersaglio non deve sparare");
        assert!(chars[0].aim_laser_segment().is_none());
    }

    #[test]
    fn daryl_and_galatto_respect_visibility_and_aim_from_own_muzzle() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 9);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(0.0, 12.0, -18.0);

        let mut chars = default_characters();
        assert_eq!(chars.len(), 3);
        for ch in &mut chars {
            ch.shoot_cooldown = 0.01;
        }

        // Disabilita Pachul, abilita solo Daryl e Galatto
        let _ = update_characters(
            &mut chars,
            [false, true, true],
            0.04,
            1.0,
            &[heavy],
            true,
            true,
            7.0,
            &mut rng,
        );
        assert!(chars[0].aim_laser_segment().is_none(), "Pachul disabilitato non deve puntare");
        let (daryl_orig, _) = chars[1].aim_laser_segment().expect("Daryl deve puntare");
        let (galatto_orig, _) = chars[2].aim_laser_segment().expect("Galatto deve puntare");
        assert!((daryl_orig.y - 1.24).abs() < 1e-3);
        assert!((galatto_orig.y - 1.81).abs() < 1e-3);
    }
}
