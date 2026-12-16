//! Stato dell'applicazione, barra di navigazione e salvataggio.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::db::SqliteStore;
use chrono::Datelike;
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, RichText, TextStyle};
use fattura_core::store::Store;
use fattura_core::{tipi::Area, Anagrafica, Archivio, Articolo, Documento, TipoDoc};

use crate::sistema;
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sezione {
    Home,
    Riepilogo,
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
            Sezione::Riepilogo => "Riepilogo",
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
            Sezione::Home | Sezione::Riepilogo => "🏠",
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
            .chain([Sezione::Riepilogo])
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
    pub filtro_tipo: Option<TipoDoc>,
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
    pub riepilogo_all_avvio: bool,
    // filtri e selezioni per le liste
    pub cerca: String,
    pub sel_anag: Option<u64>,
    pub sel_art: Option<u64>,
    pub sel_docs: Vec<u64>,
    pub tipo_vendite: TipoDoc,
    pub tipo_acquisti: TipoDoc,
    pub tipi_nascosti: BTreeSet<TipoDoc>,
    /// Errore di lettura della preferenza all'avvio: finché c'è, le spunte non vengono salvate
    /// per non sovrascrivere la scelta precedente con un insieme vuoto.
    pub tipi_nascosti_errore: Option<String>,
    pub mostra_tipi_nascosti: bool,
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
        let riepilogo_all_avvio = if screenshot.is_some() {
            false
        } else {
            match sistema::leggi_riepilogo_all_avvio(&sistema::cartella_dati()) {
                Ok(riepilogo) => riepilogo,
                Err(e) => {
                    messaggio = Some((format!("Impossibile leggere la vista iniziale: {e}"), true));
                    false
                }
            }
        };
        let (tipi_nascosti, tipi_nascosti_errore) = if screenshot.is_some() {
            (BTreeSet::new(), None)
        } else {
            match sistema::leggi_tipi_nascosti(&sistema::cartella_dati()) {
                Ok(tipi) => (tipi, None),
                Err(e) => {
                    let errore = format!("Impossibile leggere i tipi di documento nascosti: {e}");
                    messaggio = Some((errore.clone(), true));
                    (BTreeSet::new(), Some(errore))
                }
            }
        };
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
            } else if riepilogo_all_avvio {
                Sezione::Riepilogo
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
            riepilogo_all_avvio,
            cerca: String::new(),
            sel_anag: None,
            sel_art: None,
            sel_docs: Vec::new(),
            tipo_vendite: TipoDoc::I,
            tipo_acquisti: TipoDoc::H,
            tipi_nascosti,
            tipi_nascosti_errore,
            mostra_tipi_nascosti: false,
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

    pub fn imposta_riepilogo_all_avvio(&mut self, riepilogo: bool) {
        if self.screenshot.is_none() {
            if let Err(e) = sistema::salva_riepilogo_all_avvio(&sistema::cartella_dati(), riepilogo) {
                self.errore(format!("Impossibile salvare la vista iniziale: {e}"));
                return;
            }
        }
        self.riepilogo_all_avvio = riepilogo;
    }

    pub fn imposta_tipi_nascosti(&mut self, tipi: BTreeSet<TipoDoc>) {
        if self.tipi_nascosti_errore.is_some() {
            self.errore("La preferenza sui tipi nascosti non è stata letta: riprova o azzerala da Impostazioni.");
            return;
        }
        self.scrivi_tipi_nascosti(tipi);
    }

    /// Rilegge la preferenza dal disco dopo un errore all'avvio.
    pub fn rileggi_tipi_nascosti(&mut self) {
        match sistema::leggi_tipi_nascosti(&sistema::cartella_dati()) {
            Ok(tipi) => {
                self.tipi_nascosti = tipi;
                self.tipi_nascosti_errore = None;
                self.info("Tipi di documento nascosti letti.");
            }
            Err(e) => {
                let errore = format!("Impossibile leggere i tipi di documento nascosti: {e}");
                self.tipi_nascosti_errore = Some(errore.clone());
                self.errore(errore);
            }
        }
    }

    /// Azzeramento esplicito, chiesto dall'utente: sovrascrive la preferenza solo se è ancora
    /// illeggibile. Se nel frattempo è tornata leggibile la carica, senza cancellarla.
    pub fn azzera_tipi_nascosti(&mut self) {
        if let Ok(tipi) = sistema::leggi_tipi_nascosti(&sistema::cartella_dati()) {
            self.tipi_nascosti = tipi;
            self.tipi_nascosti_errore = None;
            self.info("La preferenza ora si legge: caricata senza azzerarla.");
            return;
        }
        if self.scrivi_tipi_nascosti(BTreeSet::new()) {
            self.tipi_nascosti_errore = None;
            self.info("Tipi di documento nascosti azzerati.");
        }
    }

    fn scrivi_tipi_nascosti(&mut self, tipi: BTreeSet<TipoDoc>) -> bool {
        if self.screenshot.is_none() {
            if let Err(e) = sistema::salva_tipi_nascosti(&sistema::cartella_dati(), &tipi) {
                self.errore(format!("Impossibile salvare i tipi di documento nascosti: {e}"));
                return false;
            }
        }
        self.tipi_nascosti = tipi;
        self.mostra_tipi_nascosti = false;
        true
    }

    pub fn archivio_disponibile(&self) -> bool {
        self.store.is_some() || self.screenshot.is_some()
    }

    /// Scrive le modifiche nell'archivio. In caso di errore le lascia da salvare.
    pub fn salva(&mut self) -> bool {
        match &self.store {
            Some(st) => {
                if let Err(e) = st.salva(&mut self.arc) {
                    self.errore(format!("Errore di salvataggio: {e}"));
                    return false;
                }
            }
            None if self.screenshot.is_some() => {}
            None => {
                self.errore("Impossibile salvare: nessun archivio aperto.");
                return false;
            }
        }
        true
    }

    pub fn info(&mut self, s: impl Into<String>) {
        self.messaggio = Some((s.into(), false));
    }

    pub fn errore(&mut self, s: impl Into<String>) {
        self.messaggio = Some((s.into(), true));
    }

    pub fn seleziona_archivio(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("Archivio", &["sqlite"]).pick_file() {
            self.apri_archivio(p);
        }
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
        if s == Sezione::Home {
            self.messaggio = None;
        }
        if self.sezione != s || s == Sezione::Home {
            self.sezione = s;
            self.cerca.clear();
            self.stato.ricerca_home = None;
            self.sel_docs.clear();
            self.mostra_tipi_nascosti = false;
        }
    }

    pub fn apri_documento(&mut self, d: Documento) {
        let sezione = if d.tipo.info().area == Area::Vendite {
            self.tipo_vendite = d.tipo;
            Sezione::Vendite
        } else {
            self.tipo_acquisti = d.tipo;
            Sezione::Acquisti
        };
        self.vai(sezione);
        if d.id != 0 && !self.tutti_anni {
            self.anno = d.data.year();
        }
        self.doc_ui = Default::default();
        self.editor = Editor::Documento(Box::new(d));
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        let chiaro = Color32::from_rgb(0xdc, 0xe7, 0xf6);
        ui.label(RichText::new("Fattura RS").heading().strong().color(Color32::WHITE));
        if !self.arc.azienda.nome.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.arc.azienda.nome).small().color(chiaro)).truncate())
                .on_hover_text(&self.arc.azienda.nome);
        }
        ui.add_space(10.0);
        let visuali = ui.visuals_mut();
        visuali.selection.bg_fill = chiaro;
        visuali.selection.stroke = egui::Stroke::new(1.0, chiaro);
        visuali.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x33, 0x50, 0x77);
        visuali.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, chiaro);
        visuali.widgets.active = visuali.widgets.hovered;
        for s in Sezione::ALL {
            let sel = self.sezione == s || (s == Sezione::Home && self.sezione == Sezione::Riepilogo);
            let colore = if sel { NAV_BG } else { chiaro };
            let txt = RichText::new(format!("{}   {}", s.icona(), s.nome())).color(colore);
            let r = ui.add_sized(
                [ui.available_width(), 36.0],
                egui::Button::selectable(sel, (if sel { txt.strong() } else { txt }, egui::Atom::grow()))
                    .corner_radius(6),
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
                ui.add_space(6.0);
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
                titolo_sezione(ui, "Conferma");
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
            titolo_sezione(ui, "Benvenuto");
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
                let [w, h] = img.resolution();
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in img.pixels() {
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
            .exact_size(202.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(NAV_BG)
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.nav(ui));
            });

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
                            if ui.button("✕").on_hover_text("Chiudi messaggio").clicked() {
                                self.messaggio = None;
                            }
                        }
                        None => {
                            ui.label(RichText::new("Pronto").color(GRIGIO));
                        }
                    }
                    if self.sezione != Sezione::Home {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let p = self
                                .percorso
                                .as_ref()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| {
                                    if self.screenshot.is_some() {
                                        "Archivio d'esempio (non salvato)".into()
                                    } else {
                                        "Nessun archivio aperto".into()
                                    }
                                });
                            ui.add(egui::Label::new(RichText::new(&p).small().color(GRIGIO)).truncate())
                                .on_hover_text(p);
                        });
                    }
                });
            });

        egui::CentralPanel::default_margins()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(0xf4, 0xf6, 0xf9))
                    .inner_margin(16),
            )
            .show(ui, |ui| match self.sezione {
                Sezione::Home => crate::ui_altro::home(self, ui),
                Sezione::Riepilogo => crate::ui_altro::riepilogo(self, ui),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn salvataggio_senza_archivio_ammesso_solo_per_screenshot() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx);
        let mut app = App::new(&cc, None, Some("non-salvato.png".into()), None);
        assert!(app.archivio_disponibile());
        assert!(app.salva());

        app.screenshot = None;
        assert!(!app.archivio_disponibile());
        assert!(!app.salva());
        assert!(matches!(&app.messaggio, Some((testo, true)) if testo.contains("nessun archivio aperto")));
    }
}

fn imposta_stile(ctx: &egui::Context) {
    let mut font = FontDefinitions::default();
    font.font_data.insert(
        "Cantarell".into(),
        Arc::new(FontData::from_static(crate::pdf::CANTARELL)),
    );
    font.font_data.insert(
        "Cantarell Bold".into(),
        Arc::new(FontData::from_static(crate::pdf::CANTARELL_GRASSETTO)),
    );
    let titoli = FontFamily::Name("Titoli".into());
    if let Some(proporzionali) = font.families.get_mut(&FontFamily::Proportional) {
        proporzionali.insert(0, "Cantarell".into());
        let mut famiglia_titoli = proporzionali.clone();
        famiglia_titoli.insert(0, "Cantarell Bold".into());
        font.families.insert(titoli.clone(), famiglia_titoli);
    }
    ctx.set_fonts(font);

    ctx.set_visuals(egui::Visuals::light());
    ctx.all_styles_mut(|s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(14.0)),
            (TextStyle::Body, FontId::proportional(16.0)),
            (TextStyle::Button, FontId::proportional(16.0)),
            (TextStyle::Heading, FontId::new(24.0, titoli.clone())),
            (TextStyle::Monospace, FontId::monospace(15.0)),
        ]
        .into();
        s.spacing.item_spacing = egui::vec2(10.0, 7.0);
        s.spacing.interact_size.y = 30.0;
        s.spacing.button_padding = egui::vec2(10.0, 5.0);
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 9.0;
        s.spacing.scroll.dormant_handle_opacity = 0.6;
        s.visuals.selection.bg_fill = Color32::from_rgb(0xc6, 0xda, 0xf3);
        s.visuals.selection.stroke = egui::Stroke::new(1.0, BLU);
        s.visuals.hyperlink_color = BLU;
        s.visuals.grid.striped = false;
        s.visuals.table.striped = false;
        s.visuals.extreme_bg_color = Color32::from_rgb(0xfc, 0xfd, 0xff);
        s.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(0xbf, 0xcb, 0xda));
        s.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, BLU);
        s.visuals.faint_bg_color = Color32::from_rgb(0xf1, 0xf5, 0xfa);
    });
}
