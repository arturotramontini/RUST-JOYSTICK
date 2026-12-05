use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Sink};

const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug)]
pub enum SoundEffect {
    EnemyShotDown,
    BarrierDisintegrate,
    LaserBurst { owner: u8 },
}

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    seed_counter: AtomicU32,
}

impl AudioEngine {
    pub fn new() -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(err) => {
                eprintln!("Audio output non disponibile: {err}");
                (None, None)
            }
        };

        let init_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_nanos() as u32) ^ 0x5A17_9C3D)
            .unwrap_or(0x5A17_9C3D);

        Self {
            _stream: stream,
            handle,
            seed_counter: AtomicU32::new(init_seed.max(1)),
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
    pub fn is_available(&self) -> bool {
        self.handle.is_some()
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
    pub fn play(&self, effect: SoundEffect, enabled: bool, volume_pct: f32) {
        if !enabled || volume_pct <= 0.1 {
            return;
        }
        let Some(handle) = self.handle.as_ref() else {
            return;
        };
        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };

        let seed = self
            .seed_counter
            .fetch_add(0x9E37_79B9, Ordering::Relaxed)
            .max(1);
        let samples = match effect {
            SoundEffect::EnemyShotDown => {
                // Sceglie casualmente una delle 6 varianti di distruzione (incluse 2 tipo tuono lontano)
                let mut mix = seed;
                mix ^= mix >> 16;
                mix = mix.wrapping_mul(0x7FEB_352D);
                mix ^= mix >> 15;
                match mix % 6 {
                    0 => synth_enemy_shot_down_v1(seed),
                    1 => synth_enemy_shot_down_v2(seed),
                    2 => synth_enemy_shot_down_v3(seed),
                    3 => synth_enemy_shot_down_v4(seed),
                    4 => synth_enemy_shot_down_v5(seed),
                    _ => synth_enemy_shot_down_v6(seed),
                }
            }
            SoundEffect::BarrierDisintegrate => synth_barrier_disintegrate(seed),
            SoundEffect::LaserBurst { owner } => synth_laser_burst(seed, owner),
        };
        let vol = (volume_pct / 100.0).clamp(0.0, 1.0);
        sink.set_volume(vol);
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, samples));
        sink.detach();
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
fn next_noise(state: &mut u32) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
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
fn synth_enemy_shot_down_v1(seed: u32) -> Vec<f32> {
    // Variante 1: esplosione grave profonda con forte rombo e noise detriti
    let duration_s = 0.92_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng_state = (seed ^ 0x5A17_9C3D).max(1);
    let mut lp_rumble = 0.0_f32;
    let mut lp_mid = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / duration_s;

        let attack = (t / 0.003).min(1.0);
        let tail_fade = ((duration_s - t) / 0.035).clamp(0.0, 1.0);
        let boom_env = (-t * 3.6).exp();
        let rumble_env = (-t * 3.9).exp();
        let grit_env = (-t * 5.2).exp();

        let freq = 34.0 + 210.0 * (-t * 5.5).exp();
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let body = phase.sin() * boom_env * 0.42;

        let raw_n = next_noise(&mut rng_state);
        lp_rumble += (raw_n - lp_rumble) * (0.045 + 0.16 * (1.0 - progress));
        lp_mid += (raw_n - lp_mid) * (0.28 + 0.35 * (1.0 - progress));
        let noise_layer = lp_rumble * rumble_env * 0.95
            + (raw_n - lp_mid) * grit_env * 0.55
            + raw_n * (-t * 9.0).exp() * 0.35;

        let spark = (t * std::f32::consts::TAU * 980.0).sin() * (-t * 32.0).exp() * 0.16;

        let sample = ((body + noise_layer + spark) * attack * tail_fade).clamp(-0.95, 0.95);
        out.push(sample);
    }

    out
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
fn synth_enemy_shot_down_v2(seed: u32) -> Vec<f32> {
    // Variante 2: doppio scoppio con frantumazione e coda lunga di noise sabbioso
    let duration_s = 0.98_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase1 = 0.0_f32;
    let mut phase2 = 0.0_f32;
    let mut rng_state = (seed ^ 0x3B71_E4A9).max(1);
    let mut lp_noise = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.0025).min(1.0);
        let tail_fade = ((duration_s - t) / 0.04).clamp(0.0, 1.0);

        // Primo impatto immediato
        let f1 = 55.0 + 280.0 * (-t * 14.0).exp();
        phase1 += std::f32::consts::TAU * f1 / SAMPLE_RATE as f32;
        let hit1 = phase1.sin() * (-t * 8.0).exp() * 0.38;

        // Secondo scoppio secondario a +0.12 s
        let t2 = (t - 0.12).max(0.0);
        let second_active = if t >= 0.12 { 1.0 } else { 0.0 };
        let f2 = 30.0 + 145.0 * (-t2 * 5.0).exp();
        phase2 += std::f32::consts::TAU * f2 / SAMPLE_RATE as f32;
        let hit2 = phase2.sin() * (-t2 * 3.8).exp() * 0.42 * second_active;

        // Forte noise a due picchi (frantumazione + scarica detriti)
        let raw_n = next_noise(&mut rng_state);
        lp_noise += (raw_n - lp_noise) * 0.14;
        let crackle = (raw_n - hp_prev) * 0.55;
        hp_prev = raw_n;
        let env_n = (-t * 6.5).exp() * 0.65 + (-t2 * 3.6).exp() * 0.95 * second_active;
        let noise_layer = (lp_noise * 0.85 + crackle * 0.65) * env_n;

        let sample = ((hit1 + hit2 + noise_layer) * attack * tail_fade).clamp(-0.95, 0.95);
        out.push(sample);
    }

    out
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
fn synth_enemy_shot_down_v3(seed: u32) -> Vec<f32> {
    // Variante 3: breve implosione plasma che sfocia in uno scoppio turbolento di noise
    let duration_s = 0.94_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng_state = (seed ^ 0x91D4_62F3).max(1);
    let mut lp_n = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.004).min(1.0);
        let tail_fade = ((duration_s - t) / 0.04).clamp(0.0, 1.0);

        let freq = if t < 0.085 {
            130.0 + (t / 0.085) * 380.0
        } else {
            let td = t - 0.085;
            32.0 + 478.0 * (-td * 7.2).exp()
        };
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let tone_env = if t < 0.085 {
            0.35 + 0.65 * (t / 0.085)
        } else {
            (-(t - 0.085) * 4.1).exp()
        };
        let body = (phase.sin() + 0.25 * (phase * 1.5).sin()) * tone_env * 0.36;

        let raw_n = next_noise(&mut rng_state);
        let burst_env = if t < 0.085 {
            0.25 + 0.55 * (t / 0.085)
        } else {
            (-(t - 0.085) * 3.7).exp()
        };
        let cut = 0.06 + 0.32 * burst_env;
        lp_n += (raw_n - lp_n) * cut;
        let noise_layer = (lp_n * 0.90 + raw_n * 0.42) * burst_env;

        let sample = ((body + noise_layer) * attack * tail_fade).clamp(-0.95, 0.95);
        out.push(sample);
    }

    out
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
fn synth_enemy_shot_down_v4(seed: u32) -> Vec<f32> {
    // Variante 4: crunch sci-fi metallico con modulazione caotica e denso noise statico
    let duration_s = 0.88_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase_c = 0.0_f32;
    let mut phase_m = 0.0_f32;
    let mut rng_state = (seed ^ 0x6F29_A815).max(1);
    let mut lp_n = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let tail_fade = ((duration_s - t) / 0.035).clamp(0.0, 1.0);
        let env = (-t * 4.0).exp();

        let fc = 48.0 + 310.0 * (-t * 6.5).exp();
        let fm = 29.0 + 95.0 * (-t * 5.0).exp();
        phase_c += std::f32::consts::TAU * fc / SAMPLE_RATE as f32;
        phase_m += std::f32::consts::TAU * fm / SAMPLE_RATE as f32;
        let crunch = (phase_c + phase_m.sin() * 2.6 * env).sin() * env * 0.34;

        let raw_n = next_noise(&mut rng_state);
        lp_n += (raw_n - lp_n) * 0.12;
        let hiss = (raw_n - hp_prev) * 0.5;
        hp_prev = raw_n;
        let noise_layer =
            lp_n * (-t * 3.8).exp() * 0.85 + hiss * (-t * 5.4).exp() * 0.65 + raw_n * (-t * 7.5).exp() * 0.32;

        let sample = ((crunch + noise_layer) * attack * tail_fade).clamp(-0.95, 0.95);
        out.push(sample);
    }

    out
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
fn synth_enemy_shot_down_v5(seed: u32) -> Vec<f32> {
    // Variante 5: tuono lontano profondo e rotolante (sub-bassi potenti + riverbero di nuvole)
    let duration_s = 1.45_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase_sub = 0.0_f32;
    let mut rng_state = (seed ^ 0x91D3_5C7B).max(1);
    let mut lp1 = 0.0_f32;
    let mut lp2 = 0.0_f32;
    let mut lp3 = 0.0_f32;
    let mut lp_mod = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.028).min(1.0);
        let tail_fade = ((duration_s - t) / 0.14).clamp(0.0, 1.0);

        // Onde di pressione distanti (tuono principale + due rimbombi successivi)
        let swell1 = (-((t - 0.05) / 0.18).powi(2)).exp();
        let swell2 = (-((t - 0.36) / 0.24).powi(2)).exp() * 0.78;
        let swell3 = (-((t - 0.78) / 0.34).powi(2)).exp() * 0.55;
        let thunder_env = (swell1 + swell2 + swell3).min(1.35) * (-t * 1.15).exp();

        // Sub-basso profondo (36–72 Hz) + 2a armonica calda per resa potente anche su speaker Mac
        let freq = 34.0 + 42.0 * (-t * 2.4).exp();
        phase_sub += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let sub_body = (phase_sub.sin() * 0.72 + (phase_sub * 2.0).sin() * 0.30) * thunder_env * 0.52;

        // Rumore filtrato in tripla cascata passa-basso -> rombo cupo da tuono lontano
        let raw_n = next_noise(&mut rng_state);
        lp1 += (raw_n - lp1) * 0.042;
        lp2 += (lp1 - lp2) * 0.028;
        lp3 += (lp2 - lp3) * 0.022;
        lp_mod += (next_noise(&mut rng_state) - lp_mod) * 0.0018;
        let roll_mod = 0.75 + 0.55 * (lp_mod * 6.0).clamp(-0.6, 0.8);

        let deep_rumble = (lp3 * 3.8 + lp2 * 1.6) * thunder_env * roll_mod;
        let saturated = ((sub_body + deep_rumble) * 1.35).tanh() * 0.94;
        out.push((saturated * attack * tail_fade).clamp(-0.96, 0.96));
    }

    out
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
fn synth_enemy_shot_down_v6(seed: u32) -> Vec<f32> {
    // Variante 6: doppio boato grave tipo tuono tellurico da lontano con coda lunghissima
    let duration_s = 1.55_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase_a = 0.0_f32;
    let mut phase_b = 0.0_f32;
    let mut rng_state = (seed ^ 0x4E82_B16F).max(1);
    let mut lp_a = 0.0_f32;
    let mut lp_b = 0.0_f32;
    let mut lp_c = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.018).min(1.0);
        let tail_fade = ((duration_s - t) / 0.16).clamp(0.0, 1.0);

        // Primo boato grave
        let fa = 28.0 + 54.0 * (-t * 3.2).exp();
        phase_a += std::f32::consts::TAU * fa / SAMPLE_RATE as f32;
        let boom_a = (phase_a.sin() + 0.35 * (phase_a * 2.0).sin()) * (-t * 2.1).exp() * 0.45;

        // Secondo rimbombo ancora più grave a +0.20 s
        let t2 = (t - 0.20).max(0.0);
        let second_on = if t >= 0.20 { 1.0 } else { 0.0 };
        let fb = 25.0 + 38.0 * (-t2 * 2.2).exp();
        phase_b += std::f32::consts::TAU * fb / SAMPLE_RATE as f32;
        let boom_b = second_on
            * (phase_b.sin() + 0.32 * (phase_b * 2.0).sin())
            * (t2 / 0.03).min(1.0)
            * (-t2 * 1.45).exp()
            * 0.50;

        // Coda tuonante con ondulazioni lente irregolari
        let raw_n = next_noise(&mut rng_state);
        lp_a += (raw_n - lp_a) * 0.055;
        lp_b += (lp_a - lp_b) * 0.030;
        lp_c += (lp_b - lp_c) * 0.018;

        let wave = 0.68
            + 0.22 * (t * std::f32::consts::TAU * 2.3).sin()
            + 0.16 * (t * std::f32::consts::TAU * 4.7 + 1.2).sin();
        let tail_env = ((-t * 1.35).exp() + second_on * (-t2 * 1.25).exp() * 0.85) * wave;
        let rumble = (lp_c * 4.2 + lp_b * 1.5) * tail_env;

        let saturated = ((boom_a + boom_b + rumble) * 1.30).tanh() * 0.94;
        out.push((saturated * attack * tail_fade).clamp(-0.96, 0.96));
    }

    out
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
fn synth_barrier_disintegrate(seed: u32) -> Vec<f32> {
    let duration_s = 0.84_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng_state = (seed ^ 0xC41B_72E1).max(1);
    let mut hp_prev = 0.0_f32;
    let mut lp_fizz = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;

        let attack = (t / 0.003).min(1.0);
        let tail_fade = ((duration_s - t) / 0.035).clamp(0.0, 1.0);
        let env = (-t * 4.0).exp();

        // Scarica energetica prolungata con modulazione elettrica (FM)
        let base_freq = 130.0 + 780.0 * (-t * 4.5).exp();
        let fm = (t * std::f32::consts::TAU * 38.0).sin() * 110.0 * env;
        phase += std::f32::consts::TAU * (base_freq + fm).max(55.0) / SAMPLE_RATE as f32;
        let zap = (phase.sin() + 0.35 * (phase * 2.0).sin()) * env * 0.32;

        // Noise random crepitante e fruscio rinforzati
        let raw_n = next_noise(&mut rng_state);
        let crackle = (raw_n - hp_prev) * 0.55;
        hp_prev = raw_n;
        lp_fizz += (raw_n - lp_fizz) * 0.20;
        let noise_layer = crackle * (-t * 5.2).exp() * 0.72
            + lp_fizz * (-t * 4.2).exp() * 0.58
            + raw_n * (-t * 8.0).exp() * 0.28;

        let sample = ((zap + noise_layer) * attack * tail_fade).clamp(-0.95, 0.95);
        out.push(sample);
    }

    out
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
fn synth_laser_burst(seed: u32, owner: u8) -> Vec<f32> {
    // Brevissimo sibilo "tsium" (~105 ms) per ogni singolo burst laser
    let duration_s = 0.105_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng_state = (seed ^ 0x71E9_2B5D).max(1);
    let mut hp_prev = 0.0_f32;

    // Micro variazione casuale di intonazione (±4%) + tono leggermente più acuto per G2
    let jitter = 0.96 + 0.08 * ((next_noise(&mut rng_state) + 1.0) * 0.5);
    let (f_hi, f_lo) = if owner == 0 {
        (2350.0 * jitter, 340.0 * jitter)
    } else {
        (2850.0 * jitter, 430.0 * jitter)
    };

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let tail_fade = ((duration_s - t) / 0.014).clamp(0.0, 1.0);

        // Parte "ts-": breve sibilo ad alta frequenza iniziale + leggero fruscio d'aria
        let raw_n = next_noise(&mut rng_state);
        let hiss = (raw_n - hp_prev) * 0.5;
        hp_prev = raw_n;
        let sibilant = hiss * ((-t * 95.0).exp() * 0.24 + (-t * 28.0).exp() * 0.09);

        // Parte "-ium": rapido fischio laser discendente
        let freq = f_lo + (f_hi - f_lo) * (-t * 32.0).exp();
        phase += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let whistle = (phase.sin() + 0.22 * (phase * 2.0).sin()) * (-t * 24.0).exp() * 0.26;

        let sample = ((sibilant + whistle) * attack * tail_fade).clamp(-0.60, 0.60);
        out.push(sample);
    }

    out
}
