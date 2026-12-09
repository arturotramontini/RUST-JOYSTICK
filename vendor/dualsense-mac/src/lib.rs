//! # dualsense-mac
//!
//! Libreria Rust nativa per macOS (zero dipendenze esterne) per leggere il controller
//! **Sony PlayStation 5 DualSense** (USB e Bluetooth) tramite `IOKit`, con supporto
//! completo a stick analogici, grilletti, tasti, touchpad a 2 dita, giroscopio/accelerometro
//! e feedback audio nativi.
//!
//! ## Esempio rapido per un gioco
//! ```no_run
//! use dualsense_mac::DualSenseReader;
//! use std::time::Duration;
//!
//! let pad = DualSenseReader::spawn();
//! loop {
//!     if pad.is_connected() {
//!         let st = pad.state();
//!         let (lx, ly) = st.left_stick(0.08);
//!         if st.cross {
//!             println!("Salto! stick=({lx:.2}, {ly:.2})");
//!         }
//!     }
//!     std::thread::sleep(Duration::from_millis(16));
//! }
//! ```

pub mod audio;
pub mod config;
pub mod dualsense;
pub mod macos;
pub mod trackpad;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;

pub use audio::{AudioEngine, SoundCue};
pub use config::Config;
pub use dualsense::{
    parse_hid_report, DualSenseOutput, DualSenseState, MotionData, TouchFinger, TriggerEffect,
};
pub use trackpad::TrackpadController;

/// Lettore thread-safe pensato per i game loop (60/120 FPS).
///
/// Avvia `IOHIDManager` su un thread dedicato in background: il tuo loop grafico
/// può chiamare [`DualSenseReader::state`] e [`DualSenseReader::set_output`] ad ogni frame senza mai bloccarsi.
#[derive(Clone)]
pub struct DualSenseReader {
    state: Arc<RwLock<DualSenseState>>,
    connected: Arc<AtomicBool>,
    output: macos::OutputChannel,
}

struct SharedHidHandler {
    state: Arc<RwLock<DualSenseState>>,
    connected: Arc<AtomicBool>,
}

impl macos::HidHandler for SharedHidHandler {
    fn on_connect(&mut self) {
        self.connected.store(true, Ordering::Relaxed);
    }

    fn on_disconnect(&mut self) {
        self.connected.store(false, Ordering::Relaxed);
        if let Ok(mut guard) = self.state.write() {
            *guard = DualSenseState::default();
        }
    }

    fn on_report(&mut self, report: &[u8]) {
        if let Some(parsed) = parse_hid_report(report) {
            self.connected.store(true, Ordering::Relaxed);
            if let Ok(mut guard) = self.state.write() {
                *guard = parsed;
            }
        }
    }
}

impl DualSenseReader {
    /// Avvia il listener DualSense (Bluetooth o USB) in un thread separato.
    pub fn spawn() -> Self {
        let state = Arc::new(RwLock::new(DualSenseState::default()));
        let connected = Arc::new(AtomicBool::new(false));
        let output = macos::OutputChannel::new();

        let handler = SharedHidHandler {
            state: Arc::clone(&state),
            connected: Arc::clone(&connected),
        };
        let output_for_thread = output.clone();

        thread::Builder::new()
            .name("dualsense-hid".into())
            .spawn(move || {
                let _ = macos::run_hid_loop_with_output(Box::new(handler), Some(output_for_thread));
            })
            .expect("Impossibile avviare il thread HID DualSense");

        Self {
            state,
            connected,
            output,
        }
    }

    /// Indica se almeno un controller DualSense è attualmente connesso.
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Indica se almeno un DualSense è connesso via USB.
    pub fn is_usb_connected(&self) -> bool {
        self.output.is_usb_connected()
    }

    /// Indica se almeno un DualSense è connesso via Bluetooth.
    pub fn is_bluetooth_connected(&self) -> bool {
        self.output.is_bluetooth_connected()
    }

    /// Abilita o disabilita l'invio degli Output Report HID su Bluetooth.
    pub fn set_bluetooth_output_enabled(&self, enabled: bool) {
        self.output.set_bluetooth_output_enabled(enabled);
    }

    /// Restituisce l'ultimo snapshot completo dello stato del controller.
    pub fn state(&self) -> DualSenseState {
        self.state
            .read()
            .map(|guard| *guard)
            .unwrap_or_default()
    }

    /// Invia in modo non bloccante lo stato di feedback (vibrazione, lightbar RGB, LED, grilletti adattivi).
    pub fn set_output(&self, output: DualSenseOutput) {
        self.output.send(output);
    }

    /// Spegne motori, LED e resistenza dei grilletti sul controller.
    pub fn reset_output(&self) {
        self.output.send(DualSenseOutput::reset());
    }

    /// Ultimo codice `IOReturn` restituito da `IOHIDDeviceSetReport` (`0` = successo).
    pub fn last_output_io_return(&self) -> i32 {
        self.output.last_io_return()
    }

    /// Numero totale di Output Report inviati finora al controller.
    pub fn output_sent_count(&self) -> u64 {
        self.output.sent_count()
    }

    /// Scorciatoia per leggere lo stick sinistro con deadzone radiale (es. `0.08`).
    pub fn left_stick(&self, deadzone: f32) -> (f32, f32) {
        self.state().left_stick(deadzone)
    }

    /// Scorciatoia per leggere lo stick destro con deadzone radiale (es. `0.08`).
    pub fn right_stick(&self, deadzone: f32) -> (f32, f32) {
        self.state().right_stick(deadzone)
    }

    /// Coordinate normalizzate `(0.0..=1.0, 0.0..=1.0)` del primo dito sul touchpad, se appoggiato.
    pub fn touchpad_primary_normalized(&self) -> Option<(f32, f32)> {
        self.state().finger0.normalized()
    }
}
