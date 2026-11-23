# Fattura RS

Gestionale di fatturazione scritto in Rust, per Linux e Windows, con la struttura
pronta per diventare anche una webapp.

## Cosa fa

- Clienti e fornitori, prodotti con 3 listini, costo, scorta minima
- Documenti di vendita: preventivi, ordini, rapporti di intervento, DDT, pro-forma,
  avvisi di parcella, fatture, fatture accompagnatorie, parcelle, note d'accredito/addebito,
  autofatture, vendite al banco, ricevute fiscali
- Documenti d'acquisto: ordini fornitore, arrivi merce, fatture e note d'accredito fornitore
- Trasformazione di documenti (preventivo → ordine → DDT → fattura differita, fattura → nota d'accredito)
- Sconti a cascata (es. 10+5%), riepilogo Iva per aliquota, ritenuta d'acconto, cassa previdenziale,
  bollo virtuale, spese
- Scadenze automatiche secondo il pagamento, scadenziario incassi/pagamenti, prima nota con saldi
- Magazzino: giacenze, impegni, movimenti manuali
- Stampa (pagina HTML da stampare o salvare in PDF dal browser) e fattura elettronica XML (FPR12/FPA12)
- Analisi: fatturato mensile, migliori clienti, prodotti più venduti; esportazione CSV

## Compilare

    cargo build --release

Su Windows serve la toolchain Rust MSVC; l'eseguibile è `target/release/fattura-desktop.exe`.
Su Linux `target/release/fattura-desktop`.

L'icona sta in `assets/icona.svg` (sorgente); `icona.png` e `icona.ico` ne sono ricavate
(`magick -background none icona.svg -define icon:auto-resize=256,64,48,32,24,16 icona.ico`).
Su Windows l'icona è incorporata nell'`.exe` da `build.rs`. Su Linux, per averla nel menu:

    install -Dm644 assets/icona.svg ~/.local/share/icons/hicolor/scalable/apps/fattura-rs.svg
    install -Dm644 assets/fattura-rs.desktop ~/.local/share/applications/fattura-rs.desktop

Opzioni: `fattura-desktop [archivio.sqlite] [--sezione vendite] [--screenshot file.png]`.

## Importare un archivio Easyfatt

Gli archivi di Danea Easyfatt (`.eft`) sono database Firebird 2.5: per leggerli serve la libreria
embedded di Firebird 2.5, che si usa solo durante l'importazione.

    scripts/prepara-firebird25.sh            # una volta: scarica Firebird 2.5.9 in ~/.cache/fattura-rs/firebird25

Poi dall'app: Impostazioni → Archivio → "Importa da Easyfatt...", oppure da riga di comando:

    fattura-desktop --importa-easyfatt "Archivio.eft" nuovo.sqlite --firebird ~/.cache/fattura-rs/firebird25

Il file `.eft` non viene modificato (si legge da una copia temporanea). La destinazione è un file
nuovo oppure un archivio vuoto creato dall'app (Impostazioni → "Nuovo archivio vuoto"); un archivio
che contiene già dati viene rifiutato. Accanto all'archivio viene scritto `nuovo.importazione.txt` con quello che è stato
importato, gli avvisi e il confronto dei totali con quelli salvati da Easyfatt. Con `--json tabelle.json`
si salvano anche le tabelle lette (si possono poi usare al posto del `.eft`, senza Firebird).
Su Windows Firebird 2.5 embedded (x64) è già nel repository, in `windows/firebird25/`
(file ufficiali non modificati, con licenze e provenienza in `LEGGIMI.txt`): per distribuire il
programma si copia quella cartella accanto a `fattura-desktop.exe`, e il pulsante di importazione
la trova da solo.

## Struttura (pensata per il web)

- `crates/fattura-core`: modelli, calcoli, numerazione, scadenze, magazzino, fattura elettronica, stampa HTML.
  Nessuna dipendenza grafica; salvataggio dietro il trait `Store`, con l'elenco dei record cambiati (`Archivio::modifiche`).
- `src/db.rs`: database SQLite (file `.sqlite`, incluso nel programma, nessun server). Tabelle anagrafiche, articoli,
  documenti, documenti_righe, documenti_scadenze, movimenti_magazzino, prima_nota, config, con indici.
  Ogni salvataggio scrive solo i record cambiati in una transazione. Prova di carico
  (`cargo test --release -- --ignored volume`): 5.000 clienti e 30.000 documenti, apertura ~0,3 s,
  salvataggio di una modifica < 1 ms.
- `src/`: interfaccia desktop eframe/egui.

Per la webapp ci sono due strade:
1. la stessa interfaccia egui compilata per `wasm32-unknown-unknown` con `eframe::WebRunner`
   e uno `Store` che salva su un server o nello storage del browser;
2. un server HTTP (es. axum) che espone l'`Archivio` come API JSON e un front-end web separato:
   tutti i modelli sono già serializzabili.

Le regole di calcolo sono documentate in `MECHANICS.md`.

## Licenza

Fattura RS è distribuito secondo la [GNU Affero General Public License](../LICENSE),
versione 3 o, a tua scelta, qualsiasi versione successiva (`AGPL-3.0-or-later`).
