//! Preset di "primo avvio" selezionabili: setup completi (mondo, avversari, opzioni)
//! incorporati nell'app. Per aggiungerne uno: copia il JSON in `assets/presets/`
//! e aggiungi una riga a `PRESETS`.

use crate::state::SavedState;

/// (nome mostrato, contenuto JSON). Il JSON vuoto = default precedente (classico) di primo avvio.
pub const PRESETS: &[(&str, &str)] = &[
    (
        "Default attuale (14/12/2026)",
        include_str!("../assets/presets/default_attuale.json"),
    ),
    (
        "Default precedente (13/12/2026)",
        include_str!("../assets/presets/default_2026_12_13.json"),
    ),
    ("Default precedente (classico)", ""),
    (
        "Partita 6",
        include_str!("../assets/presets/partita_6.json"),
    ),
];

pub fn preset_names() -> Vec<&'static str> {
    PRESETS.iter().map(|(n, _)| *n).collect()
}

/// Stato del preset `idx`; se il JSON è assente o non valido ricade sul default originale.
pub fn preset_state(idx: usize) -> SavedState {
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
