use glam::Vec3;

use crate::state::{Enemy, EnemyKind, SimpleRng, BARRIER_RADIUS, DOME_RADIUS_XZ};

pub const MAX_CHARACTER_INSTANCES: usize = 16;
pub const PACHUL_LASER_OWNER: u8 = 2;

/// Giunto spalla del braccio sinistro anatomico di Galatto nello spazio locale (post-rotazione 180° Y).
pub const GALATTO_LEFT_ARM_PIVOT: Vec3 = Vec3::new(-0.590, 1.315, 0.020);
/// Distanza dal giunto spalla alla punta inferiore del braccio sinistro di Galatto (emettitore laser).
pub const GALATTO_LEFT_ARM_TIP_LEN: f32 = 0.87;

/// Giunti anca delle gambe di Daryl nello spazio locale (post-rotazione 180° Y).
pub const DARYL_LEFT_LEG_PIVOT: Vec3 = Vec3::new(-0.125, 0.460, 0.0);
pub const DARYL_RIGHT_LEG_PIVOT: Vec3 = Vec3::new(0.125, 0.460, 0.0);

/// Angolo orizzontale massimo (`±gradi`) entro cui un personaggio è considerato
/// rivolto con la parte anteriore verso lo schermo del display.
pub const CHARACTER_FACING_SCREEN_DEG: f32 = 45.0;

/// Espressioni facciali animate di Galatto (codificate in `yaw_and_pad.w` dello shader).
pub const GALATTO_FACE_NEUTRAL: u8 = 0;
pub const GALATTO_FACE_BLINK: u8 = 1;
pub const GALATTO_FACE_WINK_LEFT: u8 = 2;
pub const GALATTO_FACE_WINK_RIGHT: u8 = 3;
pub const GALATTO_FACE_FOCUSED: u8 = 4;
pub const GALATTO_FACE_SURPRISED: u8 = 5;
pub const GALATTO_FACE_HAPPY: u8 = 6;
pub const GALATTO_FACE_CALM_SERIOUS: u8 = 7;

/// Sequenza ciclica di espressioni mostrate da Galatto ogni volta che entra nell'angolo
/// frontale davanti allo schermo (`±CHARACTER_FACING_SCREEN_DEG`).
/// Esclude `GALATTO_FACE_CALM_SERIOUS` perché è l'espressione mantenuta quando non guarda lo schermo.
pub const GALATTO_SCREEN_EXPR_CYCLE: [u8; 7] = [
    GALATTO_FACE_NEUTRAL,    // 1: Contenta
    GALATTO_FACE_WINK_LEFT,  // 2: Occhiolino SX
    GALATTO_FACE_WINK_RIGHT, // 3: Occhiolino DX
    GALATTO_FACE_FOCUSED,    // 4: Concentrato
    GALATTO_FACE_SURPRISED,  // 5: Sorpreso
    GALATTO_FACE_HAPPY,      // 6: Felice
    GALATTO_FACE_BLINK,      // 8: Occhi chiusi
];

fn default_true() -> bool {
    true
}

fn default_char_scale() -> f32 {
    1.0
}

fn default_char_shot_interval_s() -> f32 {
    7.0
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CharacterOptions {
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default = "default_char_scale")]
    pub scale: f32,
    #[serde(default = "default_true")]
    pub can_shoot: bool,
    #[serde(default = "default_true")]
    pub prefer_heavies: bool,
    #[serde(default = "default_char_shot_interval_s")]
    pub shot_interval_s: f32,
    #[serde(default)]
    pub lock_camera_face: bool,
    #[serde(default)]
    pub camera_face_angle_deg: f32,
    /// Scelta espressione facciale: `0` = automatica (decisa dal programma), `1..` = fissa.
    #[serde(default)]
    pub expression_mode: u8,
    /// Se `true`, il personaggio è definito come `'villain'`:
    /// nemico delle navi spaziali (sonde, caccia, corazzate) ma emette un raggio blu
    /// invece che magenta (per ora non spara ai personaggi 'buoni').
    #[serde(default)]
    pub is_villain: bool,
}

impl Default for CharacterOptions {
    fn default() -> Self {
        Self {
            visible: true,
            scale: default_char_scale(),
            can_shoot: true,
            prefer_heavies: true,
            shot_interval_s: default_char_shot_interval_s(),
            lock_camera_face: false,
            camera_face_angle_deg: 0.0,
            expression_mode: 0,
            is_villain: false,
        }
    }
}

impl CharacterOptions {
    /// Colore RGBA del raggio laser di puntamento: blu per i `'villain'`, magenta per i personaggi `'buoni'`.
    pub const fn aim_beam_color(&self) -> [f32; 4] {
        if self.is_villain {
            [0.12, 0.45, 1.0, 1.0]
        } else {
            [1.0, 0.08, 0.92, 1.0]
        }
    }

    /// Colore RGBA dei colpi laser sparati dal personaggio: blu per i `'villain'`, verde per i `'buoni'`.
    pub const fn shot_laser_color(&self) -> [f32; 4] {
        if self.is_villain {
            [0.16, 0.48, 1.0, 1.0]
        } else {
            [0.25, 1.0, 0.35, 1.0]
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CharacterStats {
    pub shots_fired: u32,
    pub kills: u32,
    pub heavies_killed: u32,
}

pub const fn character_laser_owner(kind: CharacterKind) -> u8 {
    PACHUL_LASER_OWNER + kind.index() as u8
}

pub const fn character_kind_from_laser_owner(owner: u8) -> Option<CharacterKind> {
    match owner {
        2 => Some(CharacterKind::Pachul),
        3 => Some(CharacterKind::Daryl),
        4 => Some(CharacterKind::Galatto),
        _ => None,
    }
}

pub const fn is_character_laser_owner(owner: u8) -> bool {
    owner >= PACHUL_LASER_OWNER
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CharacterKind {
    #[default]
    Pachul,
    Daryl,
    Galatto,
}

impl CharacterKind {
    pub const ALL: [Self; 3] = [Self::Pachul, Self::Daryl, Self::Galatto];

    pub const fn index(self) -> usize {
        match self {
            Self::Pachul => 0,
            Self::Daryl => 1,
            Self::Galatto => 2,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Pachul => "Pachul",
            Self::Daryl => "Daryl",
            Self::Galatto => "Galatto",
        }
    }

    /// Offset locale `(y_up, z_forward)` del punto di sparo a scala 1.0.
    pub const fn muzzle_offset(self) -> (f32, f32) {
        match self {
            Self::Pachul => (0.99, 0.35),
            Self::Daryl => (1.24, 0.27),
            Self::Galatto => (1.81, 0.28),
        }
    }

    /// Altezza locale del bersaglio camera in terza persona a scala 1.0.
    pub const fn camera_focus_y(self) -> f32 {
        match self {
            Self::Pachul => 0.75,
            Self::Daryl => 1.05,
            Self::Galatto => 1.35,
        }
    }

    /// Raggio di ingombro orizzontale (piano XZ) a scala 1.0, ricavato dai bounds 3D di `object.json`.
    pub const fn footprint_radius(self) -> f32 {
        match self {
            Self::Pachul => 0.65,
            Self::Daryl => 0.62,
            Self::Galatto => 0.92,
        }
    }

    /// Altezza totale verticale (asse +Y) a scala 1.0 per il volume di sicurezza sulla linea di tiro.
    pub const fn body_height(self) -> f32 {
        match self {
            Self::Pachul => 1.55,
            Self::Daryl => 2.10,
            Self::Galatto => 2.65,
        }
    }

    /// Elenco scelte espressione (`0` = automatiche dal programma, `1..` = espressione fissa).
    pub const fn expression_choices(self) -> &'static [(u8, &'static str)] {
        match self {
            Self::Galatto => &[
                (0, "0: Auto"),
                (1, "1: Contenta"),
                (2, "2: Occhiolino SX"),
                (3, "3: Occhiolino DX"),
                (4, "4: Concentrato"),
                (5, "5: Sorpreso"),
                (6, "6: Felice"),
                (7, "7: Seriosa"),
                (8, "8: Occhi chiusi"),
            ],
            Self::Pachul | Self::Daryl => &[(0, "0: Auto"), (1, "1: Neutra")],
        }
    }

    pub fn expression_label(self, mode: u8) -> &'static str {
        self.expression_choices()
            .iter()
            .find(|(id, _)| *id == mode)
            .map(|(_, label)| *label)
            .unwrap_or("0: Auto")
    }
}

/// Raggio minimo (cupola interna / torretta) e massimo (cupola esterna) consentiti
/// per il centro di un personaggio con raggio di ingombro `radius`.
fn character_arena_bounds(radius: f32) -> (f32, f32) {
    let min_r = BARRIER_RADIUS + radius + 0.25;
    let max_r = (DOME_RADIUS_XZ - radius - 0.35).max(min_r + 0.5);
    (min_r, max_r)
}

/// Verifica se il raggio `(ray_origin, ray_dir)` (`t >= 0`, con `ray_dir` normalizzato)
/// interseca il cilindro verticale centrato in `(center_xz.x, _, center_xz.z)` di raggio `radius`
/// e intervallo verticale `[y_min, y_max]`. Restituisce il parametro `t_hit >= 0.0` di ingresso.
fn ray_hits_cylinder_xz_y(
    ray_origin: Vec3,
    ray_dir: Vec3,
    center_xz: Vec3,
    radius: f32,
    y_min: f32,
    y_max: f32,
) -> Option<f32> {
    let ox = ray_origin.x - center_xz.x;
    let oz = ray_origin.z - center_xz.z;
    let dx = ray_dir.x;
    let dz = ray_dir.z;

    let a = dx * dx + dz * dz;
    let (t_xz_min, t_xz_max) = if a < 1e-8 {
        if ox * ox + oz * oz <= radius * radius {
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            return None;
        }
    } else {
        let b = 2.0 * (ox * dx + oz * dz);
        let c = ox * ox + oz * oz - radius * radius;
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 {
            return None;
        }
        let sqrt_d = disc.sqrt();
        let inv = 0.5 / a;
        ((-b - sqrt_d) * inv, (-b + sqrt_d) * inv)
    };

    let (t_y_min, t_y_max) = if ray_dir.y.abs() < 1e-8 {
        if ray_origin.y >= y_min && ray_origin.y <= y_max {
            (f32::NEG_INFINITY, f32::INFINITY)
        } else {
            return None;
        }
    } else {
        let t0 = (y_min - ray_origin.y) / ray_dir.y;
        let t1 = (y_max - ray_origin.y) / ray_dir.y;
        (t0.min(t1), t0.max(t1))
    };

    let t_enter = t_xz_min.max(t_y_min);
    let t_exit = t_xz_max.min(t_y_max);
    if t_exit < t_enter || t_exit < 0.0 {
        return None;
    }
    Some(t_enter.max(0.0))
}

/// Distanza minima tra il punto `p` e la semiretta `(ray_origin, ray_dir)` (`t >= 0`).
fn point_to_ray_distance(p: Vec3, ray_origin: Vec3, ray_dir: Vec3) -> f32 {
    let t = (p - ray_origin).dot(ray_dir).max(0.0);
    let closest = ray_origin + ray_dir * t;
    p.distance(closest)
}

/// Rileva se il personaggio è attualmente nella linea di tiro di uno dei cannoni attivi
/// oppure se, proseguendo nella direzione corrente, si sta avvicinando alla linea di tiro.
fn is_threatened_by_cannon_rays(
    pos_xz: Vec3,
    forward_xz: Vec3,
    is_moving: bool,
    speed: f32,
    radius: f32,
    height: f32,
    cannon_rays: &[(Vec3, Vec3)],
) -> bool {
    let mid_y = height * 0.5;
    let lookahead = (speed * 1.15).clamp(2.2, 5.5);
    for &(ray_origin, raw_dir) in cannon_rays {
        let ray_dir = raw_dir.normalize_or_zero();
        if ray_dir.length_squared() < 0.5 {
            continue;
        }
        // 1) Il personaggio è già nella linea di tiro (o nel corridoio di pericolo immediato)
        if ray_hits_cylinder_xz_y(
            ray_origin,
            ray_dir,
            pos_xz,
            radius + 0.85,
            -0.25,
            height + 0.45,
        )
        .is_some()
        {
            return true;
        }
        // 2) Il personaggio sta camminando e si sta avvicinando alla linea di tiro
        if is_moving && forward_xz.length_squared() > 0.5 {
            let p_now = Vec3::new(pos_xz.x, mid_y, pos_xz.z);
            let dist_now = point_to_ray_distance(p_now, ray_origin, ray_dir);
            for frac in [0.5_f32, 1.0_f32] {
                let ahead_xz = pos_xz + forward_xz * (lookahead * frac);
                if ray_hits_cylinder_xz_y(
                    ray_origin,
                    ray_dir,
                    ahead_xz,
                    radius + 0.65,
                    -0.25,
                    height + 0.40,
                )
                .is_some()
                {
                    let p_ahead = Vec3::new(ahead_xz.x, mid_y, ahead_xz.z);
                    let dist_ahead = point_to_ray_distance(p_ahead, ray_origin, ray_dir);
                    if dist_ahead < dist_now - 0.05 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// Verifica se il raggio di sparo `(ray_origin, ray_dir)` (`t >= 0`) intercetta un personaggio visibile
/// (modellato come cilindro verticale scalato in base a `footprint_radius` e `body_height`).
/// Restituisce il personaggio più vicino intercettato `(kind, t_hit, center_world)`.
pub fn ray_hits_visible_character(
    ray_origin: Vec3,
    ray_dir: Vec3,
    characters: &[Character],
    options: &[CharacterOptions; 3],
) -> Option<(CharacterKind, f32, Vec3)> {
    let dir = ray_dir.normalize_or_zero();
    if dir.length_squared() < 0.5 {
        return None;
    }
    let mut best: Option<(CharacterKind, f32, Vec3)> = None;
    for ch in characters {
        let opts = options[ch.kind.index()];
        if !opts.visible {
            continue;
        }
        let scale = opts.scale.clamp(0.5, 4.0);
        let radius = ch.kind.footprint_radius() * scale + 0.12;
        let height = ch.kind.body_height() * scale;
        let Some(t_hit) = ray_hits_cylinder_xz_y(ray_origin, dir, ch.pos, radius, 0.0, height)
        else {
            continue;
        };
        if best.is_none_or(|(_, bt, _)| t_hit < bt) {
            let center_world = Vec3::new(ch.pos.x, height * 0.55, ch.pos.z);
            best = Some((ch.kind, t_hit, center_world));
        }
    }
    best
}

#[derive(Clone, Copy, Debug)]
pub enum CharacterBehavior {
    Idle { remaining: f32 },
    Wandering { target: Vec3, speed: f32 },
}

#[derive(Clone, Copy, Debug)]
pub enum PachulAttackState {
    None,
    Turning {
        target_id: u64,
        aim_duration: f32,
    },
    Aiming {
        target_id: u64,
        remaining: f32,
        beam_origin: Vec3,
        beam_end: Vec3,
    },
    FiringBurst {
        target_id: u64,
        shots_left: u8,
        shot_delay: f32,
    },
}

#[derive(Clone, Debug)]
pub struct Character {
    pub kind: CharacterKind,
    pub pos: Vec3,
    pub yaw: f32,
    /// Elevazione del braccio sinistro di Galatto (`0.0` = braccio lungo il fianco,
    /// `PI/2` = orizzontale in avanti, `PI/2 + elev` = puntato verso il bersaglio in cielo).
    pub arm_pitch: f32,
    /// Angolo di oscillazione delle gambe di Daryl (gamba SX = `+leg_swing`, gamba DX = `-leg_swing`).
    pub leg_swing: f32,
    /// Espressione facciale corrente di Galatto (`GALATTO_FACE_*`).
    pub face_expr: u8,
    pub face_timer: f32,
    pub face_duration: f32,
    /// `true` se al frame precedente la parte anteriore era rivolta verso lo schermo (`±CHARACTER_FACING_SCREEN_DEG`).
    pub was_facing_screen: bool,
    /// Indice della prossima espressione in `GALATTO_SCREEN_EXPR_CYCLE` al prossimo ingresso davanti allo schermo.
    pub screen_expr_cursor: usize,
    pub behavior: CharacterBehavior,
    pub walk_phase: f32,
    pub target_speed: f32,
    pub pace_timer: f32,
    pub shoot_cooldown: f32,
    pub retarget_cooldown: f32,
    /// Timer residuo della rotazione rapida di 180° per uscire dalla linea di tiro dei cannoni.
    pub cannon_evade_timer: f32,
    /// Cooldown anti-oscillazione prima di poter innescare una nuova inversione di 180°.
    pub cannon_evade_cooldown: f32,
    pub attack_state: PachulAttackState,
}

#[derive(Clone, Copy, Debug)]
pub struct PachulShotRequest {
    pub shooter: CharacterKind,
    pub origin: Vec3,
    pub dir: Vec3,
    pub target_id: u64,
}

impl Character {
    pub fn new(kind: CharacterKind, pos: Vec3, yaw: f32, shoot_cooldown: f32) -> Self {
        Self {
            kind,
            pos: Vec3::new(pos.x, 0.0, pos.z),
            yaw,
            arm_pitch: 0.0,
            leg_swing: 0.0,
            face_expr: if kind == CharacterKind::Galatto {
                GALATTO_FACE_CALM_SERIOUS
            } else {
                GALATTO_FACE_NEUTRAL
            },
            face_timer: 0.0,
            face_duration: 0.0,
            was_facing_screen: false,
            screen_expr_cursor: 0,
            behavior: CharacterBehavior::Idle { remaining: 2.0 },
            walk_phase: 0.0,
            target_speed: 2.2,
            pace_timer: 2.5,
            shoot_cooldown,
            retarget_cooldown: 0.0,
            cannon_evade_timer: 0.0,
            cannon_evade_cooldown: 0.0,
            attack_state: PachulAttackState::None,
        }
    }

    /// Versore orizzontale (piano XZ) della parte anteriore (faccia) del personaggio.
    pub fn forward_xz(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    /// Restituisce `true` se la parte anteriore del personaggio è rivolta verso lo schermo/camera
    /// (`camera_eye`) entro un angolo orizzontale di `±max_angle_deg` gradi.
    pub fn is_facing_camera(&self, camera_eye: Vec3, max_angle_deg: f32) -> bool {
        let to_cam = Vec3::new(camera_eye.x - self.pos.x, 0.0, camera_eye.z - self.pos.z);
        let len_sq = to_cam.length_squared();
        if len_sq < 1e-6 {
            return false;
        }
        let to_cam_dir = to_cam / len_sq.sqrt();
        let cos_thresh = max_angle_deg.clamp(0.0, 180.0).to_radians().cos();
        self.forward_xz().dot(to_cam_dir) >= cos_thresh
    }

    /// Aggiorna l'espressione facciale di Galatto in base alla modalità scelta e all'orientamento rispetto allo schermo:
    /// - `expression_mode > 0`: mantiene fissa l'espressione selezionata dall'utente.
    /// - `expression_mode == 0`: fuori da `±CHARACTER_FACING_SCREEN_DEG` mantiene sempre `Seriosa`;
    ///   ogni volta che entra nell'angolo davanti allo schermo passa alla prossima espressione della sequenza
    ///   `GALATTO_SCREEN_EXPR_CYCLE` (ciclando 1..N) e la mantiene finché resta davanti allo schermo.
    pub fn update_galatto_screen_expression(&mut self, camera_eye: Vec3, expression_mode: u8) {
        if self.kind != CharacterKind::Galatto {
            return;
        }
        if expression_mode > 0 {
            self.was_facing_screen = false;
            self.face_expr = galatto_fixed_expr_from_mode(expression_mode);
            self.face_duration = 1.0;
            self.face_timer = 0.5;
            return;
        }
        let facing_now = self.is_facing_camera(camera_eye, CHARACTER_FACING_SCREEN_DEG);
        if facing_now {
            if !self.was_facing_screen {
                self.was_facing_screen = true;
                let expr = GALATTO_SCREEN_EXPR_CYCLE
                    [self.screen_expr_cursor % GALATTO_SCREEN_EXPR_CYCLE.len()];
                self.screen_expr_cursor =
                    (self.screen_expr_cursor + 1) % GALATTO_SCREEN_EXPR_CYCLE.len();
                self.face_expr = expr;
            }
            // Mantiene piena intensità per tutto il tempo in cui resta rivolto verso lo schermo
            self.face_duration = 1.0;
            self.face_timer = 0.5;
        } else {
            self.was_facing_screen = false;
            self.face_expr = GALATTO_FACE_CALM_SERIOUS;
            self.face_duration = 0.0;
            self.face_timer = 0.0;
        }
    }

    /// Numero dell'espressione corrente coerente con l'elenco UI (`1..=8` per Galatto, `1` per Pachul/Daryl).
    pub fn current_expression_number(&self) -> u8 {
        if self.kind != CharacterKind::Galatto {
            return 1;
        }
        match self.face_expr {
            GALATTO_FACE_NEUTRAL => 1,
            GALATTO_FACE_WINK_LEFT => 2,
            GALATTO_FACE_WINK_RIGHT => 3,
            GALATTO_FACE_FOCUSED => 4,
            GALATTO_FACE_SURPRISED => 5,
            GALATTO_FACE_HAPPY => 6,
            GALATTO_FACE_CALM_SERIOUS => 7,
            GALATTO_FACE_BLINK => 8,
            _ => 1,
        }
    }

    pub fn aim_laser_segment(&self) -> Option<(Vec3, Vec3)> {
        match self.attack_state {
            PachulAttackState::Aiming {
                beam_origin,
                beam_end,
                ..
            } => Some((beam_origin, beam_end)),
            _ => None,
        }
    }

    /// Fattore `[0.0, 1.0]` di accorciamento delle zampette durante il saltino di camminata (solo Pachul).
    pub fn leg_tuck(&self) -> f32 {
        if self.kind != CharacterKind::Pachul {
            return 0.0;
        }
        match self.behavior {
            CharacterBehavior::Wandering { .. } if self.pos.y > 0.0 => {
                self.walk_phase.sin().abs().clamp(0.0, 1.0)
            }
            _ => 0.0,
        }
    }

    /// Parametro animazione codificato in `yaw_and_pad.y` per lo shader `vs_textured_mesh`:
    /// - Pachul / Daryl: `leg_tuck()` in `[0.0, 1.0]`
    /// - Galatto: `2.0 + fase_cingoli` in `[2.0, 3.0)` per simulare il movimento dei cingoli.
    pub fn shader_anim_param(&self) -> f32 {
        if self.kind == CharacterKind::Galatto {
            2.0 + self.walk_phase.rem_euclid(1.0)
        } else {
            self.leg_tuck()
        }
    }

    /// Valore codificato per `yaw_and_pad.w` di Galatto: `(expr_id * 2.0) + intensity` (`0.0` per gli altri).
    pub fn galatto_face_code(&self) -> f32 {
        if self.kind != CharacterKind::Galatto || self.face_expr == GALATTO_FACE_NEUTRAL {
            return 0.0;
        }
        // Espressione di riposo predefinita (n.7 Seriosa) con durata 0 -> sempre piena intensità
        if self.face_expr == GALATTO_FACE_CALM_SERIOUS && self.face_duration <= 0.0 {
            return (GALATTO_FACE_CALM_SERIOUS as f32) * 2.0 + 1.0;
        }
        let dur = self.face_duration.max(0.05);
        let elapsed = (dur - self.face_timer).clamp(0.0, dur);
        let rem = self.face_timer.clamp(0.0, dur);
        let intensity = if self.face_expr == GALATTO_FACE_BLINK {
            // Chiusura rapida e riapertura fluida del battito di ciglia
            let phase = (elapsed / dur).clamp(0.0, 1.0);
            (phase * std::f32::consts::PI).sin().clamp(0.0, 1.0)
        } else if self.face_expr == GALATTO_FACE_FOCUSED {
            (elapsed / 0.16).clamp(0.0, 1.0).min((rem / 0.16).clamp(0.0, 1.0))
        } else {
            let ramp = 0.18_f32.min(dur * 0.3);
            (elapsed / ramp).clamp(0.0, 1.0).min((rem / ramp).clamp(0.0, 1.0))
        };
        (self.face_expr as f32) * 2.0 + intensity
    }

    /// Posizione mondo del giunto spalla del braccio sinistro di Galatto (stessa convenzione di `vs_textured_mesh`).
    pub fn galatto_left_arm_pivot_world(&self, scale: f32) -> Vec3 {
        self.local_point_world(GALATTO_LEFT_ARM_PIVOT, scale)
    }

    /// Posizioni mondo dei giunti anca `(sinistra, destra)` delle gambe di Daryl.
    pub fn daryl_leg_pivots_world(&self, scale: f32) -> (Vec3, Vec3) {
        (
            self.local_point_world(DARYL_LEFT_LEG_PIVOT, scale),
            self.local_point_world(DARYL_RIGHT_LEG_PIVOT, scale),
        )
    }

    fn local_point_world(&self, p: Vec3, scale: f32) -> Vec3 {
        let c = self.yaw.cos();
        let s = self.yaw.sin();
        self.pos + Vec3::new(p.x * c - p.z * s, p.y, p.x * s + p.z * c) * scale
    }
}

pub fn default_characters() -> Vec<Character> {
    vec![
        Character::new(CharacterKind::Pachul, Vec3::new(10.0, 0.0, -12.0), 0.4, 4.0),
        Character::new(CharacterKind::Daryl, Vec3::new(-12.0, 0.0, -9.0), -0.5, 5.5),
        Character::new(CharacterKind::Galatto, Vec3::new(3.0, 0.0, 14.0), 2.4, 7.0),
    ]
}

fn sample_character_pace(rng: &mut SimpleRng) -> f32 {
    let roll = rng.range_f32(0.0, 1.0);
    if roll < 0.45 {
        // Camminata tranquilla
        rng.range_f32(1.4, 2.5)
    } else if roll < 0.75 {
        // Passo svelto / corsetta leggera
        rng.range_f32(2.6, 4.0)
    } else {
        // Corsa vivace
        rng.range_f32(4.5, 6.4)
    }
}

fn sample_dome_plane_target(
    rng: &mut SimpleRng,
    current: Vec3,
    my_radius: f32,
    obstacles: &[(Vec3, f32)],
    away_hint: Option<Vec3>,
) -> Vec3 {
    let (min_r_hard, max_r_hard) = character_arena_bounds(my_radius);
    let min_r = (min_r_hard + 0.45).min(max_r_hard);
    let max_r = (max_r_hard - 0.45).max(min_r);
    let r_min_sq = min_r * min_r;
    let r_max_sq = max_r * max_r;
    let cur_xz = Vec3::new(current.x, 0.0, current.z);
    for attempt in 0..24 {
        let angle = rng.range_f32(0.0, std::f32::consts::TAU);
        let r = rng.range_f32(r_min_sq, r_max_sq).sqrt();
        let candidate = Vec3::new(angle.cos() * r, 0.0, angle.sin() * r);
        let to_cand = candidate - cur_xz;
        let dist = to_cand.length();
        if dist < 6.0 {
            continue;
        }
        let dir = to_cand / dist;
        if let Some(away) = away_hint {
            // Nei primi tentativi pretendi una direzione chiaramente lontana dall'ostacolo
            let min_dot = if attempt < 16 { 0.20 } else { -0.05 };
            if dir.dot(away) < min_dot {
                continue;
            }
        }
        let clear_of_others = obstacles
            .iter()
            .all(|(pos, rad)| candidate.distance(*pos) >= my_radius + *rad + 1.2);
        if clear_of_others {
            return candidate;
        }
    }
    // Fallback deterministico nella direzione `away_hint` (se presente), altrimenti punto medio sicuro
    if let Some(away) = away_hint {
        let fallback_dir = away.normalize_or_zero();
        if fallback_dir.length_squared() > 0.5 {
            let mut candidate = cur_xz + fallback_dir * 8.0;
            let cr = candidate.length();
            if cr < min_r && cr > 1e-4 {
                candidate = candidate * (min_r / cr);
            } else if cr > max_r {
                candidate = candidate * (max_r / cr);
            }
            return candidate;
        }
    }
    let angle = rng.range_f32(0.0, std::f32::consts::TAU);
    let r = (min_r + max_r) * 0.5;
    Vec3::new(angle.cos() * r, 0.0, angle.sin() * r)
}

/// Risolve in modo deterministico le compenetrazioni tra personaggi visibili e contro
/// gli ingombri dell'arena (cupola interna/torretta e parete della cupola esterna).
fn resolve_character_collisions(characters: &mut [Character], options: &[CharacterOptions; 3]) {
    let n = characters.len();
    if n == 0 {
        return;
    }
    let mut visible = [false; MAX_CHARACTER_INSTANCES];
    let mut radii = [0.65_f32; MAX_CHARACTER_INSTANCES];
    let mut moving = [false; MAX_CHARACTER_INSTANCES];
    let count = n.min(MAX_CHARACTER_INSTANCES);
    for i in 0..count {
        let opts = options[characters[i].kind.index()];
        visible[i] = opts.visible;
        radii[i] = characters[i].kind.footprint_radius() * opts.scale.max(0.1);
        moving[i] = matches!(characters[i].behavior, CharacterBehavior::Wandering { .. });
    }

    const CLEARANCE: f32 = 0.12;
    for _iter in 0..4 {
        // 1) Separazione a coppie tra personaggi visibili
        for i in 0..count {
            if !visible[i] {
                continue;
            }
            for j in (i + 1)..count {
                if !visible[j] {
                    continue;
                }
                let pi = Vec3::new(characters[i].pos.x, 0.0, characters[i].pos.z);
                let pj = Vec3::new(characters[j].pos.x, 0.0, characters[j].pos.z);
                let min_sep = radii[i] + radii[j] + CLEARANCE;
                let delta = pj - pi;
                let dist = delta.length();
                if dist < min_sep {
                    let normal = if dist > 1e-4 {
                        delta / dist
                    } else {
                        let angle = ((i * 3 + j) as f32) * 2.0943951;
                        Vec3::new(angle.cos(), 0.0, angle.sin())
                    };
                    let overlap = min_sep - dist;
                    let (wi, wj) = match (moving[i], moving[j]) {
                        (true, false) => (0.85, 0.15),
                        (false, true) => (0.15, 0.85),
                        _ => {
                            let sum_r = (radii[i] + radii[j]).max(0.01);
                            (radii[j] / sum_r, radii[i] / sum_r)
                        }
                    };
                    let new_pi = pi - normal * (overlap * wi);
                    let new_pj = pj + normal * (overlap * wj);
                    characters[i].pos.x = new_pi.x;
                    characters[i].pos.z = new_pi.z;
                    characters[j].pos.x = new_pj.x;
                    characters[j].pos.z = new_pj.z;
                }
            }
        }

        // 2) Vincolo rigido rispetto a cupola interna (torretta/barriera) e cupola esterna
        for i in 0..count {
            if !visible[i] {
                continue;
            }
            let (min_r, max_r) = character_arena_bounds(radii[i]);
            let p = Vec3::new(characters[i].pos.x, 0.0, characters[i].pos.z);
            let r = p.length();
            if r < min_r {
                let dir = if r > 1e-4 {
                    p / r
                } else {
                    let angle = (i as f32) * 2.0943951;
                    Vec3::new(angle.cos(), 0.0, angle.sin())
                };
                let clamped = dir * min_r;
                characters[i].pos.x = clamped.x;
                characters[i].pos.z = clamped.z;
            } else if r > max_r {
                let clamped = p * (max_r / r);
                characters[i].pos.x = clamped.x;
                characters[i].pos.z = clamped.z;
            }
        }
    }
}

fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn pick_pachul_target<'a>(
    enemies: &'a [Enemy],
    prefer_heavies: bool,
    rng: &mut SimpleRng,
) -> Option<&'a Enemy> {
    if prefer_heavies {
        let heavies: Vec<&Enemy> = enemies
            .iter()
            .filter(|e| e.is_inside_dome() && e.kind == EnemyKind::Heavy)
            .collect();
        if !heavies.is_empty() {
            let idx = (rng.next_u64() as usize) % heavies.len();
            return Some(heavies[idx]);
        }
        // Nessuna Corazzata dentro la cupola: solo ogni tanto (30%) punta un altro bersaglio
        if rng.range_f32(0.0, 1.0) >= 0.30 {
            return None;
        }
    }
    let others: Vec<&Enemy> = enemies.iter().filter(|e| e.is_inside_dome()).collect();
    if others.is_empty() {
        return None;
    }
    let idx = (rng.next_u64() as usize) % others.len();
    Some(others[idx])
}

fn character_muzzle_origin(ch: &Character, scale: f32) -> Vec3 {
    if ch.kind == CharacterKind::Galatto {
        // Emettitore sulla punta del braccio sinistro mobile di Galatto:
        // a `arm_pitch = 0` la punta è `(0, -L, 0)` sotto il giunto spalla;
        // dopo pitch attorno a X diventa `(0, -L*cos(p), -L*sin(p))` (stessa formula di `vs_textured_mesh`).
        let tip_local = GALATTO_LEFT_ARM_PIVOT
            + Vec3::new(
                0.0,
                -GALATTO_LEFT_ARM_TIP_LEN * ch.arm_pitch.cos(),
                -GALATTO_LEFT_ARM_TIP_LEN * ch.arm_pitch.sin(),
            );
        let c = ch.yaw.cos();
        let s = ch.yaw.sin();
        return ch.pos
            + Vec3::new(
                tip_local.x * c - tip_local.z * s,
                tip_local.y,
                tip_local.x * s + tip_local.z * c,
            ) * scale;
    }
    let (y_up, z_fwd) = ch.kind.muzzle_offset();
    let forward = Vec3::new(ch.yaw.sin(), 0.0, -ch.yaw.cos());
    ch.pos + Vec3::Y * (y_up * scale) + forward * (z_fwd * scale)
}

const GALATTO_ARM_RAISE_SPEED: f32 = 3.8; // rad/s: sollevamento fluido del braccio-cannone
const GALATTO_ARM_LOWER_SPEED: f32 = 2.6; // rad/s: ritorno fluido lungo il fianco

/// Ruota fluidamente il braccio sinistro di Galatto verso l'elevazione del bersaglio e restituisce
/// l'errore angolare residuo (in radianti). Per gli altri personaggi restituisce sempre `0.0`.
fn aim_galatto_arm_toward(ch: &mut Character, target_pos: Vec3, scale: f32, dt: f32) -> f32 {
    if ch.kind != CharacterKind::Galatto {
        return 0.0;
    }
    let pivot = ch.galatto_left_arm_pivot_world(scale);
    let to_target = target_pos - pivot;
    let horiz_dist = Vec3::new(to_target.x, 0.0, to_target.z).length();
    let elev = to_target.y.atan2(horiz_dist.max(0.05));
    let desired_pitch = (std::f32::consts::FRAC_PI_2 + elev).clamp(0.0, 2.95);
    let diff = desired_pitch - ch.arm_pitch;
    let max_step = GALATTO_ARM_RAISE_SPEED * dt;
    let delta = diff.clamp(-max_step, max_step);
    ch.arm_pitch += delta;
    (diff - delta).abs()
}

/// Riporta fluidamente il braccio sinistro di Galatto in posizione di riposo (`arm_pitch = 0.0`).
fn lower_galatto_arm(ch: &mut Character, dt: f32) {
    if ch.kind != CharacterKind::Galatto || ch.arm_pitch <= 0.0 {
        return;
    }
    ch.arm_pitch = (ch.arm_pitch - GALATTO_ARM_LOWER_SPEED * dt).max(0.0);
}

fn galatto_fixed_expr_from_mode(expression_mode: u8) -> u8 {
    match expression_mode {
        1 => GALATTO_FACE_NEUTRAL,
        2 => GALATTO_FACE_WINK_LEFT,
        3 => GALATTO_FACE_WINK_RIGHT,
        4 => GALATTO_FACE_FOCUSED,
        5 => GALATTO_FACE_SURPRISED,
        6 => GALATTO_FACE_HAPPY,
        7 => GALATTO_FACE_CALM_SERIOUS,
        8 => GALATTO_FACE_BLINK,
        _ => GALATTO_FACE_NEUTRAL,
    }
}

/// Applica l'eventuale espressione fissa di Galatto (`expression_mode >= 1`).
/// Quando `expression_mode == 0`, l'espressione è gestita da `Character::update_galatto_screen_expression`
/// in base all'orientamento rispetto allo schermo (`±CHARACTER_FACING_SCREEN_DEG`).
fn update_galatto_expression(ch: &mut Character, expression_mode: u8, _dt: f32, _rng: &mut SimpleRng) {
    if ch.kind != CharacterKind::Galatto {
        return;
    }
    if expression_mode > 0 {
        ch.was_facing_screen = false;
        ch.face_expr = galatto_fixed_expr_from_mode(expression_mode);
        ch.face_duration = 1.0;
        // 0.5 -> intensità piena (1.0) per tutte le espressioni, compreso Blink (sin(PI*0.5) = 1.0)
        ch.face_timer = 0.5;
    }
}

fn pachul_lead_dir(origin: Vec3, target: &Enemy, laser_speed: Option<f32>) -> Vec3 {
    let lead_t = match laser_speed {
        None => 0.0,
        Some(spd) => {
            let dist = (target.pos - origin).length();
            (dist / spd.max(1.0)).clamp(0.0, 0.65)
        }
    };
    let predicted = target.pos + target.vel * lead_t;
    (predicted - origin).normalize_or_zero()
}

const AIM_TURN_SPEED: f32 = 4.2; // rad/s (~240°/s): rotazione fluida, mai di scatto
const AIM_ALIGN_TOLERANCE: f32 = 0.22; // rad (~12.6°): soglia di allineamento per attivare il puntamento
const CANNON_EVADE_TURN_SPEED: f32 = 12.5; // rad/s (~716°/s): inversione rapida di 180° in ~0.25 s
const CANNON_EVADE_TURN_DURATION: f32 = 0.55; // s: finestra di rotazione rapida post-rilevamento
const CANNON_EVADE_COOLDOWN: f32 = 1.60; // s: anti-oscillazione prima di una nuova inversione

/// Calcola la destinazione di fuga in direzione `escape_dir` (180° rispetto al verso attuale),
/// mantenendola entro i limiti sicuri dell'arena `[min_r, max_r]`.
fn compute_cannon_evade_target(pos_xz: Vec3, escape_dir: Vec3, min_r: f32, max_r: f32) -> Vec3 {
    let dir = escape_dir.normalize_or_zero();
    let dir = if dir.length_squared() > 0.5 {
        dir
    } else {
        Vec3::NEG_Z
    };
    let safe_min_r = (min_r + 0.45).min(max_r);
    let safe_max_r = (max_r - 0.45).max(safe_min_r);
    let clamp_to_arena = |mut p: Vec3| -> Vec3 {
        let r = p.length();
        if r < safe_min_r {
            if r > 1e-4 {
                p *= safe_min_r / r;
            } else {
                p = dir * safe_min_r;
            }
        } else if r > safe_max_r {
            p *= safe_max_r / r;
        }
        p
    };

    let target = clamp_to_arena(pos_xz + dir * 12.0);
    if target.distance(pos_xz) >= 2.0 {
        return target;
    }
    // Se il personaggio ha le spalle addossate a un bordo (cupola esterna o barriera interna),
    // aggiunge una componente tangenziale per continuare a muoversi via dalla linea di tiro.
    let radial = pos_xz.normalize_or_zero();
    let tang_a = Vec3::new(-radial.z, 0.0, radial.x);
    let tang = if tang_a.dot(dir) >= 0.0 { tang_a } else { -tang_a };
    let fallback_dir = (dir * 0.4 + tang * 0.9).normalize_or_zero();
    clamp_to_arena(pos_xz + fallback_dir * 8.0)
}

/// Ruota fluidamente il personaggio verso `target_pos` sul piano XZ e restituisce
/// l'errore angolare residuo (in radianti).
fn turn_toward_target_xz(ch: &mut Character, target_pos: Vec3, dt: f32) -> f32 {
    let horiz = Vec3::new(target_pos.x - ch.pos.x, 0.0, target_pos.z - ch.pos.z);
    if horiz.length_squared() <= 1e-4 {
        return 0.0;
    }
    let desired_yaw = horiz.x.atan2(-horiz.z);
    let diff = shortest_angle_diff(ch.yaw, desired_yaw);
    let max_turn = AIM_TURN_SPEED * dt;
    let delta = diff.clamp(-max_turn, max_turn);
    ch.yaw += delta;
    if ch.kind == CharacterKind::Galatto && delta.abs() > 1e-5 {
        // Durante la rotazione sul posto, muove i cingoli in proporzione all'arco percorso
        const GALATTO_TREAD_CYCLE_DIST: f32 = 1.05;
        const GALATTO_TRACK_HALF_GAUGE: f32 = 0.42;
        let arc_local = delta.abs() * GALATTO_TRACK_HALF_GAUGE;
        ch.walk_phase = (ch.walk_phase + arc_local / GALATTO_TREAD_CYCLE_DIST).rem_euclid(1.0);
    }
    (diff - delta).abs()
}

#[cfg(test)]
pub fn update_characters(
    characters: &mut [Character],
    options: &[CharacterOptions; 3],
    dt: f32,
    enemies: &[Enemy],
    cannon_rays: &[(Vec3, Vec3)],
    rng: &mut SimpleRng,
) -> Vec<PachulShotRequest> {
    update_characters_with_laser_speed(
        characters,
        options,
        dt,
        enemies,
        cannon_rays,
        rng,
        Some(crate::state::LASER_SPEED),
    )
}

pub fn update_characters_with_laser_speed(
    characters: &mut [Character],
    options: &[CharacterOptions; 3],
    dt: f32,
    enemies: &[Enemy],
    cannon_rays: &[(Vec3, Vec3)],
    rng: &mut SimpleRng,
    laser_speed: Option<f32>,
) -> Vec<PachulShotRequest> {
    let dt = dt.clamp(0.0, 0.1);
    let mut shots = Vec::new();

    // Snapshot posizioni/ingombri dei personaggi visibili per evitamento fluido durante la marcia
    let mut snapshot: Vec<(Vec3, f32, bool)> = Vec::with_capacity(characters.len());
    for ch in characters.iter() {
        let opts = options[ch.kind.index()];
        let rad = ch.kind.footprint_radius() * opts.scale.max(0.1);
        snapshot.push((Vec3::new(ch.pos.x, 0.0, ch.pos.z), rad, opts.visible));
    }

    for (ch_idx, ch) in characters.iter_mut().enumerate() {
        let opts = options[ch.kind.index()];
        let scale = opts.scale.max(0.1);
        let my_radius = ch.kind.footprint_radius() * scale;
        let (min_r, max_r) = character_arena_bounds(my_radius);
        let shot_interval_s = opts.shot_interval_s.clamp(1.5, 30.0);
        if !opts.visible {
            ch.attack_state = PachulAttackState::None;
            continue;
        }
        ch.cannon_evade_timer = (ch.cannon_evade_timer - dt).max(0.0);
        ch.cannon_evade_cooldown = (ch.cannon_evade_cooldown - dt).max(0.0);

        // Evitamento linea di tiro dei cannoni (valido per tutti i personaggi, buoni e villain):
        // se sono nella linea di tiro o si accorgono di avvicinarvisi, si girano rapidamente di 180°
        // e proseguono in quella direzione.
        if !cannon_rays.is_empty() && ch.cannon_evade_cooldown <= 0.0 {
            let pos_xz = Vec3::new(ch.pos.x, 0.0, ch.pos.z);
            let (is_moving, current_speed, move_dir) = match ch.behavior {
                CharacterBehavior::Wandering { target, speed } => {
                    let to_t = Vec3::new(target.x - ch.pos.x, 0.0, target.z - ch.pos.z);
                    let dir = if to_t.length_squared() > 1e-4 {
                        to_t.normalize()
                    } else {
                        ch.forward_xz()
                    };
                    (true, speed, dir)
                }
                CharacterBehavior::Idle { .. } => (false, 0.0, ch.forward_xz()),
            };
            let body_height = ch.kind.body_height() * scale;
            if is_threatened_by_cannon_rays(
                pos_xz,
                move_dir,
                is_moving,
                current_speed,
                my_radius,
                body_height,
                cannon_rays,
            ) {
                let escape_dir = -ch.forward_xz();
                let escape_target = compute_cannon_evade_target(pos_xz, escape_dir, min_r, max_r);
                let evade_speed = current_speed.max(4.6);
                ch.target_speed = evade_speed;
                ch.pace_timer = 2.0;
                ch.behavior = CharacterBehavior::Wandering {
                    target: escape_target,
                    speed: evade_speed,
                };
                ch.attack_state = PachulAttackState::None;
                ch.cannon_evade_timer = CANNON_EVADE_TURN_DURATION;
                ch.cannon_evade_cooldown = CANNON_EVADE_COOLDOWN;
                ch.retarget_cooldown = 0.85;
            }
        }

        if !opts.can_shoot || ch.cannon_evade_timer > 0.0 {
            ch.attack_state = PachulAttackState::None;
            lower_galatto_arm(ch, dt);
        } else {
            match ch.attack_state {
                PachulAttackState::None => {
                    lower_galatto_arm(ch, dt);
                    ch.shoot_cooldown -= dt;
                    if ch.shoot_cooldown <= 0.0 {
                        if let Some(target) = pick_pachul_target(enemies, opts.prefer_heavies, rng) {
                            ch.pos.y = 0.0;
                            let yaw_err = turn_toward_target_xz(ch, target.pos, dt);
                            let arm_err = aim_galatto_arm_toward(ch, target.pos, scale, dt);
                            let aim_duration = rng.range_f32(0.92, 1.12);
                            ch.behavior = CharacterBehavior::Idle {
                                remaining: aim_duration + 0.65,
                            };
                            if yaw_err <= AIM_ALIGN_TOLERANCE && arm_err <= AIM_ALIGN_TOLERANCE {
                                ch.attack_state = PachulAttackState::Aiming {
                                    target_id: target.id,
                                    remaining: aim_duration,
                                    beam_origin: character_muzzle_origin(ch, scale),
                                    beam_end: target.pos,
                                };
                            } else {
                                ch.attack_state = PachulAttackState::Turning {
                                    target_id: target.id,
                                    aim_duration,
                                };
                            }
                        } else {
                            // Nessun bersaglio adatto al momento: riprova più tardi
                            ch.shoot_cooldown = rng.range_f32(1.2, 2.8);
                        }
                    }
                }
                PachulAttackState::Turning {
                    target_id,
                    aim_duration,
                } => {
                    if let Some(target) = enemies
                        .iter()
                        .find(|e| e.id == target_id && e.is_inside_dome())
                    {
                        ch.pos.y = 0.0;
                        let yaw_err = turn_toward_target_xz(ch, target.pos, dt);
                        let arm_err = aim_galatto_arm_toward(ch, target.pos, scale, dt);
                        ch.behavior = CharacterBehavior::Idle {
                            remaining: aim_duration + 0.55,
                        };
                        if yaw_err <= AIM_ALIGN_TOLERANCE && arm_err <= AIM_ALIGN_TOLERANCE {
                            ch.attack_state = PachulAttackState::Aiming {
                                target_id,
                                remaining: aim_duration,
                                beam_origin: character_muzzle_origin(ch, scale),
                                beam_end: target.pos,
                            };
                        }
                    } else {
                        // Bersaglio perso mentre si stava girando: annulla lo sparo
                        ch.attack_state = PachulAttackState::None;
                        ch.shoot_cooldown = rng.range_f32(1.5, 3.0);
                    }
                }
                PachulAttackState::Aiming {
                    target_id,
                    remaining,
                    ..
                } => {
                    if let Some(target) = enemies
                        .iter()
                        .find(|e| e.id == target_id && e.is_inside_dome())
                    {
                        ch.pos.y = 0.0;
                        let _ = turn_toward_target_xz(ch, target.pos, dt);
                        let _ = aim_galatto_arm_toward(ch, target.pos, scale, dt);
                        let origin = character_muzzle_origin(ch, scale);
                        let next_rem = remaining - dt;
                        if next_rem <= 0.0 {
                            let dir = pachul_lead_dir(origin, target, laser_speed);
                            if dir.length_squared() > 0.5 {
                                // Primo dei 2 colpi subito al termine del puntamento rosso
                                shots.push(PachulShotRequest {
                                    shooter: ch.kind,
                                    origin,
                                    dir,
                                    target_id,
                                });
                                ch.behavior = CharacterBehavior::Idle { remaining: 0.55 };
                                ch.attack_state = PachulAttackState::FiringBurst {
                                    target_id,
                                    shots_left: 1,
                                    shot_delay: 0.16,
                                };
                            } else {
                                ch.attack_state = PachulAttackState::None;
                                ch.shoot_cooldown = rng.range_f32(1.2, 2.6);
                            }
                        } else {
                            ch.behavior = CharacterBehavior::Idle {
                                remaining: next_rem + 0.35,
                            };
                            ch.attack_state = PachulAttackState::Aiming {
                                target_id,
                                remaining: next_rem,
                                beam_origin: origin,
                                beam_end: target.pos,
                            };
                        }
                    } else {
                        // Bersaglio perso durante il puntamento: annulla lo sparo
                        ch.attack_state = PachulAttackState::None;
                        ch.shoot_cooldown = rng.range_f32(1.5, 3.0);
                    }
                }
                PachulAttackState::FiringBurst {
                    target_id,
                    shots_left,
                    shot_delay,
                } => {
                    if let Some(target) = enemies
                        .iter()
                        .find(|e| e.id == target_id && e.is_inside_dome())
                    {
                        ch.pos.y = 0.0;
                        let _ = turn_toward_target_xz(ch, target.pos, dt);
                        let _ = aim_galatto_arm_toward(ch, target.pos, scale, dt);
                        let next_delay = shot_delay - dt;
                        if next_delay <= 0.0 {
                            let origin = character_muzzle_origin(ch, scale);
                            let dir = pachul_lead_dir(origin, target, laser_speed);
                            if dir.length_squared() > 0.5 {
                                shots.push(PachulShotRequest {
                                    shooter: ch.kind,
                                    origin,
                                    dir,
                                    target_id,
                                });
                            }
                            let rem_shots = shots_left.saturating_sub(1);
                            if rem_shots == 0 {
                                ch.attack_state = PachulAttackState::None;
                                ch.shoot_cooldown = shot_interval_s * rng.range_f32(0.60, 1.55);
                                ch.behavior = CharacterBehavior::Idle { remaining: 0.50 };
                            } else {
                                ch.attack_state = PachulAttackState::FiringBurst {
                                    target_id,
                                    shots_left: rem_shots,
                                    shot_delay: 0.16,
                                };
                            }
                        } else {
                            ch.behavior = CharacterBehavior::Idle { remaining: 0.45 };
                            ch.attack_state = PachulAttackState::FiringBurst {
                                target_id,
                                shots_left,
                                shot_delay: next_delay,
                            };
                        }
                    } else {
                        // Bersaglio già abbattuto/perso prima del secondo colpo
                        ch.attack_state = PachulAttackState::None;
                        ch.shoot_cooldown = shot_interval_s * rng.range_f32(0.60, 1.55);
                    }
                }
            }
        }
        ch.retarget_cooldown = (ch.retarget_cooldown - dt).max(0.0);
        update_galatto_expression(ch, opts.expression_mode, dt, rng);
        match ch.behavior {
            CharacterBehavior::Idle { ref mut remaining } => {
                *remaining -= dt;
                // Piedi poggiati sul piano quando è fermo
                ch.pos.y = 0.0;
                if ch.kind == CharacterKind::Daryl {
                    ch.leg_swing *= 1.0 - (dt * 10.0).min(1.0);
                    if ch.leg_swing.abs() < 1e-3 {
                        ch.leg_swing = 0.0;
                    }
                }
                if *remaining <= 0.0 {
                    let other_obstacles: Vec<(Vec3, f32)> = snapshot
                        .iter()
                        .enumerate()
                        .filter(|(idx, (_, _, vis))| *idx != ch_idx && *vis)
                        .map(|(_, (pos, rad, _))| (*pos, *rad))
                        .collect();
                    let target =
                        sample_dome_plane_target(rng, ch.pos, my_radius, &other_obstacles, None);
                    let speed = sample_character_pace(rng);
                    ch.target_speed = speed;
                    ch.pace_timer = rng.range_f32(1.8, 4.5);
                    ch.behavior = CharacterBehavior::Wandering { target, speed };
                }
            }
            CharacterBehavior::Wandering { mut target, mut speed } => {
                // Varia ogni tanto l'andatura in modo fluido tra camminata tranquilla e corsa
                ch.pace_timer -= dt;
                if ch.pace_timer <= 0.0 {
                    ch.target_speed = sample_character_pace(rng);
                    ch.pace_timer = rng.range_f32(1.8, 4.5);
                }
                let speed_blend = (dt * 2.8).min(1.0);
                speed += (ch.target_speed - speed) * speed_blend;
                ch.behavior = CharacterBehavior::Wandering { target, speed };

                let pos_xz = Vec3::new(ch.pos.x, 0.0, ch.pos.z);
                let mut to_target = target - pos_xz;
                let mut dist = to_target.length();
                if dist <= 0.35 {
                    ch.pos.x = target.x;
                    ch.pos.z = target.z;
                    ch.pos.y = 0.0;
                    ch.behavior = CharacterBehavior::Idle {
                        remaining: rng.range_f32(2.0, 6.5),
                    };
                    continue;
                }

                let desired_dir = to_target / dist;

                // Rileva se un ostacolo blocca la rotta attuale: in tal caso non insiste in quella
                // direzione, ma sceglie una nuova destinazione libera e si gira gradualmente.
                let mut blocked_away: Option<Vec3> = None;
                let r_center = pos_xz.length();
                if r_center > 1e-4 {
                    let outward = pos_xz / r_center;
                    if r_center < min_r + 1.15 && (-outward).dot(desired_dir) > 0.20 {
                        blocked_away = Some(outward);
                    } else if r_center > max_r - 0.85 && outward.dot(desired_dir) > 0.25 {
                        blocked_away = Some(-outward);
                    }
                }
                if blocked_away.is_none() {
                    for (j, &(other_pos, other_rad, other_vis)) in snapshot.iter().enumerate() {
                        if j == ch_idx || !other_vis {
                            continue;
                        }
                        let to_other = other_pos - pos_xz;
                        let d = to_other.length();
                        let block_dist = my_radius + other_rad + 1.05;
                        if d < block_dist {
                            let away = if d > 1e-4 {
                                -to_other / d
                            } else {
                                let angle = ((ch_idx * 3 + j) as f32) * 2.0943951;
                                Vec3::new(angle.cos(), 0.0, angle.sin())
                            };
                            let heading_into_other = d < my_radius + other_rad + 0.35
                                || (-away).dot(desired_dir) > 0.25;
                            if heading_into_other {
                                blocked_away = Some(away);
                                break;
                            }
                        }
                    }
                }

                if let Some(away) = blocked_away {
                    if ch.retarget_cooldown <= 0.0 {
                        let other_obstacles: Vec<(Vec3, f32)> = snapshot
                            .iter()
                            .enumerate()
                            .filter(|(idx, (_, _, vis))| *idx != ch_idx && *vis)
                            .map(|(_, (pos, rad, _))| (*pos, *rad))
                            .collect();
                        target = sample_dome_plane_target(
                            rng,
                            ch.pos,
                            my_radius,
                            &other_obstacles,
                            Some(away),
                        );
                        ch.behavior = CharacterBehavior::Wandering { target, speed };
                        ch.retarget_cooldown = 0.85;
                        to_target = target - pos_xz;
                        dist = to_target.length();
                        if dist <= 0.35 {
                            ch.pos.y = 0.0;
                            continue;
                        }
                    }
                }

                let desired_dir = to_target / dist;
                let mut dir = desired_dir;

                // Leggero scorrimento tangenziale di sicurezza vicino al centro o ad altri personaggi
                let center_avoid_r = min_r + 1.8;
                if r_center < center_avoid_r && r_center > 0.001 {
                    let away = pos_xz / r_center;
                    let push = ((center_avoid_r - r_center) / 1.8).clamp(0.0, 1.0);
                    let tang_l = Vec3::new(-away.z, 0.0, away.x);
                    let tang = if tang_l.dot(desired_dir) >= 0.0 {
                        tang_l
                    } else {
                        -tang_l
                    };
                    dir = (dir + away * (1.1 * push) + tang * (0.65 * push)).normalize_or_zero();
                    if dir.length_squared() < 1e-4 {
                        dir = tang;
                    }
                }
                for (j, &(other_pos, other_rad, other_vis)) in snapshot.iter().enumerate() {
                    if j == ch_idx || !other_vis {
                        continue;
                    }
                    let min_sep = my_radius + other_rad + 0.25;
                    let avoid_dist = min_sep + 1.6;
                    let from_other = pos_xz - other_pos;
                    let d = from_other.length();
                    if d < avoid_dist {
                        let away = if d > 1e-4 {
                            from_other / d
                        } else {
                            let angle = ((ch_idx * 3 + j) as f32) * 2.0943951;
                            Vec3::new(angle.cos(), 0.0, angle.sin())
                        };
                        let push = ((avoid_dist - d) / (avoid_dist - min_sep + 0.4)).clamp(0.0, 1.2);
                        let tang_r = Vec3::new(-away.z, 0.0, away.x);
                        let tang = if tang_r.dot(desired_dir) >= -0.15 {
                            tang_r
                        } else {
                            -tang_r
                        };
                        dir = (dir + away * (1.1 * push) + tang * (0.75 * push)).normalize_or_zero();
                        if dir.length_squared() < 1e-4 {
                            dir = away;
                        }
                    }
                }

                // Rotazione graduale verso la direzione scelta (-Z forward),
                // oppure rapida (180°) quando il personaggio sta uscendo dalla linea di tiro dei cannoni
                let desired_yaw = dir.x.atan2(-dir.z);
                let diff = shortest_angle_diff(ch.yaw, desired_yaw);
                let turn_speed = if ch.cannon_evade_timer > 0.0 {
                    CANNON_EVADE_TURN_SPEED
                } else {
                    4.2
                };
                let max_turn = turn_speed * dt;
                let delta_yaw = diff.clamp(-max_turn, max_turn);
                ch.yaw += delta_yaw;

                // Avanza nella direzione in cui il personaggio è effettivamente rivolto:
                // se deve cambiare direzione in modo marcato, prima si gira sul posto poi riparte.
                let forward = Vec3::new(ch.yaw.sin(), 0.0, -ch.yaw.cos());
                let rem_angle = (diff - delta_yaw).abs();
                let align = rem_angle.cos().clamp(0.0, 1.0);
                let move_factor = if align < 0.35 {
                    0.0
                } else {
                    (align - 0.35) / 0.65
                };

                let step = (speed * move_factor * dt).min(dist);
                let mut next_xz = pos_xz + forward * step;

                // Mantieni comunque tra cupola interna ed esterna tenendo conto dell'ingombro
                let next_r = next_xz.length();
                if next_r < min_r && next_r > 1e-4 {
                    next_xz = next_xz * (min_r / next_r);
                } else if next_r > max_r {
                    next_xz = next_xz * (max_r / next_r);
                }

                let moved = (next_xz - pos_xz).length();
                ch.pos.x = next_xz.x;
                ch.pos.z = next_xz.z;

                if ch.kind == CharacterKind::Galatto {
                    // Galatto si muove su cingoli: resta sempre aderente al suolo senza saltellare
                    // e avanza la fase dei cingoli restando ben sotto la soglia di aliasing temporale
                    // (evita l'effetto ottico di rotazione all'indietro a 30-60 FPS).
                    const GALATTO_TREAD_CYCLE_DIST: f32 = 1.05;
                    const GALATTO_TRACK_HALF_GAUGE: f32 = 0.42;
                    let tread_arc =
                        moved / scale.max(0.8) + delta_yaw.abs() * GALATTO_TRACK_HALF_GAUGE;
                    ch.walk_phase =
                        (ch.walk_phase + tread_arc / GALATTO_TREAD_CYCLE_DIST).rem_euclid(1.0);
                    ch.pos.y = 0.0;
                } else if ch.kind == CharacterKind::Daryl {
                    // Daryl cammina o corre oscillando le gambe avanti/indietro senza saltellare
                    let run_t = ((speed - 1.6) / 4.6).clamp(0.0, 1.0);
                    let leg_swing_max = 0.42 + 0.30 * run_t; // ~24° camminata -> ~41° corsa
                    let stride_input = moved / scale + delta_yaw.abs() * 0.16;
                    if stride_input > 1e-4 {
                        ch.walk_phase =
                            (ch.walk_phase + stride_input * 5.2).rem_euclid(std::f32::consts::TAU);
                        let target_swing = leg_swing_max * ch.walk_phase.sin();
                        let blend = (dt * 14.0).min(1.0);
                        ch.leg_swing += (target_swing - ch.leg_swing) * blend;
                    } else {
                        ch.leg_swing *= 1.0 - (dt * 10.0).min(1.0);
                        if ch.leg_swing.abs() < 1e-3 {
                            ch.leg_swing = 0.0;
                        }
                    }
                    ch.pos.y = 0.0;
                } else if moved > 1e-4 {
                    // Pachul: leggero rimbalzo di camminata/corsa proporzionato alla scala
                    let run_t = ((speed - 1.6) / 4.6).clamp(0.0, 1.0);
                    ch.walk_phase = (ch.walk_phase + dt * speed * move_factor * 4.5)
                        % std::f32::consts::TAU;
                    ch.pos.y = (0.04 + 0.015 * run_t) * scale * ch.walk_phase.sin().abs();
                } else {
                    ch.pos.y = 0.0;
                }
            }
        }
    }

    // Risoluzione rigida delle collisioni residue (personaggio-personaggio e arena)
    resolve_character_collisions(characters, options);

    shots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pachul_wanders_within_dome_plane() {
        let mut chars = default_characters();
        let mut rng = SimpleRng::from_time();
        let mut opts = [CharacterOptions::default(); 3];
        for o in &mut opts {
            o.can_shoot = false;
        }
        for _ in 0..600 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            for ch in &chars {
                let p = &ch.pos;
                let r = Vec3::new(p.x, 0.0, p.z).length();
                let (_, max_r) = character_arena_bounds(ch.kind.footprint_radius());
                assert!(r <= max_r + 1e-3, "{} fuori cupola: {r}", ch.kind.label());
                assert!(p.y >= 0.0, "{} sotto il piano: {}", ch.kind.label(), p.y);
            }
        }
    }

    #[test]
    fn pachul_prefers_heavies_aims_red_laser_then_fires_two_shots() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut striker = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 1);
        striker.kind = EnemyKind::Striker;
        striker.pos = Vec3::new(0.0, 10.0, -15.0);

        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 2);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(12.0, 12.0, -20.0);

        let enemies = vec![striker, heavy];
        let mut chars = vec![default_characters().into_iter().next().unwrap()];
        chars[0].shoot_cooldown = 0.01;
        let opts = [CharacterOptions::default(); 3];

        // 1) Inizia il puntamento laser rosso (nessun colpo immediato)
        let s0 = update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng);
        assert!(s0.is_empty(), "Prima deve puntare con il laser rosso ~1s");
        assert!(
            chars[0].aim_laser_segment().is_some(),
            "Il raggio di puntamento rosso deve essere attivo"
        );

        // 2) Simula ~1.6 s: deve sparare esattamente 2 colpi verso la Corazzata (id = 2)
        let mut total_shots = Vec::new();
        for _ in 0..40 {
            let s = update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng);
            total_shots.extend(s);
        }
        assert_eq!(total_shots.len(), 2, "Pachul deve sparare 2 colpi");
        assert!(
            total_shots
                .iter()
                .all(|s| s.target_id == 2 && s.shooter == CharacterKind::Pachul),
            "Pachul deve scegliere la Corazzata"
        );
        assert!(
            chars[0].aim_laser_segment().is_none(),
            "Dopo lo sparo il laser di puntamento deve spegnersi"
        );
    }

    #[test]
    fn pachul_aborts_shot_if_target_lost_during_aiming() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 5);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(10.0, 12.0, -18.0);

        let mut chars = vec![default_characters().into_iter().next().unwrap()];
        chars[0].shoot_cooldown = 0.01;
        let opts = [CharacterOptions::default(); 3];

        // Avvia il puntamento (con breve rotazione fluida verso il bersaglio)
        let enemies = [heavy];
        for _ in 0..4 {
            let _ = update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng);
        }
        assert!(chars[0].aim_laser_segment().is_some());

        // Bersaglio perso prima del termine del secondo di puntamento
        let shots = update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        assert!(shots.is_empty(), "Se perde il bersaglio non deve sparare");
        assert!(chars[0].aim_laser_segment().is_none());
    }

    #[test]
    fn daryl_and_galatto_respect_visibility_and_aim_from_own_muzzle() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 9);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(0.0, 12.0, -18.0);

        let mut chars = default_characters();
        assert_eq!(chars.len(), 3);
        for ch in &mut chars {
            ch.shoot_cooldown = 0.01;
        }

        // Disabilita Pachul, abilita solo Daryl e Galatto con scale diverse; lascia il tempo di girarsi fluidamente
        let mut opts = [CharacterOptions::default(); 3];
        opts[0].visible = false;
        opts[1].scale = 1.0;
        opts[2].scale = 2.0;
        let enemies = [heavy];
        for _ in 0..20 {
            let _ = update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng);
        }
        assert!(chars[0].aim_laser_segment().is_none(), "Pachul disabilitato non deve puntare");
        let (daryl_orig, _) = chars[1].aim_laser_segment().expect("Daryl deve puntare");
        let (galatto_orig, _) = chars[2].aim_laser_segment().expect("Galatto deve puntare");
        assert!((daryl_orig.y - 1.24).abs() < 1e-3);
        // Galatto spara dalla punta del braccio sinistro sollevato (non più dal centro occhi a 1.81)
        assert!(chars[2].arm_pitch > std::f32::consts::FRAC_PI_2);
        let pivot = chars[2].galatto_left_arm_pivot_world(2.0);
        let arm_len_world = GALATTO_LEFT_ARM_TIP_LEN * 2.0;
        assert!(
            (galatto_orig.distance(pivot) - arm_len_world).abs() < 1e-3,
            "L'origine laser di Galatto deve coincidere con la punta del braccio sinistro"
        );
    }

    #[test]
    fn galatto_left_arm_splits_raises_emits_laser_and_lowers() {
        use crate::mesh_asset::{load_galatto_asset, load_galatto_split_assets};
        use crate::state::spawn_enemy_on_dome;

        // 1) Lo scorporamento conserva il 100% dei triangoli senza perderne nessuno
        let full = load_galatto_asset();
        let (body, arm) = load_galatto_split_assets();
        assert_eq!(
            body.indices.len() + arm.indices.len(),
            full.indices.len(),
            "Corpo + braccio sinistro devono sommare esattamente tutti i triangoli di Galatto"
        );
        assert_eq!(
            arm.indices.len() / 3,
            124,
            "Il braccio sinistro anatomico di Galatto deve avere esattamente 124 triangoli"
        );

        // 2) Il braccio parte a riposo (0), si solleva per mirare, emette dalla punta e torna giù
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 77);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(0.0, 14.0, -18.0);
        let enemies = [heavy];

        let mut chars = vec![Character::new(
            CharacterKind::Galatto,
            Vec3::new(0.0, 0.0, 12.0),
            0.0,
            0.01,
        )];
        let opts = [CharacterOptions::default(); 3];
        assert_eq!(chars[0].arm_pitch, 0.0);

        // Sollevamento fluido + puntamento
        let mut saw_aim = false;
        for _ in 0..25 {
            let _ = update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng);
            if let Some((orig, _)) = chars[0].aim_laser_segment() {
                saw_aim = true;
                let pivot = chars[0].galatto_left_arm_pivot_world(1.0);
                assert!((orig.distance(pivot) - GALATTO_LEFT_ARM_TIP_LEN).abs() < 1e-3);
                // Deve essere spostato sul lato sinistro (-X) rispetto al centro occhi (x=0)
                assert!(orig.x < -0.45, "Laser Galatto deve partire dal braccio sinistro, x={}", orig.x);
                break;
            }
        }
        assert!(saw_aim, "Galatto deve alzare il braccio sinistro e attivare il puntamento");

        // Senza nemici, il braccio torna fluidamente a riposo (arm_pitch == 0.0)
        for _ in 0..40 {
            let _ = update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        }
        assert_eq!(chars[0].arm_pitch, 0.0, "Finito lo sparo il braccio deve tornare lungo il fianco");
    }

    #[test]
    fn characters_turn_smoothly_without_snapping_when_targeting() {
        use crate::state::spawn_enemy_on_dome;
        let mut rng = SimpleRng::from_time();
        let mut heavy = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 42);
        heavy.kind = EnemyKind::Heavy;
        heavy.pos = Vec3::new(0.0, 10.0, -20.0);

        // Personaggio rivolto esattamente nella direzione opposta (+Z -> yaw = PI)
        let ch = Character::new(CharacterKind::Galatto, Vec3::new(0.0, 0.0, 15.0), std::f32::consts::PI, 0.01);
        let initial_yaw = ch.yaw;
        let initial_phase = ch.walk_phase;
        let mut chars = vec![ch];
        let opts = [CharacterOptions::default(); 3];

        let enemies = [heavy];
        // Al primo frame non deve girarsi di scatto né attivare il laser all'indietro
        let dt = 0.04;
        let s0 = update_characters(&mut chars, &opts, dt, &enemies, &[], &mut rng);
        assert!(s0.is_empty());
        let step_turn = shortest_angle_diff(initial_yaw, chars[0].yaw).abs();
        assert!(
            step_turn <= AIM_TURN_SPEED * dt + 1e-4 && step_turn > 0.05,
            "Rotazione iniziale non fluida: {step_turn:.4} rad"
        );
        assert!(
            chars[0].aim_laser_segment().is_none(),
            "Il laser di puntamento non deve accendersi finché il personaggio è ancora voltato di spalle"
        );
        assert!(
            (chars[0].walk_phase - initial_phase).abs() > 1e-4,
            "Galatto deve far scorrere i cingoli mentre ruota sul posto"
        );

        // Dopo alcuni frame di rotazione fluida, si allinea e attiva il laser di puntamento
        let mut aimed = false;
        for _ in 0..25 {
            let _ = update_characters(&mut chars, &opts, dt, &enemies, &[], &mut rng);
            if chars[0].aim_laser_segment().is_some() {
                aimed = true;
                break;
            }
        }
        assert!(aimed, "Dopo la rotazione fluida il personaggio deve iniziare il puntamento");
    }

    #[test]
    fn galatto_never_hops_and_advances_treads_only_when_moving() {
        let mut rng = SimpleRng::from_time();
        let mut galatto = Character::new(CharacterKind::Galatto, Vec3::new(3.0, 0.0, 14.0), 0.0, 10.0);
        galatto.behavior = CharacterBehavior::Idle { remaining: 1.0 };
        let initial_param = galatto.shader_anim_param();
        assert!((2.0..3.0).contains(&initial_param));

        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Galatto.index()].scale = 1.5;
        opts[CharacterKind::Galatto.index()].can_shoot = false;

        // Da fermo: nessun movimento dei cingoli e y == 0
        let mut chars = vec![galatto];
        for _ in 0..10 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            assert_eq!(chars[0].pos.y, 0.0, "Galatto fermo deve restare a y = 0");
            assert_eq!(
                chars[0].shader_anim_param(),
                initial_param,
                "Da fermo i cingoli di Galatto non devono avanzare"
            );
        }

        // In movimento: y resta sempre 0.0, leg_tuck == 0.0, fase cingoli avanza
        chars[0].behavior = CharacterBehavior::Wandering {
            target: Vec3::new(15.0, 0.0, 14.0),
            speed: 2.5,
        };
        let mut prev_phase = chars[0].walk_phase;
        let mut phase_changed = false;
        for _ in 0..30 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            assert_eq!(chars[0].pos.y, 0.0, "Galatto non deve saltellare durante il movimento");
            assert_eq!(chars[0].leg_tuck(), 0.0);
            let param = chars[0].shader_anim_param();
            assert!((2.0..3.0).contains(&param));
            if (chars[0].walk_phase - prev_phase).abs() > 1e-4 {
                phase_changed = true;
            }
            prev_phase = chars[0].walk_phase;
        }
        assert!(phase_changed, "I cingoli di Galatto devono avanzare durante il movimento");
    }

    #[test]
    fn characters_never_overlap_head_on_or_when_scaled_up() {
        let mut rng = SimpleRng::from_time();
        let mut opts = [CharacterOptions::default(); 3];
        for o in &mut opts {
            o.can_shoot = false;
        }
        opts[CharacterKind::Pachul.index()].scale = 1.5;
        opts[CharacterKind::Galatto.index()].scale = 2.0;

        let mut pachul = Character::new(CharacterKind::Pachul, Vec3::new(10.0, 0.0, 12.0), 0.0, 10.0);
        let mut galatto = Character::new(CharacterKind::Galatto, Vec3::new(18.0, 0.0, 12.0), 0.0, 10.0);
        // Rotta frontale diretta l'uno verso la posizione dell'altro
        pachul.behavior = CharacterBehavior::Wandering {
            target: Vec3::new(18.0, 0.0, 12.0),
            speed: 3.0,
        };
        galatto.behavior = CharacterBehavior::Wandering {
            target: Vec3::new(10.0, 0.0, 12.0),
            speed: 3.0,
        };
        let mut chars = vec![pachul, galatto];
        let min_sum = CharacterKind::Pachul.footprint_radius() * 1.5
            + CharacterKind::Galatto.footprint_radius() * 2.0;

        for _ in 0..200 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            let d = Vec3::new(chars[0].pos.x, 0.0, chars[0].pos.z)
                .distance(Vec3::new(chars[1].pos.x, 0.0, chars[1].pos.z));
            assert!(
                d >= min_sum - 1e-3,
                "Compenetrazione tra Pachul e Galatto: distanza={d:.3} < {min_sum:.3}"
            );
        }

        // Anche se scalati bruscamente da fermi, vengono separati subito
        chars[0].behavior = CharacterBehavior::Idle { remaining: 5.0 };
        chars[1].behavior = CharacterBehavior::Idle { remaining: 5.0 };
        chars[0].pos = Vec3::new(14.0, 0.0, 12.0);
        chars[1].pos = Vec3::new(15.0, 0.0, 12.0);
        opts[CharacterKind::Pachul.index()].scale = 4.0;
        opts[CharacterKind::Galatto.index()].scale = 4.0;
        let big_sum = CharacterKind::Pachul.footprint_radius() * 4.0
            + CharacterKind::Galatto.footprint_radius() * 4.0;
        update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        let d_after = Vec3::new(chars[0].pos.x, 0.0, chars[0].pos.z)
            .distance(Vec3::new(chars[1].pos.x, 0.0, chars[1].pos.z));
        assert!(
            d_after >= big_sum - 1e-3,
            "Personaggi scalati da fermi non separati: {d_after:.3} < {big_sum:.3}"
        );
    }

    #[test]
    fn characters_respect_inner_barrier_and_outer_dome_with_large_scale() {
        let mut rng = SimpleRng::from_time();
        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Galatto.index()].scale = 5.0;
        opts[CharacterKind::Galatto.index()].can_shoot = false;
        let r_gal = CharacterKind::Galatto.footprint_radius() * 5.0;

        // Spinto dentro la barriera centrale
        let mut g_in = Character::new(CharacterKind::Galatto, Vec3::new(2.0, 0.0, 0.0), 0.0, 10.0);
        g_in.behavior = CharacterBehavior::Wandering {
            target: Vec3::new(-10.0, 0.0, 0.0),
            speed: 3.0,
        };
        let mut chars = vec![g_in];
        for _ in 0..40 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            let r = Vec3::new(chars[0].pos.x, 0.0, chars[0].pos.z).length();
            assert!(
                r >= BARRIER_RADIUS + r_gal,
                "Galatto (5x) ha invaso la cupola interna: r={r:.3} < {:.3}",
                BARRIER_RADIUS + r_gal
            );
        }

        // Spinto oltre la cupola esterna
        chars[0].pos = Vec3::new(DOME_RADIUS_XZ - 1.0, 0.0, 0.0);
        chars[0].behavior = CharacterBehavior::Wandering {
            target: Vec3::new(DOME_RADIUS_XZ + 10.0, 0.0, 0.0),
            speed: 3.0,
        };
        update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        let r_out = Vec3::new(chars[0].pos.x, 0.0, chars[0].pos.z).length();
        assert!(
            r_out <= DOME_RADIUS_XZ - r_gal,
            "Galatto (5x) ha sfondato la cupola esterna: r={r_out:.3} > {:.3}",
            DOME_RADIUS_XZ - r_gal
        );
    }

    #[test]
    fn character_retargets_and_turns_away_when_blocked_by_obstacle() {
        let mut rng = SimpleRng::from_time();
        let mut opts = [CharacterOptions::default(); 3];
        for o in &mut opts {
            o.can_shoot = false;
        }

        // Pachul marcia verso +X (yaw = PI/2), ma Daryl fermo gli blocca la strada subito davanti
        let old_target = Vec3::new(22.0, 0.0, 12.0);
        let mut pachul = Character::new(
            CharacterKind::Pachul,
            Vec3::new(10.0, 0.0, 12.0),
            std::f32::consts::FRAC_PI_2,
            10.0,
        );
        pachul.behavior = CharacterBehavior::Wandering {
            target: old_target,
            speed: 2.5,
        };
        let mut daryl = Character::new(CharacterKind::Daryl, Vec3::new(12.0, 0.0, 12.0), 0.0, 10.0);
        daryl.behavior = CharacterBehavior::Idle { remaining: 20.0 };

        let mut chars = vec![pachul, daryl];
        let initial_yaw = chars[0].yaw;

        // Al primo frame rileva l'ostacolo davanti: cambia destinazione e inizia a girarsi gradualmente
        let dt = 0.04;
        update_characters(&mut chars, &opts, dt, &[], &[], &mut rng);
        match chars[0].behavior {
            CharacterBehavior::Wandering { target, .. } => {
                assert!(
                    target.distance(old_target) > 1.0,
                    "Incontrando un ostacolo deve abbandonare la vecchia destinazione"
                );
            }
            _ => panic!("Pachul dovrebbe scegliere una nuova direzione di marcia"),
        }
        let first_turn = shortest_angle_diff(initial_yaw, chars[0].yaw).abs();
        assert!(
            first_turn <= 4.2 * dt + 1e-4,
            "La rotazione verso la nuova direzione deve essere graduale: {first_turn:.4}"
        );

        // Nei frame successivi si allontana da Daryl senza insistere né compenetrarlo
        for _ in 0..40 {
            update_characters(&mut chars, &opts, dt, &[], &[], &mut rng);
        }
        let d_final = Vec3::new(chars[0].pos.x, 0.0, chars[0].pos.z)
            .distance(Vec3::new(chars[1].pos.x, 0.0, chars[1].pos.z));
        assert!(
            d_final > 2.5,
            "Pachul deve allontanarsi dall'ostacolo invece di insistere: dist={d_final:.2}"
        );
    }

    #[test]
    fn daryl_legs_split_and_swing_without_hopping() {
        use crate::mesh_asset::{load_daryl_asset, load_daryl_split_assets};

        let full = load_daryl_asset();
        let (body, left_leg, right_leg) = load_daryl_split_assets();
        assert_eq!(
            body.indices.len() + left_leg.indices.len() + right_leg.indices.len(),
            full.indices.len(),
            "Corpo + gamba SX + gamba DX devono sommare tutti i triangoli di Daryl"
        );
        assert_eq!(left_leg.indices.len() / 3, 116);
        assert_eq!(right_leg.indices.len() / 3, 116);

        let mut rng = SimpleRng::from_time();
        let mut daryl = Character::new(CharacterKind::Daryl, Vec3::new(-12.0, 0.0, -9.0), std::f32::consts::FRAC_PI_2, 10.0);
        daryl.behavior = CharacterBehavior::Wandering {
            target: Vec3::new(0.0, 0.0, -9.0),
            speed: 2.6,
        };
        let mut chars = vec![daryl];
        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Daryl.index()].can_shoot = false;

        let mut saw_pos = false;
        let mut saw_neg = false;
        for _ in 0..50 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
            assert_eq!(chars[0].pos.y, 0.0, "Daryl non deve saltellare durante la marcia");
            assert_eq!(chars[0].leg_tuck(), 0.0);
            if chars[0].leg_swing > 0.15 {
                saw_pos = true;
            }
            if chars[0].leg_swing < -0.15 {
                saw_neg = true;
            }
        }
        assert!(
            saw_pos && saw_neg,
            "Le gambe di Daryl devono oscillare sia avanti sia indietro"
        );

        // Da fermo le gambe tornano fluidamente a riposo (0.0)
        chars[0].behavior = CharacterBehavior::Idle { remaining: 5.0 };
        for _ in 0..30 {
            update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        }
        assert_eq!(chars[0].leg_swing, 0.0, "Da fermo le gambe di Daryl devono tornare a riposo");
    }

    #[test]
    fn galatto_expressions_cycle_on_screen_entry_and_fixed_modes() {
        let mut rng = SimpleRng::from_time();
        let mut galatto = Character::new(CharacterKind::Galatto, Vec3::new(0.0, 0.0, 0.0), 0.0, 10.0);
        // Default a riposo = n.7 Seriosa (7 * 2 + 1 = 15.0)
        assert_eq!(galatto.face_expr, GALATTO_FACE_CALM_SERIOUS);
        assert!((galatto.galatto_face_code() - 15.0).abs() < 1e-4);
        assert_eq!(CharacterKind::Galatto.expression_label(1), "1: Contenta");

        // Camera davanti a Galatto (yaw = 0 -> forward = (0, 0, -1))
        let eye_front = Vec3::new(0.0, 2.0, -10.0);
        // Camera a 40° (dentro ±45°)
        let eye_inside_45 = Vec3::new(40.0_f32.to_radians().sin() * 10.0, 2.0, -40.0_f32.to_radians().cos() * 10.0);
        // Camera a 60° (fuori ±45°)
        let eye_outside_45 = Vec3::new(60.0_f32.to_radians().sin() * 10.0, 2.0, -60.0_f32.to_radians().cos() * 10.0);

        // Fuori angolo -> Seriosa
        galatto.update_galatto_screen_expression(eye_outside_45, 0);
        assert_eq!(galatto.face_expr, GALATTO_FACE_CALM_SERIOUS);

        // Cicla tutte le N espressioni in sequenza, poi ricomincia dalla n.1
        for cycle in 0..2 {
            for &expected_expr in &GALATTO_SCREEN_EXPR_CYCLE {
                // Entra nell'angolo -> mostra la prossima espressione
                galatto.update_galatto_screen_expression(eye_front, 0);
                assert_eq!(
                    galatto.face_expr, expected_expr,
                    "ciclo {cycle}: attesa espressione {expected_expr}"
                );
                // Resta nell'angolo (anche spostandosi entro ±45°) -> mantiene la stessa espressione
                galatto.update_galatto_screen_expression(eye_inside_45, 0);
                assert_eq!(galatto.face_expr, expected_expr);
                // Esce dall'angolo -> torna Seriosa
                galatto.update_galatto_screen_expression(eye_outside_45, 0);
                assert_eq!(galatto.face_expr, GALATTO_FACE_CALM_SERIOUS);
            }
        }

        // Modalità espressione fissa (es. 7 = Seriosa, 8 = Occhi chiusi)
        let mut chars = vec![galatto];
        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Galatto.index()].expression_mode = 7;
        update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        assert_eq!(chars[0].face_expr, GALATTO_FACE_CALM_SERIOUS);
        assert!((chars[0].galatto_face_code() - (7.0 * 2.0 + 1.0)).abs() < 1e-4);

        opts[CharacterKind::Galatto.index()].expression_mode = 8;
        update_characters(&mut chars, &opts, 0.04, &[], &[], &mut rng);
        assert_eq!(chars[0].face_expr, GALATTO_FACE_BLINK);
        assert!((chars[0].galatto_face_code() - (1.0 * 2.0 + 1.0)).abs() < 1e-4);
    }

    #[test]
    fn characters_vary_speed_between_walk_and_run() {
        let mut rng = SimpleRng::from_time();
        let mut chars = default_characters();
        let mut opts = [CharacterOptions::default(); 3];
        for o in &mut opts {
            o.can_shoot = false;
        }
        let mut min_speed = f32::MAX;
        let mut max_speed = 0.0_f32;
        for _ in 0..800 {
            update_characters(&mut chars, &opts, 0.05, &[], &[], &mut rng);
            for ch in &chars {
                if let CharacterBehavior::Wandering { speed, .. } = ch.behavior {
                    min_speed = min_speed.min(speed);
                    max_speed = max_speed.max(speed);
                }
            }
        }
        assert!(
            min_speed < 2.6 && max_speed > 4.2,
            "I personaggi devono variare tra camminata e corsa: min={min_speed:.2}, max={max_speed:.2}"
        );
    }

    #[test]
    fn ray_hits_visible_character_detects_visible_and_skips_hidden() {
        let chars = vec![
            Character::new(CharacterKind::Pachul, Vec3::new(0.0, 0.0, -15.0), 0.0, 2.0),
            Character::new(CharacterKind::Galatto, Vec3::new(0.0, 0.0, -25.0), 0.0, 2.0),
        ];
        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Pachul.index()].visible = true;
        opts[CharacterKind::Galatto.index()].visible = true;

        let hit = ray_hits_visible_character(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Z, &chars, &opts);
        assert!(matches!(hit, Some((CharacterKind::Pachul, t, _)) if (t - 14.23).abs() < 0.5));

        // Se Pachul è nascosto, il raggio raggiunge Galatto più indietro
        opts[CharacterKind::Pachul.index()].visible = false;
        let hit2 = ray_hits_visible_character(Vec3::new(0.0, 1.0, 0.0), Vec3::NEG_Z, &chars, &opts);
        assert!(matches!(hit2, Some((CharacterKind::Galatto, _, _))));

        // Raggio alto sopra la testa non intercetta nessuno
        let miss = ray_hits_visible_character(
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.5, -1.0).normalize(),
            &chars,
            &opts,
        );
        assert!(miss.is_none());
    }

    #[test]
    fn villain_emits_blue_beam_and_still_targets_enemy_ships() {
        use crate::state::spawn_enemy_on_dome;
        let good = CharacterOptions::default();
        assert!(!good.is_villain);
        let good_beam = good.aim_beam_color();
        assert!(good_beam[0] > 0.8 && good_beam[2] > 0.8, "Buono: raggio magenta");

        let mut villain = CharacterOptions::default();
        villain.is_villain = true;
        let villain_beam = villain.aim_beam_color();
        assert!(
            villain_beam[2] > 0.85 && villain_beam[0] < 0.25,
            "Villain: raggio blu invece che magenta, ottenuto {villain_beam:?}"
        );

        let mut rng = SimpleRng::from_time();
        let mut scout = spawn_enemy_on_dome(&mut rng, Vec3::ZERO, 11);
        scout.kind = EnemyKind::Scout;
        scout.pos = Vec3::new(0.0, 10.0, -18.0);
        let enemies = [scout];

        let mut chars = vec![
            Character::new(CharacterKind::Pachul, Vec3::new(6.0, 0.0, -10.0), 0.0, 0.01),
            Character::new(CharacterKind::Daryl, Vec3::new(-6.0, 0.0, -10.0), 0.0, 10.0),
        ];
        let mut opts = [CharacterOptions::default(); 3];
        opts[CharacterKind::Pachul.index()].is_villain = true;
        opts[CharacterKind::Pachul.index()].prefer_heavies = false;

        let mut total_shots = Vec::new();
        for _ in 0..45 {
            total_shots.extend(update_characters(&mut chars, &opts, 0.04, &enemies, &[], &mut rng));
        }
        assert_eq!(total_shots.len(), 2, "Il villain deve sparare 2 colpi alla nave nemica");
        assert!(total_shots.iter().all(|s| s.target_id == 11));
    }

    #[test]
    fn characters_turn_180_rapidly_when_approaching_or_in_cannon_line_of_fire() {
        let mut rng = SimpleRng::from_time();
        let mut opts = [CharacterOptions::default(); 3];
        for o in &mut opts {
            o.can_shoot = false;
        }
        // Anche un villain deve eseguire l'evitamento della linea di tiro
        opts[CharacterKind::Daryl.index()].is_villain = true;

        // Cannone G1 punta a Nord (-Z) ad altezza personaggio (y = 1.2)
        let cannon_ray = (Vec3::new(0.0, 1.2, 0.0), Vec3::NEG_Z);

        // 1) Pachul cammina verso Est (+X, yaw = +PI/2) avvicinandosi alla linea di tiro (x = 0)
        let mut pachul = Character::new(
            CharacterKind::Pachul,
            Vec3::new(-3.0, 0.0, -16.0),
            std::f32::consts::FRAC_PI_2,
            10.0,
        );
        pachul.behavior = CharacterBehavior::Wandering {
            target: Vec3::new(10.0, 0.0, -16.0),
            speed: 3.2,
        };

        // 2) Daryl (villain) fermo (Idle) direttamente nella linea di tiro (x = 0, z = -22), rivolto a Est
        let mut daryl = Character::new(
            CharacterKind::Daryl,
            Vec3::new(0.0, 0.0, -22.0),
            std::f32::consts::FRAC_PI_2,
            10.0,
        );
        daryl.behavior = CharacterBehavior::Idle { remaining: 10.0 };

        let mut chars = vec![pachul, daryl];
        let dt = 0.04;

        // Dopo ~0.32 s (8 step) entrambi devono essersi girati rapidamente di ~180° (verso Ovest, yaw ≈ -PI/2)
        for _ in 0..8 {
            update_characters(&mut chars, &opts, dt, &[], &[cannon_ray], &mut rng);
        }
        for (idx, name) in [(0, "Pachul"), (1, "Daryl (villain)")] {
            let err_to_west = shortest_angle_diff(chars[idx].yaw, -std::f32::consts::FRAC_PI_2).abs();
            assert!(
                err_to_west < 0.25,
                "{name} deve girarsi rapidamente di 180° verso Ovest: err={err_to_west:.3} rad"
            );
        }

        // Proseguendo per 1 s si allontanano chiaramente verso -X (Ovest)
        for _ in 0..25 {
            update_characters(&mut chars, &opts, dt, &[], &[cannon_ray], &mut rng);
        }
        assert!(
            chars[0].pos.x < -5.5,
            "Pachul deve proseguire nella direzione opposta (-X): x={:.2}",
            chars[0].pos.x
        );
        assert!(
            chars[1].pos.x < -2.5,
            "Daryl deve uscire dalla linea di tiro proseguendo verso -X: x={:.2}",
            chars[1].pos.x
        );

        // 3) Cannone puntato in alto nel cielo non deve innescare l'inversione
        let high_ray = (Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.0, 0.7, -0.7).normalize());
        let mut galatto = Character::new(
            CharacterKind::Galatto,
            Vec3::new(0.0, 0.0, -18.0),
            std::f32::consts::FRAC_PI_2,
            10.0,
        );
        galatto.behavior = CharacterBehavior::Idle { remaining: 10.0 };
        let mut g_chars = vec![galatto];
        update_characters(&mut g_chars, &opts, dt, &[], &[high_ray], &mut rng);
        assert_eq!(
            g_chars[0].cannon_evade_timer, 0.0,
            "Un cannone puntato alto nel cielo non deve far scappare il personaggio"
        );
    }
}
