use glam::Vec3;

use crate::state::{
    cannon_aim_basis, ApproachStyle, Enemy, EnemyFlightPhase, EnemyKind, RetreatPlan, SimpleRng,
    BARRIER_RADIUS, DEEP_DESPAWN_DIST, DOME_HEIGHT_Y, DOME_RADIUS_XZ, GROUND_ISLAND_CLEAR_R,
    HEAVY_ORBIT_RADIUS,
};

/// Polinomio quintico `smootherstep`: `f(0)=0`, `f(1)=1`, `f'(0)=f'(1)=0`, `f''(0)=f''(1)=0`.
/// Garantisce raccordi spline C² (velocità e accelerazione continue, senza spigoli).
#[inline]
fn smootherstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// Impulso morbido C² a campana in `[0, 1]`: `p(0)=p(1)=p'(0)=p'(1)=p''(0)=p''(1)=0`, picco `1.0` a `u=0.5`.
/// Usato per dare agli "scatti" un guizzo di propulsione laterale fluido senza spigoli.
#[inline]
fn smooth_pulse(u: f32) -> f32 {
    let x = (4.0 * u.clamp(0.0, 1.0) * (1.0 - u.clamp(0.0, 1.0))).max(0.0);
    x * x * x
}

#[derive(Clone, Copy)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    fn range_f32(&mut self, min: f32, max: f32) -> f32 {
        min + (max - min) * self.next_f32()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ManeuverMode {
    /// Scatto laterale/diagonale rapido con raccordo spline stretto e impulso morbido.
    Dart,
    /// Virata ampia ad arco prolungato sul cielo.
    WideSweep,
    /// Breve planata / affondo quasi dritto per spezzare il ritmo e risaltare lo scatto successivo.
    Glide,
}

#[derive(Clone, Copy)]
struct SplineVector {
    /// Componente laterale orizzontale (multiplo di `enemy.speed`).
    h: f32,
    /// Componente laterale verticale (multiplo di `enemy.speed`).
    v: f32,
    /// Fattore di avanzamento radiale verso la torretta (sempre positivo).
    inward: f32,
}

impl SplineVector {
    const STRAIGHT: Self = Self {
        h: 0.0,
        v: 0.0,
        inward: 1.0,
    };

    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        Self {
            h: self.h + (other.h - self.h) * t,
            v: self.v + (other.v - self.v) * t,
            inward: self.inward + (other.inward - self.inward) * t,
        }
    }
}

#[derive(Clone, Copy)]
struct ManeuverSegment {
    mode: ManeuverMode,
    start_t: f32,
    duration: f32,
    /// Vettore all'ingresso del segmento (dopo il raccordo di testa).
    entry: SplineVector,
    /// Vettore all'uscita del segmento (prima del raccordo di coda).
    exit: SplineVector,
    /// Semi-ampiezza preferita del raccordo spline in ingresso (secondi scalati).
    fillet_pref: f32,
    /// Intensità extra di guizzo a metà segmento per gli scatti (`Dart`).
    burst_gain: f32,
}

#[derive(Clone, Copy)]
struct ProfileParams {
    dart_prob: f32,
    sweep_prob: f32,
    dart_dur: (f32, f32),
    sweep_dur: (f32, f32),
    glide_dur: (f32, f32),
    dart_amp_h: (f32, f32),
    sweep_amp_h: (f32, f32),
    glide_amp_h: (f32, f32),
    vert_ratio: (f32, f32),
    dart_fillet: (f32, f32),
    sweep_fillet: (f32, f32),
    glide_fillet: (f32, f32),
    dart_burst_gain: (f32, f32),
    /// Limite massimo di accelerazione trasversale nei raccordi spline (garantisce curve sempre dolci).
    max_lat_accel: f32,
    max_bias_h: f32,
    max_bias_v: f32,
}

fn profile_for(kind: EnemyKind) -> ProfileParams {
    match kind {
        // Sonda: scarti evasivi contenuti e fluidi, con ampiezza moderata e curve dolci.
        EnemyKind::Scout => ProfileParams {
            dart_prob: 0.42,
            sweep_prob: 0.38,
            dart_dur: (1.55, 2.55),
            sweep_dur: (3.00, 4.90),
            glide_dur: (1.15, 1.95),
            dart_amp_h: (1.05, 1.65),
            sweep_amp_h: (0.72, 1.24),
            glide_amp_h: (0.04, 0.22),
            vert_ratio: (0.28, 0.58),
            dart_fillet: (0.62, 0.90),
            sweep_fillet: (0.95, 1.38),
            glide_fillet: (0.68, 0.98),
            dart_burst_gain: (0.14, 0.24),
            max_lat_accel: 1.45,
            max_bias_h: 2.9,
            max_bias_v: 1.4,
        },
        // Caccia: virate eleganti e contenute con deviazioni moderate e raccordi morbidi.
        EnemyKind::Striker => ProfileParams {
            dart_prob: 0.36,
            sweep_prob: 0.44,
            dart_dur: (1.85, 2.95),
            sweep_dur: (3.50, 5.60),
            glide_dur: (1.35, 2.25),
            dart_amp_h: (0.95, 1.52),
            sweep_amp_h: (0.66, 1.18),
            glide_amp_h: (0.04, 0.20),
            vert_ratio: (0.26, 0.52),
            dart_fillet: (0.74, 1.06),
            sweep_fillet: (1.10, 1.58),
            glide_fillet: (0.78, 1.12),
            dart_burst_gain: (0.12, 0.22),
            max_lat_accel: 1.20,
            max_bias_h: 3.1,
            max_bias_v: 1.4,
        },
        EnemyKind::Heavy => unreachable!("Corazzato usa la traiettoria classica"),
    }
}

struct ManeuverGen {
    rng: SplitMix64,
    params: ProfileParams,
    amp_scale: f32,
    tempo_scale: f32,
    cur_t: f32,
    last_mode: Option<ManeuverMode>,
    last_exit: SplineVector,
    last_dur: f32,
    last_fillet_pref: f32,
    last_sign_h: f32,
    last_sign_v: f32,
    bias_h: f32,
    bias_v: f32,
}

impl ManeuverGen {
    fn new(enemy: &Enemy) -> Self {
        let mut seed = enemy.id.wrapping_mul(0xD1B5_4A32_D192_ED03)
            ^ ((enemy.weave_phase_h.to_bits() as u64) << 32)
            ^ (enemy.weave_phase_v.to_bits() as u64)
            ^ match enemy.kind {
                EnemyKind::Scout => 0x517C_C1B7_2722_0A95,
                EnemyKind::Striker => 0xA076_1D64_78BD_642F,
                EnemyKind::Heavy => 0x9E37_79B9_7F4A_7C15,
            };
        if seed == 0 {
            seed = 0xCAFE_BABE_1234_5678;
        }
        let mut rng = SplitMix64::new(seed);
        let amp_scale = rng.range_f32(0.88, 1.16);
        let tempo_scale = rng.range_f32(0.88, 1.14);
        let init_sign_h = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        let init_sign_v = if rng.next_u64() & 1 == 0 { 1.0 } else { -1.0 };
        Self {
            rng,
            params: profile_for(enemy.kind),
            amp_scale,
            tempo_scale,
            cur_t: 0.0,
            last_mode: None,
            last_exit: SplineVector::STRAIGHT,
            last_dur: 1.6,
            last_fillet_pref: 0.45,
            last_sign_h: init_sign_h,
            last_sign_v: init_sign_v,
            bias_h: 0.0,
            bias_v: 0.0,
        }
    }

    fn next_segment(&mut self) -> ManeuverSegment {
        let p = self.params;
        // Primo segmento: mai Glide così il nemico inizia subito a deviare dolcemente.
        // Evita inoltre due Glide consecutivi per mantenere il volo vivo e dinamico.
        let forbid_glide = self.last_mode.is_none() || self.last_mode == Some(ManeuverMode::Glide);
        let roll = self.rng.next_f32();
        let mode = if forbid_glide {
            let dart_cut = p.dart_prob / (p.dart_prob + p.sweep_prob);
            if roll < dart_cut {
                ManeuverMode::Dart
            } else {
                ManeuverMode::WideSweep
            }
        } else if roll < p.dart_prob {
            ManeuverMode::Dart
        } else if roll < p.dart_prob + p.sweep_prob {
            ManeuverMode::WideSweep
        } else {
            ManeuverMode::Glide
        };

        let raw_dur = match mode {
            ManeuverMode::Dart => self.rng.range_f32(p.dart_dur.0, p.dart_dur.1),
            ManeuverMode::WideSweep => self.rng.range_f32(p.sweep_dur.0, p.sweep_dur.1),
            ManeuverMode::Glide => self.rng.range_f32(p.glide_dur.0, p.glide_dur.1),
        };

        // Scelta segno orizzontale: ~65% invertito, ~35% doppio scarto nello stesso lato
        // (completamente non sinusoidale!), ma corretto se il bias cumulato diventa troppo ampio.
        let sign_h = if self.bias_h.abs() > p.max_bias_h {
            -self.bias_h.signum()
        } else if self.rng.next_f32() < 0.65 {
            -self.last_sign_h
        } else {
            self.last_sign_h
        };
        let sign_v = if self.bias_v.abs() > p.max_bias_v {
            -self.bias_v.signum()
        } else if self.rng.next_f32() < 0.58 {
            -self.last_sign_v
        } else {
            self.last_sign_v
        };

        let (entry, exit, fillet_pref, burst_gain) = match mode {
            ManeuverMode::Dart => {
                // Occasionalmente (22%) uno scatto più verticale (picchiata/cabrata diagonale)
                let vertical_jink = self.rng.next_f32() < 0.22;
                let base_h = self.rng.range_f32(p.dart_amp_h.0, p.dart_amp_h.1) * self.amp_scale;
                let (h, v) = if vertical_jink {
                    let h_part = sign_h * base_h * self.rng.range_f32(0.45, 0.72);
                    let v_part = sign_v * base_h * self.rng.range_f32(0.68, 0.95);
                    (h_part, v_part)
                } else {
                    let v_ratio = self.rng.range_f32(p.vert_ratio.0, p.vert_ratio.1);
                    (sign_h * base_h, sign_v * base_h * v_ratio)
                };
                let inward = self.rng.range_f32(0.76, 0.92);
                let vec = SplineVector { h, v, inward };
                let fillet = self.rng.range_f32(p.dart_fillet.0, p.dart_fillet.1);
                let burst = self.rng.range_f32(p.dart_burst_gain.0, p.dart_burst_gain.1);
                (vec, vec, fillet, burst)
            }
            ManeuverMode::WideSweep => {
                let base_h = self.rng.range_f32(p.sweep_amp_h.0, p.sweep_amp_h.1) * self.amp_scale;
                let v_ratio = self.rng.range_f32(p.vert_ratio.0, p.vert_ratio.1);
                let h0 = sign_h * base_h * self.rng.range_f32(0.85, 1.08);
                let h1 = sign_h * base_h * self.rng.range_f32(0.80, 1.12);
                let v0 = sign_v * base_h * v_ratio * self.rng.range_f32(0.75, 1.15);
                // Leggera curvatura verticale durante la virata ampia (arco 3D fluido)
                let v1 = v0 * self.rng.range_f32(-0.35, 0.85);
                let inward0 = self.rng.range_f32(0.86, 1.02);
                let inward1 = self.rng.range_f32(0.86, 1.02);
                let entry = SplineVector {
                    h: h0,
                    v: v0,
                    inward: inward0,
                };
                let exit = SplineVector {
                    h: h1,
                    v: v1,
                    inward: inward1,
                };
                let fillet = self.rng.range_f32(p.sweep_fillet.0, p.sweep_fillet.1);
                (entry, exit, fillet, 0.0)
            }
            ManeuverMode::Glide => {
                let h = sign_h * self.rng.range_f32(p.glide_amp_h.0, p.glide_amp_h.1);
                let v = sign_v * self.rng.range_f32(0.0, 0.28);
                let inward = self.rng.range_f32(1.06, 1.22);
                let vec = SplineVector { h, v, inward };
                let fillet = self.rng.range_f32(p.glide_fillet.0, p.glide_fillet.1);
                (vec, vec, fillet, 0.0)
            }
        };

        // Adatta la durata minima del segmento all'ampiezza del raccordo di ingresso
        // (anche quando il segmento precedente era una breve planata), così l'accelerazione
        // laterale resta sempre limitata a `max_lat_accel`.
        let delta_in = ((entry.h - self.last_exit.h).powi(2) + (entry.v - self.last_exit.v).powi(2))
            .sqrt();
        let span_pref = (self.last_fillet_pref + fillet_pref)
            .max((1.875 * delta_in) / p.max_lat_accel);
        let tau_left = if self.cur_t == 0.0 {
            0.0
        } else {
            (0.5 * span_pref).min(0.45 * self.last_dur)
        };
        let min_tau_right = (span_pref - tau_left).max(0.15);
        let duration = (raw_dur * self.tempo_scale)
            .max(min_tau_right / 0.44)
            .max(0.80);

        let seg = ManeuverSegment {
            mode,
            start_t: self.cur_t,
            duration,
            entry,
            exit,
            fillet_pref,
            burst_gain,
        };

        self.cur_t += duration;
        self.last_mode = Some(mode);
        self.last_exit = exit;
        self.last_dur = duration;
        self.last_fillet_pref = fillet_pref;
        if mode != ManeuverMode::Glide {
            self.last_sign_h = sign_h;
            self.last_sign_v = sign_v;
        }
        let avg_h = 0.5 * (entry.h + exit.h);
        let avg_v = 0.5 * (entry.v + exit.v);
        self.bias_h = self.bias_h * 0.84 + avg_h * duration * 0.50;
        self.bias_v = self.bias_v * 0.80 + avg_v * duration * 0.50;

        seg
    }
}

/// Calcola le semi-ampiezze `(tau_left, tau_right)` del raccordo spline C² sul confine
/// tra `prev` e `curr`. Se `prev` è corto, `curr` assorbe il resto del raccordo così
/// la curva rimane sempre dolce (senza mai violare `max_lat_accel`) e senza sovrapposizioni.
#[inline]
fn boundary_fillet_sides(
    prev_dur: f32,
    curr_dur: f32,
    prev_pref: f32,
    curr_pref: f32,
    prev_exit: SplineVector,
    curr_entry: SplineVector,
    max_lat_accel: f32,
) -> (f32, f32) {
    let delta_lat = ((curr_entry.h - prev_exit.h).powi(2) + (curr_entry.v - prev_exit.v).powi(2))
        .sqrt();
    // Picco derivata di smootherstep a s=0.5 è 1.875: accel_max = (1.875 / span) * delta_lat.
    let span_pref = (prev_pref + curr_pref).max((1.875 * delta_lat) / max_lat_accel);
    let tau_left = (0.5 * span_pref).min(0.45 * prev_dur).max(0.05);
    let tau_right = (span_pref - tau_left).min(0.45 * curr_dur).max(0.05);
    (tau_left, tau_right)
}

/// Valuta la spline di manovra C² a raccordi arrotondati al tempo scalato `t`.
fn eval_maneuver_spline(enemy: &Enemy, t: f32) -> SplineVector {
    let t = t.max(0.0);
    let mut gen = ManeuverGen::new(enemy);
    let max_lat_accel = gen.params.max_lat_accel;

    // Segmento virtuale di ingresso prima di t = 0: volo dritto verso la torretta.
    let mut prev_exit = SplineVector::STRAIGHT;
    let mut prev_dur = 1.6_f32;
    let mut prev_fillet_pref = 0.45_f32;

    let mut curr = gen.next_segment();
    // Limite superiore di sicurezza per evitare loop infiniti con tempi patologici.
    let mut steps = 0usize;
    while curr.start_t + curr.duration <= t && steps < 4096 {
        prev_exit = curr.exit;
        prev_dur = curr.duration;
        prev_fillet_pref = curr.fillet_pref;
        curr = gen.next_segment();
        steps += 1;
    }
    let next = gen.next_segment();

    let (in_left, in_right) = if curr.start_t == 0.0 {
        let delta0 = (curr.entry.h.powi(2) + curr.entry.v.powi(2)).sqrt();
        let span0 = (prev_fillet_pref + curr.fillet_pref).max((1.875 * delta0) / max_lat_accel);
        (0.0, span0.min(0.45 * curr.duration).max(0.05))
    } else {
        boundary_fillet_sides(
            prev_dur,
            curr.duration,
            prev_fillet_pref,
            curr.fillet_pref,
            prev_exit,
            curr.entry,
            max_lat_accel,
        )
    };
    let (out_left, out_right) = boundary_fillet_sides(
        curr.duration,
        next.duration,
        curr.fillet_pref,
        next.fillet_pref,
        curr.exit,
        next.entry,
        max_lat_accel,
    );

    let local_t = (t - curr.start_t).clamp(0.0, curr.duration);

    if local_t < in_right {
        // Parte destra (o intera se t=0) del raccordo quintico C² sul confine `curr.start_t`.
        let span = (in_left + in_right).max(1e-4);
        let s = (in_left + local_t) / span;
        return prev_exit.lerp(curr.entry, smootherstep(s));
    }

    let exit_start = curr.duration - out_left;
    if local_t > exit_start {
        // Parte sinistra del raccordo quintico C² sul confine `curr.start_t + curr.duration`.
        let span = (out_left + out_right).max(1e-4);
        let s = (local_t - exit_start) / span;
        return curr.exit.lerp(next.entry, smootherstep(s));
    }

    // Zona interna del segmento `[in_right, duration - out_left]`
    let inner_len = (exit_start - in_right).max(1e-4);
    let u = ((local_t - in_right) / inner_len).clamp(0.0, 1.0);
    match curr.mode {
        ManeuverMode::WideSweep => curr.entry.lerp(curr.exit, smootherstep(u)),
        ManeuverMode::Dart => {
            let boost = 1.0 + curr.burst_gain * smooth_pulse(u);
            SplineVector {
                h: curr.entry.h * boost,
                v: curr.entry.v * boost,
                inward: curr.entry.inward,
            }
        }
        ManeuverMode::Glide => curr.entry,
    }
}

/// Base ortonormale `(right, up)` continua fino a ~84° di elevazione, evitando il flip a 67° di `cannon_aim_basis`.
fn approach_basis(inward_dir: Vec3) -> (Vec3, Vec3) {
    let up_ref = if inward_dir.y.abs() > 0.995 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let right_d = inward_dir.cross(up_ref).normalize_or_zero();
    let up_d = right_d.cross(inward_dir).normalize_or_zero();
    (right_d, up_d)
}

/// Calcola il vettore velocità istantaneo di avvicinamento di un avversario verso `player_center`.
///
/// - **Sonda (`Scout`)** e **Caccia (`Striker`)**: movimento evasivo ampio, non sinusoidale,
///   a raccordi spline C² arrotondati ma con scatti rapidi alternati ad ampie virate e brevi affondi.
/// - **Corazzato (`Heavy`)**: mantiene la traiettoria sinusoidale lenta e pesante classica.
pub fn compute_enemy_approach_velocity(
    enemy: &Enemy,
    player_center: Vec3,
    enemy_speed_mult: f32,
    dome_trajectory_pct: u8,
) -> Vec3 {
    let to_player = player_center - enemy.pos;
    let dist = to_player.length();
    if dist <= 1e-4 {
        return Vec3::ZERO;
    }
    let inward_dir = to_player / dist;
    let traj_t = (dome_trajectory_pct.min(100) as f32) / 100.0;
    let orbit_sign = if enemy.id % 2 == 0 { 1.0_f32 } else { -1.0_f32 };
    let orbit_dir = Vec3::new(-inward_dir.z, 0.0, inward_dir.x).normalize_or_zero();

    if enemy.kind == EnemyKind::Heavy {
        let (side_h, side_v) = cannon_aim_basis(inward_dir);
        let weave_scale = ((dist - BARRIER_RADIUS) / 10.0).clamp(0.15, 1.0);
        let sway_h = (enemy.weave_time * enemy.weave_freq_h + enemy.weave_phase_h).sin()
            * enemy.weave_amp_h
            * weave_scale
            * traj_t;
        let sway_v = (enemy.weave_time * enemy.weave_freq_v + enemy.weave_phase_v).sin()
            * enemy.weave_amp_v
            * weave_scale
            * traj_t;
        let orbit_v = orbit_dir * (orbit_sign * 0.35 * traj_t * weave_scale);
        let mut move_vec = inward_dir + side_h * sway_h + side_v * sway_v + orbit_v;
        if enemy.pos.y < enemy.radius + 1.0 && move_vec.y < 0.0 {
            move_vec.y *= 0.2;
        }
        let move_dir = move_vec.normalize_or_zero();
        // Se il Corazzato sta scendendo dall'orbita esterna (~90 m) verso la cupola (ellissoide = 1.0),
        // mantiene una velocità d'ingresso scorrevole che decelera dolcemente esattamente sul bordo cupola
        let dome_norm = crate::state::dome_ellipsoid_norm(enemy.pos);
        let outside_t = ((dome_norm - 0.96) / 0.85).clamp(0.0, 1.0);
        let entry_boost = 1.0 + 38.0 * outside_t * (0.60 + 0.40 * outside_t);
        return move_dir * (enemy.speed * enemy_speed_mult * entry_boost);
    }

    let (side_h, side_v) = approach_basis(inward_dir);
    let sample = eval_maneuver_spline(enemy, enemy.weave_time);

    // Attenuazione dolce avvicinandosi alla cupola protettiva interna (r = BARRIER_RADIUS).
    let close_t = ((dist - BARRIER_RADIUS) / 9.5).clamp(0.0, 1.0);
    let weave_scale = 0.16 + 0.84 * smootherstep(close_t);

    let lat_h = sample.h * weave_scale * traj_t;
    let mut lat_v = sample.v * weave_scale * traj_t;

    // Cuscino morbido allo zenit: evita di superare ~72° di elevazione per mantenere la base stabile.
    let zenith_ratio = -inward_dir.y; // = (enemy.pos.y - player_center.y) / dist
    if zenith_ratio > 0.86 && lat_v > 0.0 {
        let z_damp = 1.0 - smootherstep((zenith_ratio - 0.86) / 0.10);
        lat_v *= z_damp;
    }

    // Cuscino morbido verso la volta della cupola esterna.
    let dome_norm = ((enemy.pos.x / DOME_RADIUS_XZ).powi(2)
        + (enemy.pos.y / DOME_HEIGHT_Y).powi(2)
        + (enemy.pos.z / DOME_RADIUS_XZ).powi(2))
    .sqrt();
    let dome_blend = smootherstep((dome_norm - 0.90) / 0.08);
    let inward_factor_raw = sample.inward + (sample.inward.max(1.0) - sample.inward) * dome_blend;
    let inward_factor = 1.0 + (inward_factor_raw - 1.0) * traj_t;
    let orbit_v = orbit_dir * (orbit_sign * 0.45 * traj_t * weave_scale);

    let mut vel_unit = inward_dir * inward_factor + side_h * lat_h + side_v * lat_v + orbit_v;

    // Cuscino morbido sul terreno: curva dolcemente verso l'alto senza raschiare il suolo.
    let floor_min = enemy.radius + 0.65;
    if enemy.pos.y < enemy.radius + 3.4 {
        let ground_t = smootherstep((enemy.pos.y - floor_min) / 2.75);
        if vel_unit.y < 0.0 {
            vel_unit.y *= ground_t;
        }
        vel_unit.y += (1.0 - ground_t) * 0.45;
    }

    // Limite morbido di quota massima vicino al vertice della cupola.
    if enemy.pos.y > DOME_HEIGHT_Y * 0.90 && vel_unit.y > 0.0 {
        let roof_t = 1.0 - smootherstep((enemy.pos.y - DOME_HEIGHT_Y * 0.90) / (DOME_HEIGHT_Y * 0.08));
        vel_unit.y *= roof_t;
    }

    vel_unit * (enemy.speed * enemy_speed_mult)
}

/// Esito dell'avanzamento di un singolo frame di volo per un avversario.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyStepOutcome {
    /// L'avversario continua il proprio volo attivo.
    Active,
    /// L'avversario ha raggiunto la barriera protettiva interna.
    ReachedBarrier,
    /// L'avversario si è disimpegnato volontariamente ed è scomparso nello spazio profondo.
    RetreatedOut,
}

/// Legge oraria C∞ monotona in `[0, 1]` con forte accelerazione centrale nello spazio profondo
/// e decelerazione dolce fino a raccordarsi alla velocità normale sulla cupola esterna (`s'(1) ≈ 0.035`).
#[inline]
pub fn deep_approach_ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    0.035 * u + 0.14 * (2.0 * u - u * u) + 0.825 * smootherstep(u)
}

/// Valuta una curva di Bézier cubica al parametro `s` in `[0, 1]`.
#[inline]
fn eval_cubic_bezier(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, s: f32) -> Vec3 {
    let oms = 1.0 - s;
    let oms2 = oms * oms;
    let s2 = s * s;
    p0 * (oms2 * oms) + p1 * (3.0 * oms2 * s) + p2 * (3.0 * oms * s2) + p3 * (s2 * s)
}

/// Softplus morbido C∞ per garantire `val >= min_val` senza alcun punto spigoloso.
#[inline]
fn soft_max(val: f32, min_val: f32, margin: f32) -> f32 {
    let x = (val - min_val) / margin;
    if x >= 6.0 {
        val
    } else {
        let sp = if x > 0.0 {
            x + (-x).exp().ln_1p()
        } else {
            x.exp().ln_1p()
        };
        min_val + sp * margin
    }
}

/// Devia in modo continuo C² qualsiasi posizione che entri nella fascia attorno al piano
/// terreno (`y = 0`), spingendola radialmente fuori dal perimetro dell'isola (`GROUND_ISLAND_CLEAR_R = 66.5 m`).
/// Nello spazio profondo sotto il piano (`y < -36 m`) lascia libero il passaggio anche sotto il centro
/// dell'isola, così gli avversari possono salire quasi perpendicolarmente verso il fondo del piano
/// per poi deviare dolcemente verso il bordo senza mai toccarlo né bucarlo.
fn avoid_ground_plane_disk(mut pos: Vec3, fallback_dir_xz: Vec3, enemy_radius: f32) -> Vec3 {
    let top_fade = 4.5 + enemy_radius;
    let top_hard = 0.6 + enemy_radius;
    let bot_hard = -4.5 - enemy_radius;
    let bot_fade = -36.0 - enemy_radius;
    if pos.y > bot_fade && pos.y < top_fade {
        let weight = if pos.y >= top_hard {
            smootherstep((top_fade - pos.y) / (top_fade - top_hard).max(0.5))
        } else if pos.y <= bot_hard {
            smootherstep((pos.y - bot_fade) / (bot_hard - bot_fade).max(0.5))
        } else {
            1.0
        };
        let rim_r = GROUND_ISLAND_CLEAR_R + enemy_radius;
        let r_xz = (pos.x * pos.x + pos.z * pos.z).sqrt();
        if r_xz < rim_r + 20.0 {
            let safe_r = soft_max(r_xz, rim_r, 6.0);
            let target_r = r_xz + (safe_r - r_xz) * weight;
            if target_r > r_xz + 1e-4 {
                let dir_xz = if r_xz > 1e-3 {
                    Vec3::new(pos.x / r_xz, 0.0, pos.z / r_xz)
                } else {
                    fallback_dir_xz
                };
                pos.x = dir_xz.x * target_r;
                pos.z = dir_xz.z * target_r;
            }
        }
    }
    pos
}

/// Valuta la posizione 3D lungo la traiettoria di avvicinamento dallo spazio profondo (`s` in `[0, 1]`).
pub fn eval_deep_approach_pos(enemy: &Enemy, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    let p0 = enemy.approach_start;
    let p1 = enemy.approach_ctrl1;
    let p2 = enemy.approach_ctrl2;
    let p3 = enemy.approach_entry;

    let pos = match enemy.approach_style {
        ApproachStyle::Direct | ApproachStyle::Spline => eval_cubic_bezier(p0, p1, p2, p3, s),
        ApproachStyle::Spiral => {
            // La spirale si avvolge attorno alla spina Bézier curva `(p0..p3)`: così anche chi arriva
            // da sotto il piano avvolge a elica il percorso aggirando l'isola verso la cupola superiore!
            let base = eval_cubic_bezier(p0, p1, p2, p3, s);
            let eps = 0.01_f32;
            let s0 = (s - eps).max(0.0);
            let s1 = (s + eps).min(1.0);
            let tang = (eval_cubic_bezier(p0, p1, p2, p3, s1)
                - eval_cubic_bezier(p0, p1, p2, p3, s0))
            .normalize_or_zero();
            let axis = if tang.length_squared() > 1e-4 {
                tang
            } else {
                (p3 - p0).normalize_or_zero()
            };
            let up_ref = if axis.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
            let right_ax = axis.cross(up_ref).normalize_or_zero();
            let up_ax = right_ax.cross(axis).normalize_or_zero();

            // Inviluppo a campana asimmetrica: parte a 0, si apre a elica ampia e si stringe dolcemente
            // fino a 0 esatto sul punto di ingresso della cupola esterna
            let env = (std::f32::consts::PI * s).sin().max(0.0).powf(1.15) * (1.0 - 0.55 * s);
            let rad = enemy.approach_spiral_radius * env;
            let angle =
                enemy.weave_phase_h + std::f32::consts::TAU * enemy.approach_spiral_turns * s;
            base + (right_ax * angle.cos() + up_ax * angle.sin()) * rad
        }
    };

    let fb_xz = {
        let d = Vec3::new(p3.x, 0.0, p3.z).normalize_or_zero();
        if d.length_squared() > 1e-4 { d } else { Vec3::NEG_Z }
    };
    avoid_ground_plane_disk(pos, fb_xz, enemy.radius)
}

/// Restituisce `true` se il nemico è un Corazzato che occupa già uno dei 2 slot in cupola
/// (già dentro oppure già impegnato nella discesa finale sotto la soglia orbitale).
#[inline]
pub fn heavy_holds_dome_slot(enemy: &Enemy) -> bool {
    if enemy.kind != EnemyKind::Heavy {
        return false;
    }
    match enemy.flight_phase {
        EnemyFlightPhase::InsideDome => true,
        EnemyFlightPhase::DeepApproach => {
            let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            r_xz <= HEAVY_ORBIT_RADIUS + 55.0 || enemy.approach_progress >= 0.65
        }
        EnemyFlightPhase::ReconSpiral
        | EnemyFlightPhase::Orbiting
        | EnemyFlightPhase::Retreating => false,
    }
}

/// Posizione 3D della parte anteriore (prua/punta) dell'avversario lungo il suo asse di volo (`heading`).
#[inline]
pub fn enemy_front_nose_pos(enemy: &Enemy, player_center: Vec3, front_extent: f32) -> Vec3 {
    let fwd = if enemy.heading.length_squared() > 1e-4 {
        enemy.heading.normalize()
    } else {
        (player_center - enemy.pos).normalize_or_zero()
    };
    enemy.pos + fwd * front_extent.max(0.0)
}

/// Restituisce `true` quando la parte anteriore (o il segmento centro -> punta anteriore)
/// dell'avversario tocca o penetra la cupola protettiva interna (`BARRIER_RADIUS`).
#[inline]
pub fn enemy_touches_inner_barrier(
    enemy: &Enemy,
    player_center: Vec3,
    front_extent: f32,
) -> bool {
    let nose = enemy_front_nose_pos(enemy, player_center, front_extent);
    crate::state::segment_hits_sphere(enemy.pos, nose, player_center, BARRIER_RADIUS)
}

/// Avanza di `dt` secondi il volo completo di un avversario (arrivo da lontano, eventuale orbita
/// d'attesa per Corazzati a 2× cupola, combattimento in cupola oppure disimpegno/fuga).
pub fn step_enemy_flight(
    enemy: &mut Enemy,
    player_center: Vec3,
    enemy_speed_mult: f32,
    dt: f32,
    allow_heavy_dome_entry: bool,
    front_extent: f32,
    dome_trajectory_pct: u8,
    rng: &mut SimpleRng,
) -> EnemyStepOutcome {
    let dt = dt.clamp(1e-4, 0.1);
    match enemy.flight_phase {
        EnemyFlightPhase::DeepApproach => {
            let prev_pos = enemy.pos;
            let pace = 0.70 + 0.30 * enemy_speed_mult.clamp(0.25, 4.0);
            let du = (dt * pace) / enemy.approach_duration.max(2.0);
            enemy.approach_progress = (enemy.approach_progress + du).min(1.0);

            let s = deep_approach_ease(enemy.approach_progress);
            let next_pos = eval_deep_approach_pos(enemy, s);
            let delta = next_pos - prev_pos;
            if delta.length_squared() > 1e-8 {
                enemy.vel = delta / dt;
            }
            enemy.pos = next_pos;

            match enemy.retreat_plan {
                RetreatPlan::FarApproach(trig) | RetreatPlan::NearDome(trig)
                    if enemy.approach_progress >= trig =>
                {
                    enemy.begin_retreat(player_center, rng);
                    return EnemyStepOutcome::Active;
                }
                _ => {}
            }

            // Limite massimo 2 Corazzate in cupola: se ci sono già 2 Corazzate impegnate,
            // le altre deviano con largo anticipo (~145 m) in orbita attorno alla cupola a distanza doppia (~90 m)
            if enemy.kind == EnemyKind::Heavy && !allow_heavy_dome_entry {
                let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
                if r_xz <= HEAVY_ORBIT_RADIUS + 55.0 || enemy.approach_progress >= 0.65 {
                    enemy.flight_phase = EnemyFlightPhase::Orbiting;
                    enemy.weave_time = 0.0;
                    return EnemyStepOutcome::Active;
                }
            }

            // Spirale di ricognizione attorno alla cupola esterna (1..2.3 giri) prima di scegliere
            // punto/momento d'ingresso oppure di desistere e dileguarsi
            if enemy.recon_turns_total > 0.0 {
                let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
                let ready_for_recon = (r_xz <= 122.0 && enemy.pos.y >= 4.0)
                    || (enemy.approach_progress >= 0.84 && enemy.pos.y >= 2.0);
                if ready_for_recon {
                    let rad_dir = if r_xz > 1e-3 {
                        Vec3::new(enemy.pos.x / r_xz, 0.0, enemy.pos.z / r_xz)
                    } else {
                        Vec3::NEG_Z
                    };
                    let tang_ccw = Vec3::new(-rad_dir.z, 0.0, rad_dir.x);
                    let tang_proj = enemy.vel.dot(tang_ccw);
                    if tang_proj.abs() > 0.5 {
                        enemy.recon_dir_sign = tang_proj.signum();
                    }
                    enemy.recon_start_radius = r_xz.clamp(68.0, 128.0);
                    enemy.recon_angle_accum = 0.0;
                    enemy.flight_phase = EnemyFlightPhase::ReconSpiral;
                    enemy.weave_time = 0.0;
                    return EnemyStepOutcome::Active;
                }
            }

            if enemy.approach_progress >= 1.0 {
                enemy.flight_phase = EnemyFlightPhase::InsideDome;
                enemy.weave_time = 0.0;
            }
            EnemyStepOutcome::Active
        }
        EnemyFlightPhase::ReconSpiral => {
            enemy.weave_time += dt;
            // Se è una Corazzata e ci sono già 2 Corazzate impegnate in cupola, passa subito
            // nell'orbita d'attesa esterna (~90 m) senza aspettare oltre
            if enemy.kind == EnemyKind::Heavy && !allow_heavy_dome_entry {
                enemy.flight_phase = EnemyFlightPhase::Orbiting;
                enemy.weave_time = 0.0;
                return EnemyStepOutcome::Active;
            }
            let total_angle = enemy.recon_turns_total.max(0.5) * std::f32::consts::TAU;
            let progress = (enemy.recon_angle_accum / total_angle).clamp(0.0, 1.0);
            let will_abort =
                matches!(enemy.retreat_plan, RetreatPlan::AfterRecon | RetreatPlan::NearDome(_));

            let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            let rad_dir = if r_xz > 1e-3 {
                Vec3::new(enemy.pos.x / r_xz, 0.0, enemy.pos.z / r_xz)
            } else {
                Vec3::NEG_Z
            };
            let orbit_sign = if enemy.recon_dir_sign < 0.0 { -1.0 } else { 1.0 };
            let tang_dir = Vec3::new(-rad_dir.z * orbit_sign, 0.0, rad_dir.x * orbit_sign);

            if progress >= 1.0 {
                if will_abort {
                    enemy.begin_retreat(player_center, rng);
                    return EnemyStepOutcome::Active;
                }
                // Ingresso deciso nella cupola dal punto scelto al termine della spirale di ricognizione
                let entry_target = Vec3::new(
                    rad_dir.x * (DOME_RADIUS_XZ * 0.68),
                    enemy.pos.y.clamp(12.0, 22.0),
                    rad_dir.z * (DOME_RADIUS_XZ * 0.68),
                );
                let to_entry = (entry_target - enemy.pos).normalize_or_zero();
                let dive_speed = match enemy.kind {
                    EnemyKind::Scout => (enemy.speed * enemy_speed_mult * 8.5).clamp(18.0, 34.0),
                    EnemyKind::Striker => (enemy.speed * enemy_speed_mult * 10.5).clamp(16.0, 28.0),
                    EnemyKind::Heavy => (enemy.speed * enemy_speed_mult * 16.0).clamp(13.0, 22.0),
                };
                let desired_vel = to_entry * dive_speed;
                let blend_rate = match enemy.kind {
                    EnemyKind::Scout => 3.2,
                    EnemyKind::Striker => 2.6,
                    EnemyKind::Heavy => 1.6,
                };
                let blend = 1.0 - (-blend_rate * dt).exp();
                enemy.vel = if enemy.vel.length_squared() > 1e-4 {
                    enemy.vel.lerp(desired_vel, blend)
                } else {
                    desired_vel
                };
                enemy.pos += enemy.vel * dt;
                enemy.pos = avoid_ground_plane_disk(enemy.pos, rad_dir, enemy.radius);
                if enemy.is_inside_dome() {
                    enemy.flight_phase = EnemyFlightPhase::InsideDome;
                    enemy.weave_time = 0.0;
                }
                return EnemyStepOutcome::Active;
            }

            // Spirale in chiusura progressiva attorno alla cupola esterna con lieve ondulazione di quota
            let r_end = if will_abort { 60.0 } else { 52.0 };
            let r_start = enemy.recon_start_radius.max(r_end + 12.0);
            let target_r = r_start * (1.0 - progress)
                + r_end * progress
                + 3.5 * (progress * std::f32::consts::TAU * 1.3 + enemy.weave_phase_h).sin();
            let base_y = 14.0 + ((enemy.id % 5) as f32) * 3.2;
            let target_y = (base_y
                + 6.5 * (progress * std::f32::consts::TAU * 1.15 + enemy.weave_phase_v).sin())
            .clamp(10.0, 34.0);

            let tang_speed = match enemy.kind {
                EnemyKind::Scout => (enemy.speed * enemy_speed_mult * 13.0).clamp(30.0, 48.0),
                EnemyKind::Striker => (enemy.speed * enemy_speed_mult * 17.5).clamp(26.0, 40.0),
                EnemyKind::Heavy => (enemy.speed * enemy_speed_mult * 26.0).clamp(20.0, 28.0),
            };
            let rad_vel = ((target_r - r_xz) * 0.55).clamp(-18.0, 22.0);
            let y_vel = ((target_y - enemy.pos.y) * 0.42).clamp(-8.0, 8.0);
            let desired_vel = tang_dir * tang_speed + rad_dir * rad_vel + Vec3::Y * y_vel;

            let inward_speed = -(enemy.vel.x * rad_dir.x + enemy.vel.z * rad_dir.z);
            let base_blend: f32 = match enemy.kind {
                EnemyKind::Scout => 2.2,
                EnemyKind::Striker => 1.8,
                EnemyKind::Heavy => 0.95,
            };
            let blend_rate = if r_xz < target_r + 10.0 && inward_speed > 8.0 {
                base_blend.max(2.9)
            } else {
                base_blend
            };
            let blend = 1.0 - (-blend_rate * dt).exp();
            enemy.vel = if enemy.vel.length_squared() > 1e-4 {
                enemy.vel.lerp(desired_vel, blend)
            } else {
                desired_vel
            };
            enemy.pos += enemy.vel * dt;

            // Durante i giri di ricognizione resta rigorosamente fuori dalla cupola esterna
            let min_recon_r = DOME_RADIUS_XZ * 1.12;
            let new_r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            if new_r_xz < min_recon_r && new_r_xz > 1e-3 {
                let scale = min_recon_r / new_r_xz;
                enemy.pos.x *= scale;
                enemy.pos.z *= scale;
            }
            enemy.pos = avoid_ground_plane_disk(enemy.pos, rad_dir, enemy.radius);

            let actual_tang = (enemy.vel.x * tang_dir.x + enemy.vel.z * tang_dir.z).abs();
            enemy.recon_angle_accum += (actual_tang.max(tang_speed * 0.45) * dt) / r_xz.max(25.0);
            EnemyStepOutcome::Active
        }
        EnemyFlightPhase::Orbiting => {
            enemy.weave_time += dt;
            // Se si è liberato uno slot tra le 2 Corazzate in cupola, rompe l'orbita e scende dolcemente dentro
            if allow_heavy_dome_entry {
                enemy.flight_phase = EnemyFlightPhase::InsideDome;
                enemy.weave_time = 0.0;
                return EnemyStepOutcome::Active;
            }
            // Eventuale disimpegno volontario pianificato vicino alla cupola
            if matches!(enemy.retreat_plan, RetreatPlan::NearDome(_)) && enemy.weave_time > 7.5 {
                enemy.begin_retreat(player_center, rng);
                return EnemyStepOutcome::Active;
            }

            let orbit_sign = if enemy.approach_spiral_turns != 0.0 {
                enemy.approach_spiral_turns.signum()
            } else if (enemy.id & 1) == 0 {
                1.0
            } else {
                -1.0
            };
            // Raggio orbitale ~2× cupola (90 m ± 9 m per evitare sovrapposizioni tra più Corazzate in orbita)
            let target_r = HEAVY_ORBIT_RADIUS + (((enemy.id % 5) as f32) - 2.0) * 4.5;
            let target_y = 18.0
                + ((enemy.id % 4) as f32) * 5.5
                + 3.5 * (enemy.weave_time * 0.08 + enemy.weave_phase_v).sin();

            let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            let rad_dir = if r_xz > 1e-3 {
                Vec3::new(enemy.pos.x / r_xz, 0.0, enemy.pos.z / r_xz)
            } else {
                Vec3::NEG_Z
            };
            let tang_dir = Vec3::new(-rad_dir.z * orbit_sign, 0.0, rad_dir.x * orbit_sign);

            let orbit_speed = (enemy.speed * enemy_speed_mult * 14.0).clamp(5.0, 14.0);
            let rad_vel = ((target_r - r_xz) * 0.40).clamp(-16.0, 20.0);
            let y_vel = ((target_y - enemy.pos.y) * 0.28).clamp(-6.0, 6.0);
            let desired_vel = tang_dir * orbit_speed + rad_dir * rad_vel + Vec3::Y * y_vel;

            // Transizione fluida in orbita; se la nave arriva veloce verso l'interno sotto target_r,
            // frena dolcemente la componente radiale per non sconfinare mai nella cupola
            let inward_speed = -(enemy.vel.x * rad_dir.x + enemy.vel.z * rad_dir.z);
            let blend_rate = if r_xz < target_r + 12.0 && inward_speed > 6.0 {
                2.8
            } else {
                1.05
            };
            let blend = 1.0 - (-blend_rate * dt).exp();
            enemy.vel = if enemy.vel.length_squared() > 1e-4 {
                enemy.vel.lerp(desired_vel, blend)
            } else {
                desired_vel
            };
            enemy.pos += enemy.vel * dt;

            // Mantiene comunque sicurezza fuori dalla cupola e fuori dal disco terreno
            let min_orbit_r = DOME_RADIUS_XZ * 1.38;
            let new_r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            if new_r_xz < min_orbit_r && new_r_xz > 1e-3 {
                let scale = min_orbit_r / new_r_xz;
                enemy.pos.x *= scale;
                enemy.pos.z *= scale;
            }
            let fb_xz = rad_dir;
            enemy.pos = avoid_ground_plane_disk(enemy.pos, fb_xz, enemy.radius);
            EnemyStepOutcome::Active
        }
        EnemyFlightPhase::InsideDome => {
            let dist = (player_center - enemy.pos).length();
            if enemy_touches_inner_barrier(enemy, player_center, front_extent) {
                return EnemyStepOutcome::ReachedBarrier;
            }
            if let RetreatPlan::InsideDome(trig_dist) = enemy.retreat_plan {
                if dist <= trig_dist {
                    enemy.begin_retreat(player_center, rng);
                    return EnemyStepOutcome::Active;
                }
            }

            enemy.weave_time += dt * enemy_speed_mult;
            let desired_vel = compute_enemy_approach_velocity(
                enemy,
                player_center,
                enemy_speed_mult,
                dome_trajectory_pct,
            );
            // Filtraggio inerziale morbido della velocità: elimina ogni spigolo sia al passaggio
            // dalla tratta profonda dentro la cupola sia nelle inversioni di virata
            if enemy.vel.length_squared() > 1e-4 {
                let vel_rate = match enemy.kind {
                    EnemyKind::Scout => 3.6,
                    EnemyKind::Striker => 2.9,
                    // Corazzato: grande inerzia da nave pesante, curve ultra-morbide e realistiche
                    EnemyKind::Heavy => 0.85,
                };
                let blend = 1.0 - (-vel_rate * dt).exp();
                enemy.vel = enemy.vel.lerp(desired_vel, blend);
            } else {
                enemy.vel = desired_vel;
            }
            enemy.pos += enemy.vel * dt;
            if enemy.pos.y < enemy.radius + 0.45 {
                enemy.pos.y = enemy.radius + 0.45;
            }
            if enemy_touches_inner_barrier(enemy, player_center, front_extent) {
                return EnemyStepOutcome::ReachedBarrier;
            }
            EnemyStepOutcome::Active
        }
        EnemyFlightPhase::Retreating => {
            enemy.retreat_time += dt;
            let cur_dir = if enemy.vel.length_squared() > 1e-4 {
                enemy.vel.normalize()
            } else if enemy.heading.length_squared() > 1e-4 {
                enemy.heading.normalize()
            } else {
                enemy.retreat_dir
            };

            let mut target_dir = enemy.retreat_dir.normalize_or_zero();
            if target_dir.length_squared() < 1e-4 {
                target_dir = Vec3::new(0.0, 0.5, -0.866);
            }
            // Se si trova sopra il disco terreno ed è basso, impenna dolcemente verso l'alto durante la virata
            let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            if r_xz < GROUND_ISLAND_CLEAR_R + 12.0 && enemy.pos.y >= 0.0 && enemy.pos.y < enemy.radius + 4.5 && target_dir.y < 0.35 {
                target_dir = (target_dir + Vec3::Y * 0.45).normalize();
            }

            // Virata ampia e dolce in disimpegno (niente ganci stretti)
            let turn_rate = match enemy.kind {
                EnemyKind::Scout => 1.35,
                EnemyKind::Striker => 1.15,
                EnemyKind::Heavy => 0.85,
            };
            let turn_blend = 1.0 - (-turn_rate * dt).exp();
            let mut next_dir = cur_dir.lerp(target_dir, turn_blend);
            if next_dir.length_squared() < 1e-4 {
                // Evita cancellazione su virata quasi a 180°
                let side = cur_dir.cross(Vec3::Y).normalize_or_zero();
                let side = if side.length_squared() > 1e-4 { side } else { Vec3::X };
                next_dir = (cur_dir + side * 0.45 + Vec3::Y * 0.25).normalize();
            } else {
                next_dir = next_dir.normalize();
            }

            let cur_speed = enemy.vel.length().max(enemy.speed * enemy_speed_mult);
            let target_speed =
                (enemy.speed * enemy_speed_mult).max(2.0) + 108.0 * smootherstep(enemy.retreat_time / 4.2);
            let speed_blend = 1.0 - (-2.2 * dt).exp();
            let next_speed = cur_speed + (target_speed - cur_speed) * speed_blend;

            enemy.vel = next_dir * next_speed;
            enemy.pos += enemy.vel * dt;
            // Protegge l'isola/terreno anche durante una fuga: libero di volare sotto il piano solo fuori dal bordo
            let new_r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
            if new_r_xz < GROUND_ISLAND_CLEAR_R + enemy.radius {
                if enemy.pos.y < enemy.radius + 0.65 && enemy.pos.y > -2.5 {
                    enemy.pos.y = enemy.radius + 0.65;
                } else if enemy.pos.y <= -2.5 {
                    let fb_xz = Vec3::new(enemy.retreat_dir.x, 0.0, enemy.retreat_dir.z)
                        .normalize_or_zero();
                    let fb_xz = if fb_xz.length_squared() > 1e-4 { fb_xz } else { Vec3::NEG_Z };
                    enemy.pos = avoid_ground_plane_disk(enemy.pos, fb_xz, enemy.radius);
                }
            }
            if (enemy.pos - player_center).length() >= DEEP_DESPAWN_DIST {
                return EnemyStepOutcome::RetreatedOut;
            }
            EnemyStepOutcome::Active
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{spawn_enemy_on_dome, SimpleRng};

    fn make_enemy_of_kind(kind: EnemyKind, seed_id: u64) -> Enemy {
        let mut rng = SimpleRng::from_time();
        // Usa un posizionamento deterministico a 42 m sull'asse -Z a quota 14 m
        let mut e = spawn_enemy_on_dome(&mut rng, Vec3::new(0.0, 0.15, 0.0), seed_id);
        e.kind = kind;
        e.speed = kind.speed();
        e.radius = kind.radius();
        e.pos = Vec3::new(0.0, 14.0, -42.0);
        e.weave_time = 0.0;
        e.weave_phase_h = ((seed_id % 360) as f32).to_radians();
        e.weave_phase_v = (((seed_id * 73) % 360) as f32).to_radians();
        e
    }

    #[test]
    fn spline_is_c1_smooth_without_sharp_corners() {
        for kind in [EnemyKind::Scout, EnemyKind::Striker] {
            for seed in 1..=10u64 {
                let enemy = make_enemy_of_kind(kind, seed * 17);
                let dt = 0.005_f32;
                let mut prev = eval_maneuver_spline(&enemy, 0.0);
                let mut max_delta = 0.0_f32;
                let mut max_speed_lat = 0.0_f32;
                let mut min_speed_lat = f32::MAX;
                for i in 1..=8000 {
                    let t = i as f32 * dt;
                    let cur = eval_maneuver_spline(&enemy, t);
                    let dh = cur.h - prev.h;
                    let dv = cur.v - prev.v;
                    let di = cur.inward - prev.inward;
                    let delta = (dh * dh + dv * dv + di * di).sqrt();
                    max_delta = max_delta.max(delta);
                    let lat_mag = (cur.h * cur.h + cur.v * cur.v).sqrt();
                    max_speed_lat = max_speed_lat.max(lat_mag);
                    if t > 1.5 {
                        min_speed_lat = min_speed_lat.min(lat_mag);
                    }
                    prev = cur;
                }
                // Con dt=0.005 s una spline C² non deve mai presentare salti bruschi (> 0.25 per step)
                assert!(
                    max_delta < 0.25,
                    "{kind:?} seed={seed}: salto brusco rilevato max_delta={max_delta}"
                );
                // Deve avere sia variazioni percepibili (scatti morbidi) sia momenti più calmi
                assert!(
                    max_speed_lat > 1.05,
                    "{kind:?} seed={seed}: ampiezza laterale troppo piccola ({max_speed_lat})"
                );
                assert!(
                    min_speed_lat < 0.95,
                    "{kind:?} seed={seed}: poca variazione scatto/pausa (min={min_speed_lat})"
                );
            }
        }
    }

    #[test]
    fn scout_and_striker_have_wide_excursion_and_reach_barrier() {
        let player_center = Vec3::new(0.0, 0.15, 0.0);
        let dt = 0.04_f32; // 25 FPS

        for kind in [EnemyKind::Scout, EnemyKind::Striker] {
            let mut sum_peak_off_axis = 0.0_f32;
            let mut sum_peak_deg = 0.0_f32;
            let mut sum_flight_secs = 0.0_f32;
            let mut worst_turn_deg = 0.0_f32;
            let trials = 20u64;

            for seed in 1..=trials {
                let mut enemy = make_enemy_of_kind(kind, seed * 31 + 5);
                let start_dir = (enemy.pos - player_center).normalize();
                let mut peak_off_axis = 0.0_f32;
                let mut peak_angle_deg = 0.0_f32;
                let mut reached = false;
                let mut prev_dir = Vec3::ZERO;
                let mut max_turn_deg_per_frame = 0.0_f32;
                let mut flight_steps = 0usize;

                for step in 0..4500 {
                    let dist = (player_center - enemy.pos).length();
                    if dist <= BARRIER_RADIUS {
                        reached = true;
                        flight_steps = step;
                        break;
                    }
                    enemy.weave_time += dt;
                    enemy.vel = compute_enemy_approach_velocity(&enemy, player_center, 1.0, 100);
                    enemy.pos += enemy.vel * dt;
                    assert!(
                        enemy.pos.y >= enemy.radius + 0.40,
                        "{kind:?} seed={seed} step={step}: troppo vicino al terreno y={}",
                        enemy.pos.y
                    );

                    let cur_dir = enemy.vel.normalize_or_zero();
                    if step > 0 {
                        let turn_deg = prev_dir.dot(cur_dir).clamp(-1.0, 1.0).acos().to_degrees();
                        max_turn_deg_per_frame = max_turn_deg_per_frame.max(turn_deg);
                    }
                    prev_dir = cur_dir;

                    let rel = enemy.pos - player_center;
                    let proj = rel.dot(start_dir);
                    let off_axis = (rel - start_dir * proj).length();
                    let angle_deg = rel
                        .normalize_or_zero()
                        .dot(start_dir)
                        .clamp(-1.0, 1.0)
                        .acos()
                        .to_degrees();
                    peak_off_axis = peak_off_axis.max(off_axis);
                    peak_angle_deg = peak_angle_deg.max(angle_deg);
                }

                assert!(reached, "{kind:?} seed={seed} non ha raggiunto la barriera!");
                // Svolta fluida per frame a 25 FPS (niente spigoli istantanei)
                assert!(
                    max_turn_deg_per_frame < 24.0,
                    "{kind:?} seed={seed}: svolta troppo brusca ({max_turn_deg_per_frame}°/frame)"
                );
                worst_turn_deg = worst_turn_deg.max(max_turn_deg_per_frame);
                sum_peak_off_axis += peak_off_axis;
                sum_peak_deg += peak_angle_deg;
                sum_flight_secs += flight_steps as f32 * dt;
            }

            let avg_off_axis = sum_peak_off_axis / trials as f32;
            let avg_deg = sum_peak_deg / trials as f32;
            // Deviazione morbida e contenuta ma non piatta
            assert!(
                avg_off_axis > 2.0,
                "{kind:?}: deviazione media fuori asse troppo stretta ({avg_off_axis:.2} m, {avg_deg:.1}°)"
            );
            assert!(
                avg_deg > 4.2,
                "{kind:?}: deviazione angolare media troppo piccola ({avg_deg:.1}°)"
            );
            assert!(
                sum_flight_secs > 0.0 && worst_turn_deg < 16.0,
                "{kind:?}: metriche di volo anomale"
            );
        }
    }

    #[test]
    fn heavy_keeps_classic_behavior_and_reaches_barrier() {
        let player_center = Vec3::new(0.0, 0.15, 0.0);
        let mut enemy = make_enemy_of_kind(EnemyKind::Heavy, 42);
        enemy.weave_amp_h = 0.35;
        enemy.weave_amp_v = 0.15;
        enemy.weave_freq_h = 0.28;
        enemy.weave_freq_v = 0.25;
        let dt = 0.04_f32;
        let mut reached = false;
        for _ in 0..8000 {
            if (player_center - enemy.pos).length() <= BARRIER_RADIUS {
                reached = true;
                break;
            }
            enemy.weave_time += dt;
            enemy.vel = compute_enemy_approach_velocity(&enemy, player_center, 1.0, 100);
            enemy.pos += enemy.vel * dt;
        }
        assert!(reached, "Corazzato deve sempre raggiungere la barriera");
    }

    #[test]
    fn handles_extreme_spawns_and_max_speed_mult() {
        let player_center = Vec3::new(0.0, 0.15, 0.0);
        let dt = 0.04_f32;
        let spawns = [
            // Bassa quota vicino al terreno (phi ~ 10°)
            Vec3::new(0.0, 1.4, -44.0),
            // Alta quota vicino allo zenit (phi ~ 68°)
            Vec3::new(0.0, 27.1, -16.8),
        ];

        for kind in [EnemyKind::Scout, EnemyKind::Striker] {
            for &spawn_pos in &spawns {
                for &speed_mult in &[0.5_f32, 1.0, 3.0] {
                    for seed in 1..=5u64 {
                        let mut enemy = make_enemy_of_kind(kind, seed * 97 + 13);
                        enemy.pos = spawn_pos;
                        let mut reached = false;
                        for _ in 0..10_000 {
                            if (player_center - enemy.pos).length() <= BARRIER_RADIUS {
                                reached = true;
                                break;
                            }
                            enemy.weave_time += dt * speed_mult;
                            enemy.vel =
                                compute_enemy_approach_velocity(&enemy, player_center, speed_mult, 100);
                            assert!(enemy.vel.is_finite(), "Velocità non finita!");
                            enemy.pos += enemy.vel * dt;
                            if enemy.pos.y < enemy.radius + 0.45 {
                                enemy.pos.y = enemy.radius + 0.45;
                            }
                            // Non deve mai schizzare fuori dalla cupola esterna
                            let dome_norm = ((enemy.pos.x / DOME_RADIUS_XZ).powi(2)
                                + (enemy.pos.y / DOME_HEIGHT_Y).powi(2)
                                + (enemy.pos.z / DOME_RADIUS_XZ).powi(2))
                            .sqrt();
                            assert!(
                                dome_norm < 1.08,
                                "{kind:?} spawn={spawn_pos:?} mult={speed_mult} seed={seed}: uscito dalla cupola dome_norm={dome_norm:.3}"
                            );
                        }
                        assert!(
                            reached,
                            "{kind:?} spawn={spawn_pos:?} mult={speed_mult} seed={seed} non ha raggiunto la barriera"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn trajectories_are_non_sinusoidal_and_bursty() {
        // Verifica che la sequenza di manovre presenti sia scatti rapidi sia virate ampie
        // e non sia simmetrica/periodica come una sinusoide pura.
        for kind in [EnemyKind::Scout, EnemyKind::Striker] {
            let mut saw_same_side_double_move = false;
            let mut saw_wide_contrast = false;
            for seed in 1..=15u64 {
                let enemy = make_enemy_of_kind(kind, seed * 53 + 7);
                let mut gen = ManeuverGen::new(&enemy);
                let mut prev_sign = 0.0_f32;
                let mut min_amp = f32::MAX;
                let mut max_amp = 0.0_f32;
                let mut min_dur = f32::MAX;
                let mut max_dur = 0.0_f32;
                for _ in 0..25 {
                    let seg = gen.next_segment();
                    let amp = (seg.entry.h.powi(2) + seg.entry.v.powi(2)).sqrt();
                    min_amp = min_amp.min(amp);
                    max_amp = max_amp.max(amp);
                    min_dur = min_dur.min(seg.duration);
                    max_dur = max_dur.max(seg.duration);
                    if seg.mode != ManeuverMode::Glide {
                        let s = seg.entry.h.signum();
                        if prev_sign != 0.0 && s == prev_sign {
                            saw_same_side_double_move = true;
                        }
                        prev_sign = s;
                    }
                }
                if max_amp > min_amp * 4.0 && max_dur > min_dur * 2.0 {
                    saw_wide_contrast = true;
                }
            }
            assert!(
                saw_same_side_double_move,
                "{kind:?}: deve poter eseguire doppi scarti sullo stesso lato (non sinusoidale)"
            );
            assert!(
                saw_wide_contrast,
                "{kind:?}: deve alternare scatti intensi e fasi più calme con durate irregolari"
            );
        }
    }

    #[test]
    fn deep_approach_accelerates_then_decelerates_into_dome_for_all_styles() {
        use crate::state::{spawn_enemy_deep_space, DEEP_SPAWN_MAX_DIST, DEEP_SPAWN_MIN_DIST};

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);

        for style in [ApproachStyle::Spiral, ApproachStyle::Spline, ApproachStyle::Direct] {
            let mut enemy = spawn_enemy_deep_space(&mut rng, center, 100);
            enemy.approach_style = style;
            enemy.retreat_plan = RetreatPlan::None;
            enemy.recon_turns_total = 0.0;
            if style == ApproachStyle::Spiral && enemy.approach_spiral_radius < 1.0 {
                enemy.approach_spiral_turns = 1.6;
                enemy.approach_spiral_radius = 85.0;
            }

            let start_dist = enemy.pos.length();
            assert!(
                start_dist >= DEEP_SPAWN_MIN_DIST * 0.95 && start_dist <= DEEP_SPAWN_MAX_DIST * 1.05,
                "Spawn lontano atteso in [{DEEP_SPAWN_MIN_DIST}, {DEEP_SPAWN_MAX_DIST}], ottenuto {start_dist}"
            );
            assert!(!enemy.is_inside_dome(), "Non deve nascere dentro la cupola");

            let dt = 0.04_f32;
            let mut mid_peak_speed = 0.0_f32;
            let mut end_speed = 0.0_f32;
            let mut entered = false;

            for _ in 0..800 {
                let outcome = step_enemy_flight(&mut enemy, center, 1.0, dt, true, 0.0, 100, &mut rng);
                assert_eq!(outcome, EnemyStepOutcome::Active);
                if enemy.flight_phase == EnemyFlightPhase::DeepApproach {
                    let sp = enemy.vel.length();
                    if enemy.approach_progress > 0.25 && enemy.approach_progress < 0.70 {
                        mid_peak_speed = mid_peak_speed.max(sp);
                    }
                    if enemy.approach_progress > 0.96 {
                        end_speed = sp;
                    }
                } else if enemy.flight_phase == EnemyFlightPhase::InsideDome {
                    entered = true;
                    break;
                }
            }
            assert!(entered, "{style:?}: deve raggiungere la cupola esterna");
            assert!(enemy.is_inside_dome(), "{style:?}: all'ingresso deve risultare dentro la cupola");
            assert!(
                mid_peak_speed > end_speed * 2.5,
                "{style:?}: deve accelerare al centro ({mid_peak_speed:.1} m/s) e decelerare vicino alla cupola ({end_speed:.1} m/s)"
            );
        }
    }

    #[test]
    fn enemies_retreat_and_despawn_from_far_near_and_inside_dome() {
        use crate::state::spawn_enemy_deep_space;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);
        let plans = [
            RetreatPlan::FarApproach(0.45),
            RetreatPlan::NearDome(0.85),
            RetreatPlan::InsideDome(26.0),
        ];

        for (i, plan) in plans.into_iter().enumerate() {
            let mut enemy = spawn_enemy_deep_space(&mut rng, center, 200 + i as u64);
            enemy.retreat_plan = plan;
            let mut retreated_out = false;
            let mut saw_retreating = false;

            for _ in 0..4000 {
                let out = step_enemy_flight(&mut enemy, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
                if enemy.flight_phase == EnemyFlightPhase::Retreating {
                    saw_retreating = true;
                }
                if out == EnemyStepOutcome::RetreatedOut {
                    retreated_out = true;
                    break;
                }
                assert_ne!(
                    out,
                    EnemyStepOutcome::ReachedBarrier,
                    "Piano {plan:?} non doveva raggiungere la barriera"
                );
            }
            assert!(saw_retreating, "Piano {plan:?}: deve entrare in fase Retreating");
            assert!(retreated_out, "Piano {plan:?}: deve allontanarsi fino a sparire");
        }
    }

    #[test]
    fn targeting_and_lock_only_engage_enemies_inside_outer_dome() {
        use crate::state::{
            enemy_lock_score, find_enemy_on_meridian, find_locked_enemy_with_score,
            find_nearest_ahead_enemy, spawn_enemy_deep_space,
        };

        let mut rng = SimpleRng::from_time();
        let origin = Vec3::new(0.0, 2.0, 0.0);
        let dir = Vec3::new(0.0, 0.25, -1.0).normalize();

        let mut far_enemy = spawn_enemy_deep_space(&mut rng, Vec3::ZERO, 301);
        far_enemy.pos = origin + dir * 320.0;
        assert!(!far_enemy.is_inside_dome());
        assert!(enemy_lock_score(origin, dir, &far_enemy, 2.0).is_none());
        assert!(find_locked_enemy_with_score(origin, dir, &[far_enemy], 2.0, None).is_none());

        let mut far_enemy2 = spawn_enemy_deep_space(&mut rng, Vec3::ZERO, 302);
        far_enemy2.pos = origin + dir * 240.0;
        let mut inside_enemy = make_enemy_of_kind(EnemyKind::Scout, 303);
        inside_enemy.pos = origin + dir * 22.0;
        assert!(inside_enemy.is_inside_dome());

        let list = [far_enemy2, inside_enemy];
        assert_eq!(
            find_locked_enemy_with_score(origin, dir, &list, 2.0, None).map(|(i, _)| i),
            Some(1)
        );
        assert_eq!(find_nearest_ahead_enemy(origin, dir, &list), Some(1));
        assert_eq!(
            find_enemy_on_meridian(origin, 0.0, crate::state::MIN_NOSE_PITCH_RAD, 1.4, &list, 2.0, None),
            Some(1)
        );
    }

    #[test]
    fn below_plane_approaches_never_pierce_ground_and_enter_upper_dome() {
        use crate::state::spawn_enemy_deep_space_from_origin;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);

        for trial in 0..60u64 {
            let angle = (trial as f32) * 0.618_034 * std::f32::consts::TAU;
            let elev = (-15.0 - (trial % 35) as f32).to_radians();
            let dist = 580.0 + ((trial * 37) % 280) as f32;
            let under_origin = Vec3::new(
                dist * elev.cos() * angle.sin(),
                dist * elev.sin(),
                -dist * elev.cos() * angle.cos(),
            );
            assert!(under_origin.y < -120.0);

            let mut enemy = spawn_enemy_deep_space_from_origin(
                &mut rng,
                center,
                700 + trial,
                Some(under_origin),
            );
            enemy.retreat_plan = RetreatPlan::None;
            assert!(enemy.pos.y < -80.0, "Deve partire sotto il piano (y={})", enemy.pos.y);

            let mut entered_upper = false;
            let mut prev = enemy.pos;
            for step in 0..1600 {
                let out = step_enemy_flight(&mut enemy, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
                assert_eq!(out, EnemyStepOutcome::Active);
                let cur = enemy.pos;
                let cur_r_xz = (cur.x * cur.x + cur.z * cur.z).sqrt();

                // Non deve MAI toccare o stare dentro la lastra del disco terreno (r < 63 m nella fascia piano)
                assert!(
                    !(cur_r_xz < 63.0 && cur.y >= -4.0 && cur.y <= 0.3),
                    "trial={trial} step={step} style={:?}: collisione piano r_xz={cur_r_xz:.1} y={:.2}",
                    enemy.approach_style,
                    cur.y
                );

                // Se attraversa il piano y = 0 tra prev e cur, l'attraversamento deve avvenire FUORI dal disco terreno!
                if (prev.y < 0.0 && cur.y >= 0.0) || (prev.y >= 0.0 && cur.y < 0.0) {
                    let t = (0.0 - prev.y) / (cur.y - prev.y);
                    let cross = prev.lerp(cur, t.clamp(0.0, 1.0));
                    let cross_r_xz = (cross.x * cross.x + cross.z * cross.z).sqrt();
                    assert!(
                        cross_r_xz >= 63.0,
                        "trial={trial} step={step} style={:?}: ha bucato il piano a r_xz={cross_r_xz:.1} m!",
                        enemy.approach_style
                    );
                }
                prev = cur;

                if enemy.flight_phase == EnemyFlightPhase::InsideDome {
                    assert!(enemy.is_inside_dome());
                    assert!(enemy.pos.y > 1.5, "Deve entrare dalla cupola superiore (y={})", enemy.pos.y);
                    entered_upper = true;
                    break;
                }
            }
            assert!(
                entered_upper,
                "trial={trial} style={:?}: non ha raggiunto la cupola esterna superiore",
                enemy.approach_style
            );
        }
    }

    #[test]
    fn upper_fixed_origin_sends_substantial_fraction_under_plane_safely() {
        use crate::state::spawn_enemy_deep_space_from_origin;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);
        let upper_origin = Vec3::new(160.0, 145.0, -410.0);

        let mut dipped_below = 0usize;
        let total = 80u64;
        for trial in 0..total {
            let mut enemy = spawn_enemy_deep_space_from_origin(
                &mut rng,
                center,
                1400 + trial,
                Some(upper_origin),
            );
            enemy.retreat_plan = RetreatPlan::None;
            assert!(enemy.pos.y > 100.0);

            let mut min_y = enemy.pos.y;
            let mut prev = enemy.pos;
            let mut entered = false;
            for step in 0..1600 {
                let out = step_enemy_flight(&mut enemy, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
                assert_eq!(out, EnemyStepOutcome::Active);
                let cur = enemy.pos;
                min_y = min_y.min(cur.y);
                let cur_r_xz = (cur.x * cur.x + cur.z * cur.z).sqrt();
                assert!(
                    !(cur_r_xz < 63.0 && cur.y >= -4.0 && cur.y <= 0.3),
                    "trial={trial} step={step}: collisione piano r_xz={cur_r_xz:.1} y={:.2}",
                    cur.y
                );
                if (prev.y < 0.0 && cur.y >= 0.0) || (prev.y >= 0.0 && cur.y < 0.0) {
                    let t = (0.0 - prev.y) / (cur.y - prev.y);
                    let cross = prev.lerp(cur, t.clamp(0.0, 1.0));
                    let cross_r_xz = (cross.x * cross.x + cross.z * cross.z).sqrt();
                    assert!(
                        cross_r_xz >= 63.0,
                        "trial={trial} step={step}: ha bucato il piano a r_xz={cross_r_xz:.1} m!"
                    );
                }
                prev = cur;
                if enemy.flight_phase == EnemyFlightPhase::InsideDome {
                    assert!(enemy.pos.y > 1.5);
                    entered = true;
                    break;
                }
            }
            assert!(entered, "trial={trial}: non è entrato nella cupola");
            if min_y < -12.0 {
                dipped_below += 1;
            }
        }
        assert!(
            dipped_below >= 18 && dipped_below <= 58,
            "attesa una quota consistente (~45%) che passi sotto il piano anche da origine superiore, ottenuti {dipped_below}/{total}"
        );
    }

    #[test]
    fn steep_perpendicular_under_plane_approaches_climb_vertically_and_clear_rim() {
        use crate::state::spawn_enemy_deep_space_from_origin;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);

        let mut steep_vertical_count = 0usize;
        let total = 120u64;
        for trial in 0..total {
            let mut enemy =
                spawn_enemy_deep_space_from_origin(&mut rng, center, 2200 + trial, None);
            enemy.retreat_plan = RetreatPlan::None;
            let started_steep_below = {
                let r_xz = (enemy.pos.x * enemy.pos.x + enemy.pos.z * enemy.pos.z).sqrt();
                enemy.pos.y <= -480.0 && r_xz <= 40.0
            };

            let mut passed_under_center = false;
            let mut prev = enemy.pos;
            let mut entered = false;
            for step in 0..1600 {
                let out = step_enemy_flight(&mut enemy, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
                assert_eq!(out, EnemyStepOutcome::Active);
                let cur = enemy.pos;
                let cur_r_xz = (cur.x * cur.x + cur.z * cur.z).sqrt();
                if cur_r_xz < 40.0 && cur.y < -150.0 {
                    passed_under_center = true;
                }
                assert!(
                    !(cur_r_xz < 63.0 && cur.y >= -4.0 && cur.y <= 0.3),
                    "trial={trial} step={step}: collisione piano r_xz={cur_r_xz:.1} y={:.2}",
                    cur.y
                );
                if (prev.y < 0.0 && cur.y >= 0.0) || (prev.y >= 0.0 && cur.y < 0.0) {
                    let t = (0.0 - prev.y) / (cur.y - prev.y);
                    let cross = prev.lerp(cur, t.clamp(0.0, 1.0));
                    let cross_r_xz = (cross.x * cross.x + cross.z * cross.z).sqrt();
                    assert!(
                        cross_r_xz >= 63.0,
                        "trial={trial} step={step}: ha bucato il piano a r_xz={cross_r_xz:.1} m!"
                    );
                }
                prev = cur;
                if enemy.flight_phase == EnemyFlightPhase::InsideDome {
                    assert!(enemy.pos.y > 1.5);
                    entered = true;
                    break;
                }
            }
            assert!(entered, "trial={trial}: non è entrato nella cupola");
            if started_steep_below && passed_under_center {
                steep_vertical_count += 1;
            }
        }
        assert!(
            steep_vertical_count >= 10,
            "attesi diversi arrivi quasi perpendicolari da sotto il centro del piano, ottenuti {steep_vertical_count}/{total}"
        );
    }

    #[test]
    fn recon_spiral_orbits_dome_for_multiple_turns_then_enters_or_retreats() {
        use crate::state::spawn_enemy_deep_space;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);

        // 1) Ricognizione di ~1.6 giri attorno alla cupola seguita da ingresso deciso in cupola
        let mut attacker = spawn_enemy_deep_space(&mut rng, center, 3101);
        attacker.kind = EnemyKind::Striker;
        attacker.recon_turns_total = 1.6;
        attacker.retreat_plan = RetreatPlan::None;

        let mut saw_recon = false;
        let mut entered = false;
        for _ in 0..1600 {
            let out = step_enemy_flight(&mut attacker, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
            assert_eq!(out, EnemyStepOutcome::Active);
            if attacker.flight_phase == EnemyFlightPhase::ReconSpiral {
                saw_recon = true;
                if attacker.recon_angle_accum < attacker.recon_turns_total * std::f32::consts::TAU * 0.95 {
                    assert!(
                        !attacker.is_inside_dome(),
                        "durante i giri di ricognizione deve restare fuori dalla cupola esterna"
                    );
                }
            } else if attacker.flight_phase == EnemyFlightPhase::InsideDome {
                assert!(attacker.is_inside_dome());
                assert!(
                    attacker.recon_angle_accum >= 1.55 * std::f32::consts::TAU,
                    "deve completare i giri di ricognizione prima di entrare (accum={:.2} rad)",
                    attacker.recon_angle_accum
                );
                entered = true;
                break;
            }
        }
        assert!(saw_recon && entered, "attesa fase ReconSpiral seguita da ingresso in cupola");

        // 2) Ricognizione seguita da decisione di NON entrare (RetreatPlan::AfterRecon -> fuga)
        let mut aborter = spawn_enemy_deep_space(&mut rng, center, 3102);
        aborter.kind = EnemyKind::Scout;
        aborter.recon_turns_total = 1.3;
        aborter.retreat_plan = RetreatPlan::AfterRecon;

        let mut aborter_saw_recon = false;
        let mut aborter_retreated = false;
        for _ in 0..2000 {
            let out = step_enemy_flight(&mut aborter, center, 1.0, 0.04, true, 0.0, 100, &mut rng);
            if aborter.flight_phase == EnemyFlightPhase::ReconSpiral {
                aborter_saw_recon = true;
            }
            assert_ne!(
                aborter.flight_phase,
                EnemyFlightPhase::InsideDome,
                "con AfterRecon non deve entrare nella cupola"
            );
            if out == EnemyStepOutcome::RetreatedOut {
                aborter_retreated = true;
                break;
            }
        }
        assert!(
            aborter_saw_recon && aborter_retreated,
            "con AfterRecon deve completare i giri e poi dileguarsi"
        );
    }

    #[test]
    fn max_two_heavies_in_dome_extras_orbit_at_double_dome_distance() {
        use crate::state::{spawn_enemy_deep_space, MAX_HEAVIES_IN_DOME};

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);
        let mut heavies: Vec<Enemy> = (0..5u64)
            .map(|i| {
                let mut e = spawn_enemy_deep_space(&mut rng, center, 800 + i);
                e.kind = EnemyKind::Heavy;
                e.speed = EnemyKind::Heavy.speed();
                e.radius = EnemyKind::Heavy.radius();
                e.retreat_plan = RetreatPlan::None;
                e
            })
            .collect();

        // Simula l'arrivo di 5 Corazzate: al massimo 2 devono entrare in cupola, le altre 3 orbitano a ~90 m
        for _ in 0..700 {
            let mut holding = heavies.iter().filter(|e| heavy_holds_dome_slot(e)).count();
            for e in &mut heavies {
                let before = heavy_holds_dome_slot(e);
                let allow = before || holding < MAX_HEAVIES_IN_DOME;
                let _ = step_enemy_flight(e, center, 1.0, 0.04, allow, 0.0, 100, &mut rng);
                let after = heavy_holds_dome_slot(e);
                if !before && after {
                    holding += 1;
                } else if before && !after {
                    holding = holding.saturating_sub(1);
                }
            }
            let in_dome = heavies.iter().filter(|e| e.is_inside_dome()).count();
            assert!(
                in_dome <= MAX_HEAVIES_IN_DOME,
                "Mai più di {MAX_HEAVIES_IN_DOME} Corazzate contemporaneamente in cupola (trovate {in_dome})"
            );
        }

        let in_dome_count = heavies.iter().filter(|e| e.is_inside_dome()).count();
        let orbiting: Vec<&Enemy> = heavies
            .iter()
            .filter(|e| e.flight_phase == EnemyFlightPhase::Orbiting)
            .collect();
        assert_eq!(in_dome_count, MAX_HEAVIES_IN_DOME);
        assert_eq!(orbiting.len(), 3);
        for orb in orbiting {
            let r_xz = (orb.pos.x * orb.pos.x + orb.pos.z * orb.pos.z).sqrt();
            assert!(
                (r_xz - HEAVY_ORBIT_RADIUS).abs() < 22.0,
                "Corazzata in orbita dovrebbe girare attorno a ~{HEAVY_ORBIT_RADIUS} m, trovata a {r_xz:.1} m"
            );
        }

        // Abbatti una delle 2 Corazzate in cupola: esattamente 1 Corazzata in orbita deve subentrare!
        let remove_idx = heavies.iter().position(|e| e.is_inside_dome()).unwrap();
        heavies.remove(remove_idx);
        for _ in 0..500 {
            let mut holding = heavies.iter().filter(|e| heavy_holds_dome_slot(e)).count();
            for e in &mut heavies {
                let before = heavy_holds_dome_slot(e);
                let allow = before || holding < MAX_HEAVIES_IN_DOME;
                let _ = step_enemy_flight(e, center, 1.0, 0.04, allow, 0.0, 100, &mut rng);
                let after = heavy_holds_dome_slot(e);
                if !before && after {
                    holding += 1;
                } else if before && !after {
                    holding = holding.saturating_sub(1);
                }
            }
        }
        let in_dome_after = heavies.iter().filter(|e| e.is_inside_dome()).count();
        let orbiting_after = heavies
            .iter()
            .filter(|e| e.flight_phase == EnemyFlightPhase::Orbiting)
            .count();
        assert_eq!(in_dome_after, MAX_HEAVIES_IN_DOME);
        assert_eq!(orbiting_after, 2);
    }

    #[test]
    fn inner_barrier_contact_triggers_on_enemy_front_nose_not_center() {
        use crate::enemies::EnemyOptions;
        use crate::state::spawn_enemy_on_dome;

        let mut rng = SimpleRng::from_time();
        let center = Vec3::new(0.0, 0.15, 0.0);

        let mut opts = EnemyOptions::default();
        opts.use_heavy_mesh = true;
        opts.heavy_mesh_mh = true;
        opts.heavy_mesh_scale = 3.0;

        let mut heavy = spawn_enemy_on_dome(&mut rng, center, 4201);
        heavy.kind = EnemyKind::Heavy;
        heavy.radius = EnemyKind::Heavy.radius();
        heavy.speed = EnemyKind::Heavy.speed();
        heavy.flight_phase = EnemyFlightPhase::InsideDome;
        heavy.retreat_plan = RetreatPlan::None;
        heavy.heading = Vec3::new(0.0, 0.0, 1.0); // prua puntata verso la torretta (+Z)

        let mesh_extent = opts.enemy_front_extent(EnemyKind::Heavy, heavy.radius);
        assert!(
            mesh_extent > 3.8,
            "estensione anteriore Corazzato 3x MH attesa > 3.8 m, trovata {mesh_extent:.2} m"
        );

        // Con centro a 9.4 m (prua a ~5.1 m > BARRIER_RADIUS = 4.5 m): non ha ancora toccato
        heavy.pos = Vec3::new(0.0, 0.15, -(BARRIER_RADIUS + mesh_extent + 0.6));
        assert!(!enemy_touches_inner_barrier(&heavy, center, mesh_extent));
        let out_far = step_enemy_flight(&mut heavy, center, 1.0, 0.04, true, mesh_extent, 100, &mut rng);
        assert_eq!(out_far, EnemyStepOutcome::Active);

        // Con centro a BARRIER_RADIUS + mesh_extent - 0.15 (~8.6 m): il centro è molto fuori dalla cupola
        // ma la prua anteriore la tocca -> deve scattare subito ReachedBarrier!
        heavy.pos = Vec3::new(0.0, 0.15, -(BARRIER_RADIUS + mesh_extent - 0.15));
        assert!(heavy.pos.length() > BARRIER_RADIUS + 3.0);
        assert!(enemy_touches_inner_barrier(&heavy, center, mesh_extent));
        let out_hit = step_enemy_flight(&mut heavy, center, 1.0, 0.04, true, mesh_extent, 100, &mut rng);
        assert_eq!(out_hit, EnemyStepOutcome::ReachedBarrier);

        // In modalità solido geometrico (cubo): estensione pari al raggio base (~0.62 m)
        opts.use_heavy_mesh = false;
        let solid_extent = opts.enemy_front_extent(EnemyKind::Heavy, heavy.radius);
        assert!((solid_extent - heavy.radius).abs() < 1e-4);
        heavy.pos = Vec3::new(0.0, 0.15, -(BARRIER_RADIUS + solid_extent - 0.10));
        assert!(enemy_touches_inner_barrier(&heavy, center, solid_extent));
        heavy.pos = Vec3::new(0.0, 0.15, -(BARRIER_RADIUS + solid_extent + 0.35));
        assert!(!enemy_touches_inner_barrier(&heavy, center, solid_extent));
    }
}
