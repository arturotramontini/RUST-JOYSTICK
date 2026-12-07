use dualsense_mac::{DualSenseOutput, DualSenseReader, TriggerEffect};
use serde::{Deserialize, Serialize};

use crate::state::{EnemyKind, MatchPhase, ShotSound, MAX_ZOOM_DIST, MIN_ZOOM_DIST};

fn default_true() -> bool {
    true
}

fn default_haptics_intensity_pct() -> f32 {
    75.0
}

/// Opzioni persistenti per il feedback hardware del DualSense via USB.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HapticsOptions {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_haptics_intensity_pct")]
    pub intensity_pct: f32,
    #[serde(default = "default_true")]
    pub rumble_enabled: bool,
    #[serde(default = "default_true")]
    pub rumble_laser: bool,
    #[serde(default = "default_true")]
    pub rumble_hit: bool,
    #[serde(default = "default_true")]
    pub rumble_barrier: bool,
    #[serde(default = "default_true")]
    pub rumble_lock: bool,
    #[serde(default = "default_true")]
    pub lightbar_enabled: bool,
    #[serde(default = "default_true")]
    pub triggers_enabled: bool,
    #[serde(default = "default_true")]
    pub r2_fire_enabled: bool,
}

impl Default for HapticsOptions {
    fn default() -> Self {
        Self {
            enabled: true,
            intensity_pct: default_haptics_intensity_pct(),
            rumble_enabled: true,
            rumble_laser: true,
            rumble_hit: true,
            rumble_barrier: true,
            rumble_lock: true,
            lightbar_enabled: true,
            triggers_enabled: true,
            r2_fire_enabled: true,
        }
    }
}

/// Azioni di test inviate dalla UI al motore aptico.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticsTestAction {
    RumbleLight,
    RumbleHeavy,
    RumbleBarrier,
    LightbarFlash,
    AdaptiveTriggers,
}

/// Contesto per-frame usato per calcolare lightbar, LED giocatore e grilletti adattivi.
pub struct HapticsFrameContext<'a> {
    pub options: &'a HapticsOptions,
    pub paused: bool,
    pub match_phase: MatchPhase,
    pub close_threat: bool,
    pub prealarm_threat: bool,
    pub joy_slot: Option<usize>,
    pub joy_locked: bool,
    pub joy_firing: bool,
    pub joy_shot_sound: ShotSound,
    pub first_person: bool,
    pub camera_distance: f32,
}

struct RumblePulse {
    left: f32,
    right: f32,
    remaining: f32,
    duration: f32,
}

struct LightbarFlash {
    color: [u8; 3],
    remaining: f32,
    duration: f32,
}

/// Gestore runtime del feedback DualSense via USB (rumble temporizzato, lightbar RGB, LED e grilletti adattivi).
pub struct HapticsEngine {
    pulses: Vec<RumblePulse>,
    flash: Option<LightbarFlash>,
    test_triggers_timer: f32,
    test_color_idx: usize,
    pulse_phase: f32,
    last_sent: Option<DualSenseOutput>,
    heartbeat_timer: f32,
}

impl Default for HapticsEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl HapticsEngine {
    pub fn new() -> Self {
        Self {
            pulses: Vec::with_capacity(16),
            flash: None,
            test_triggers_timer: 0.0,
            test_color_idx: 0,
            pulse_phase: 0.0,
            last_sent: None,
            heartbeat_timer: 0.0,
        }
    }

    fn push_pulse(&mut self, left: f32, right: f32, duration: f32) {
        if self.pulses.len() >= 16 {
            self.pulses.remove(0);
        }
        self.pulses.push(RumblePulse {
            left: left.clamp(0.0, 1.0),
            right: right.clamp(0.0, 1.0),
            remaining: duration.max(0.02),
            duration: duration.max(0.02),
        });
    }

    fn set_flash(&mut self, color: [u8; 3], duration: f32) {
        self.flash = Some(LightbarFlash {
            color,
            remaining: duration.max(0.05),
            duration: duration.max(0.05),
        });
    }

    /// Impulso di rinculo allo sparo di un colpo laser/raffica.
    pub fn trigger_laser(&mut self, options: &HapticsOptions, sound: ShotSound) {
        if !options.enabled || !options.rumble_enabled || !options.rumble_laser {
            return;
        }
        let (left, right, dur) = match sound {
            ShotSound::Laser => (0.14, 0.50, 0.085),
            ShotSound::MachineGun => (0.28, 0.68, 0.075),
            ShotSound::Pistol => (0.20, 0.58, 0.080),
            ShotSound::Rifle => (0.48, 0.72, 0.110),
            ShotSound::Whistle => (0.08, 0.34, 0.095),
            ShotSound::Plasma => (0.44, 0.52, 0.115),
        };
        self.push_pulse(left, right, dur);
    }

    /// Impulso su nemico colpito o abbattuto (scalato per tipo nemico e distanza).
    pub fn trigger_enemy_hit(
        &mut self,
        options: &HapticsOptions,
        kind: EnemyKind,
        killed: bool,
        dist_gain: f32,
    ) {
        if !options.enabled {
            return;
        }
        let gain = dist_gain.clamp(0.25, 1.0);
        if options.rumble_enabled && options.rumble_hit {
            let (base_l, base_r, dur) = match (kind, killed) {
                (EnemyKind::Heavy, true) => (0.95, 0.75, 0.24),
                (EnemyKind::Heavy, false) => (0.45, 0.42, 0.10),
                (EnemyKind::Striker, true) => (0.68, 0.65, 0.18),
                (EnemyKind::Striker, false) => (0.30, 0.38, 0.09),
                (EnemyKind::Scout, true) => (0.42, 0.60, 0.13),
                (EnemyKind::Scout, false) => (0.20, 0.35, 0.08),
            };
            self.push_pulse(base_l * gain, base_r * gain, dur);
        }
        if killed && options.lightbar_enabled {
            let col = match kind {
                EnemyKind::Heavy => [255, 165, 20],
                EnemyKind::Striker => [255, 220, 55],
                EnemyKind::Scout => [120, 255, 150],
            };
            self.set_flash(col, 0.24);
        }
    }

    /// Scossa forte per disintegrazione nemico sulla cupola protettiva interna.
    pub fn trigger_barrier_impact(&mut self, options: &HapticsOptions) {
        if !options.enabled {
            return;
        }
        if options.rumble_enabled && options.rumble_barrier {
            self.push_pulse(1.0, 0.92, 0.36);
        }
        if options.lightbar_enabled {
            self.set_flash([40, 225, 255], 0.40);
        }
    }

    /// Micro-impulso tattile al momento dell'aggancio bersaglio (LOCK).
    pub fn trigger_lock_acquired(&mut self, options: &HapticsOptions) {
        if !options.enabled || !options.rumble_enabled || !options.rumble_lock {
            return;
        }
        self.push_pulse(0.0, 0.32, 0.065);
    }

    /// Leggero impulso sul salto della torretta.
    pub fn trigger_jump(&mut self, options: &HapticsOptions) {
        if !options.enabled || !options.rumble_enabled {
            return;
        }
        self.push_pulse(0.26, 0.14, 0.09);
    }

    /// Esegue un'azione di test manuale richiesta dai pulsanti nella UI.
    pub fn trigger_test(&mut self, action: HapticsTestAction) {
        match action {
            HapticsTestAction::RumbleLight => {
                self.push_pulse(0.0, 0.85, 0.28);
            }
            HapticsTestAction::RumbleHeavy => {
                self.push_pulse(0.95, 0.15, 0.35);
            }
            HapticsTestAction::RumbleBarrier => {
                self.push_pulse(1.0, 0.95, 0.42);
                self.set_flash([50, 235, 255], 0.45);
            }
            HapticsTestAction::LightbarFlash => {
                const PALETTE: [[u8; 3]; 4] = [
                    [255, 35, 35],
                    [35, 255, 95],
                    [35, 165, 255],
                    [255, 195, 20],
                ];
                let col = PALETTE[self.test_color_idx % PALETTE.len()];
                self.test_color_idx = self.test_color_idx.wrapping_add(1);
                self.set_flash(col, 1.1);
            }
            HapticsTestAction::AdaptiveTriggers => {
                self.test_triggers_timer = 3.0;
            }
        }
    }

    /// Ferma immediatamente gli effetti attivi e azzera il pad.
    pub fn stop_all(&mut self, pad: &DualSenseReader) {
        self.pulses.clear();
        self.flash = None;
        self.test_triggers_timer = 0.0;
        let reset = DualSenseOutput::reset();
        self.last_sent = Some(reset);
        pad.set_output(reset);
    }

    /// Aggiorna i timer e invia l'Output Report USB al DualSense solo se necessario.
    pub fn update_and_send(
        &mut self,
        dt: f32,
        pad: &DualSenseReader,
        ctx: &HapticsFrameContext<'_>,
    ) {
        let dt = dt.clamp(0.0, 0.15);
        self.pulse_phase = (self.pulse_phase + dt * std::f32::consts::TAU * 2.5)
            .rem_euclid(std::f32::consts::TAU);
        self.heartbeat_timer += dt;

        for p in &mut self.pulses {
            p.remaining -= dt;
        }
        self.pulses.retain(|p| p.remaining > 0.0);

        if let Some(fl) = self.flash.as_mut() {
            fl.remaining -= dt;
            if fl.remaining <= 0.0 {
                self.flash = None;
            }
        }

        if self.test_triggers_timer > 0.0 {
            self.test_triggers_timer = (self.test_triggers_timer - dt).max(0.0);
        }

        if !pad.is_usb_connected() {
            self.last_sent = None;
            return;
        }

        let opts = ctx.options;
        let desired = if !opts.enabled {
            DualSenseOutput::reset()
        } else {
            let scale = (opts.intensity_pct / 100.0).clamp(0.0, 1.0);

            // 1. Vibrazione: somma/max degli impulsi attivi con decadimento morbido
            let (rumble_left, rumble_right) = if opts.rumble_enabled {
                let mut l = 0.0f32;
                let mut r = 0.0f32;
                for p in &self.pulses {
                    let env = (p.remaining / p.duration).clamp(0.0, 1.0).powf(0.7);
                    l = l.max(p.left * env);
                    r = r.max(p.right * env);
                }
                // In pausa consente comunque eventuali impulsi di Test dalla UI
                if ctx.paused && self.pulses.is_empty() {
                    (0, 0)
                } else {
                    (
                        (l * scale * 255.0).round().clamp(0.0, 255.0) as u8,
                        (r * scale * 255.0).round().clamp(0.0, 255.0) as u8,
                    )
                }
            } else {
                (0, 0)
            };

            // 2. Lightbar RGB + Player LEDs
            let (lightbar, player_leds, mute_led) = if opts.lightbar_enabled {
                let lb = if let Some(fl) = &self.flash {
                    let k = (fl.remaining / fl.duration).clamp(0.25, 1.0);
                    [
                        (fl.color[0] as f32 * k) as u8,
                        (fl.color[1] as f32 * k) as u8,
                        (fl.color[2] as f32 * k) as u8,
                    ]
                } else if ctx.paused {
                    [12, 22, 52]
                } else if ctx.close_threat {
                    let wave = 0.45 + 0.55 * (self.pulse_phase * 2.0).sin().abs();
                    [(255.0 * wave) as u8, (18.0 * wave) as u8, 10]
                } else if ctx.prealarm_threat {
                    let wave = 0.55 + 0.45 * self.pulse_phase.sin().abs();
                    [(245.0 * wave) as u8, (145.0 * wave) as u8, 12]
                } else if ctx.joy_locked {
                    [20, 235, 130]
                } else if ctx.match_phase == MatchPhase::Running {
                    match ctx.joy_slot {
                        Some(0) => [45, 215, 95],   // G1 verde
                        Some(1) => [30, 165, 255],  // G2 azzurro
                        _ => [70, 120, 210],
                    }
                } else if ctx.match_phase == MatchPhase::Finished {
                    [180, 110, 255]
                } else {
                    [16, 55, 85]
                };

                let p_leds = if ctx.paused {
                    0x00
                } else if ctx.close_threat {
                    0b11111
                } else if ctx.prealarm_threat {
                    0b01110
                } else {
                    match ctx.joy_slot {
                        Some(0) => 0b00100, // 1 LED centrale per G1
                        Some(1) => 0b01010, // 2 LED per G2
                        _ => 0b00100,
                    }
                };

                let m_led = if ctx.close_threat && !ctx.paused {
                    2 // pulsante su allarme rosso
                } else {
                    0
                };

                (Some(lb), Some(p_leds), Some(m_led))
            } else {
                (Some([0, 0, 0]), Some(0), Some(0))
            };

            // 3. Grilletti adattivi L2 / R2
            let (left_trigger, right_trigger) = if opts.triggers_enabled {
                if self.test_triggers_timer > 0.0 {
                    // Demo immediata: L2 resistenza ferma continua, R2 scatto arma netto
                    let f_l = (210.0 * scale.max(0.35)).round().clamp(30.0, 255.0) as u8;
                    let f_r = (245.0 * scale.max(0.35)).round().clamp(40.0, 255.0) as u8;
                    (
                        Some(TriggerEffect::Continuous {
                            start: 28,
                            force: f_l,
                        }),
                        Some(TriggerEffect::Section {
                            start: 44,
                            end: 118,
                            force: f_r,
                        }),
                    )
                } else if ctx.paused {
                    (Some(TriggerEffect::Off), Some(TriggerEffect::Off))
                } else {
                    let zoom_t = ((ctx.camera_distance - MIN_ZOOM_DIST)
                        / (MAX_ZOOM_DIST - MIN_ZOOM_DIST))
                        .clamp(0.0, 1.0);

                    // L2: smorzamento elastico per zoom out in terza persona
                    let lt = if ctx.first_person || scale < 0.05 {
                        TriggerEffect::Off
                    } else {
                        let force = ((35.0 + 135.0 * zoom_t) * scale).round().clamp(15.0, 220.0) as u8;
                        TriggerEffect::Continuous { start: 32, force }
                    };

                    // R2: se sparo R2 attivo -> scatto arma / vibrazione in raffica; altrimenti zoom in elastico
                    let rt = if scale < 0.05 {
                        TriggerEffect::Off
                    } else if opts.r2_fire_enabled {
                        if ctx.joy_firing {
                            let (freq, amp) = match ctx.joy_shot_sound {
                                ShotSound::MachineGun => (28, 52),
                                ShotSound::Rifle => (18, 56),
                                ShotSound::Plasma => (14, 48),
                                _ => (22, 42),
                            };
                            TriggerEffect::Vibration {
                                frequency: freq,
                                amplitude: ((amp as f32) * scale).round().clamp(8.0, 63.0) as u8,
                                position: 28,
                            }
                        } else {
                            let force = (230.0 * scale).round().clamp(40.0, 255.0) as u8;
                            TriggerEffect::Section {
                                start: 42,
                                end: 112,
                                force,
                            }
                        }
                    } else if ctx.first_person {
                        TriggerEffect::Off
                    } else {
                        let near_min = 1.0 - zoom_t;
                        let force =
                            ((35.0 + 135.0 * near_min) * scale).round().clamp(15.0, 220.0) as u8;
                        TriggerEffect::Continuous { start: 32, force }
                    };

                    (Some(lt), Some(rt))
                }
            } else {
                (Some(TriggerEffect::Off), Some(TriggerEffect::Off))
            };

            DualSenseOutput {
                rumble_left,
                rumble_right,
                lightbar,
                player_leds,
                mute_led,
                left_trigger,
                right_trigger,
            }
        };

        let should_send = self.last_sent != Some(desired) || self.heartbeat_timer >= 0.5;
        if should_send {
            pad.set_output(desired);
            self.last_sent = Some(desired);
            self.heartbeat_timer = 0.0;
        }
    }
}
