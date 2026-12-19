//! Preset di "primo avvio" selezionabili: setup completi (mondo, avversari, opzioni)
//! incorporati nell'app. Per aggiungerne uno: copia il JSON in `assets/presets/`
//! e aggiungi una riga a `PRESETS`.

use crate::state::SavedState;

/// Indice sentinella per il setup di primo avvio personalizzato salvato localmente
/// in `~/Downloads/rust_joystick_first_launch.json` (distinto dai preset di fabbrica).
pub const CUSTOM_FIRST_LAUNCH_PRESET_IDX: usize = usize::MAX;

/// (nome mostrato, contenuto JSON). Il JSON vuoto = default precedente (classico) di primo avvio.
pub const PRESETS: &[(&str, &str)] = &[
    (
        "Default di fabbrica (19/12/2026)",
        include_str!("../assets/presets/default_attuale.json"),
    ),
    // (
    //     "Default precedente (13/12/2026)",
    //     // include_str!("../assets/presets/default_2026_12_13.json"),
    // ),
    // ("Default precedente (classico)", ""),
    // (
    //     "Partita 6",
    //     include_str!("../assets/presets/partita_6.json"),
    // ),
];

pub fn preset_names() -> Vec<&'static str> {
    PRESETS.iter().map(|(n, _)| *n).collect()
}

/// Stato usato al vero primo avvio (quando manca `rust_joystick_state.json`):
/// se esiste un setup personalizzato locale usa quello, altrimenti il default di fabbrica.
/// Restituisce `(stato, is_custom)`.
pub fn startup_first_launch_state() -> (SavedState, bool) {
    if let Some(custom) = crate::state::load_custom_first_launch_state() {
        (custom, true)
    } else {
        (preset_state(0), false)
    }
}

/// Stato del preset `idx`; se `idx == CUSTOM_FIRST_LAUNCH_PRESET_IDX` legge il JSON
/// personalizzato locale (con fallback al default di fabbrica).
pub fn preset_state(idx: usize) -> SavedState {
    if idx == CUSTOM_FIRST_LAUNCH_PRESET_IDX {
        if let Some(custom) = crate::state::load_custom_first_launch_state() {
            return custom;
        }
        return preset_state(0);
    }
    PRESETS
        .get(idx)
        .filter(|(_, json)| !json.is_empty())
        .and_then(|(_, json)| serde_json::from_str::<SavedState>(json).ok())
        .unwrap_or_else(SavedState::first_launch_default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tutti_i_preset_sono_json_validi() {
        for (name, json) in PRESETS {
            if !json.is_empty() {
                serde_json::from_str::<SavedState>(json)
                    .unwrap_or_else(|e| panic!("preset '{name}' non valido: {e}"));
            }
        }
    }
}
