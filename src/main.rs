//! Gestionale di fatturazione - app desktop (Linux e Windows) con eframe/egui.
//! Tutta la logica sta nel crate `fattura-core`; qui c'è solo l'interfaccia.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod db;
mod easyfatt;
mod pdf;
mod sistema;
mod ui_altro;
mod ui_anag;
mod ui_art;
mod ui_doc;
mod ui_import;
mod widgets;

use std::path::PathBuf;

const NOME_CON_VERSIONE: &str = concat!("Fattura RS ", env!("CARGO_PKG_VERSION"));
const DIMENSIONI_MINIME: [f32; 2] = [960.0, 600.0];

fn adatta_finestra(cc: &eframe::CreationContext<'_>) {
    let Some(finestra) = cc.winit_window() else { return };
    let Some(monitor) = finestra
        .current_monitor()
        .or_else(|| finestra.primary_monitor())
        .or_else(|| finestra.available_monitors().next())
    else {
        return;
    };

    let scala = monitor.scale_factor();
    let mut limite = monitor.size();
    // Lascia spazio alle decorazioni della finestra e alla barra di sistema.
    limite.width = limite.width.saturating_sub((32.0 * scala).ceil() as u32).max(1);
    limite.height = limite.height.saturating_sub((80.0 * scala).ceil() as u32).max(1);

    let mut minimo = limite;
    minimo.width = minimo
        .width
        .min((f64::from(DIMENSIONI_MINIME[0]) * scala).round() as u32);
    minimo.height = minimo
        .height
        .min((f64::from(DIMENSIONI_MINIME[1]) * scala).round() as u32);
    finestra.set_min_inner_size(Some(minimo));

    let attuale = finestra.inner_size();
    limite.width = limite.width.min(attuale.width);
    limite.height = limite.height.min(attuale.height);
    if limite != attuale {
        let _ = finestra.request_inner_size(limite);
    }
}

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
        .with_inner_size([1600.0, 1000.0])
        .with_clamp_size_to_monitor_size(true)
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
        Box::new(move |cc| {
            adatta_finestra(cc);
            Ok(Box::new(app::App::new(cc, archivio, screenshot, sezione)))
        }),
    )
}
