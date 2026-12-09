/// Configurazione personalizzabile dell'app DualSense Trackpad.
#[derive(Debug, Clone)]
pub struct Config {
    /// Velocità base del cursore (default: 0.75)
    pub sensitivity: f64,
    /// Fattore di accelerazione per movimenti veloci (0.0 = lineare, default: 0.9)
    pub acceleration: f64,
    /// Velocità dello scroll a 2 dita (default: 0.45)
    pub scroll_speed: f64,
    /// Scroll "naturale" stile macOS (true = le dita in su fanno scorrere la pagina in su)
    pub natural_scroll: bool,
    /// Abilita il tap leggero (senza premere fisicamente) per il click sinistro / destro a 2 dita
    pub tap_to_click: bool,
    /// Zona destra del touchpad (0.0..1.0) che genera click destro alla pressione fisica
    pub right_click_zone_x: f64,
    /// Abilita i suoni di feedback macOS (connessione, toggle pausa, azioni)
    pub audio_feedback: bool,
    /// Abilita il controllo volume del Mac tramite D-Pad Su/Giù e tasto Mute
    pub audio_volume_controls: bool,
    /// Step percentuale del volume (default: 6%)
    pub volume_step: i32,
    /// Stampa log dettagliati dei pacchetti HID (utile per debug/calibrazione)
    pub debug: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sensitivity: 0.75,
            acceleration: 0.9,
            scroll_speed: 0.45,
            natural_scroll: true,
            tap_to_click: true,
            right_click_zone_x: 0.72,
            audio_feedback: true,
            audio_volume_controls: true,
            volume_step: 6,
            debug: false,
        }
    }
}

impl Config {
    pub fn from_args() -> Self {
        let mut cfg = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--sensitivity" | "-s" => {
                    if let Some(v) = args.next().and_then(|s| s.parse::<f64>().ok()) {
                        cfg.sensitivity = v.clamp(0.1, 5.0);
                    }
                }
                "--scroll-speed" => {
                    if let Some(v) = args.next().and_then(|s| s.parse::<f64>().ok()) {
                        cfg.scroll_speed = v.clamp(0.05, 3.0);
                    }
                }
                "--no-natural-scroll" => cfg.natural_scroll = false,
                "--no-tap" => cfg.tap_to_click = false,
                "--no-audio" => cfg.audio_feedback = false,
                "--no-volume" => cfg.audio_volume_controls = false,
                "--debug" | "-d" => cfg.debug = true,
                "--help" | "-h" => {
                    print_help();
                    std::process::exit(0);
                }
                _ => {}
            }
        }
        cfg
    }
}

pub fn print_help() {
    println!(
        r#"DualSense Mac Trackpad (Rust)

USO:
  dualsense-mac [OPZIONI]

OPZIONI:
  -s, --sensitivity <VAL>   Velocità cursore (default: 0.75, es. 1.2 più veloce)
      --scroll-speed <VAL>  Velocità scroll 2 dita (default: 0.45)
      --no-natural-scroll   Disattiva scroll naturale macOS
      --no-tap              Disattiva tap-to-click (usa solo click fisico)
      --no-audio            Disattiva feedback sonori
      --no-volume           Disattiva controllo volume con D-Pad / Mute
  -d, --debug               Mostra pacchetti HID e coordinate touchpad in tempo reale
  -h, --help                Mostra questo aiuto

CONTROLLI:
  1 dito sul touchpad        Muove il cursore
  Tap 1 dito / Click pad     Click sinistro (tieni premuto per trascinare)
  Tap 2 dita / Click dx / R1 Click destro
  2 dita sul touchpad        Scroll verticale e orizzontale
  D-Pad Su / Giù             Alza / Abbassa volume Mac
  Tasto Mute (sotto PS)      Muta / Riattiva audio Mac
  Tasto Options              Metti in pausa / Riattiva modalità trackpad
"#
    );
}
