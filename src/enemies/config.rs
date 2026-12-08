use serde::{Deserialize, Serialize};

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

/// Opzioni dedicate alla gestione e visualizzazione degli avversari.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnemyOptions {
    /// Disegna una linea `#80808080` da ogni avversario attivo verso il centro torretta.
    #[serde(default)]
    pub show_turret_lines: bool,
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
    /// Usa la mesh 3D texturizzata `sonda_aliena` al posto del tronco di piramide per le Sonde.
    #[serde(default = "default_use_scout_mesh")]
    pub use_scout_mesh: bool,
    /// Usa la variante Medio-Alto (`sonda_aliena_MH`) al posto di `sonda_aliena`.
    #[serde(default)]
    pub scout_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `sonda_aliena` (rispetto al raggio della Sonda).
    #[serde(default = "default_scout_mesh_scale")]
    pub scout_mesh_scale: f32,
    /// Usa la mesh 3D texturizzata `caccia_alieno` al posto dell'ottaedro per i Caccia.
    #[serde(default = "default_use_striker_mesh")]
    pub use_striker_mesh: bool,
    /// Usa la variante Medio-Alto (`caccia_alieno_MH`) al posto di `caccia_alieno`.
    #[serde(default)]
    pub striker_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `caccia_alieno` (rispetto al raggio del Caccia).
    #[serde(default = "default_striker_mesh_scale")]
    pub striker_mesh_scale: f32,
    /// Usa la mesh 3D texturizzata `corazzato_alieno` al posto del cubo per i Corazzati.
    #[serde(default = "default_use_heavy_mesh")]
    pub use_heavy_mesh: bool,
    /// Usa la variante Medio-Alto (`corazzato_alieno_MH`) al posto di `corazzato_alieno`.
    #[serde(default)]
    pub heavy_mesh_mh: bool,
    /// Fattore di scala visiva applicato alla mesh 3D `corazzato_alieno` (rispetto al raggio del Corazzato).
    #[serde(default = "default_heavy_mesh_scale")]
    pub heavy_mesh_scale: f32,
}

impl Default for EnemyOptions {
    fn default() -> Self {
        Self {
            show_turret_lines: false,
            show_scout_trajectory: false,
            show_striker_trajectory: false,
            show_heavy_trajectory: false,
            use_spawn_origins: false,
            spawn_origins: Vec::new(),
            toxic_trails_enabled: false,
            toxic_trails_max_emitters: default_toxic_trails_max_emitters(),
            striker_trails_enabled: default_striker_trails_enabled(),
            striker_trails_max_emitters: default_striker_trails_max_emitters(),
            use_scout_mesh: default_use_scout_mesh(),
            scout_mesh_mh: false,
            scout_mesh_scale: default_scout_mesh_scale(),
            use_striker_mesh: default_use_striker_mesh(),
            striker_mesh_mh: false,
            striker_mesh_scale: default_striker_mesh_scale(),
            use_heavy_mesh: default_use_heavy_mesh(),
            heavy_mesh_mh: false,
            heavy_mesh_scale: default_heavy_mesh_scale(),
        }
    }
}
