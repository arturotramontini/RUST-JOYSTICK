use std::fs::File;
use std::io::{BufReader, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rodio::buffer::SamplesBuffer;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};

use crate::state::{EnemyKind, ShotSound};

const SAMPLE_RATE: u32 = 44_100;
pub const DEFAULT_BG_MUSIC_FILE: &str = "musica-gioco-1.mp3";
const BG_MUSIC_MP3: &[u8] = include_bytes!("../assets/audio/musica-gioco-1.mp3");

#[derive(Clone, Debug)]
pub struct AudioTrack {
    pub file_name: String,
    pub path: Option<PathBuf>,
}

fn is_supported_audio_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "mp3" | "ogg" | "wav"
    )
}

pub fn discover_music_tracks() -> Vec<AudioTrack> {
    let mut dirs = vec![
        PathBuf::from("assets/audio"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/audio"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("assets/audio"));
            dirs.push(dir.join("../Resources/assets/audio"));
        }
    }

    let mut tracks: Vec<AudioTrack> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || !is_supported_audio_ext(&path) {
                continue;
            }
            let Some(file_name) = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
            else {
                continue;
            };
            if !tracks.iter().any(|t| t.file_name == file_name) {
                tracks.push(AudioTrack {
                    file_name,
                    path: Some(path),
                });
            }
        }
    }

    if !tracks.iter().any(|t| t.file_name == DEFAULT_BG_MUSIC_FILE) {
        tracks.push(AudioTrack {
            file_name: DEFAULT_BG_MUSIC_FILE.to_string(),
            path: None,
        });
    }

    tracks.sort_by(|a, b| {
        let a_def = a.file_name == DEFAULT_BG_MUSIC_FILE;
        let b_def = b.file_name == DEFAULT_BG_MUSIC_FILE;
        b_def
            .cmp(&a_def)
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
    });
    tracks
}

#[derive(Clone, Copy, Debug)]
pub enum SoundEffect {
    EnemyShotDown(EnemyKind),
    BarrierDisintegrate,
    AsteroidImpact { intensity: f32 },
    LaserBurst { sound: ShotSound, owner: u8 },
}

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    seed_counter: AtomicU32,
    music_sink: Option<Sink>,
    music_last_volume: f32,
    music_current_track: String,
    music_track_duration_s: Option<f32>,
    music_playback_offset_s: f32,
    music_last_range_enabled: bool,
    music_last_append_at: Option<Instant>,
    music_skip_invalid: bool,
    music_tracks: Vec<AudioTrack>,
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
            music_sink: None,
            music_last_volume: -1.0,
            music_current_track: String::new(),
            music_track_duration_s: None,
            music_playback_offset_s: 0.0,
            music_last_range_enabled: false,
            music_last_append_at: None,
            music_skip_invalid: false,
            music_tracks: discover_music_tracks(),
        }
    }

    pub fn music_tracks(&self) -> &[AudioTrack] {
        &self.music_tracks
    }

    pub fn music_track_duration_s(&self) -> Option<f32> {
        self.music_track_duration_s
    }

    pub fn music_position_s(&self) -> Option<f32> {
        self.music_sink
            .as_ref()
            .map(|sink| self.music_playback_offset_s + sink.get_pos().as_secs_f32())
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
            SoundEffect::EnemyShotDown(kind) => {
                // Suono fisso per ciascuna categoria di bersaglio, dal più grave (più grande) al più acuto (più piccolo)
                match kind {
                    EnemyKind::Heavy => synth_enemy_hit_heavy(),
                    EnemyKind::Striker => synth_enemy_hit_striker(),
                    EnemyKind::Scout => synth_enemy_hit_scout(),
                }
            }
            SoundEffect::BarrierDisintegrate => synth_barrier_disintegrate(seed),
            SoundEffect::AsteroidImpact { intensity } => synth_asteroid_impact(seed, intensity),
            SoundEffect::LaserBurst { sound, owner } => match sound {
                ShotSound::Laser => synth_laser_burst(seed, owner),
                ShotSound::MachineGun => synth_machine_gun_burst(seed, owner),
                ShotSound::Pistol => synth_pistol_shot(seed, owner),
                ShotSound::Rifle => synth_rifle_shot(seed, owner),
                ShotSound::Whistle => synth_whistle_shot(seed, owner),
                ShotSound::Plasma => synth_plasma_shot(seed, owner),
            },
        };
        let effect_gain = match effect {
            SoundEffect::BarrierDisintegrate => 2.0_f32,
            SoundEffect::AsteroidImpact { intensity } => 1.15 + 0.55 * intensity.clamp(0.0, 1.0),
            _ => 1.0_f32,
        };
        let vol = (volume_pct / 100.0).clamp(0.0, 1.0) * effect_gain;
        sink.set_volume(vol);
        sink.append(SamplesBuffer::new(1, SAMPLE_RATE, samples));
        sink.detach();
    }

    fn push_source_with_range<S>(
        sink: &Sink,
        source: S,
        range_enabled: bool,
        start_s: f32,
        end_s: f32,
    ) -> f32
    where
        S: Source<Item = i16> + Send + 'static,
    {
        if !range_enabled {
            sink.append(source);
            return 0.0;
        }
        let mut s = start_s.max(0.0);
        let e = end_s.max(0.0);
        if let Some(dur) = source.total_duration().map(|d| d.as_secs_f32()) {
            if dur > 0.0 && s >= (dur - 0.25).max(0.0) {
                s = 0.0;
            }
        }
        if s > 0.05 && e > s + 0.05 {
            sink.append(
                source
                    .skip_duration(Duration::from_secs_f32(s))
                    .take_duration(Duration::from_secs_f32(e - s)),
            );
            s
        } else if s > 0.05 {
            sink.append(source.skip_duration(Duration::from_secs_f32(s)));
            s
        } else if e > 0.05 {
            sink.append(source.take_duration(Duration::from_secs_f32(e)));
            0.0
        } else {
            sink.append(source);
            0.0
        }
    }

    fn append_track_to_sink(
        &mut self,
        sink: &Sink,
        track_file: &str,
        range_enabled: bool,
        start_s: f32,
        end_s: f32,
    ) -> Option<f32> {
        let selected = self
            .music_tracks
            .iter()
            .find(|t| t.file_name == track_file)
            .or_else(|| self.music_tracks.first())
            .cloned();

        if let Some(track) = selected {
            if let Some(path) = &track.path {
                match File::open(path) {
                    Ok(file) => match Decoder::new(BufReader::new(file)) {
                        Ok(source) => {
                            self.music_track_duration_s =
                                source.total_duration().map(|d| d.as_secs_f32());
                            let offset = Self::push_source_with_range(
                                sink,
                                source,
                                range_enabled,
                                start_s,
                                end_s,
                            );
                            return Some(offset);
                        }
                        Err(err) => {
                            eprintln!("Errore decodifica '{}': {err}", path.display());
                        }
                    },
                    Err(err) => {
                        eprintln!("Errore apertura '{}': {err}", path.display());
                    }
                }
            }
        }

        match Decoder::new(Cursor::new(BG_MUSIC_MP3)) {
            Ok(source) => {
                self.music_track_duration_s = source.total_duration().map(|d| d.as_secs_f32());
                let offset =
                    Self::push_source_with_range(sink, source, range_enabled, start_s, end_s);
                Some(offset)
            }
            Err(err) => {
                eprintln!("Errore decodifica musica di sottofondo fallback: {err}");
                None
            }
        }
    }

    pub fn sync_background_music(
        &mut self,
        audio_enabled: bool,
        _master_volume_pct: f32,
        music_enabled: bool,
        music_volume_pct: f32,
        music_loop: bool,
        track_file: &str,
        range_enabled: bool,
        start_s: f32,
        end_s: f32,
    ) {
        if !music_enabled || self.handle.is_none() {
            if let Some(sink) = self.music_sink.take() {
                sink.stop();
            }
            self.music_last_volume = -1.0;
            self.music_playback_offset_s = 0.0;
            return;
        }

        if self.music_current_track != track_file || self.music_last_range_enabled != range_enabled
        {
            if let Some(sink) = self.music_sink.take() {
                sink.stop();
            }
            self.music_last_volume = -1.0;
            self.music_last_range_enabled = range_enabled;
            self.music_skip_invalid = false;
        }

        if !audio_enabled {
            if let Some(sink) = self.music_sink.as_ref() {
                if !sink.is_paused() {
                    sink.pause();
                }
            }
            return;
        }

        let vol = (music_volume_pct / 100.0).clamp(0.0, 2.0);

        let eff_range = range_enabled && !self.music_skip_invalid;

        if self.music_sink.is_none() {
            let Some(handle) = self.handle.as_ref() else {
                return;
            };
            let Ok(sink) = Sink::try_new(handle) else {
                return;
            };
            if let Some(offset) =
                self.append_track_to_sink(&sink, track_file, eff_range, start_s, end_s)
            {
                sink.set_volume(vol);
                self.music_last_volume = vol;
                self.music_current_track = track_file.to_string();
                self.music_last_range_enabled = range_enabled;
                self.music_playback_offset_s = offset;
                self.music_last_append_at = Some(Instant::now());
                self.music_sink = Some(sink);
            }
            return;
        }

        let sink_is_empty = self.music_sink.as_ref().is_some_and(|sink| sink.empty());
        // Se il sink si è svuotato quasi subito dopo un `skip_duration`, significa che `start_s`
        // superava la durata reale del brano (es. MP3 VBR senza durata o brano cambiato):
        // evita il loop di decodifica CPU al 100% ripartendo dall'inizio del brano.
        if sink_is_empty
            && eff_range
            && start_s > 0.05
            && self
                .music_last_append_at
                .is_some_and(|t| t.elapsed() < Duration::from_millis(1200))
        {
            self.music_skip_invalid = true;
            if let Some(old_sink) = self.music_sink.take() {
                old_sink.stop();
            }
            if let Some(handle) = self.handle.as_ref() {
                if let Ok(sink) = Sink::try_new(handle) {
                    if let Some(offset) =
                        self.append_track_to_sink(&sink, track_file, false, 0.0, 0.0)
                    {
                        sink.set_volume(vol);
                        self.music_last_volume = vol;
                        self.music_playback_offset_s = offset;
                        self.music_last_append_at = Some(Instant::now());
                        self.music_sink = Some(sink);
                    }
                }
            }
            return;
        }

        let loop_cooldown_ok = self
            .music_last_append_at
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(1));
        let needs_loop_append = loop_cooldown_ok && sink_is_empty && music_loop;
        if needs_loop_append {
            if let Some(old_sink) = self.music_sink.take() {
                old_sink.stop();
            }
            if let Some(handle) = self.handle.as_ref() {
                if let Ok(sink) = Sink::try_new(handle) {
                    if let Some(offset) =
                        self.append_track_to_sink(&sink, track_file, eff_range, start_s, end_s)
                    {
                        sink.set_volume(vol);
                        self.music_last_volume = vol;
                        self.music_playback_offset_s = offset;
                        self.music_last_append_at = Some(Instant::now());
                        self.music_sink = Some(sink);
                    }
                }
            }
        }

        if let Some(sink) = self.music_sink.as_ref() {
            if sink.is_paused() {
                sink.play();
            }
            if (vol - self.music_last_volume).abs() > 0.001 {
                sink.set_volume(vol);
                self.music_last_volume = vol;
            }
        }
    }

    pub fn seek_background_music(
        &mut self,
        audio_enabled: bool,
        music_enabled: bool,
        music_volume_pct: f32,
        track_file: &str,
        range_enabled: bool,
        end_s: f32,
        target_s: f32,
    ) {
        if let Some(sink) = self.music_sink.take() {
            sink.stop();
        }
        self.music_last_volume = -1.0;
        self.music_playback_offset_s = 0.0;
        if !audio_enabled || !music_enabled {
            return;
        }
        let Some(handle) = self.handle.as_ref() else {
            return;
        };
        let Ok(sink) = Sink::try_new(handle) else {
            return;
        };
        let target_s = target_s.max(0.0);
        let eff_end = if range_enabled && end_s > target_s + 0.05 {
            end_s
        } else {
            0.0
        };
        if let Some(offset) =
            self.append_track_to_sink(&sink, track_file, true, target_s, eff_end)
        {
            let vol = (music_volume_pct / 100.0).clamp(0.0, 2.0);
            sink.set_volume(vol);
            self.music_last_volume = vol;
            self.music_current_track = track_file.to_string();
            self.music_last_range_enabled = range_enabled;
            self.music_playback_offset_s = offset;
            self.music_last_append_at = Some(Instant::now());
            self.music_skip_invalid = false;
            self.music_sink = Some(sink);
        }
    }

    pub fn restart_background_music(
        &mut self,
        audio_enabled: bool,
        master_volume_pct: f32,
        music_enabled: bool,
        music_volume_pct: f32,
        track_file: &str,
        range_enabled: bool,
        start_s: f32,
        end_s: f32,
    ) {
        if let Some(sink) = self.music_sink.take() {
            sink.stop();
        }
        self.music_last_volume = -1.0;
        if audio_enabled && music_enabled {
            self.sync_background_music(
                audio_enabled,
                master_volume_pct,
                music_enabled,
                music_volume_pct,
                false,
                track_file,
                range_enabled,
                start_s,
                end_s,
            );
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
fn synth_enemy_hit_heavy() -> Vec<f32> {
    // Corazzato (cubo, il più grande): suono sempre identico, grave e profondo tipo boato/tuono
    let duration_s = 1.15_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase_a = 0.0_f32;
    let mut phase_b = 0.0_f32;
    let mut rng_state = 0x4E82_B16F_u32;
    let mut lp_a = 0.0_f32;
    let mut lp_b = 0.0_f32;
    let mut lp_c = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.012).min(1.0);
        let tail_fade = ((duration_s - t) / 0.14).clamp(0.0, 1.0);

        // Primo boato grave (30–82 Hz + 2a armonica calda per speaker Mac)
        let fa = 30.0 + 52.0 * (-t * 3.4).exp();
        phase_a += std::f32::consts::TAU * fa / SAMPLE_RATE as f32;
        let boom_a = (phase_a.sin() + 0.36 * (phase_a * 2.0).sin()) * (-t * 2.4).exp() * 0.48;

        // Secondo rimbombo profondo a +0.16 s
        let t2 = (t - 0.16).max(0.0);
        let second_on = if t >= 0.16 { 1.0 } else { 0.0 };
        let fb = 26.0 + 36.0 * (-t2 * 2.4).exp();
        phase_b += std::f32::consts::TAU * fb / SAMPLE_RATE as f32;
        let boom_b = second_on
            * (phase_b.sin() + 0.32 * (phase_b * 2.0).sin())
            * (t2 / 0.025).min(1.0)
            * (-t2 * 1.85).exp()
            * 0.48;

        // Coda tuonante filtrata passa-basso molto cupa
        let raw_n = next_noise(&mut rng_state);
        lp_a += (raw_n - lp_a) * 0.052;
        lp_b += (lp_a - lp_b) * 0.028;
        lp_c += (lp_b - lp_c) * 0.018;
        let tail_env = (-t * 1.65).exp() + second_on * (-t2 * 1.60).exp() * 0.80;
        let rumble = (lp_c * 4.0 + lp_b * 1.4) * tail_env;

        let saturated = ((boom_a + boom_b + rumble) * 1.28).tanh() * 0.94;
        out.push((saturated * attack * tail_fade).clamp(-0.96, 0.96));
    }

    out
}

//--------------------------------------
//
//blk
//--------------------------------------
fn synth_enemy_hit_striker() -> Vec<f32> {
    // Caccia (ottaedro, dimensione media): suono sempre identico di registro medio-pieno
    let duration_s = 0.66_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut phase_fm = 0.0_f32;
    let mut rng_state = 0x3B71_E4A9_u32;
    let mut lp_mid = 0.0_f32;
    let mut lp_low = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.003).min(1.0);
        let tail_fade = ((duration_s - t) / 0.045).clamp(0.0, 1.0);
        let env = (-t * 4.8).exp();

        // Corpo tonale medio (195–465 Hz) con modulazione metallica controllata
        let fc = 195.0 + 270.0 * (-t * 8.5).exp();
        let fm = 110.0 + 130.0 * (-t * 7.0).exp();
        phase += std::f32::consts::TAU * fc / SAMPLE_RATE as f32;
        phase_fm += std::f32::consts::TAU * fm / SAMPLE_RATE as f32;
        let tone = (phase + phase_fm.sin() * 1.35 * env).sin() * env * 0.44
            + (phase * 1.5).sin() * (-t * 7.5).exp() * 0.18;

        // Rumore banda media (passa-banda morbido = lp_mid - lp_low)
        let raw_n = next_noise(&mut rng_state);
        lp_mid += (raw_n - lp_mid) * 0.30;
        lp_low += (raw_n - lp_low) * 0.06;
        let band_noise = (lp_mid - lp_low) * (-t * 5.2).exp() * 0.95;

        let sample = ((tone + band_noise) * 1.15).tanh() * 0.90;
        out.push((sample * attack * tail_fade).clamp(-0.95, 0.95));
    }

    out
}

//--------------------------------------
//
//blk
//--------------------------------------
fn synth_enemy_hit_scout() -> Vec<f32> {
    // Sonda (sfera, la più piccola): suono sempre identico, acuto, brillante e secco
    let duration_s = 0.42_f32;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut phase = 0.0_f32;
    let mut phase_hi = 0.0_f32;
    let mut rng_state = 0x91D4_62F3_u32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.002).min(1.0);
        let tail_fade = ((duration_s - t) / 0.035).clamp(0.0, 1.0);

        // Impulso acuto cristallino (680–1560 Hz) + armonica brillante
        let f_main = 680.0 + 880.0 * (-t * 14.0).exp();
        let f_hi = f_main * 1.5;
        phase += std::f32::consts::TAU * f_main / SAMPLE_RATE as f32;
        phase_hi += std::f32::consts::TAU * f_hi / SAMPLE_RATE as f32;
        let tone = phase.sin() * (-t * 7.8).exp() * 0.44
            + phase_hi.sin() * (-t * 11.5).exp() * 0.24;

        // Schiocco/scintillio ad alta frequenza (passa-alto)
        let raw_n = next_noise(&mut rng_state);
        let high_crackle = (raw_n - hp_prev) * 0.55;
        hp_prev = raw_n;
        let spark_noise = high_crackle * (-t * 10.5).exp() * 0.72;

        let sample = ((tone + spark_noise) * 1.10).tanh() * 0.88;
        out.push((sample * attack * tail_fade).clamp(-0.95, 0.95));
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

fn synth_asteroid_impact(seed: u32, intensity: f32) -> Vec<f32> {
    let intens = intensity.clamp(0.0, 1.0);
    let duration_s = 0.72 + 0.36 * intens;
    let count = (SAMPLE_RATE as f32 * duration_s) as usize;
    let mut out = Vec::with_capacity(count);
    let mut sub_phase = 0.0_f32;
    let mut shield_phase = 0.0_f32;
    let mut rng_state = (seed ^ 0x7A91_4D35).max(1);
    let mut lp_rumble = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for i in 0..count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let attack = (t / 0.004).min(1.0);
        let tail_fade = ((duration_s - t) / 0.05).clamp(0.0, 1.0);

        // Colpo profondo dell'impatto (sub-bass)
        let sub_freq = 44.0 + (78.0 - 30.0 * intens) * (-t * 7.5).exp();
        sub_phase += std::f32::consts::TAU * sub_freq / SAMPLE_RATE as f32;
        let sub = sub_phase.sin() * (-t * (4.8 - 1.2 * intens)).exp() * 0.62;

        // Esplosione rocciosa + detriti
        let raw_n = next_noise(&mut rng_state);
        lp_rumble += (raw_n - lp_rumble) * (0.09 + 0.06 * (-t * 4.0).exp());
        let crackle = (raw_n - hp_prev) * 0.42;
        hp_prev = raw_n;
        let explosion = lp_rumble * (-t * (3.2 - 0.8 * intens)).exp() * 0.85
            + crackle * (-t * 6.5).exp() * 0.35;

        // Risonanza breve dello scudo della cupola esterna che resiste
        let shield_freq = 260.0 + 420.0 * (-t * 8.0).exp();
        shield_phase += std::f32::consts::TAU * shield_freq / SAMPLE_RATE as f32;
        let shield_ring = (shield_phase.sin() + 0.3 * (shield_phase * 1.5).sin())
            * (-t * 9.5).exp()
            * 0.18;

        let sample = ((sub + explosion + shield_ring) * attack * tail_fade).clamp(-0.95, 0.95);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bg_music_mp3_decodes() {
        let mut decoder =
            Decoder::new(Cursor::new(BG_MUSIC_MP3)).expect("MP3 di sottofondo decodificabile");
        assert!(decoder.next().is_some(), "Il brano MP3 deve contenere campioni audio");
    }

    #[test]
    fn discover_and_decode_all_audio_tracks() {
        let tracks = discover_music_tracks();
        assert!(
            tracks.iter().any(|t| t.file_name == DEFAULT_BG_MUSIC_FILE),
            "Deve esistere la traccia di default"
        );
        for track in &tracks {
            if let Some(path) = &track.path {
                let file = File::open(path).expect("apertura file audio");
                let mut decoder =
                    Decoder::new(BufReader::new(file)).expect("decodifica file audio");
                assert!(
                    decoder.next().is_some(),
                    "Il file {} deve contenere campioni audio",
                    track.file_name
                );
            }
        }
    }
}
