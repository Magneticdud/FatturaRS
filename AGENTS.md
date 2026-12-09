# AGENTS.md

Istruzioni per agenti di coding (Claude Code, Codex, Copilot…) che lavorano su Fattura RS.

## Il progetto

Gestionale di fatturazione italiano, desktop Linux/Windows,
predisposto per diventare webapp. Lingua del codice, dei commenti e dei testi UI: **italiano**.

## Comandi

Tutti dalla radice del repository:

```sh
cargo fmt --all                                         # formattazione (config in rustfmt.toml),
                                                        # da lanciare prima di ogni commit
cargo build --workspace
cargo test --workspace                                  # va sempre lanciato con --workspace,
                                                        # altrimenti salta i test di fattura-core
cargo test --workspace --release -- --ignored volume    # prova di carico, solo se tocchi db.rs/archivio
cargo run --bin fattura-desktop -- --screenshot out.png # screenshot della UI su archivio d'esempio
                                                        # in memoria (apre la finestra, non tocca dati veri)
scripts/prepara-firebird25.sh                           # Firebird 2.5 embedded per --importa-easyfatt
cargo run --release --bin fattura-desktop -- --importa-easyfatt archivio.eft nuovo.sqlite \
    --firebird ~/.cache/fattura-rs/firebird25           # importazione Easyfatt (scrivere fuori dal repo)
```

## Architettura — regole da rispettare

- **`crates/fattura-core`** contiene tutta la logica (modelli, calcoli, numerazione, scadenze,
  magazzino, FatturaPA, stampa HTML). Deve restare **senza dipendenze grafiche né di I/O**:
  solo `serde` e `chrono`. Deve compilare anche per `wasm32-unknown-unknown`.
- Il salvataggio passa dal trait `Store` (`store.rs`); `Archivio::modifiche` tiene l'elenco dei
  record cambiati. Non salvare tutto l'archivio a ogni modifica.
- **`src/db.rs`** è l'unica implementazione di `Store` (SQLite, `rusqlite` bundled): scrive solo
  i record cambiati, in una transazione.
- **`src/ui_*.rs`, `app.rs`, `widgets.rs`** sono solo interfaccia egui: niente regole di calcolo
  qui, vanno in `fattura-core`.
- Stampa: cosa stampare e come formattarlo sta in `fattura-core/src/stampa.rs` (`documento_stampa`);
  l'HTML (`stampa_html`) e il PDF (`src/pdf.rs`, solo impaginazione) partono entrambi da lì.
  Una nuova voce stampata va aggiunta a `Stampa` e resa in tutti e due.
- I modelli restano serializzabili (`serde`), servono per la futura API JSON / webapp.
- Importazione Easyfatt: la lettura del `.eft` (Firebird, `rsfbclient`) sta solo in `src/easyfatt.rs`;
  la conversione in `fattura-core/src/easyfatt.rs`, testata con dati inventati (mai archivi veri nei test).

## Regole di dominio

- Prima di cambiare calcoli (sconti, arrotondamenti, Iva, ritenuta, cassa, bollo, scadenze,
  numerazione, tipi documento) leggi `MECHANICS.md`: lì ci sono le regole di calcolo.
  I punti segnati **stimato** non sono
  verificati: se li cambi, aggiorna anche MECHANICS.md.
- Gli importi devono essere esatti al centesimo; aggiungi un test in
  `fattura-core` per ogni regola di calcolo che tocchi.

## File da non toccare / non committare

- `target/` è ignorata da git (vedi `.gitignore`). Lascia fuori dai commit eventuali file locali
  di sessione, log, telemetria e materiale di lavoro.
- Non committare archivi `.sqlite` con dati reali di clienti.
