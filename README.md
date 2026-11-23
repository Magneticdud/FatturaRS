# Fattura RS

Gestionale di fatturazione scritto in Rust (egui/eframe) per Linux e Windows, con il nucleo
separato dall'interfaccia in modo da poter diventare anche una webapp.

Le regole di calcolo sono documentate in [`app/MECHANICS.md`](app/MECHANICS.md).

## Funzioni principali

- Clienti, fornitori e prodotti (3 listini, costo, scorta minima)
- Documenti di vendita e d'acquisto: preventivi, ordini, DDT, fatture, note d'accredito,
  parcelle, ricevute, arrivi merce… con trasformazione da un tipo all'altro
- Sconti a cascata, riepilogo Iva, ritenuta d'acconto, cassa previdenziale, bollo virtuale
- Scadenziario, prima nota, magazzino
- Stampa HTML/PDF e fattura elettronica XML (FPR12/FPA12)
- Analisi ed esportazione CSV

Elenco completo in [`app/README.md`](app/README.md).

## Avvio rapido

```sh
cd app
cargo run --release --bin fattura-desktop
```

Opzioni: `fattura-desktop [archivio.sqlite] [--sezione vendite] [--screenshot file.png]`.
L'archivio è un file SQLite `.sqlite`, nessun server da installare.

## Struttura del repository

| Percorso | Contenuto |
|---|---|
| `app/` | Workspace Cargo: app desktop `fattura-desktop` |
| `app/crates/fattura-core/` | Logica senza interfaccia: modelli, calcoli, scadenze, FatturaPA, stampa |
| `app/src/` | Interfaccia egui e database SQLite (`db.rs`) |
| `app/MECHANICS.md` | Regole di calcolo (tipi documento, sconti, Iva, scadenze…) |

## Test

```sh
cd app
cargo test --workspace
cargo test --workspace --release -- --ignored volume   # prova di carico (5.000 clienti, 30.000 documenti)
```

## Formattazione e git hook

Il codice è formattato con `rustfmt` (configurazione in [`app/rustfmt.toml`](app/rustfmt.toml)):

```sh
cd app
cargo fmt --all
```

In [`.githooks/pre-commit`](.githooks/pre-commit) c'è un hook che blocca il commit se il codice
Rust non è formattato (`cargo fmt --all --check`). Scatta solo quando nel commit ci sono file
`.rs` o `rustfmt.toml`. Va attivato una volta per ogni clone:

```sh
git config core.hooksPath .githooks
```

Se il commit viene bloccato, lancia `cargo fmt --all` in `app/`, riaggiungi i file con
`git add` e ripeti il commit. Per saltare il controllo una volta: `git commit --no-verify`.

## Licenza

Fattura RS è distribuito secondo la [GNU Affero General Public License](LICENSE),
versione 3 o, a tua scelta, qualsiasi versione successiva (`AGPL-3.0-or-later`).
