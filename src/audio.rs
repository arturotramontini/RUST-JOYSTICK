use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rodio::buffer::SamplesBuffer;
use rodio::{OutputStream, OutputStreamHandle, Sink};

use crate::state::ShotSound;

const SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Copy, Debug)]
pub enum SoundEffect {
    EnemyShotDown,
    BarrierDisintegrate,
    LaserBurst { sound: ShotSound, owner: u8 },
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
            SoundEffect::LaserBurst { sound, owner } => match sound {
                ShotSound::Laser => synth_laser_burst(seed, owner),
                ShotSound::MachineGun => synth_machine_gun_burst(seed, owner),
                ShotSound::Pistol => synth_pistol_shot(seed, owner),
                ShotSound::Rifle => synth_rifle_shot(seed, owner),
                ShotSound::Whistle => synth_whistle_shot(seed, owner),
                ShotSound::Plasma => synth_plasma_shot(seed, owner),
            },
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
    // Brevissimo sibilo laser "tsium" (~105 ms)
    let duration_s = 0.105_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut rng_state = (seed ^ 0x71E9_2B5D).max(1);
    let mut hp_prev = 0.0_f32;

    // Micro variazione casuale di intonazione (±4%) + leggero spostamento per G2
    let owner_pitch = if owner == 0 { 1.0 } else { 1.12 };
    let jitter = (0.96 + 0.08 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let f_hi = 2350.0 * jitter;
    let f_lo = 340.0 * jitter;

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
fn synth_machine_gun_burst(seed: u32, owner: u8) -> Vec<f32> {
    // Breve raffica secca tipo mitragliatrice pesante (3 colpi rapidi
    // distanziati di ~28,3 ms = 85 ms / 3, così le raffiche multi-colpo si fondono in ritmo continuo)
    let duration_s = 0.120_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng_state = (seed ^ 0x3D6A_91F7).max(1);

    let owner_pitch = if owner == 0 { 0.94 } else { 1.0 };
    let jitter = (0.94 + 0.12 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let hit_times = [0.000_f32, 0.0283_f32, 0.0567_f32];
    let hit_gains = [1.00_f32, 0.92_f32, 0.86_f32];

    let mut phases_body = [0.0_f32; 3];
    let mut phases_bolt = [0.0_f32; 3];
    let mut lp_fast = 0.0_f32;
    let mut lp_slow = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let tail_fade = ((duration_s - t) / 0.018).clamp(0.0, 1.0);

        let raw_n = next_noise(&mut rng_state);
        // Rumore passa-banda per la detonazione secca + crepitio metallico ad alta frequenza
        lp_fast += (raw_n - lp_fast) * 0.42;
        lp_slow += (raw_n - lp_slow) * 0.065;
        let bark_noise = lp_fast - lp_slow;
        let snap_noise = (raw_n - hp_prev) * 0.55;
        hp_prev = raw_n;

        let mut acc = 0.0_f32;
        for h in 0..3 {
            let dt = t - hit_times[h];
            if dt < 0.0 {
                continue;
            }
            let atk = (dt / 0.0008).min(1.0);
            let punch_env = (-dt * 72.0).exp();
            let bark_env = (-dt * 48.0).exp();
            let snap_env = (-dt * 155.0).exp();
            let bolt_env = (-dt * 110.0).exp();

            // Colpo percussivo grave di camera/otturatore (245 -> 68 Hz)
            let f_body = (68.0 + 177.0 * (-dt * 85.0).exp()) * jitter;
            phases_body[h] += std::f32::consts::TAU * f_body / SAMPLE_RATE as f32;
            let body = phases_body[h].sin() * punch_env * 0.52;

            // Clack metallico dell'otturatore della mitragliatrice
            let f_bolt = (1380.0 + 520.0 * (-dt * 130.0).exp()) * jitter;
            phases_bolt[h] += std::f32::consts::TAU * f_bolt / SAMPLE_RATE as f32;
            let bolt = phases_bolt[h].sin() * bolt_env * 0.14;

            // Esplosione secca + crack iniziale
            let gunfire = bark_noise * bark_env * 0.95 + snap_noise * snap_env * 0.55;
            acc += (body + bolt + gunfire) * atk * hit_gains[h];
        }

        let saturated = (acc * 1.15).tanh() * 0.58;
        out.push((saturated * tail_fade).clamp(-0.60, 0.60));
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
fn synth_pistol_shot(seed: u32, owner: u8) -> Vec<f32> {
    // Colpo di pistola secco e brillante: crack supersonico iniziale + pop di camera + breve coda
    let duration_s = 0.150_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng_state = (seed ^ 0xA419_6C23).max(1);

    let owner_pitch = if owner == 0 { 1.0 } else { 1.08 };
    let jitter = (0.95 + 0.10 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let mut phase_pop = 0.0_f32;
    let mut phase_slide = 0.0_f32;
    let mut lp_hi = 0.0_f32;
    let mut lp_lo = 0.0_f32;
    let mut lp_tail = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let atk = (t / 0.0006).min(1.0);
        let tail_fade = ((duration_s - t) / 0.025).clamp(0.0, 1.0);

        // Pop compatto di camera (330 -> 85 Hz)
        let f_pop = (85.0 + 245.0 * (-t * 72.0).exp()) * jitter;
        phase_pop += std::f32::consts::TAU * f_pop / SAMPLE_RATE as f32;
        let pop = phase_pop.sin() * (-t * 52.0).exp() * 0.52;

        // Scatto metallico del carrello a +14 ms
        let ts = (t - 0.014).max(0.0);
        let slide_on = if t >= 0.014 { 1.0 } else { 0.0 };
        let f_slide = (1850.0 + 420.0 * (-ts * 120.0).exp()) * jitter;
        phase_slide += std::f32::consts::TAU * f_slide / SAMPLE_RATE as f32;
        let slide = slide_on * phase_slide.sin() * (-ts * 95.0).exp() * 0.12;

        // Crack secco + coda d'eco corta
        let raw_n = next_noise(&mut rng_state);
        lp_hi += (raw_n - lp_hi) * 0.56;
        lp_lo += (raw_n - lp_lo) * 0.10;
        lp_tail += (raw_n - lp_tail) * 0.18;
        let crack = (raw_n - hp_prev) * 0.60;
        hp_prev = raw_n;

        let mid_bark = (lp_hi - lp_lo) * (-t * 44.0).exp() * 1.05;
        let tail = lp_tail * (-t * 21.0).exp() * 0.34;
        let raw = (pop + slide + mid_bark + crack * (-t * 140.0).exp() * 0.72 + tail) * atk;

        let saturated = (raw * 1.20).tanh() * 0.62;
        out.push((saturated * tail_fade).clamp(-0.64, 0.64));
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
fn synth_rifle_shot(seed: u32, owner: u8) -> Vec<f32> {
    // Colpo di fucile pesante: boato profondo di canna + esplosione ampia + riverbero aperto lungo
    let duration_s = 0.270_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng_state = (seed ^ 0x5E2C_8B41).max(1);

    let owner_pitch = if owner == 0 { 1.0 } else { 1.06 };
    let jitter = (0.95 + 0.10 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let mut phase_boom = 0.0_f32;
    let mut lp_bark = 0.0_f32;
    let mut lp_tail1 = 0.0_f32;
    let mut lp_tail2 = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let atk = (t / 0.0009).min(1.0);
        let tail_fade = ((duration_s - t) / 0.045).clamp(0.0, 1.0);

        // Boato grave di canna (180 -> 42 Hz) con 2a armonica calda
        let f_boom = (42.0 + 138.0 * (-t * 32.0).exp()) * jitter;
        phase_boom += std::f32::consts::TAU * f_boom / SAMPLE_RATE as f32;
        let boom = (phase_boom.sin() * 0.78 + (phase_boom * 2.0).sin() * 0.28)
            * (-t * 19.0).exp()
            * 0.65;

        // Onda d'urto esplosiva + coda riverberante esterna
        let raw_n = next_noise(&mut rng_state);
        lp_bark += (raw_n - lp_bark) * 0.34;
        lp_tail1 += (raw_n - lp_tail1) * 0.14;
        lp_tail2 += (lp_tail1 - lp_tail2) * 0.09;
        let crack = (raw_n - hp_prev) * 0.65;
        hp_prev = raw_n;

        let blast = lp_bark * (-t * 23.0).exp() * 1.10
            + crack * (-t * 85.0).exp() * 0.68
            + lp_tail2 * (-t * 9.5).exp() * 0.62;

        let raw = (boom + blast) * atk;
        let saturated = (raw * 1.25).tanh() * 0.66;
        out.push((saturated * tail_fade).clamp(-0.68, 0.68));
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
fn synth_whistle_shot(seed: u32, owner: u8) -> Vec<f32> {
    // Sibilo aerodinamico veloce tipo freccia/proiettile che taglia l'aria ("FIIIUUU")
    let duration_s = 0.165_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng_state = (seed ^ 0x8F4B_1D93).max(1);

    let owner_pitch = if owner == 0 { 1.0 } else { 1.14 };
    let jitter = (0.96 + 0.08 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let mut phase_w = 0.0_f32;
    let mut lp_air = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let p = t / duration_s;
        let env = (t / 0.009).min(1.0) * (1.0 - p).powf(1.35);
        let tail_fade = ((duration_s - t) / 0.018).clamp(0.0, 1.0);

        // Fischio puro modulato da leggera turbolenza d'aria (3300 -> 920 Hz)
        let flutter = 1.0 + 0.035 * (t * std::f32::consts::TAU * 46.0).sin();
        let freq = (920.0 + 2380.0 * (-t * 14.5).exp()) * jitter * flutter;
        phase_w += std::f32::consts::TAU * freq / SAMPLE_RATE as f32;
        let tone = (phase_w.sin() * 0.72 + (phase_w * 1.5).sin() * 0.14) * 0.30;

        // Taglio d'aria sibilante ad alta frequenza
        let raw_n = next_noise(&mut rng_state);
        let high_air = (raw_n - hp_prev) * 0.52;
        hp_prev = raw_n;
        lp_air += (high_air - lp_air) * (0.55 - 0.35 * p);
        let whoosh = (high_air * 0.34 + lp_air * 0.65) * (0.45 + 0.55 * (-t * 12.0).exp());

        let sample = ((tone + whoosh) * env * tail_fade).clamp(-0.58, 0.58);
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
fn synth_plasma_shot(seed: u32, owner: u8) -> Vec<f32> {
    // Impulso energetico plasma sci-fi: scarica grave + modulazione FM elettrica
    let duration_s = 0.165_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut rng_state = (seed ^ 0x2C91_E57B).max(1);

    let owner_pitch = if owner == 0 { 1.0 } else { 1.12 };
    let jitter = (0.96 + 0.08 * ((next_noise(&mut rng_state) + 1.0) * 0.5)) * owner_pitch;
    let mut phase_c = 0.0_f32;
    let mut phase_m = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let atk = (t / 0.002).min(1.0);
        let tail_fade = ((duration_s - t) / 0.022).clamp(0.0, 1.0);
        let env = (-t * 18.0).exp();

        let fc = (95.0 + 480.0 * (-t * 24.0).exp()) * jitter;
        let fm = (118.0 + 85.0 * (-t * 16.0).exp()) * jitter;
        phase_c += std::f32::consts::TAU * fc / SAMPLE_RATE as f32;
        phase_m += std::f32::consts::TAU * fm / SAMPLE_RATE as f32;
        let plasma = (phase_c + phase_m.sin() * 2.1 * env).sin() * env * 0.48;

        let raw_n = next_noise(&mut rng_state);
        let zap = (raw_n - hp_prev) * 0.50 * (-t * 42.0).exp() * 0.36;
        hp_prev = raw_n;

        let saturated = ((plasma + zap) * 1.15).tanh() * 0.58;
        out.push((saturated * atk * tail_fade).clamp(-0.60, 0.60));
    }

    out
}
