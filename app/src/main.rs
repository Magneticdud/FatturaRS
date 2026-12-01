//! Gestionale di fatturazione - app desktop (Linux e Windows) con eframe/egui.
//! Tutta la logica sta nel crate `fattura-core`; qui c'è solo l'interfaccia.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod db;
mod easyfatt;
mod sistema;
mod ui_altro;
mod ui_anag;
mod ui_art;
mod ui_doc;
mod ui_import;
mod widgets;

use std::path::PathBuf;

const NOME_CON_VERSIONE: &str = concat!("Fattura RS ", env!("CARGO_PKG_VERSION"));

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--importa-easyfatt") {
        // importazione da riga di comando, senza finestra
        let codice = match easyfatt::opzioni(&args[i + 1..]).and_then(|o| match easyfatt::prepara_ambiente(&o)? {
            Some(c) => Ok(c),
            None => easyfatt::esegui(&o).map(|_| 0),
        }) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Errore: {e}");
                1
            }
        };
        std::process::exit(codice);
    }
    let mut screenshot: Option<PathBuf> = None;
    let mut archivio: Option<PathBuf> = None;
    let mut sezione: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" if i + 1 < args.len() => {
                screenshot = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--sezione" if i + 1 < args.len() => {
                sezione = Some(args[i + 1].clone());
                i += 1;
            }
            "--help" | "-h" => {
                println!("Uso: fattura-desktop [archivio.sqlite] [--screenshot file.png] [--sezione home|vendite|clienti|prodotti|...]");
                println!("     fattura-desktop --importa-easyfatt archivio.eft nuovo.sqlite --firebird <cartella Firebird 2.5> [--json tabelle.json]");
                println!("     fattura-desktop --version");
                return Ok(());
            }
            "--version" | "-V" => {
                println!("{NOME_CON_VERSIONE}");
                return Ok(());
            }
            s if !s.starts_with("--") => archivio = Some(PathBuf::from(s)),
            _ => {}
        }
        i += 1;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(NOME_CON_VERSIONE)
        .with_inner_size([1366.0, 820.0])
        .with_min_inner_size([960.0, 600.0])
        .with_app_id("fattura-rs");
    // icona della finestra (barra del titolo, barra delle applicazioni)
    if let Ok(icona) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icona.png")) {
        viewport = viewport.with_icon(icona);
    }
    let mut options = eframe::NativeOptions::default();
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
        options.run_and_return = true;
    }
    options.viewport = viewport;

    eframe::run_native(
        "fattura-rs",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, archivio, screenshot, sezione)))),
    )
}
