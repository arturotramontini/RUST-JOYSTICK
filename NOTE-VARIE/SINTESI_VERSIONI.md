# RUST-JOYSTICK — Sintesi delle Versioni Commitate

> Cronologia completa delle release e dei commit su branch `master` · Periodo: `2026-12-04` → `2026-12-15` · Generato il `2026-12-16`

| Versione Attuale | Release Taggate | Commit Principali | Periodo |
| :---: | :---: | :---: | :---: |
| **v2.1.24** | **43** | **68** (72 tot.) | **12 giorni** (4 – 15 Dic 2026) |

---

## Panoramica dell'Evoluzione per Fasi

- **1. Prototipo e Fondamenta (Pre-release → v1.0.0)** *(4 dic 2026 · 16 commit, 1 release)*: Scena 3D di base, controllo DualSense, architettura a due finestre macOS, torretta a 2 cannoni, 3 categorie di nemici (Sonda, Caccia, Corazzato), minimappa radar e packaging macOS `.dmg`.
- **2. Espansione Gameplay, AI e Mesh 3D (v1.1.0 → v1.7.3)** *(5 – 7 dic 2026 · 17 commit, 14 release)*: Radar 24 RPM, terreni 128×128, modalità Sniffer e giocatori AI automatici, screensaver, multisparo a cono, traiettorie sinuose, modalità Continuo, allarmi su piano, mesh 3D texturizzate, universo stellato, HP nemici e feedback aptico DualSense USB.
- **3. Major Release v2.0 — Spazio Profondo e Grafica MH (v2.0.0 → v2.0.2)** *(8 dic 2026 · 3 commit, 3 release)*: Mesh Medio-Alte (`_MH`), stelle con baluginio GPU, traiettorie spline C², effetto bruciacchiato, galassie e nebulose, piano organico sfumato, arrivi dallo spazio profondo e salvataggi con nome.
- **4. Vista Ampia, HUD Trasparente e Rotta Interstellare (v2.1.0 → v2.1.14)** *(8 – 10 dic 2026 · 21 commit, 15 release)*: Vista ampia 500 m, squarcio cupola con scintille e alone, auto-rotazione azimut, finestra HUD trasparente su macOS, refactoring modulare, preset di primo avvio, modalità «Gioco senza distrazioni» e rotta interstellare 3D.
- **5. Audio Dinamico, Nuovi Personaggi e Rifiniture (v2.1.15 → v2.1.24)** *(11 – 15 dic 2026 · 11 commit, 10 release)*: Scarichi ugelli Corazzata, scie colorate, musica di sottofondo con volume e loop, nuovi personaggi (Pachul con laser magenta dagli occhi, Daryl e Galatto), tracce audio dinamiche, raffica continua e opzione 1K.

---

## Cronologia Dettagliata di Tutte le Versioni

### 1. Prototipo e Fondamenta (Pre-release → v1.0.0) *(4 dic 2026)*

*Scena 3D di base, controllo DualSense, architettura a due finestre macOS, torretta a 2 cannoni, 3 categorie di nemici (Sonda, Caccia, Corazzato), minimappa radar e packaging macOS `.dmg`.*

| Data | Versione / Commit | Sintesi delle modifiche |
| :--- | :--- | :--- |
| 2026-12-04 | `8952add` | init: base 3D con griglia, pallino mobile, DualSense e riquadro FPS |
| 2026-12-04 | `7f14c6f` | feat: freccia direzionale 3D, 20 FPS con tempo calcolo frame e salvataggio JSON in Downloads |
| 2026-12-04 | `8decfa6` | feat: bussolina 3D, inversione stick, yaw/pitch/roll in HUD, pitch 3-98°, prompt uscita e separatori |
| 2026-12-04 | `fde0360` | feat: widget DualSense 25Hz con etichette, slider velocità/rotazione, MSAA 4x, help H, accel 2x e storico |
| 2026-12-04 | `a0a47ff` | feat: sfera low-poly con opacità, cilindretto naso con tappo, gyro, minimappa 2D, bussola quadrata e movimento persistente |
| 2026-12-04 | `bba9cc7` | feat: cubo dimezzato, naso a parallelepipedo+piramide multicolor, contorni Z-buffered, opacità 0-100%, zoom 0.5-60m, toggle griglia/bussola e fix chiralità vs_cylinder |
| 2026-12-04 | `d2cf832` | feat: architettura a due finestre macOS (Area Gioco 3D pulita + Controlli/Telemetria egui) e giroscopio potenziato con Roll |
| 2026-12-04 | `f6c9164` | feat: pulsante Reset Vista (anche su tasto Create DualSense), rimossa opzione verso naso e freccia unica on/off |
| 2026-12-04 | `ad13b3a` | feat: torretta al centro, cupola vetrata con intelaiatura, laser rosso R1/MouseSX, mirino verde L1/MouseDX + crocetta su cupola e minimappa radar |
| 2026-12-04 | `7ef3264` | Refactoring modulare in 5 file, rotazione mondo mouse centrale, inverti Y cannone e rotazione mouse proporzionale |
| 2026-12-04 | `7781b04` | Primo nemico, barriera invisibile, minimappa GPU 3D, mirino toggle/tastiera e aggancio automatico con cerchio |
| 2026-12-04 | `040c3f6` | Mouse diretto + sensibilità, Shift+Frecce mondo, minimappa rotante 256px + laser, scala torretta, cupola interna rosa e audio procedurale |
| 2026-12-04 | `6694e2d` | 6 nemici attivi a ondate casuali in 3 categorie (Sonda, Caccia, Corazzato) con forme, colori, velocità e valori distinti |
| 2026-12-04 | `eb79101` | Torretta a 2 cannoni sovrapposti con tubo verticale, riquadri Giocatore 1/2 anti-accavallamento, punteggi live e minimappa dual |
| 2026-12-04 | `4037c1d` | Zoom-out 130m, punteggi e countdown live in finestra GPU, riquadro Countdown impostabile e banner vincitore |
| 2026-12-04 | **v1.0.0** `0760bec` | **Versione v1.0.0, guida Help aggiornata e script packaging macOS .dmg** |

---

### 2. Espansione Gameplay, AI e Mesh 3D (v1.1.0 → v1.7.3) *(5 – 7 dic 2026)*

*Radar 24 RPM, terreni 128×128, modalità Sniffer e giocatori AI automatici, screensaver, multisparo a cono, traiettorie sinuose, modalità Continuo, allarmi su piano, mesh 3D texturizzate, universo stellato, HP nemici e feedback aptico DualSense USB.*

| Data | Versione / Commit | Sintesi delle modifiche |
| :--- | :--- | :--- |
| 2026-12-05 | **v1.1.0** `6e96001` | radar 24 RPM, piramide mirino, profondità 3D, pausa e gestione nemici |
| 2026-12-05 | **v1.1.1** `f0b37e3` | enfatizzazione visiva TEMPO SCADUTO a fine partita |
| 2026-12-05 | `41de68a` | Cronometro sincronizzato con pausa, max 100 nemici simultanei e toggle cupola esterna |
| 2026-12-05 | **v1.2.0** `ec42f3f` | terreni 128x128, modalità Sniffer 3x, suoni tuono, colpi/efficienza e torretta 10x |
| 2026-12-05 | **v1.3.0** `97fd4d5` | giocatori Automatico AI, badge LOCKED per giocatore, Sniffer per giocatore, 3 toggle audio, orologio sessione e ondate 1..8 |
| 2026-12-05 | **v1.3.1** `e40ac9d` | scena 3D rialzata, LOCKED in basso immediato e max 5000 nemici |
| 2026-12-05 | **v1.4.0** `101e8d5` | screensaver post-timeout, durata 20000s, culling/fili cupole, lock esclusivo e 6 suoni sparo |
| 2026-12-06 | **v1.5.0** `553b4de` | multisparo a cono fermo, Sonda tronco di piramide, traiettorie sinuose, audio per bersaglio/distanza, ruota colore e profondità |
| 2026-12-06 | **v1.6.0** `ca92070` | modalità Continuo, allarme/pre-allarme 2x/4x su piano, salvataggio obiettivi/pausa, slider velocità nemici e audio barriera 2x |
| 2026-12-06 | **v1.6.1** `3723a9d` | pitch vista mondo da Stick SX verticale (-15°..90°) |
| 2026-12-06 | **v1.6.2** `8dc6549` | linee guida alzo e arco cupola esterna (`#808000F0`, priorità minima) |
| 2026-12-07 | **v1.7.0** `ef81dbe` | modulo Gestione avversari, linea `#80808080` verso torretta e scie tossiche Corazzati |
| 2026-12-07 | **v1.7.1** `ed3dae1` | setup di default primo avvio e pulsante Simula primo avvio |
| 2026-12-07 | **v1.7.2** `ca3d708` | mesh 3D texturizzate per nemici, torretta e cannoni con rinculo |
| 2026-12-07 | `c598e7a` | Sfera universo stellata, alzo automatico manuale, HP nemici (1/2/4) e default primo avvio |
| 2026-12-07 | **v1.7.3** `d4f8b67` | feedback DualSense USB, linee alzo per giocatore 50% e toggle Opzioni su finestra GPU |
| 2026-12-08 | `e0d6048` | Stelle pallino/stellina con baluginio GPU, mesh Medio-Alte (`_MH`) e migliorie haptics |

---

### 3. Major Release v2.0 — Spazio Profondo e Grafica MH (v2.0.0 → v2.0.2) *(8 dic 2026)*

*Mesh Medio-Alte (`_MH`), stelle con baluginio GPU, traiettorie spline C², effetto bruciacchiato, galassie e nebulose, piano organico sfumato, arrivi dallo spazio profondo e salvataggi con nome.*

| Data | Versione / Commit | Sintesi delle modifiche |
| :--- | :--- | :--- |
| 2026-12-08 | **v2.0.0** `17206f1` | **mesh `_MH`, stelle con baluginio, traiettorie spline C2, effetto bruciacchiato, spawn 6:3:1 e scie Caccia** |
| 2026-12-08 | **v2.0.1** `f44d53a` | galassie/nebulose, piano organico sfumato, reattori Caccia, volo da spazio profondo/fughe e salvataggi con nome |
| 2026-12-08 | **v2.0.2** `04c2770` | origine fissa visibile, max 2 Corazzate in cupola + orbita 2x, arrivi da sotto il piano, scie traiettoria, torretta scura e shift vista Quadrato+Stick SX |

---

### 4. Vista Ampia, HUD Trasparente e Rotta Interstellare (v2.1.0 → v2.1.14) *(8 – 10 dic 2026)*

*Vista ampia 500 m, squarcio cupola con scintille e alone, auto-rotazione azimut, finestra HUD trasparente su macOS, refactoring modulare, preset di primo avvio, modalità «Gioco senza distrazioni» e rotta interstellare 3D.*

| Data | Versione / Commit | Sintesi delle modifiche |
| :--- | :--- | :--- |
| 2026-12-08 | **v2.1.0** `49465c6` | **vista ampia 500m, spirale ricognizione, arrivi verticali da sotto, contatto prua, blocco cannone G1, detent 45°, selettore Nessuno/Solido/Mesh** |
| 2026-12-08 | **v2.1.1** `f33b1d3` | squarcio cupola con scintille, stop raffica su impatto e label multi-bersaglio |
| 2026-12-08 | **v2.1.2** `ae47ef0` | auto-rotazione azimut continua (screensaver) |
| 2026-12-09 | `32d897f` | Default auto-rotazione azimut attiva al primo avvio |
| 2026-12-09 | **v2.1.3** `6864c3a` | finestra HUD trasparente su macOS e default auto-rotazione azimut |
| 2026-12-09 | `6220cf2` | Fix warning clippy e vendoring di dualsense-mac (dipendenza portabile) |
| 2026-12-09 | `3c72e11` | Refactoring: `main.rs` spezzato in `app_persist`/`app_update`/`app_render`/`window_overlay` |
| 2026-12-09 | **v2.1.4** `4ca54ce` | fix clippy, vendoring dualsense-mac, `main.rs` spezzato in moduli |
| 2026-12-09 | **v2.1.5** `82eda34` | slider trasparenza finestra HUD e opacità sfondo HUD con salvataggio |
| 2026-12-09 | **v2.1.6** `8cfc9d5` | Help selezionabile con Copia tutto e guida aggiornata |
| 2026-12-09 | `0e66849` | Fix appunti di sistema (`egui-winit` clipboard) e livello finestra HUD solo con app attiva |
| 2026-12-09 | `76c76e3` | Preset di primo avvio selezionabili (Default originale, Partita 6) con scelta al primo avvio e in Simula primo avvio |
| 2026-12-09 | **v2.1.7** `dacbef8` | alone sullo squarcio della cupola e contatore avversari in cupola |
| 2026-12-09 | **v2.1.8** `c4a6375` | alone squarcio irregolare e cupola esterna più trasparente/sfaccettata |
| 2026-12-09 | **v2.1.9** `3574c0f` | opzioni cupola/avversari, pitch ±90°, slider traiettoria, fili cardinali e piano Vetro |
| 2026-12-10 | `9d0a8fa` | Aggiunto riquadro HUD 'Gioco senza distrazioni' con controlli on/off per overlay di gioco |
| 2026-12-10 | **v2.1.10** `0c6a200` | rotta interstellare con meta mobile e alone, pausa azimut, cerchi allarme on/off |
| 2026-12-10 | **v2.1.11** `67373fd` | strada rotta interstellare curva con bordi sfumati e colore `#RRGGBBAA` |
| 2026-12-10 | **v2.1.12** `4eda186` | partenza strada dietro il piano e distribuzione stelle senza artefatti lineari |
| 2026-12-10 | **v2.1.13** `5657685` | meta fissa con Nuova meta, sinuosità 3D dolce, piano parallelo sollevato e flusso stellare coerente |
| 2026-12-10 | **v2.1.14** `216cb0e` | pitch/roll dagli estremi del piano proiettati sulla strada, 15m distanza, ombreggiatura e universo fisso |

---

### 5. Audio Dinamico, Nuovi Personaggi e Rifiniture (v2.1.15 → v2.1.24) *(11 – 15 dic 2026)*

*Scarichi ugelli Corazzata, scie colorate, musica di sottofondo con volume e loop, nuovi personaggi (Pachul con laser magenta dagli occhi, Daryl e Galatto), tracce audio dinamiche, raffica continua e opzione 1K.*

| Data | Versione / Commit | Sintesi delle modifiche |
| :--- | :--- | :--- |
| 2026-12-11 | **v2.1.15** `b60242b` | attribuzione Codex nei titoli finestra |
| 2026-12-11 | **v2.1.16** `608b738` | scarichi ugelli Corazzata |
| 2026-12-12 | **v2.1.17** `54726b0` | rotta interstellare e scie colorate |
| 2026-12-13 | `14a4e6f` | Aggiorna attribuzione titoli finestra da Codex ad Antigravity |
| 2026-12-13 | **v2.1.18** `4c444f4` | musica di sottofondo con volume e loop nel riquadro Audio |
| 2026-12-13 | **v2.1.19** `2013a14` | nuovo setup di default al primo avvio con tutti gli asset inclusi |
| 2026-12-13 | **v2.1.20** `6766333` | aggiornamento setup di primo avvio (non in pausa) |
| 2026-12-13 | **v2.1.21** `d6d1996` | aggiornamento setup di primo avvio |
| 2026-12-13 | **v2.1.22** `a4c563f` | Pachul sparo occasionale con laser magenta dagli occhi e riquadro dedicato |
| 2026-12-14 | **v2.1.23** `88194da` | personaggi Daryl e Galatto, tracce audio dinamiche e rifiniture overlay macOS |
| 2026-12-15 | **v2.1.24** `abf893d` | raffica continua, opzione 1K, stop spawn a fine partita e nuovo setup default |
