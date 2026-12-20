use crate::state::{EnemyKind, SimpleRng};
use serde::{Deserialize, Serialize};

pub fn default_enemy_enabled() -> bool {
    true
}

pub fn default_toxic_trails_max_emitters() -> u8 {
    3
}

pub fn default_striker_trails_enabled() -> bool {
    true
}

pub fn default_striker_trails_max_emitters() -> u8 {
    3
}

pub fn default_use_scout_mesh() -> bool {
    true
}

pub fn default_scout_mesh_scale() -> f32 {
    3.0
}

pub fn default_use_striker_mesh() -> bool {
    true
}

pub fn default_striker_mesh_scale() -> f32 {
    3.0
}

pub fn default_use_heavy_mesh() -> bool {
    true
}

pub fn default_heavy_mesh_scale() -> f32 {
    3.0
}

pub fn default_show_outside_dome() -> bool {
    true
}

pub fn default_dome_trajectory_pct() -> u8 {
    100
}

/// Opzioni dedicate alla gestione e visualizzazione degli avversari.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyOptions {
    /// Disegna una linea `#80808080` da ogni avversario attivo verso il centro torretta.
    #[serde(default)]
    pub show_turret_lines: bool,
    /// Abilita la visualizzazione degli avversari fuori dalla cupola esterna.
    #[serde(default = "default_show_outside_dome")]
    pub show_outside_dome: bool,
    /// Mostra l'ultimo tratto di traiettoria percorsa dietro alle Sonde.
    #[serde(default)]
    pub show_scout_trajectory: bool,
    /// Mostra l'ultimo tratto di traiettoria percorsa dietro ai Caccia.
    #[serde(default)]
    pub show_striker_trajectory: bool,
    /// Mostra l'ultimo tratto di traiettoria percorsa dietro ai Corazzati.
    #[serde(default)]
    pub show_heavy_trajectory: bool,
    /// Se attivo, gli avversari partono da 1..=3 punti fissi nell'universo anziché da ogni direzione.
    #[serde(default)]
    pub use_spawn_origins: bool,
    /// Coordinate mondo dei 1..=3 punti di partenza nello spazio profondo.
    #[serde(default)]
    pub spawn_origins: Vec<[f32; 3]>,
    /// Prima arma offensiva degli avversari: scie chimiche tossiche dai Corazzati.
    #[serde(default)]
    pub toxic_trails_enabled: bool,
    /// Numero massimo di avversari grandi (Corazzati) che emettono scie tossiche contemporaneamente (1..=5).
    #[serde(default = "default_toxic_trails_max_emitters")]
    pub toxic_trails_max_emitters: u8,
    /// Abilita scie luminose dietro alcuni Caccia (lunghe ~3× la lunghezza del Caccia).
    #[serde(default = "default_striker_trails_enabled")]
    pub striker_trails_enabled: bool,
    /// Numero massimo di Caccia che emettono contemporaneamente la scia (1..=5).
    #[serde(default = "default_striker_trails_max_emitters")]
    pub striker_trails_max_emitters: u8,
    /// Abilita il mitragliamento visivo saltuario dalle due mitragliatrici laterali dei Caccia.
    #[serde(default)]
    pub striker_gunfire_enabled: bool,
    /// Abilita la generazione, visualizzazione e conteggio delle Sonde.
    #[serde(default = "default_enemy_enabled")]
    pub scout_enabled: bool,
    /// Usa la mesh 3D texturizzata `sonda_aliena` al posto del tronco di piramide per le Sonde.
    #[serde(default = "default_use_scout_mesh")]
    pub use_scout_mesh: bool,
    /// Usa la variante Medio-Alto (`sonda_aliena_MH`) al posto di `sonda_aliena`.
    #[serde(default)]
    pub scout_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `sonda_aliena` (rispetto al raggio della Sonda).
    #[serde(default = "default_scout_mesh_scale")]
    pub scout_mesh_scale: f32,
    /// Ampiezza traiettoria Sonde dentro la cupola esterna (0% = dritta, 100% = spline + moto circolare).
    #[serde(default = "default_dome_trajectory_pct")]
    pub scout_dome_trajectory_pct: u8,
    /// Modalità prioritaria in cupola per le Sonde: spline cubiche 3D casuali a velocità variabile.
    #[serde(default)]
    pub scout_dome_random_spline: bool,
    /// Abilita la generazione, visualizzazione e conteggio dei Caccia.
    #[serde(default = "default_enemy_enabled")]
    pub striker_enabled: bool,
    /// Usa la mesh 3D texturizzata `caccia_alieno` al posto dell'ottaedro per i Caccia.
    #[serde(default = "default_use_striker_mesh")]
    pub use_striker_mesh: bool,
    /// Usa la variante Medio-Alto (`caccia_alieno_MH`) al posto di `caccia_alieno`.
    #[serde(default)]
    pub striker_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `caccia_alieno` (rispetto al raggio del Caccia).
    #[serde(default = "default_striker_mesh_scale")]
    pub striker_mesh_scale: f32,
    /// Ampiezza traiettoria Caccia dentro la cupola esterna (0% = dritta, 100% = spline + moto circolare).
    #[serde(default = "default_dome_trajectory_pct")]
    pub striker_dome_trajectory_pct: u8,
    /// Modalità prioritaria in cupola per i Caccia: percorso continuo su spline cubiche tra
    /// posizione attuale e 3 punti 3D casuali in cupola, con velocità variabile (da lenta a molto veloce).
    #[serde(default)]
    pub striker_dome_random_spline: bool,
    /// Abilita la generazione, visualizzazione e conteggio dei Corazzati.
    #[serde(default = "default_enemy_enabled")]
    pub heavy_enabled: bool,
    /// Usa la mesh 3D texturizzata `corazzato_alieno` al posto del cubo per i Corazzati.
    #[serde(default = "default_use_heavy_mesh")]
    pub use_heavy_mesh: bool,
    /// Usa la variante Medio-Alto (`corazzato_alieno_MH`) al posto di `corazzato_alieno`.
    #[serde(default)]
    pub heavy_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `corazzato_alieno` (rispetto al raggio del Corazzato).
    #[serde(default = "default_heavy_mesh_scale")]
    pub heavy_mesh_scale: f32,
    /// Ampiezza traiettoria Corazzati dentro la cupola esterna (0% = dritta, 100% = sinusoidale + moto circolare).
    #[serde(default = "default_dome_trajectory_pct")]
    pub heavy_dome_trajectory_pct: u8,
    /// Modalità prioritaria in cupola per i Corazzati: spline cubiche 3D casuali a velocità variabile.
    #[serde(default)]
    pub heavy_dome_random_spline: bool,
}

impl Default for EnemyOptions {
    fn default() -> Self {
        Self {
            show_turret_lines: false,
            show_outside_dome: default_show_outside_dome(),
            show_scout_trajectory: false,
            show_striker_trajectory: false,
            show_heavy_trajectory: false,
            use_spawn_origins: false,
            spawn_origins: Vec::new(),
            toxic_trails_enabled: false,
            toxic_trails_max_emitters: default_toxic_trails_max_emitters(),
            striker_trails_enabled: default_striker_trails_enabled(),
            striker_trails_max_emitters: default_striker_trails_max_emitters(),
            striker_gunfire_enabled: false,
            scout_enabled: default_enemy_enabled(),
            use_scout_mesh: default_use_scout_mesh(),
            scout_mesh_mh: false,
            scout_mesh_scale: default_scout_mesh_scale(),
            scout_dome_trajectory_pct: default_dome_trajectory_pct(),
            scout_dome_random_spline: false,
            striker_enabled: default_enemy_enabled(),
            use_striker_mesh: default_use_striker_mesh(),
            striker_mesh_mh: false,
            striker_mesh_scale: default_striker_mesh_scale(),
            striker_dome_trajectory_pct: default_dome_trajectory_pct(),
            striker_dome_random_spline: false,
            heavy_enabled: default_enemy_enabled(),
            use_heavy_mesh: default_use_heavy_mesh(),
            heavy_mesh_mh: false,
            heavy_mesh_scale: default_heavy_mesh_scale(),
            heavy_dome_trajectory_pct: default_dome_trajectory_pct(),
            heavy_dome_random_spline: false,
        }
    }
}

impl EnemyOptions {
    /// Restituisce la percentuale di traiettoria in cupola (0..=100) per la categoria data.
    pub fn dome_trajectory_pct(&self, kind: EnemyKind) -> u8 {
        match kind {
            EnemyKind::Scout => self.scout_dome_trajectory_pct,
            EnemyKind::Striker => self.striker_dome_trajectory_pct,
            EnemyKind::Heavy => self.heavy_dome_trajectory_pct,
        }
    }

    /// Restituisce `true` se la modalità prioritaria a spline casuali 3D in cupola è attiva
    /// per la categoria data.
    pub fn dome_random_spline_enabled(&self, kind: EnemyKind) -> bool {
        match kind {
            EnemyKind::Scout => self.scout_dome_random_spline,
            EnemyKind::Striker => self.striker_dome_random_spline,
            EnemyKind::Heavy => self.heavy_dome_random_spline,
        }
    }

    /// Restituisce `true` se la categoria di avversario è abilitata (non impostata su `Nessuno`).
    pub fn is_kind_enabled(&self, kind: EnemyKind) -> bool {
        match kind {
            EnemyKind::Scout => self.scout_enabled,
            EnemyKind::Striker => self.striker_enabled,
            EnemyKind::Heavy => self.heavy_enabled,
        }
    }

    /// Restituisce `true` se almeno una categoria di avversario è abilitata.
    pub fn any_kind_enabled(&self) -> bool {
        EnemyKind::ALL.iter().any(|&k| self.is_kind_enabled(k))
    }

    /// Estrae casualmente una categoria di avversario fra quelle abilitate, mantenendo
    /// i pesi relativi originali (`Scout: 64`, `Striker: 33`, `Heavy: 3`).
    /// Restituisce `None` se tutte le categorie sono su `Nessuno`.
    pub fn sample_enabled_kind(&self, rng: &mut SimpleRng) -> Option<EnemyKind> {
        let total_weight: u32 = EnemyKind::ALL
            .iter()
            .filter(|&&k| self.is_kind_enabled(k))
            .map(|&k| k.spawn_weight())
            .sum();
        if total_weight == 0 {
            return None;
        }
        let mut pick = ((rng.next_u64() >> 32) as u32) % total_weight;
        for &k in &EnemyKind::ALL {
            if !self.is_kind_enabled(k) {
                continue;
            }
            let w = k.spawn_weight();
            if pick < w {
                return Some(k);
            }
            pick -= w;
        }
        EnemyKind::ALL.iter().copied().find(|&k| self.is_kind_enabled(k))
    }

    /// Distanza in metri dal centro dell'avversario fino alla punta anteriore del suo solido/mesh 3D
    /// lungo l'asse longitudinale (`heading`), tenendo conto della modalità (Solido / Mesh Basso / Mesh MH)
    /// e della scala corrente.
    pub fn enemy_front_extent(&self, kind: EnemyKind, base_radius: f32) -> f32 {
        match kind {
            EnemyKind::Scout => {
                if self.use_scout_mesh {
                    let max_z = if self.scout_mesh_mh { 1.005 } else { 0.960 };
                    base_radius * self.scout_mesh_scale.clamp(0.25, 3.0) * max_z
                } else {
                    base_radius * 1.05
                }
            }
            EnemyKind::Striker => {
                if self.use_striker_mesh {
                    let max_z = if self.striker_mesh_mh { 1.085 } else { 1.040 };
                    base_radius * self.striker_mesh_scale.clamp(0.25, 3.0) * max_z
                } else {
                    base_radius * 1.0
                }
            }
            EnemyKind::Heavy => {
                if self.use_heavy_mesh {
                    let max_z = if self.heavy_mesh_mh { 2.290 } else { 2.080 };
                    base_radius * self.heavy_mesh_scale.clamp(0.25, 3.0) * max_z
                } else {
                    base_radius * 1.0
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_enabled_kind_respects_zero_one_two_or_all_enabled_types() {
        let mut rng = SimpleRng::from_time();

        // Nessun tipo abilitato
        let none = EnemyOptions {
            scout_enabled: false,
            striker_enabled: false,
            heavy_enabled: false,
            ..EnemyOptions::default()
        };
        assert!(!none.any_kind_enabled());
        assert_eq!(none.sample_enabled_kind(&mut rng), None);

        // Solo Corazzati
        let only_heavy = EnemyOptions {
            scout_enabled: false,
            striker_enabled: false,
            heavy_enabled: true,
            ..EnemyOptions::default()
        };
        assert!(only_heavy.any_kind_enabled());
        for _ in 0..50 {
            assert_eq!(only_heavy.sample_enabled_kind(&mut rng), Some(EnemyKind::Heavy));
        }

        // Solo Sonde e Caccia (nessun Corazzato)
        let two = EnemyOptions {
            scout_enabled: true,
            striker_enabled: true,
            heavy_enabled: false,
            ..EnemyOptions::default()
        };
        let mut scouts = 0;
        let mut strikers = 0;
        for _ in 0..200 {
            match two.sample_enabled_kind(&mut rng) {
                Some(EnemyKind::Scout) => scouts += 1,
                Some(EnemyKind::Striker) => strikers += 1,
                other => panic!("Atteso solo Scout o Striker, trovato {other:?}"),
            }
        }
        assert!(scouts > 0 && strikers > 0);
    }
}
