use glam::Vec3;

use crate::state::{SimpleRng, BARRIER_RADIUS, DOME_RADIUS_XZ};

pub const MAX_CHARACTER_INSTANCES: usize = 16;

const PACHUL_MIN_RADIUS: f32 = BARRIER_RADIUS + 2.0;
const PACHUL_MAX_RADIUS: f32 = DOME_RADIUS_XZ - 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterKind {
    Pachul,
}

#[derive(Clone, Copy, Debug)]
pub enum CharacterBehavior {
    Idle { remaining: f32 },
    Wandering { target: Vec3, speed: f32 },
}

#[derive(Clone, Debug)]
pub struct Character {
    pub kind: CharacterKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub behavior: CharacterBehavior,
    pub walk_phase: f32,
}

impl Character {
    pub fn new_pachul(pos: Vec3, yaw: f32) -> Self {
        Self {
            kind: CharacterKind::Pachul,
            pos: Vec3::new(pos.x, 0.0, pos.z),
            yaw,
            behavior: CharacterBehavior::Idle { remaining: 2.0 },
            walk_phase: 0.0,
        }
    }
}

pub fn default_characters() -> Vec<Character> {
    vec![Character::new_pachul(Vec3::new(10.0, 0.0, -12.0), 0.4)]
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

pub fn update_characters(characters: &mut [Character], dt: f32, scale: f32, rng: &mut SimpleRng) {
    let dt = dt.clamp(0.0, 0.1);
    let scale = scale.max(0.1);

    for ch in characters {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pachul_wanders_within_dome_plane() {
        let mut chars = default_characters();
        let mut rng = SimpleRng::from_time();
        for _ in 0..600 {
            update_characters(&mut chars, 0.04, 1.0, &mut rng);
            let p = &chars[0].pos;
            let r = Vec3::new(p.x, 0.0, p.z).length();
            assert!(r <= PACHUL_MAX_RADIUS + 1e-3, "Pachul fuori cupola: {r}");
            assert!(p.y >= 0.0, "Pachul sotto il piano: {}", p.y);
        }
    }
}
