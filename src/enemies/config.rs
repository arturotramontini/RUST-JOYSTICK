use serde::{Deserialize, Serialize};

use crate::state::default_true;

pub fn default_toxic_trails_max_emitters() -> u8 {
    3
}

/// Opzioni dedicate alla gestione e visualizzazione degli avversari.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyOptions {
    /// Disegna una linea `#80808080` da ogni avversario attivo verso il centro torretta.
    #[serde(default = "default_true")]
    pub show_turret_lines: bool,
    /// Prima arma offensiva degli avversari: scie chimiche tossiche dai Corazzati.
    #[serde(default = "default_true")]
    pub toxic_trails_enabled: bool,
    /// Numero massimo di avversari grandi (Corazzati) che emettono scie tossiche contemporaneamente (1..=5).
    #[serde(default = "default_toxic_trails_max_emitters")]
    pub toxic_trails_max_emitters: u8,
}

impl Default for EnemyOptions {
    fn default() -> Self {
        Self {
            show_turret_lines: true,
            toxic_trails_enabled: true,
            toxic_trails_max_emitters: default_toxic_trails_max_emitters(),
        }
    }
}
