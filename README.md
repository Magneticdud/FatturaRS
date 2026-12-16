# Fattura RS

Gestionale di fatturazione scritto in Rust con egui ed eframe, per Linux e Windows.
L'archivio è un file SQLite e si usa senza installare un server. Il nucleo è separato
dall'interfaccia desktop per consentire, in linea teorica, anche uno sviluppo web.

![Elenco delle fatture di vendita in Fattura RS, con dati di esempio](shots/now.png)

## Perché

Usavo EasyFatt da un decennio ma TeamSystem nel corso degli anni ha quintuplicato il prezzo dell'abbonamento annuale. Non aveva senso pagare 480 euro al mese (2026, senza cloud, oltre 1200 euro se uno ha bisogno dell'opzione cloud!) per l'uso che ne facevo io quindi ho migrato alla soluzione che mi ha suggerito il commercialista e ho smesso di usare EasyFatt.

Ogni tanto però mi faceva comodo vedere i vecchi dati di EasyFatt quindi ho chiesto a Claude Code di creare un visualizzatore di database EasyFatt.

Questo programma può importare in modo **unidirezionale** i dati del database di EasyFatt e converte in sqlite il vecchio database FirebirdSQL 2.5 che usava EasyFatt (EOL da almeno un decennio). Non è prevista la sincronizzazione bidirezionale in quanto non utilizzo più quel programma.

C'è bisogno di scaricare il binario di FirebirdSQL 2.5, le istruzioni sono qui sotto nella sezione "Importare un archivio EasyFatt".

## Attenzione:

In teoria il programma può generare i file della fatturazione elettronica ma ciò è **COMPLETAMENTE NON TESTATO**. I file sono tecnicamente validi ma le funzioni sono state generate da Claude Code e messi giusto con una rilettura ultraveloce del codice: a me serviva solo un *visualizzatore* di dati passati, non una suite di fatturazione completa.

## Funzioni principali

- Ricerca testuale senza distinzione tra maiuscole e minuscole: `*` separa frammenti in ordine (es. `bigl*500` nei prodotti).
- Clienti, fornitori, storico dei documenti per cliente filtrabile per tipo (selezionare «Tutti» per ripristinare l’elenco completo) e prodotti con tre listini, costo e scorta minima
- Documenti di vendita, tra cui preventivi, ordini, rapporti di intervento, DDT, pro-forma,
  avvisi di parcella, fatture, fatture accompagnatorie, parcelle, note d'accredito e d'addebito,
  autofatture, vendite al banco e ricevute fiscali
- Documenti d'acquisto, tra cui ordini fornitore, arrivi merce, fatture e note d'accredito fornitore
- Trasformazione dei documenti, ad esempio da preventivo a ordine, DDT e fattura differita
- Sconti a cascata, riepilogo Iva per aliquota, ritenuta d'acconto, cassa previdenziale, bollo virtuale e spese
- Scadenze automatiche, scadenziario di incassi e pagamenti e prima nota con saldi
- Magazzino con giacenze, impegni e movimenti manuali
- Esportazione diretta in PDF (anche di più documenti insieme), anteprima di stampa nel browser
  e fattura elettronica XML (FPR12/FPA12)
- Analisi del fatturato mensile, dei clienti e dei prodotti più venduti, con esportazione CSV

## Avvio rapido

```sh
cargo run --release --bin fattura-desktop
```

L'eseguibile accetta queste opzioni.

```text
fattura-desktop [archivio.sqlite] [--sezione vendite] [--screenshot file.png]
```

## Compilazione

```sh
cargo build --workspace --release
```

Su Linux l'eseguibile è `target/release/fattura-desktop`. Su Windows serve la
toolchain Rust MSVC e l'eseguibile è `target/release/fattura-desktop.exe`.

### Pacchetti di release

[`scripts/release.sh`](scripts/release.sh) prepara in `dist/<versione>/` l'archivio
Linux (glibc 2.35), i pacchetti `.deb`, `.rpm` e `.pkg.tar.zst` (pacman), lo zip
Windows (cross-compilato con mingw) e `SHA256SUMS.txt`. Servono `cargo-zigbuild`,
`zig`, [`nfpm`](https://nfpm.goreleaser.com/), il target Rust `x86_64-pc-windows-gnu`
con `x86_64-w64-mingw32-gcc` e `zip`. Lo script cerca zig e nfpm anche in
`~/.cache/fattura-rs/strumenti`. La configurazione dei pacchetti è in
[`packaging/nfpm.yaml`](packaging/nfpm.yaml).

L'icona sorgente è in [`assets/icona.svg`](assets/icona.svg). Lo script
[`scripts/genera-icone.sh`](scripts/genera-icone.sh) rigenera il PNG e l'ICO.
Su Windows [`build.rs`](build.rs) incorpora l'icona nell'eseguibile. Su Linux,
questi comandi installano l'icona e la voce di menu.

```sh
install -Dm644 assets/icona.svg ~/.local/share/icons/hicolor/scalable/apps/fattura-rs.svg
install -Dm644 assets/fattura-rs.desktop ~/.local/share/applications/fattura-rs.desktop
```

## Importare un archivio Easyfatt

Per leggere i file `.eft` di Danea Easyfatt serve Firebird 2.5 Embedded, caricato
solo durante l'importazione. Su Linux lo script di preparazione scarica la
versione 2.5.9 nella cartella `~/.cache/fattura-rs/firebird25` per impostazione predefinita.

```sh
scripts/prepara-firebird25.sh
```

Su Windows, estrai il [pacchetto ufficiale Firebird 2.5.9 Embedded x64](https://github.com/FirebirdSQL/firebird/releases/download/R2_5_9/Firebird-2.5.9.27139-0_x64_embed.zip)
in una cartella `firebird25` accanto a `fattura-desktop.exe`, con `fbembed.dll`
direttamente al suo interno.

Dall'app usa **Impostazioni → Archivio → Importa da Easyfatt…**. Su Linux puoi
anche avviare l'importazione dalla radice del progetto con questo comando.

```sh
cargo run --release --bin fattura-desktop -- --importa-easyfatt "Archivio.eft" nuovo.sqlite \
    --firebird "${XDG_CACHE_HOME:-$HOME/.cache}/fattura-rs/firebird25"
```

L'importatore legge una copia temporanea del file `.eft` e scrive i dati in un
nuovo file SQLite o in un archivio vuoto. Il rapporto `nuovo.importazione.txt`
riporta gli avvisi, i dati importati e il confronto con i totali di Easyfatt.
L'opzione `--json tabelle.json` salva anche le tabelle lette. Il JSON può essere
usato come sorgente per rifare la conversione senza Firebird.

## Struttura del repository

| Percorso | Contenuto |
|---|---|
| [`Cargo.toml`](Cargo.toml) | Workspace Cargo e pacchetto desktop `fattura-desktop` |
| [`crates/fattura-core/`](crates/fattura-core/) | Modelli, calcoli, numerazione, scadenze, magazzino, FatturaPA e stampa HTML, senza dipendenze grafiche o di I/O |
| [`src/`](src/) | Interfaccia desktop egui/eframe e lettura degli archivi Easyfatt |
| [`src/pdf.rs`](src/pdf.rs) | Impaginazione A4 dei documenti in PDF (krilla, font Cantarell incorporato), a partire da `fattura_core::stampa::documento_stampa` |
| [`src/db.rs`](src/db.rs) | Implementazione SQLite del trait `Store`. Scrive i record registrati in `Archivio::modifiche` in una sola transazione |
| [`MECHANICS.md`](MECHANICS.md) | Regole di calcolo per tipi documento, sconti, Iva, scadenze e importazione |

Per una futura webapp si può riusare l'interfaccia egui con
`eframe::WebRunner` e un'implementazione web di `Store`, oppure usare
un'interfaccia separata con un'API JSON basata sui modelli serializzabili del nucleo.

## Test

```sh
cargo test --workspace
cargo test --workspace --release -- --ignored volume
```

Il secondo comando esegue la prova di carico con 5.000 clienti e 30.000 documenti.

## Formattazione e git hook

La configurazione di `rustfmt` è in [`rustfmt.toml`](rustfmt.toml).

```sh
cargo fmt --all
```

In [`.githooks/pre-commit`](.githooks/pre-commit) c'è un hook che blocca il commit se il codice
Rust non è formattato (`cargo fmt --all --check`). Scatta solo quando nel commit ci sono file
`.rs` o `rustfmt.toml`. Va attivato una volta per ogni clone:

```sh
git config core.hooksPath .githooks
```

Se il commit viene bloccato, lancia `cargo fmt --all` dalla radice, riaggiungi i file
con `git add` e ripeti il commit. Per saltare il controllo una volta, usa
`git commit --no-verify`.

## Licenza

Fattura RS è distribuito secondo la [GNU Affero General Public License](LICENSE),
versione 3 o, a tua scelta, qualsiasi versione successiva (`AGPL-3.0-or-later`).
