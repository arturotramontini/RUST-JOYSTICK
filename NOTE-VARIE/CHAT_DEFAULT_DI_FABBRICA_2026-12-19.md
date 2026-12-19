# Chat: Setup di default di fabbrica e `SavedState::first_launch_default()`

- **Data**: 19/12/2026
- **Progetto**: `RUST-JOYSTICK`

---

## 1. Fallback in assenza di JSON validi

**Utente:**
> domanda. Ho svuotato (per fare un esperimento) questo file "/Volumes/PortableSSD/RUST/RUST-JOYSTICK/assets/presets/default_attuale.json" , e supponiamo che il file "/Users/arturotramontini/Downloads/rust_joystick_state.json" non esista o sia corrotto. La domanda: cosa viene usato come setup ? se c'è un codice che lo inizializza 'di fabbrica' mi dici dove si trova quel codice ?

**Assistente:**
La catena di fallback all'avvio funziona così:

1. **Salvataggio principale**: in `src/main.rs` (`L337-L345`) `App::new()` prova a leggere `~/Downloads/rust_joystick_state.json`.
2. **Setup di primo avvio personalizzato**: se il file sopra manca o è corrotto, chiama `presets::startup_first_launch_state()` (`src/presets.rs`, `L35-L41`), che controlla prima se esiste un file locale `~/Downloads/rust_joystick_first_launch.json` (`src/state.rs`, `L191-L203`). Se esiste ed è valido, usa quello.
3. **Preset incorporato**: se manca anche `rust_joystick_first_launch.json`, chiama `presets::preset_state(0)` (`src/presets.rs`, `L45-L57`), che usa `PRESETS[0]` caricato da `assets/presets/default_attuale.json` tramite `include_str!` (`src/presets.rs`, `L12-L16`).
4. **Fallback "di fabbrica" hardcoded in Rust**: se il JSON del preset è vuoto (o non parsabile), `preset_state(0)` fa fallback su **`SavedState::first_launch_default()`** (`src/presets.rs`, `L52-L56`).

### Dove si trova il codice "di fabbrica"
Tutto il setup di fabbrica scritto a codice si trova in **`SavedState::first_launch_default()`** in:
- `src/state.rs` (`L1095-L1280`)

> **Nota per l'esperimento**: `default_attuale.json` viene incorporato nel binario **a tempo di compilazione** con `include_str!`. Quindi, se lo svuoti, vedrai l'effetto (il fallback su `SavedState::first_launch_default()`) solo **dopo aver ricompilato** l'app; un eseguibile già compilato prima continuerà a contenere il vecchio JSON. Inoltre, tieni conto del punto 2: se hai in `~/Downloads/` un file `rust_joystick_first_launch.json`, quello ha priorità sul preset di fabbrica.

---

## 2. Cosa significa "a tempo di compilazione"

**Utente:**
> 'a tempo di compilazione' significa con 'cargo build' o anche 'cargo run' o anche 'cargo run --release' , sbaglio ?

**Assistente:**
Non sbagli, è esattamente così: vale per **tutti** i comandi Cargo che compilano il progetto (`cargo build`, `cargo build --release`, `cargo run`, `cargo run --release`).

In più, Cargo tiene traccia automaticamente dei file usati da `include_str!`, quindi non appena modifichi o svuoti `assets/presets/default_attuale.json`, al successivo `cargo run` / `cargo build` (con o senza `--release`) ricompila il modulo e incorpora il nuovo contenuto.

L'unico caso in cui **non** vedresti l'effetto è se lanciassi direttamente un binario già compilato in precedenza (ad esempio l'`.app` installata dal `.dmg` o il file dentro `target/release/...`) senza passare da Cargo.

---

## 3. Comportamento con tutti i JSON assenti, vuoti o corrotti

**Utente:**
> quindi se non trova nessun JSON , e tutti quelli al momento di compilare sono vuoti o corrotti , c'è comunque del codice che inizializza il setup ( che sarebbe fatto con la funzione in SavedState::first_launch_default() ) , è così ?

**Assistente:**
Sì, esatto: l'app non va in crash e parte comunque usando **`SavedState::first_launch_default()`** (`src/state.rs`, `L1095-L1280`) come rete di sicurezza finale.

Tutte le letture JSON lungo la catena gestiscono l'errore con `.ok()` e fanno fallback in silenzio:
- `~/Downloads/rust_joystick_state.json` mancante o corrotto → ignorato (`src/main.rs`, `L339-L345`)
- `~/Downloads/rust_joystick_first_launch.json` mancante o corrotto → ignorato (`src/state.rs`, `L199-L203`)
- `assets/presets/default_attuale.json` vuoto o corrotto → ignorato → fallback su `SavedState::first_launch_default()` (`src/presets.rs`, `L52-L56`)

Due piccoli dettagli da sapere:
- L'unico caso in cui la **compilazione** fallisce è se `assets/presets/default_attuale.json` viene proprio **eliminato** (perché `include_str!` richiede che il file esista) o contiene byte non UTF-8. Se esiste ed è vuoto o corrotto, compila regolarmente.
- Se esegui `cargo test`, il test `tutti_i_preset_sono_json_validi` (`src/presets.rs`, `L64-L71`) accetta il file vuoto, mentre fallisce se il file contiene JSON corrotto.

---

## 4. Origine storica di `SavedState::first_launch_default()`

**Utente:**
> ok, allora la domanda che volevo fare fin dall'inizio : da dove arriva il codice che sta in "SavedState::first_launch_default()" ?

**Assistente:**
Arriva dallo storico del progetto — è una **fotografia di un tuo vecchio setup trascritta direttamente in codice Rust**:

1. **Quando è nata (`v1.7.1`, 7/12/2026, commit `ed3dae1`)**: prima che esistesse il sistema dei preset JSON in `assets/presets/`, il setup di primo avvio era scritto direttamente a codice dentro `SavedState::first_launch_default()` (si riconosce anche dai numeri con molti decimali presi da un tuo salvataggio, tipo `camera_yaw`, `camera_pitch`, `camera_distance`, `player_facing_yaw`).
2. **Ultimo aggiornamento "di contenuto" (`v2.1.24`, 15/12/2026, commit `abf893d`)**: in quella release il contenuto di `first_launch_default()` è stato risincronizzato con il tuo nuovo setup di default di quel giorno; da lì in poi è stato toccato solo per aggiungere i nuovi campi della struct `SavedState` mano a mano che venivano introdotte nuove opzioni (così da farlo continuare a compilare).
3. **Ruolo attuale**: dopo l'introduzione di `src/presets.rs` e dei JSON in `assets/presets/` (dove `default_attuale.json` viene aggiornato a ogni cambio di default di fabbrica, fino al 19/12/2026 in `v2.1.37`), `first_launch_default()` è rimasto come **rete di sicurezza hardcoded** nel caso nessun JSON sia utilizzabile (era anche il preset `"Default precedente (classico)"` commentato alla riga 21 di `src/presets.rs`).

In breve: non è un codice generato automaticamente, è una vecchia istantanea del tuo setup (~15/12/2026) scritta a mano in Rust in `src/state.rs` (`L1095-L1280`) e tenuta aggiornata solo quanto basta per far compilare i nuovi campi.

---

## 5. Come aggiornare `SavedState::first_launch_default()` con il setup corrente

**Utente:**
> Ok, allora anche questa domanda : cosa mi consigli di fare ( o chiedere all'AI) per definire questo file .rs se volessi che facesse apparire come un setup che sto utilizzando ?

**Assistente:**
Il modo più pulito e senza errori è partire sempre da un **JSON salvato dall'app**, invece di scrivere i valori a mano.

### Procedura consigliata
1. Avvia l'app, imposta tutto esattamente come ti piace e salva (così aggiorni `~/Downloads/rust_joystick_state.json`, oppure salva una partita con un nome dedicato).
2. Poi chiedi all'AI una cosa del genere:

> *"Leggi `~/Downloads/rust_joystick_state.json` e aggiorna `SavedState::first_launch_default()` in `src/state.rs` rispecchiando esattamente quei valori (ma mantenendo azzerati i campi di sessione come `saved_enemies`, `enemies_spawned_total`, `paused`, `game_window_rect` e `hud_window_rect`)."*

### Un consiglio pratico in più
- Nella pratica quotidiana **ti basta aggiornare `assets/presets/default_attuale.json`** (che è quello usato davvero come "Default di fabbrica", ed è già un JSON pronto senza dover trascrivere ~150 campi in Rust).
- Aggiornare anche `SavedState::first_launch_default()` in `src/state.rs` (`L1098-L1280`) ha senso solo se vuoi che **persino svuotando o rompendo `default_attuale.json`** l'app riparta comunque col tuo setup attuale. In quel caso puoi chiedere all'AI di aggiornare **entrambi insieme** dallo stesso file JSON, così restano sincronizzati.

---

## 6. Frequenza consigliata per riallineare `first_launch_default()`

**Utente:**
> E' una operazione che potrei fare giusto ogni tanto , magari per mantenere definite eventuali nuove opzioni rispetto ad una versione precedente, sbaglio?

**Assistente:**
Esatto, non sbagli affatto: farlo ogni tanto (ad esempio quando accumuli diverse novità o cambi molto il tuo setup ideale) è l'approccio più sensato.

Giusto una precisazione utile:
- Per **non dimenticare campi nuovi**, ci pensa già il compilatore Rust: se aggiungi una nuova opzione a `SavedState` e non la metti in `first_launch_default()`, il progetto non compila. Di solito però lì dentro viene messo solo il valore base/neutro della nuova opzione.
- Riallineare `first_launch_default()` ogni tanto serve quindi soprattutto a far sì che anche il fallback di emergenza rifletta i **valori reali** del tuo setup attuale (non solo i default generici dei nuovi campi), senza doverlo fare a ogni singola modifica dove basta aggiornare `assets/presets/default_attuale.json`.
