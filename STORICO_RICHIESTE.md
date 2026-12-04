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
- **Pallino low-poly con slider faccette**: introdotto *flat shading* per triangolo su `build_uv_sphere` e uno slider `Faccette (low-poly)` (`2`–`20`, default `5`) per regolare in tempo reale quanto il pallino appare spigoloso/poligonale.
- **Cilindretto direzionale**: sostituita la sferetta arancione con un cilindretto 3D (`build_cylinder` + `vs_cylinder`), poi regolato a lunghezza `0.24` (metà della precedente) e numero di facce sincronizzato con lo slider `Faccette (low-poly)`.
- **Z-buffer e luce in alto a sinistra**: confermato Z-buffer (`Depth32Float`) attivo su tutte le pipeline 3D e spostata la fonte di luce direzionale in alto a sinistra (`vec3(-0.65, 0.85, 0.45)`) in `src/shader.wgsl`.
- **Fix Z-buffer sfera / naso**: corretto il *winding* CCW verso l'esterno dei triangoli in `build_uv_sphere` (prima la faccia frontale veniva cullata lasciando intravedere l'interno e il cilindretto) e distanziate le etichette `L3`/`R3` nel widget DualSense.
- **Rotazione solidale sfera + naso**: aggiunta la rotazione `facing_yaw` anche in `vs_sphere` e ancorata la base del cilindretto esattamente al centro della sfera (`player.pos`), così ruotano insieme attorno al centro comune.
- **Rifinitura illuminazione e freccia sul naso**: ammorbidita l'ombra (`0.38 + 0.62 * ndotl`) per evitare contrasti troppo scuri sui lati del cilindretto e fatta partire la freccia gialla esattamente dalla punta del cilindretto.
- **Luce di riempimento secondaria**: aggiunta una seconda luce tenue dal lato opposto (`vec3(0.70, 0.25, -0.55)`) in `src/shader.wgsl` per mantenere sempre leggibili gli spigoli tra tappo e pareti del cilindretto anche in ombra.
- **Tappo frontale grigio scuro**: aggiunta una punta/tappo grigio scuro (`[0.18, 0.20, 0.24]`) all'estremità del cilindretto arancione, rimuovendo la faccia piatta superiore dal corpo arancione (`cylinder_open_index_count`).
- **Proporzioni cilindretto**: dimezzato il raggio (`0.04`) e raddoppiata la sporgenza esterna (`0.32`), mantenendo la freccia gialla ancorata alla punta.
- **Scorciatoie tastiera su conferma uscita**: abilitati i tasti `S` (salva ed esci), `N` (esci senza salvare) ed `Esc` (cancella) nel prompt di uscita.
- **Trasparenza sfera**: rimossa l'opzione di ordine disegno, abilitato `ALPHA_BLENDING` su `sphere_pipeline` (disegnando prima il naso e poi la sfera) e aggiunto lo slider `Opacità sfera` (`10%`–`100%`, default `100%`).
- **Movimento graduale da tastiera**: aggiunta interpolazione graduale (`smooth_axis`) sugli assi `W/A/S/D` e Frecce, evitando scatti istantanei nei cambi di direzione.
- **Giroscopio DualSense**: aggiunta lettura live `Gyro (x, y, z)` nell'HUD e opzione `Giroscopio visuale (Gyro)` (salvata in JSON) per ruotare `Yaw` e `Pitch` inclinando il controller.
- **Bussola quadrata con tacchette di posizione**: sostituito il cerchio della bussolina con un quadrato (`±0.55 m`) e aggiunte 4 tacchette verdi sui lati che scorrono proporzionalmente alla posizione `(X, Z)` sul piano (`±50 m`).
- **Minimappa 2D in basso a destra**: aggiunto in basso a destra il riquadro visto in piano (`draw_minimap_square`) con quadrato, punti cardinali (`N/S/E/O`), 4 tacchette verdi proporzionali e puntino ciano del personaggio con orientamento.
- **Movimento persistente su `facing_yaw`**: in 3ª persona il personaggio mantiene l'orientamento al rilascio dello stick (`SX/DX` ruota, `SU/GIÙ` avanza lungo `facing_yaw`), evitando di scattare sulla direzione della camera alla ripartenza.
