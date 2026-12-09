use dualsense_mac::{macos, Config, TrackpadController};

fn main() {
    let cfg = Config::from_args();

    println!("==========================================");
    println!("  DualSense Mac Trackpad (Rust v0.1.0)");
    println!("==========================================");
    println!(
        "Sensibilità: {:.2} | Scroll: {:.2} ({}) | Tap: {} | Audio: {}",
        cfg.sensitivity,
        cfg.scroll_speed,
        if cfg.natural_scroll { "naturale" } else { "classico" },
        if cfg.tap_to_click { "ON" } else { "OFF" },
        if cfg.audio_feedback { "ON" } else { "OFF" },
    );
    println!("Comandi rapidi:");
    println!("  • 1 dito            → Muove il cursore");
    println!("  • Tap / Click pad   → Click sinistro (tieni premuto = trascina)");
    println!("  • Tap 2 dita / R1   → Click destro");
    println!("  • 2 dita            → Scroll verticale / orizzontale");
    println!("  • D-Pad Su / Giù    → Volume Mac + / −");
    println!("  • Tasto Mute        → Muta / Riattiva audio Mac");
    println!("  • Tasto Options     → Pausa / Riprendi trackpad");
    println!("  • Ctrl+C            → Esci");
    println!("------------------------------------------");

    if !macos::check_accessibility(true) {
        println!("⚠️  Permesso ACCESSIBILITÀ richiesto per muovere il cursore!");
        println!("   Vai in: Impostazioni di Sistema → Privacy e sicurezza → Accessibilità");
        println!("   e abilita l'app del Terminale (o dualsense-mac), poi riavvia il programma.");
        println!("   (Nel frattempo continuo comunque a leggere il controller...)");
    } else {
        println!("✅ Permesso Accessibilità attivo.");
    }

    println!("In ascolto del DualSense (Bluetooth o USB)...");

    let controller = TrackpadController::new(cfg);
    if let Err(err) = macos::run_hid_loop(Box::new(controller)) {
        eprintln!("❌ Errore HID: {err}");
        std::process::exit(1);
    }
}
