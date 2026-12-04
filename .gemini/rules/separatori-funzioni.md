---
trigger: always_on
---

# Regola: Separatori visivi tra funzioni (`.rs`)

Quando crei o modifichi file sorgenti Rust (`.rs`) in questo progetto, applica sempre le istruzioni della skill `separatori-funzioni`:

- Inserisci un blocco separatore da 20 righe tra funzioni e metodi (esclusa la prima funzione del file e il primo metodo di un blocco `impl`, o dove è già presente `//--------------------------------------`):
  - Prima riga: `//--------------------------------------`
  - 17 righe centrali: `//`
  - Penultima riga: `//blk`
  - Ultima riga: `//--------------------------------------`
- Mantieni la stessa indentazione della funzione o del metodo (`0` spazi per funzioni top-level, `4` spazi dentro `impl`).
- Posiziona il separatore **sopra** eventuali doc-comment (`///`) o attributi (`#[...]`).
- Lascia righe vuote (1–2 righe) tra blocchi logici interni per facilitare la lettura visiva.
