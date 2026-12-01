//! Stato dell'applicazione, barra di navigazione e salvataggio.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::db::SqliteStore;
use egui::{Color32, RichText};
use fattura_core::store::Store;
use fattura_core::{Anagrafica, Archivio, Articolo, Documento, TipoDoc};

use crate::sistema;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sezione {
    Home,
    Clienti,
    Fornitori,
    Prodotti,
    Magazzino,
    Vendite,
    Acquisti,
    Scadenze,
    PrimaNota,
    Analisi,
    Impostazioni,
}

impl Sezione {
    pub const ALL: [Sezione; 11] = [
        Sezione::Home,
        Sezione::Clienti,
        Sezione::Fornitori,
        Sezione::Prodotti,
        Sezione::Magazzino,
        Sezione::Vendite,
        Sezione::Acquisti,
        Sezione::Scadenze,
        Sezione::PrimaNota,
        Sezione::Analisi,
        Sezione::Impostazioni,
    ];
    pub fn nome(self) -> &'static str {
        match self {
            Sezione::Home => "Home",
            Sezione::Clienti => "Clienti",
            Sezione::Fornitori => "Fornitori",
            Sezione::Prodotti => "Prodotti",
            Sezione::Magazzino => "Magazzino",
            Sezione::Vendite => "Vendite",
            Sezione::Acquisti => "Acquisti",
            Sezione::Scadenze => "Pagamenti",
            Sezione::PrimaNota => "Prima nota",
            Sezione::Analisi => "Analisi",
            Sezione::Impostazioni => "Impostazioni",
        }
    }
    pub fn icona(self) -> &'static str {
        match self {
            Sezione::Home => "🏠",
            Sezione::Clienti => "👤",
            Sezione::Fornitori => "🚚",
            Sezione::Prodotti => "📦",
            Sezione::Magazzino => "🏬",
            Sezione::Vendite => "🗋",
            Sezione::Acquisti => "📋",
            Sezione::Scadenze => "📅",
            Sezione::PrimaNota => "💶",
            Sezione::Analisi => "📊",
            Sezione::Impostazioni => "⚙",
        }
    }
    fn da_nome(s: &str) -> Option<Sezione> {
        Self::ALL
            .into_iter()
            .find(|x| x.nome().eq_ignore_ascii_case(s) || format!("{:?}", x).eq_ignore_ascii_case(s))
    }
}

pub enum Editor {
    Nessuno,
    Anagrafica(Box<Anagrafica>),
    StoricoCliente(StoricoCliente),
    Articolo(Box<Articolo>),
    Documento(Box<Documento>),
}

pub struct StoricoCliente {
    pub id: u64,
    pub scheda: Option<Box<Anagrafica>>,
}

pub struct App {
    pub arc: Archivio,
    pub store: Option<SqliteStore>,
    pub percorso: Option<PathBuf>,
    pub sezione: Sezione,
    pub editor: Editor,
    pub messaggio: Option<(String, bool)>,
    pub conferma: Option<(String, Azione)>,
    pub primo_avvio: bool,
    // filtri e selezioni per le liste
    pub cerca: String,
    pub sel_anag: Option<u64>,
    pub sel_art: Option<u64>,
    pub sel_docs: Vec<u64>,
    pub tipo_vendite: TipoDoc,
    pub tipo_acquisti: TipoDoc,
    pub anno: i32,
    pub tutti_anni: bool,
    pub filtro_scad: u8,
    pub stato: crate::ui_altro::StatoAltro,
    pub doc_ui: crate::ui_doc::StatoDoc,
    pub import: crate::ui_import::StatoImport,
    // modalità screenshot
    screenshot: Option<PathBuf>,
    frame: u32,
    shot_done: Arc<Mutex<Option<Result<(), String>>>>,
    shot_requested: bool,
}

pub enum Azione {
    EliminaAnagrafica(u64),
    EliminaArticolo(u64),
    EliminaDocumenti(Vec<u64>),
}

fn oggi() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

impl App {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        percorso: Option<PathBuf>,
        screenshot: Option<PathBuf>,
        sezione: Option<String>,
    ) -> Self {
        imposta_stile(&cc.egui_ctx);
        let mut primo_avvio = false;
        let mut messaggio = None;
        let (arc, store, percorso): (Archivio, Option<SqliteStore>, Option<PathBuf>) =
            if screenshot.is_some() && percorso.is_none() {
                // Le prove automatiche usano un archivio d'esempio in memoria: i dati veri non vengono toccati.
                (fattura_core::esempio::archivio_esempio(oggi()), None, None)
            } else {
                let p = percorso
                    .or_else(sistema::ultimo_archivio)
                    .unwrap_or_else(sistema::archivio_predefinito);
                if p.exists() {
                    match crate::db::apri_archivio(&p) {
                        Ok((a, st)) => {
                            let path = st.path.clone();
                            (a, Some(st), Some(path))
                        }
                        Err(e) => {
                            messaggio = Some((format!("Impossibile aprire {}: {e}", p.display()), true));
                            (Archivio::default(), None, None)
                        }
                    }
                } else {
                    primo_avvio = true;
                    (Archivio::default(), None, Some(p))
                }
            };
        if let Some(p) = &percorso {
            sistema::ricorda_archivio(p);
        }
        let apri_doc = sezione.as_deref() == Some("documento");
        let sezione = sezione
            .as_deref()
            .and_then(Sezione::da_nome)
            .unwrap_or(if screenshot.is_some() {
                Sezione::Vendite
            } else {
                Sezione::Home
            });
        let editor = if apri_doc {
            arc.documenti
                .iter()
                .find(|d| d.tipo == TipoDoc::I)
                .cloned()
                .map(|d| Editor::Documento(Box::new(d)))
                .unwrap_or(Editor::Nessuno)
        } else {
            Editor::Nessuno
        };
        Self {
            arc,
            store,
            percorso,
            sezione,
            editor,
            messaggio,
            conferma: None,
            primo_avvio,
            cerca: String::new(),
            sel_anag: None,
            sel_art: None,
            sel_docs: Vec::new(),
            tipo_vendite: TipoDoc::I,
            tipo_acquisti: TipoDoc::H,
            anno: chrono::Datelike::year(&oggi()),
            tutti_anni: screenshot.is_some(),
            filtro_scad: 0,
            stato: Default::default(),
            doc_ui: Default::default(),
            import: Default::default(),
            screenshot,
            frame: 0,
            shot_done: Arc::new(Mutex::new(None)),
            shot_requested: false,
        }
    }

    pub fn oggi(&self) -> chrono::NaiveDate {
        oggi()
    }

    /// Salva l'archivio dopo ogni modifica confermata.
    pub fn salva(&mut self) {
        if let Some(st) = &self.store {
            if let Err(e) = st.salva(&mut self.arc) {
                self.messaggio = Some((format!("Errore di salvataggio: {e}"), true));
            }
        }
    }

    pub fn info(&mut self, s: impl Into<String>) {
        self.messaggio = Some((s.into(), false));
    }

    pub fn errore(&mut self, s: impl Into<String>) {
        self.messaggio = Some((s.into(), true));
    }

    pub fn apri_archivio(&mut self, p: PathBuf) {
        match crate::db::apri_archivio(&p) {
            Ok((a, st)) => {
                self.arc = a;
                let path = st.path.clone();
                self.store = Some(st);
                sistema::ricorda_archivio(&path);
                self.percorso = Some(path);
                self.editor = Editor::Nessuno;
                self.info("Archivio aperto");
            }
            Err(e) => self.errore(e),
        }
    }

    pub fn nuovo_archivio(&mut self, p: PathBuf, esempio: bool) {
        let p = if p.extension().is_none() {
            p.with_extension("sqlite")
        } else {
            p
        };
        match SqliteStore::apri(&p) {
            Ok(st) if st.inizializzato() => {
                self.errore(format!(
                    "{} contiene già un archivio: scegli un nome nuovo oppure usa \"Apri archivio\"",
                    p.display()
                ));
            }
            Ok(st) => {
                self.arc = if esempio {
                    fattura_core::esempio::archivio_esempio(oggi())
                } else {
                    Archivio::default()
                };
                self.arc.modifiche.tutto = true;
                self.store = Some(st);
                sistema::ricorda_archivio(&p);
                self.percorso = Some(p);
                self.editor = Editor::Nessuno;
                self.salva();
            }
            Err(e) => self.errore(e),
        }
    }

    pub fn vai(&mut self, s: Sezione) {
        if self.sezione != s {
            self.sezione = s;
            self.cerca.clear();
            self.sel_docs.clear();
        }
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(10.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Fattura RS").size(18.0).strong().color(Color32::WHITE));
            ui.label(
                RichText::new(&self.arc.azienda.nome)
                    .size(11.0)
                    .color(Color32::from_rgb(0xb8, 0xc8, 0xe0)),
            );
        });
        ui.add_space(12.0);
        for s in Sezione::ALL {
            let sel = self.sezione == s;
            let fill = if sel { ARANCIO } else { Color32::TRANSPARENT };
            let txt = RichText::new(format!("  {}   {}", s.icona(), s.nome()))
                .size(15.0)
                .color(Color32::WHITE);
            let r = ui.add_sized(
                [ui.available_width(), 34.0],
                egui::Button::new(txt)
                    .fill(fill)
                    .frame(sel)
                    .stroke(egui::Stroke::NONE)
                    .corner_radius(3),
            );
            if r.clicked() {
                if matches!(self.editor, Editor::Nessuno) {
                    self.vai(s);
                } else if matches!(self.editor, Editor::StoricoCliente(_)) {
                    self.errore("Premi Indietro per chiudere lo storico prima di cambiare sezione");
                } else {
                    self.errore("Chiudi la scheda aperta (Salva o Annulla) prima di cambiare sezione");
                }
            }
            if matches!(s, Sezione::Magazzino | Sezione::Acquisti | Sezione::Analisi) {
                ui.add_space(8.0);
            }
        }
    }

    fn conferme(&mut self, ctx: &egui::Context) {
        let mut chiudi = false;
        let mut esegui = false;
        if let Some((testo, _)) = &self.conferma {
            let testo = testo.clone();
            egui::Modal::new(egui::Id::unique("conferma")).show(ctx, |ui| {
                ui.set_width(360.0);
                ui.label(RichText::new("Conferma").strong().size(16.0));
                ui.add_space(6.0);
                ui.label(testo);
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if pulsante_primario(ui, "Sì, procedi") {
                        esegui = true;
                    }
                    if pulsante(ui, "Annulla") {
                        chiudi = true;
                    }
                });
            });
        }
        if esegui {
            if let Some((_, az)) = self.conferma.take() {
                match az {
                    Azione::EliminaAnagrafica(id) => {
                        self.arc.elimina_anagrafica(id);
                        self.sel_anag = None;
                    }
                    Azione::EliminaArticolo(id) => {
                        self.arc.elimina_articolo(id);
                        self.sel_art = None;
                    }
                    Azione::EliminaDocumenti(ids) => {
                        for id in ids {
                            self.arc.elimina_documento(id);
                        }
                        self.sel_docs.clear();
                    }
                }
                self.salva();
            }
        }
        if chiudi {
            self.conferma = None;
        }
    }

    fn primo_avvio_ui(&mut self, ctx: &egui::Context) {
        if !self.primo_avvio {
            return;
        }
        let mut scelta: Option<bool> = None;
        egui::Modal::new(egui::Id::unique("primo")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new("Benvenuto").strong().size(18.0).color(BLU));
            ui.add_space(6.0);
            ui.label("Non è stato trovato un archivio. Puoi iniziare con un archivio vuoto per la tua azienda, oppure provare il programma con un archivio d'esempio con dati inventati.");
            if let Some(p) = &self.percorso {
                ui.label(RichText::new(format!("L'archivio verrà salvato in: {}", p.display())).small().color(GRIGIO));
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if pulsante_primario(ui, "Archivio vuoto") {
                    scelta = Some(false);
                }
                if pulsante(ui, "Archivio d'esempio") {
                    scelta = Some(true);
                }
            });
        });
        if let Some(es) = scelta {
            self.primo_avvio = false;
            let p = self.percorso.clone().unwrap_or_else(sistema::archivio_predefinito);
            self.nuovo_archivio(p, es);
            if !es {
                self.vai(Sezione::Impostazioni);
                self.info("Inserisci i dati della tua azienda");
            }
        }
    }

    fn screenshot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else { return };
        self.frame += 1;
        ctx.request_repaint();
        if self.frame >= 120 && !self.shot_requested {
            self.shot_requested = true;
            let done = self.shot_done.clone();
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |img| {
                let [w, h] = img.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    buf.extend_from_slice(&p.to_srgba_unmultiplied());
                }
                let r = image::save_buffer(&path, &buf, w as u32, h as u32, image::ExtendedColorType::Rgba8)
                    .map_err(|e| e.to_string());
                *done.lock().unwrap() = Some(r);
                ctx2.request_repaint();
            });
        }
        let done = self.shot_done.lock().unwrap().take();
        if let Some(r) = done {
            if let Err(e) = r {
                eprintln!("Screenshot non salvato: {e}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if self.frame > 2000 {
            eprintln!("Screenshot non ricevuto");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.screenshot_tick(&ctx);
        if self.screenshot.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }

        egui::Panel::left("nav")
            .exact_size(190.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(NAV_BG)
                    .inner_margin(egui::Margin::symmetric(8, 4)),
            )
            .show(ui, |ui| self.nav(ui));

        egui::Panel::bottom("stato")
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0xee, 0xf1, 0xf5))
                    .inner_margin(egui::Margin::symmetric(10, 4)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    match &self.messaggio {
                        Some((m, err)) => {
                            ui.label(RichText::new(m).color(if *err { ROSSO } else { VERDE }));
                            if ui.small_button("✕").clicked() {
                                self.messaggio = None;
                            }
                        }
                        None => {
                            ui.label(RichText::new("Pronto").color(GRIGIO));
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let p = self
                            .percorso
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| "archivio d'esempio (non salvato)".into());
                        ui.label(RichText::new(format!("Database SQLite: {p}")).small().color(GRIGIO));
                    });
                });
            });

        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0xf4, 0xf6, 0xf9))
                    .inner_margin(12),
            )
            .show(ui, |ui| match self.sezione {
                Sezione::Home => crate::ui_altro::home(self, ui),
                Sezione::Clienti => crate::ui_anag::sezione(self, ui, true),
                Sezione::Fornitori => crate::ui_anag::sezione(self, ui, false),
                Sezione::Prodotti => crate::ui_art::sezione(self, ui),
                Sezione::Magazzino => crate::ui_altro::magazzino(self, ui),
                Sezione::Vendite => crate::ui_doc::sezione(self, ui, true),
                Sezione::Acquisti => crate::ui_doc::sezione(self, ui, false),
                Sezione::Scadenze => crate::ui_altro::scadenze(self, ui),
                Sezione::PrimaNota => crate::ui_altro::prima_nota(self, ui),
                Sezione::Analisi => crate::ui_altro::analisi(self, ui),
                Sezione::Impostazioni => crate::ui_altro::impostazioni(self, ui),
            });

        self.conferme(&ctx);
        self.primo_avvio_ui(&ctx);
        crate::ui_import::finestra(self, &ctx);
    }
}

fn imposta_stile(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::light());
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 4.0);
        s.visuals.selection.bg_fill = Color32::from_rgb(0xc6, 0xda, 0xf3);
        s.visuals.selection.stroke = egui::Stroke::new(1.0, BLU);
        s.visuals.hyperlink_color = BLU;
        s.visuals.striped = false;
        s.visuals.extreme_bg_color = Color32::from_rgb(0xfc, 0xfd, 0xff);
        s.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(0xbf, 0xcb, 0xda));
        s.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, BLU);
        s.visuals.faint_bg_color = Color32::from_rgb(0xf1, 0xf5, 0xfa);
        for (_, f) in s.text_styles.iter_mut() {
            f.size *= 1.05;
        }
    });
}
