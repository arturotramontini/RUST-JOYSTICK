use std::time::{Duration, Instant};

use crate::audio::{AudioEngine, SoundCue};
use crate::config::Config;
use crate::dualsense::{parse_hid_report, DualSenseState, TouchFinger, TOUCHPAD_MAX_X};
use crate::macos::{self, HidHandler};

const TAP_MAX_DURATION: Duration = Duration::from_millis(230);
const TAP_MAX_TRAVEL: f64 = 32.0; // in unità native del touchpad (0..1919)
const VOLUME_REPEAT_INTERVAL: Duration = Duration::from_millis(180);

pub struct TrackpadController {
    cfg: Config,
    audio: AudioEngine,
    paused: bool,

    // Stato dita del frame precedente
    prev_f0: TouchFinger,
    prev_f1: TouchFinger,

    // Stato per tap-to-click (1 dito o 2 dita)
    touch_start_time: Option<Instant>,
    touch_max_fingers: u8,
    touch_travel: f64,
    had_physical_click_in_touch: bool,

    // Accumulatori sub-pixel per movimento e scroll fluidi
    acc_dx: f64,
    acc_dy: f64,
    scroll_acc_x: f64,
    scroll_acc_y: f64,

    // Stato pulsanti fisici
    left_held: bool,
    right_held: bool,
    prev_touchpad_click: bool,
    prev_r1: bool,
    prev_options: bool,
    prev_mute: bool,
    last_vol_step: Option<Instant>,

    // Debug throttling
    report_count: u64,
    logged_first_report: bool,
}

impl TrackpadController {
    pub fn new(cfg: Config) -> Self {
        let audio = AudioEngine::new(cfg.audio_feedback, cfg.audio_volume_controls);
        Self {
            cfg,
            audio,
            paused: false,
            prev_f0: TouchFinger::default(),
            prev_f1: TouchFinger::default(),
            touch_start_time: None,
            touch_max_fingers: 0,
            touch_travel: 0.0,
            had_physical_click_in_touch: false,
            acc_dx: 0.0,
            acc_dy: 0.0,
            scroll_acc_x: 0.0,
            scroll_acc_y: 0.0,
            left_held: false,
            right_held: false,
            prev_touchpad_click: false,
            prev_r1: false,
            prev_options: false,
            prev_mute: false,
            last_vol_step: None,
            report_count: 0,
            logged_first_report: false,
        }
    }

    fn handle_state(&mut self, st: DualSenseState) {
        if !self.logged_first_report {
            self.logged_first_report = true;
            let bat = st
                .battery_percent
                .map(|b| format!("{b}%"))
                .unwrap_or_else(|| "N/D".into());
            println!(
                "✅ DualSense attivo (Report 0x{:02X}, batteria ~{bat})",
                st.report_id
            );
        }

        if self.cfg.debug {
            self.report_count += 1;
            if self.report_count % 20 == 0 || st.finger0.active || st.finger1.active || st.touchpad_click {
                println!(
                    "[HID 0x{:02X}] F0:{}({},{}) F1:{}({},{}) click:{} R1:{} opt:{} mute:{}",
                    st.report_id,
                    if st.finger0.active { "ON" } else { "--" },
                    st.finger0.x,
                    st.finger0.y,
                    if st.finger1.active { "ON" } else { "--" },
                    st.finger1.x,
                    st.finger1.y,
                    st.touchpad_click,
                    st.r1,
                    st.options_button,
                    st.mute_button
                );
            }
        }

        // Toggle pausa con tasto Options (comodo prima di lanciare un gioco)
        if st.options_button && !self.prev_options {
            self.paused = !self.paused;
            if self.paused {
                self.release_held_buttons();
                println!("⏸️  Modalità trackpad IN PAUSA (premi Options per riattivare)");
                self.audio.play(SoundCue::Paused);
            } else {
                println!("▶️  Modalità trackpad ATTIVA");
                self.audio.play(SoundCue::Resumed);
            }
        }
        self.prev_options = st.options_button;

        if self.paused {
            self.prev_f0 = st.finger0;
            self.prev_f1 = st.finger1;
            self.prev_touchpad_click = st.touchpad_click;
            self.prev_r1 = st.r1;
            self.prev_mute = st.mute_button;
            return;
        }

        // Controlli audio del Mac (D-Pad Su/Giù + Mute)
        if self.cfg.audio_volume_controls {
            if st.mute_button && !self.prev_mute {
                println!("🔇 Toggle Mute audio Mac");
                self.audio.toggle_mute();
            }
            if st.dpad_up || st.dpad_down {
                let now = Instant::now();
                let should_step = self
                    .last_vol_step
                    .map(|t| now.duration_since(t) >= VOLUME_REPEAT_INTERVAL)
                    .unwrap_or(true);
                if should_step {
                    self.last_vol_step = Some(now);
                    if st.dpad_up {
                        self.audio.adjust_volume(self.cfg.volume_step);
                    } else if st.dpad_down {
                        self.audio.adjust_volume(-self.cfg.volume_step);
                    }
                }
            } else {
                self.last_vol_step = None;
            }
        }
        self.prev_mute = st.mute_button;

        let active_fingers: u8 = (st.finger0.active as u8) + (st.finger1.active as u8);
        let prev_active_fingers: u8 = (self.prev_f0.active as u8) + (self.prev_f1.active as u8);

        // Gestione click fisico del touchpad (supporta trascinamento / drag & drop!)
        if st.touchpad_click && !self.prev_touchpad_click {
            self.had_physical_click_in_touch = true;
            let in_right_zone = st.finger0.active
                && (st.finger0.x as f64 / TOUCHPAD_MAX_X) >= self.cfg.right_click_zone_x;
            let is_right = active_fingers >= 2 || in_right_zone;
            if is_right {
                self.right_held = true;
                macos::post_mouse_button(true, true);
            } else {
                self.left_held = true;
                macos::post_mouse_button(false, true);
            }
        } else if !st.touchpad_click && self.prev_touchpad_click {
            if self.left_held {
                self.left_held = false;
                macos::post_mouse_button(false, false);
            }
            if self.right_held {
                self.right_held = false;
                macos::post_mouse_button(true, false);
            }
        }
        self.prev_touchpad_click = st.touchpad_click;

        // Scorciatoia R1 -> Click destro
        if st.r1 && !self.prev_r1 {
            self.right_held = true;
            macos::post_mouse_button(true, true);
        } else if !st.r1 && self.prev_r1 {
            if self.right_held {
                self.right_held = false;
                macos::post_mouse_button(true, false);
            }
        }
        self.prev_r1 = st.r1;

        // Tracciamento inizio/fine tocco per Tap-to-Click
        if active_fingers > 0 && prev_active_fingers == 0 {
            self.touch_start_time = Some(Instant::now());
            self.touch_max_fingers = active_fingers;
            self.touch_travel = 0.0;
            self.had_physical_click_in_touch = st.touchpad_click;
            self.acc_dx = 0.0;
            self.acc_dy = 0.0;
            self.scroll_acc_x = 0.0;
            self.scroll_acc_y = 0.0;
        } else if active_fingers > 0 {
            self.touch_max_fingers = self.touch_max_fingers.max(active_fingers);
            if st.touchpad_click {
                self.had_physical_click_in_touch = true;
            }
        } else if active_fingers == 0 && prev_active_fingers > 0 {
            // Tutte le dita sollevate: controlla se era un tap rapido
            if self.cfg.tap_to_click && !self.had_physical_click_in_touch {
                if let Some(t0) = self.touch_start_time {
                    if t0.elapsed() <= TAP_MAX_DURATION && self.touch_travel <= TAP_MAX_TRAVEL {
                        let right_tap = self.touch_max_fingers >= 2;
                        macos::post_click(right_tap);
                    }
                }
            }
            self.touch_start_time = None;
            self.touch_max_fingers = 0;
            self.touch_travel = 0.0;
            self.had_physical_click_in_touch = false;
        }

        // Movimento cursore (1 dito) o Scroll fluido (2 dita)
        if active_fingers == 1 {
            let (curr, prev) = if st.finger0.active {
                (st.finger0, self.prev_f0)
            } else {
                (st.finger1, self.prev_f1)
            };

            if prev.active && curr.tracking_id == prev.tracking_id {
                let raw_dx = curr.x as f64 - prev.x as f64;
                let raw_dy = curr.y as f64 - prev.y as f64;
                let dist = (raw_dx * raw_dx + raw_dy * raw_dy).sqrt();

                // Ignora eventuali salti spuri assurdi (> 350 px in un singolo frame)
                if dist > 0.0 && dist < 350.0 {
                    self.touch_travel += dist;
                    // Curva di accelerazione morbida in stile macOS Trackpad
                    let accel = 1.0 + (dist / 22.0).powf(1.25) * self.cfg.acceleration;
                    let scale = self.cfg.sensitivity * accel;

                    self.acc_dx += raw_dx * scale;
                    self.acc_dy += raw_dy * scale;

                    let move_x = self.acc_dx.trunc();
                    let move_y = self.acc_dy.trunc();
                    if move_x != 0.0 || move_y != 0.0 {
                        self.acc_dx -= move_x;
                        self.acc_dy -= move_y;
                        macos::move_cursor_by(move_x, move_y, self.left_held, self.right_held);
                    }
                }
            }
        } else if active_fingers == 2 {
            // Scroll a 2 dita usando la media del movimento di entrambe le dita
            if self.prev_f0.active
                && self.prev_f1.active
                && st.finger0.tracking_id == self.prev_f0.tracking_id
                && st.finger1.tracking_id == self.prev_f1.tracking_id
            {
                let dx0 = st.finger0.x as f64 - self.prev_f0.x as f64;
                let dy0 = st.finger0.y as f64 - self.prev_f0.y as f64;
                let dx1 = st.finger1.x as f64 - self.prev_f1.x as f64;
                let dy1 = st.finger1.y as f64 - self.prev_f1.y as f64;

                let avg_dx = (dx0 + dx1) * 0.5;
                let avg_dy = (dy0 + dy1) * 0.5;
                let dist = (avg_dx * avg_dx + avg_dy * avg_dy).sqrt();

                if dist > 0.0 && dist < 350.0 {
                    self.touch_travel += dist;
                    let dir = if self.cfg.natural_scroll { 1.0 } else { -1.0 };
                    self.scroll_acc_x += avg_dx * self.cfg.scroll_speed * dir;
                    self.scroll_acc_y += avg_dy * self.cfg.scroll_speed * dir;

                    let sx = self.scroll_acc_x.trunc() as i32;
                    let sy = self.scroll_acc_y.trunc() as i32;
                    if sx != 0 || sy != 0 {
                        self.scroll_acc_x -= sx as f64;
                        self.scroll_acc_y -= sy as f64;
                        macos::post_scroll_pixels(sx, sy);
                    }
                }
            }
        }

        self.prev_f0 = st.finger0;
        self.prev_f1 = st.finger1;
    }

    fn release_held_buttons(&mut self) {
        if self.left_held {
            self.left_held = false;
            macos::post_mouse_button(false, false);
        }
        if self.right_held {
            self.right_held = false;
            macos::post_mouse_button(true, false);
        }
    }
}

impl HidHandler for TrackpadController {
    fn on_connect(&mut self) {
        self.logged_first_report = false;
        println!("🎮 Controller DualSense connesso!");
        self.audio.play(SoundCue::Connected);
    }

    fn on_disconnect(&mut self) {
        self.release_held_buttons();
        self.prev_f0 = TouchFinger::default();
        self.prev_f1 = TouchFinger::default();
        self.logged_first_report = false;
        println!("🔌 Controller DualSense disconnesso. In attesa di riconnessione...");
        self.audio.play(SoundCue::Disconnected);
    }

    fn on_report(&mut self, report: &[u8]) {
        if let Some(st) = parse_hid_report(report) {
            self.handle_state(st);
        } else if self.cfg.debug && !report.is_empty() {
            self.report_count += 1;
            if self.report_count <= 5 || self.report_count % 100 == 0 {
                println!(
                    "[HID ignorato] Report ID 0x{:02X}, len={} byte",
                    report[0],
                    report.len()
                );
            }
        }
    }
}
