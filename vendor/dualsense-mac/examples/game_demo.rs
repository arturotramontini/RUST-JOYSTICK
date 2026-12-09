use dualsense_mac::DualSenseReader;
use std::io::{self, Write};
use std::time::Duration;

/// Esempio minimale di come usare `dualsense-mac` dentro un game loop Rust.
/// Avvia con: `cargo run --example game_demo`
fn main() {
    println!("Demo libreria dualsense-mac — muovi stick/tasti/touchpad (Ctrl+C per uscire)");
    let pad = DualSenseReader::spawn();

    // Se passi `--once`, legge uno snapshot dopo 500ms ed esce (comodo per test rapidi)
    let once = std::env::args().any(|a| a == "--once");

    let mut player_x = 0.0_f32;
    let mut player_y = 0.0_f32;
    let dt = 1.0 / 30.0;

    if once {
        std::thread::sleep(Duration::from_millis(500));
        let st = pad.state();
        println!(
            "Connesso: {} | Batteria: {:?}% | Stick SX: ({:.2}, {:.2}) | Stick DX: ({:.2}, {:.2}) | L2: {:.2} R2: {:.2} | Touch0: {:?}",
            pad.is_connected(),
            st.battery_percent,
            st.lx,
            st.ly,
            st.rx,
            st.ry,
            st.l2_analog,
            st.r2_analog,
            st.finger0.normalized()
        );
        return;
    }

    loop {
        if pad.is_connected() {
            let st = pad.state();
            let (lx, ly) = st.left_stick(0.08);
            player_x += lx * 100.0 * dt;
            player_y += ly * 100.0 * dt;

            let mut btns = Vec::new();
            if st.cross { btns.push("✕"); }
            if st.circle { btns.push("○"); }
            if st.square { btns.push("□"); }
            if st.triangle { btns.push("△"); }
            if st.l1 { btns.push("L1"); }
            if st.r1 { btns.push("R1"); }
            if st.touchpad_click { btns.push("PAD"); }

            let touch = st
                .finger0
                .normalized()
                .map(|(x, y)| format!("({x:.2},{y:.2})"))
                .unwrap_or_else(|| "---".into());

            print!(
                "\rPos:({:6.1},{:6.1}) | L:({:+.2},{:+.2}) R:({:+.2},{:+.2}) | L2:{:.2} R2:{:.2} | Touch:{} | Tasti:[{}]     ",
                player_x,
                player_y,
                lx,
                ly,
                st.rx,
                st.ry,
                st.l2_analog,
                st.r2_analog,
                touch,
                btns.join(" ")
            );
            let _ = io::stdout().flush();
        } else {
            print!("\rIn attesa del controller DualSense...                                                  ");
            let _ = io::stdout().flush();
        }

        std::thread::sleep(Duration::from_millis(33));
    }
}
