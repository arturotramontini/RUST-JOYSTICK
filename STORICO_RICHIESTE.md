# Storico richieste — `RUST-JOYSTICK`

Elenco puntato delle richieste e modifiche implementate in questo progetto:

- **Supervisione `RUST-ANIMATION`**: controllo stato git, compilazione (`cargo check` / `cargo test` / `cargo clippy`) e analisi dell'integrazione iniziale di `dualsense-mac`.
- **Creazione base 3D (`RUST-JOYSTICK`)**: nuovo progetto minimale in Rust (`wgpu`, `winit`, `egui`, `glam`, `dualsense-mac`) con griglia 3D sul piano XZ, pallino mobile, visuale 1ª/3ª persona e riquadro HUD con FPS.
- **Freccia direzionale, 20 FPS e salvataggio JSON**: aggiunta freccia 3D davanti al pallino (e proiezione sul piano), frame pacing a 20 FPS con misura del tempo di calcolo frame, e salvataggio/ripristino automatico in `~/Downloads/rust_joystick_state.json` (incluso clic sul pallino rosso macOS).
- **Skill e regola `separatori-funzioni`**: applicati i separatori da 20 righe tra funzioni/metodi in `src/main.rs` e salvata la regola automatica in `.gemini/rules/separatori-funzioni.md`.
- **Prompt di conferma uscita**: finestra modale `Sì (Salva ed esci)` / `No (Esci senza salvare)` / `Cancella` alla chiusura (pallino rosso o `Esc`), con finestra portata in primo piano.
- **Bussolina 3D, inversione stick, `Yaw/Pitch/Roll` e limite `Pitch`**: aggiunta bussolina stilizzata (N/E/S/W) attorno al pallino, checkbox `Inverti stick (SX <-> DX)`, visualizzazione `Yaw / Pitch / Roll` nell'HUD e limite `Pitch` tra `3°` e `98°` in 3ª persona per non vedere sotto il pavimento.
- **Joystick stilizzato in basso a sinistra e 25 FPS**: portati gli FPS fissi a 25 Hz (`40 ms`) e aggiunto il widget grafico del DualSense in basso a sinistra (con opzione on/off, quadratini on/off per i tasti, barre per `L2/R2` e quadratini mobili per gli stick).
- **Slider Velocità e Rotazione**: aggiunti due slider `10%`–`150%` nell'HUD per regolare velocità di movimento e velocità di rotazione (salvati anche nel JSON).
- **Badge Vista verde/rosso**: label `Vista: 1ª Persona (FPS)` con sfondo verde e `Vista: 3ª Persona` con sfondo rosso nell'HUD.
- **Direzione stick movimento**: corretto l'asse Y dello stick di movimento (`-ly`) e del quadratino nel widget DualSense, così spingendo in alto si avanza verso Nord (`-Z`) e spingendo in basso si arretra.
- **Finestra Help (`H`)**: aggiunto il tasto `H` per aprire/chiudere un riquadro `egui` scorrevole con la guida dettagliata di comandi DualSense, tastiera/mouse e tutti i flag dell'HUD.
- **File storico richieste**: creato `STORICO_RICHIESTE.md` con l'elenco puntato delle richieste della sessione.
- **Antialiasing minimo (MSAA 4x)**: abilitato MSAA 4x fisso sulle pipeline 3D (`line_pipeline` e `sphere_pipeline`) con resolve automatico sul frame buffer.
- **Etichette e valori nel widget DualSense**: aggiunti i nomi standard (`L1/L2`, `R1/R2`, `TP`, `CR/OP`, `PS`, `D-PAD`, `△○✕□`, `L3/R3`) e i valori analogici live (`L2/R2 %`, `L3/R3 (x, y)`) in piccolo sotto/accanto ai controlli.
- **Accelerazione graduale fino a 2x**: mantenendo attivo il movimento (anche cambiando direzione) la velocità sale gradualmente fino a `2.0x` senza alterare lo slider `Velocità`, azzerandosi subito a `1.0x` appena ci si ferma.
