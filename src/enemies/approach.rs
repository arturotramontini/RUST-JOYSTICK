use glam::Vec3;

use crate::state::{
    cannon_aim_basis, ApproachStyle, Enemy, EnemyFlightPhase, EnemyKind, RetreatPlan, SimpleRng,
    BARRIER_RADIUS, DEEP_DESPAWN_DIST, DOME_HEIGHT_Y, DOME_RADIUS_XZ,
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
        // Sonda: molto agile, ampie virate e scatti brillanti con raccordi spline scattanti ma sempre morbidi.
        EnemyKind::Scout => ProfileParams {
            dart_prob: 0.44,
            sweep_prob: 0.36,
            dart_dur: (1.25, 2.15),
            sweep_dur: (2.60, 4.40),
            glide_dur: (0.95, 1.65),
            dart_amp_h: (2.75, 4.00),
            sweep_amp_h: (1.90, 3.00),
            glide_amp_h: (0.05, 0.40),
            vert_ratio: (0.42, 0.85),
            dart_fillet: (0.36, 0.52),
            sweep_fillet: (0.60, 0.90),
            glide_fillet: (0.40, 0.58),
            dart_burst_gain: (0.24, 0.38),
            max_lat_accel: 5.8,
            max_bias_h: 6.2,
            max_bias_v: 2.8,
        },
        // Caccia: ampie spazzate sul cielo alternate a decisi scarti evasivi con raccordi fluidi.
        EnemyKind::Striker => ProfileParams {
            dart_prob: 0.38,
            sweep_prob: 0.42,
            dart_dur: (1.55, 2.55),
            sweep_dur: (3.10, 5.20),
            glide_dur: (1.15, 1.95),
            dart_amp_h: (2.85, 4.10),
            sweep_amp_h: (2.05, 3.20),
            glide_amp_h: (0.05, 0.38),
            vert_ratio: (0.38, 0.78),
            dart_fillet: (0.44, 0.62),
            sweep_fillet: (0.72, 1.08),
            glide_fillet: (0.46, 0.68),
            dart_burst_gain: (0.20, 0.34),
            max_lat_accel: 4.8,
            max_bias_h: 7.0,
            max_bias_v: 3.0,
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
) -> Vec3 {
    let to_player = player_center - enemy.pos;
    let dist = to_player.length();
    if dist <= 1e-4 {
        return Vec3::ZERO;
    }
    let inward_dir = to_player / dist;

    if enemy.kind == EnemyKind::Heavy {
        let (side_h, side_v) = cannon_aim_basis(inward_dir);
        let weave_scale = ((dist - BARRIER_RADIUS) / 10.0).clamp(0.15, 1.0);
        let sway_h = (enemy.weave_time * enemy.weave_freq_h + enemy.weave_phase_h).sin()
            * enemy.weave_amp_h
            * weave_scale;
        let sway_v = (enemy.weave_time * enemy.weave_freq_v + enemy.weave_phase_v).sin()
            * enemy.weave_amp_v
            * weave_scale;
        let mut move_vec = inward_dir + side_h * sway_h + side_v * sway_v;
        if enemy.pos.y < enemy.radius + 1.0 && move_vec.y < 0.0 {
            move_vec.y *= 0.2;
        }
        let move_dir = move_vec.normalize_or_zero();
        return move_dir * (enemy.speed * enemy_speed_mult);
    }

    let (side_h, side_v) = approach_basis(inward_dir);
    let sample = eval_maneuver_spline(enemy, enemy.weave_time);

    // Attenuazione dolce avvicinandosi alla cupola protettiva interna (r = BARRIER_RADIUS).
    let close_t = ((dist - BARRIER_RADIUS) / 9.5).clamp(0.0, 1.0);
    let weave_scale = 0.16 + 0.84 * smootherstep(close_t);

    let lat_h = sample.h * weave_scale;
    let mut lat_v = sample.v * weave_scale;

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
    let inward_factor = sample.inward + (sample.inward.max(1.0) - sample.inward) * dome_blend;

    let mut vel_unit = inward_dir * inward_factor + side_h * lat_h + side_v * lat_v;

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

/// Valuta la posizione 3D lungo la traiettoria di avvicinamento dallo spazio profondo (`s` in `[0, 1]`).
pub fn eval_deep_approach_pos(enemy: &Enemy, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    let p0 = enemy.approach_start;
    let p3 = enemy.approach_entry;

    let mut pos = match enemy.approach_style {
        ApproachStyle::Direct | ApproachStyle::Spline => {
            let p1 = enemy.approach_ctrl1;
            let p2 = enemy.approach_ctrl2;
            let oms = 1.0 - s;
            let oms2 = oms * oms;
            let s2 = s * s;
            p0 * (oms2 * oms)
                + p1 * (3.0 * oms2 * s)
                + p2 * (3.0 * oms * s2)
                + p3 * (s2 * s)
        }
        ApproachStyle::Spiral => {
            let base = p0.lerp(p3, s);
            let axis = (p3 - p0).normalize_or_zero();
            let up_ref = if axis.y.abs() > 0.92 { Vec3::Z } else { Vec3::Y };
            let right_ax = axis.cross(up_ref).normalize_or_zero();
            let up_ax = right_ax.cross(axis).normalize_or_zero();

            // Inviluppo a campana asimmetrica: parte a 0, si apre a elica ampia e si stringe dolcemente
            // fino a 0 esatto sul punto di ingresso della cupola esterna
            let env = (std::f32::consts::PI * s).sin().max(0.0).powf(1.15) * (1.0 - 0.55 * s);
            let rad = enemy.approach_spiral_radius * env;
            let angle = enemy.weave_phase_h + std::f32::consts::TAU * enemy.approach_spiral_turns * s;
            base + (right_ax * angle.cos() + up_ax * angle.sin()) * rad
        }
    };

    let min_y = enemy.radius + 1.4;
    if pos.y < min_y {
        pos.y = min_y;
    }
    pos
}

/// Avanza di `dt` secondi il volo completo di un avversario (arrivo da lontano, combattimento in cupola
/// oppure disimpegno e fuga verso lo spazio profondo).
pub fn step_enemy_flight(
    enemy: &mut Enemy,
    player_center: Vec3,
    enemy_speed_mult: f32,
    dt: f32,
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

            if enemy.approach_progress >= 1.0 {
                enemy.flight_phase = EnemyFlightPhase::InsideDome;
                enemy.weave_time = 0.0;
            }
            EnemyStepOutcome::Active
        }
        EnemyFlightPhase::InsideDome => {
            let dist = (player_center - enemy.pos).length();
            if dist <= BARRIER_RADIUS {
                return EnemyStepOutcome::ReachedBarrier;
            }
            if let RetreatPlan::InsideDome(trig_dist) = enemy.retreat_plan {
                if dist <= trig_dist {
                    enemy.begin_retreat(player_center, rng);
                    return EnemyStepOutcome::Active;
                }
            }

            enemy.weave_time += dt * enemy_speed_mult;
            enemy.vel = compute_enemy_approach_velocity(enemy, player_center, enemy_speed_mult);
            enemy.pos += enemy.vel * dt;
            if enemy.pos.y < enemy.radius + 0.45 {
                enemy.pos.y = enemy.radius + 0.45;
            }
            if (player_center - enemy.pos).length() <= BARRIER_RADIUS {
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
            // Se molto basso vicino al terreno, impenna leggermente verso l'alto durante la virata
            if enemy.pos.y < enemy.radius + 4.0 && target_dir.y < 0.35 {
                target_dir = (target_dir + Vec3::Y * 0.45).normalize();
            }

            let turn_blend = 1.0 - (-2.1 * dt).exp();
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
            if enemy.pos.y < enemy.radius + 0.65 {
                enemy.pos.y = enemy.radius + 0.65;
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
                // Deve avere sia picchi ampi (scatti) sia momenti più calmi (non piatto)
                assert!(
                    max_speed_lat > 2.8,
                    "{kind:?} seed={seed}: ampiezza laterale troppo piccola ({max_speed_lat})"
                );
                assert!(
                    min_speed_lat < 1.5,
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
                    enemy.vel = compute_enemy_approach_velocity(&enemy, player_center, 1.0);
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
            // Media molto più ampia del vecchio movimento (~1.0-1.3 m / ~2°)
            assert!(
                avg_off_axis > 4.5,
                "{kind:?}: deviazione media fuori asse troppo stretta ({avg_off_axis:.2} m, {avg_deg:.1}°)"
            );
            assert!(
                avg_deg > 9.0,
                "{kind:?}: deviazione angolare media troppo piccola ({avg_deg:.1}°)"
            );
            assert!(
                sum_flight_secs > 0.0 && worst_turn_deg < 24.0,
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
            enemy.vel = compute_enemy_approach_velocity(&enemy, player_center, 1.0);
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
                                compute_enemy_approach_velocity(&enemy, player_center, speed_mult);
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
                let outcome = step_enemy_flight(&mut enemy, center, 1.0, dt, &mut rng);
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
                let out = step_enemy_flight(&mut enemy, center, 1.0, 0.04, &mut rng);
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
        assert_eq!(find_enemy_on_meridian(origin, 0.0, 1.4, &list, 2.0, None), Some(1));
    }
}
