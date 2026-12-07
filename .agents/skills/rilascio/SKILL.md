---
name: rilascio
description: >-
  Esegue la procedura completa di rilascio del progetto: aggiorna la versione in
  Cargo.toml, compila e rigenera l'installer macOS .dmg, aggiorna
  STORICO_RICHIESTE.md, committa e tagga su Git e pubblica su GitHub (push +
  GitHub Release con .dmg). Usare quando l'utente invoca /rilascio o chiede di
  rilasciare una nuova versione e aggiornare .dmg, git e GitHub.
---

# Rilascio nuova versione (`Cargo.toml` + `.dmg` + Git + GitHub)

Quando l'utente invoca `/rilascio` (eventualmente passando una versione esplicita come `/rilascio 1.8.0`, `minor`, `major`, o senza argomenti), esegui tutti i passaggi seguenti in ordine:

## 1. Determina la nuova versione
- Leggi la versione attuale (`X.Y.Z`) da `Cargo.toml`.
- Se l'utente ha specificato una versione esplicita (es. `1.8.0`), usa quella.
- Se l'utente ha scritto `minor`, incrementa `Y` e azzera `Z` (`X.(Y+1).0`).
- Se l'utente ha scritto `major`, incrementa `X` e azzera `Y.Z` (`(X+1).0.0`).
- Altrimenti (nessun argomento): incrementa il numero di patch `Z` (`X.Y.(Z+1)`).
- Aggiorna `version = "NUOVA_VERSIONE"` in `Cargo.toml`.

## 2. Verifica compilazione e genera il `.dmg`
- Esegui `cargo test` per verificare che compilazione, test e shader siano verdi.
- Esegui `./scripts/build_dmg.sh` per compilare in `--release`, generare `dist/RustJoystick.app`, firmarlo ad-hoc e creare `dist/RustJoystick-v<NUOVA_VERSIONE>-<ARCH>.dmg`.
- Verifica che il file `.dmg` sia stato creato correttamente in `dist/`.

## 3. Aggiorna `STORICO_RICHIESTE.md`
- Aggiungi in fondo a `STORICO_RICHIESTE.md` le eventuali voci sulle novità di questa versione e la riga di riepilogo del rilascio nel formato:
  `- **Release \`v<NUOVA_VERSIONE>\` macOS e GitHub**: aggiornata la versione in \`Cargo.toml\` a \`<NUOVA_VERSIONE>\` (\`v<NUOVA_VERSIONE>\`), rigenerato \`dist/RustJoystick-v<NUOVA_VERSIONE>-<ARCH>.dmg\`, committato, taggato \`v<NUOVA_VERSIONE>\` e pubblicato su GitHub.`

## 4. Commit e Tag Git
- Controlla `git status` (assicurati che `target/`, `dist/` e `.DS_Store` siano ignorati da `.gitignore`).
- Esegui `git add -A`.
- Esegui il commit con messaggio descrittivo in stile del progetto:
  `Release v<NUOVA_VERSIONE>: <breve sintesi delle modifiche rispetto al tag precedente>`
- Crea il tag `git tag v<NUOVA_VERSIONE>`.

## 5. Aggiorna GitHub (push + Release con `.dmg`)
- Il repository GitHub di riferimento è **`https://github.com/arturotramontini/RUST-JOYSTICK`**.
- Verifica che il remote `origin` punti a `https://github.com/arturotramontini/RUST-JOYSTICK.git` (se manca, aggiungilo con `git remote add origin https://github.com/arturotramontini/RUST-JOYSTICK.git`).
- Esegui `git push -u origin HEAD --tags`.
- Pubblica (o aggiorna) la GitHub Release su `arturotramontini/RUST-JOYSTICK` allegando il `.dmg` appena creato:
  `gh release create v<NUOVA_VERSIONE> dist/RustJoystick-v<NUOVA_VERSIONE>-<ARCH>.dmg --repo arturotramontini/RUST-JOYSTICK --title "RustJoystick v<NUOVA_VERSIONE>" --notes "<breve riepilogo delle modifiche>"`
  (se la release per quel tag esiste già, usa `gh release upload v<NUOVA_VERSIONE> dist/RustJoystick-v<NUOVA_VERSIONE>-<ARCH>.dmg --repo arturotramontini/RUST-JOYSTICK --clobber`).

## 6. Riepilogo finale
- Riporta all'utente: nuova versione, percorso del `.dmg`, commit/tag Git creati e link diretto alla Release su GitHub.
