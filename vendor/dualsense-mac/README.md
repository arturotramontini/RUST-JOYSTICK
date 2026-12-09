# dualsense-mac

App e **libreria Rust** nativa per macOS (zero dipendenze esterne) per **Sony PlayStation 5 DualSense** (USB e Bluetooth).

---

## 1. Uso come App Trackpad + Audio per macOS

Compila e avvia:
```bash
cargo build --release
./target/release/dualsense-mac
```

Opzioni utili:
```bash
./target/release/dualsense-mac --sensitivity 1.0 --scroll-speed 0.6
./target/release/dualsense-mac --help
```

Controlli predefiniti:
- **1 dito sul touchpad** → muove il cursore
- **Tap 1 dito / Click touchpad** → click sinistro (tieni premuto = drag & drop)
- **Tap 2 dita / Click lato destro / R1** → click destro
- **2 dita sul touchpad** → scroll verticale e orizzontale
- **D-Pad Su / Giù** → alza / abbassa volume del Mac
- **Tasto Mute** → muta / riattiva audio del Mac
- **Tasto Options** → mette in pausa / riattiva la modalità trackpad

---

## 2. Uso come Libreria Rust in un gioco

Nel `Cargo.toml` del tuo nuovo progetto Rust aggiungi:

```toml
[dependencies]
dualsense-mac = { path = "/Users/arturotramontini/dualsense-mac" }
```

Nel codice del tuo gioco:

```rust
use dualsense_mac::DualSenseReader;

fn main() {
    let pad = DualSenseReader::spawn();

    // Nel tuo game loop (60/120 FPS):
    loop {
        if pad.is_connected() {
            let st = pad.state();
            let (lx, ly) = st.left_stick(0.08);
            let (rx, ry) = st.right_stick(0.08);

            if st.cross {
                // Salto!
            }
            if st.r2_analog > 0.2 {
                // Spara / accelera proporzionalmente a st.r2_analog (0.0..=1.0)
            }
            if let Some((tx, ty)) = st.finger0.normalized() {
                // Usa il touchpad (0.0..=1.0) come input extra nel gioco
            }
        }
    }
}
```

### Provare la demo inclusa
```bash
cargo run --example game_demo
```

> **Tip:** Quando giochi con la tua app, premi **Options** sull'app trackpad (o chiudila) così il touchpad del DualSense controlla solo il gioco senza muovere il cursore del Mac.
