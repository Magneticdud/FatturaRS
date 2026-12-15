//! Documenti di vendita e d'acquisto: elenco per tipo, scheda con righe, totali,
//! scadenze, trasporto; stampa, fattura elettronica e conversione tra documenti.

use chrono::Datelike;
use egui::{Color32, RichText, Ui};
use fattura_core::calc::{importo_ivato_riga, importo_riga, parse_sconti};
use fattura_core::tipi::Area;
use fattura_core::{Documento, RiferimentoFe, RigaDoc, StatoOrdine, TipoDoc, TipoRiferimentoFe};

use crate::app::{App, Azione, Editor, Sezione, StoricoCliente};
use crate::widgets::*;

#[derive(Default)]
pub struct StatoDoc {
    pub tab: u8,
    pub cerca_cliente: String,
    pub cerca_prodotto: String,
    pub riga_sel: Option<usize>,
    pub storico_cliente: Option<StoricoCliente>,
    mostra_totali: bool,
}

pub fn corrisponde_ricerca(d: &Documento, cerca: &str) -> bool {
    contiene(
        &format!("{} {} {}", d.numero_completo(), d.cliente.denominazione, d.note),
        cerca,
    )
}

pub fn sezione(app: &mut App, ui: &mut Ui, vendite: bool) {
    if let Editor::Documento(_) = &app.editor {
        scheda_documento(app, ui);
        return;
    }
    let titolo = if vendite { "Vendite" } else { "Acquisti" };
    let tipi_area = if vendite {
        TipoDoc::VENDITE.as_slice()
    } else {
        TipoDoc::ACQUISTI.as_slice()
    };
    if tipi_area.iter().any(|t| app.tipi_nascosti.contains(t)) {
        ui.checkbox(&mut app.mostra_tipi_nascosti, "Mostra tipi nascosti");
    }
    let tipi: Vec<_> = tipi_area
        .iter()
        .copied()
        .filter(|t| app.mostra_tipi_nascosti || !app.tipi_nascosti.contains(t))
        .collect();
    let Some(&primo) = tipi.first() else {
        app.sel_docs.clear();
        titolo_sezione(ui, titolo);
        ui.label("Tutti i tipi di documento di questa sezione sono nascosti.");
        return;
    };
    let selezionato = if vendite { app.tipo_vendite } else { app.tipo_acquisti };
    let tipo = if tipi.contains(&selezionato) {
        selezionato
    } else {
        primo
    };

    let mut scelto = tipo;
    let compatto = ui.available_width() < 920.0;
    if compatto {
        ui.horizontal_wrapped(|ui| {
            titolo_sezione(ui, titolo);
            egui::ComboBox::from_id_salt("tipo_doc")
                .selected_text(tipo.info().plurale)
                .show_ui(ui, |ui| {
                    for t in &tipi {
                        ui.selectable_value(&mut scelto, *t, t.info().plurale);
                    }
                });
        });
    } else {
        egui::Panel::left(if vendite { "tipi_v" } else { "tipi_a" })
            .exact_size(264.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xc8, 0xd3, 0xe0)))
                    .inner_margin(8)
                    .outer_margin(egui::Margin {
                        right: 12,
                        ..Default::default()
                    })
                    .corner_radius(6),
            )
            .show(ui, |ui| {
                ui.label(RichText::new("Tipi di documento").strong().color(BLU));
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for t in &tipi {
                        let n = app
                            .arc
                            .documenti
                            .iter()
                            .filter(|d| d.tipo == *t && (app.tutti_anni || d.data.year() == app.anno))
                            .count();
                        if ui
                            .add_sized(
                                [ui.available_width(), 32.0],
                                egui::Button::selectable(
                                    tipo == *t,
                                    (
                                        t.info().plurale,
                                        egui::Atom::grow(),
                                        RichText::new(n.to_string()).small(),
                                    ),
                                ),
                            )
                            .clicked()
                        {
                            scelto = *t;
                        }
                    }
                });
            });
    }
    if scelto != selezionato {
        if vendite {
            app.tipo_vendite = scelto;
        } else {
            app.tipo_acquisti = scelto;
        }
        app.sel_docs.clear();
    }
    let tipo = scelto;
    let visibile = !app.tipi_nascosti.contains(&tipo);
    let puo_creare = app.archivio_disponibile() && visibile;
    if !compatto {
        titolo_sezione(ui, tipo.info().plurale);
    }

    ui.horizontal_wrapped(|ui| {
        if puo_creare && pulsante_primario(ui, "+ Nuovo") {
            let d = app.arc.nuovo_documento(tipo, app.oggi());
            app.apri_documento(d);
        }
        let sel: Vec<Documento> = app
            .sel_docs
            .iter()
            .filter_map(|id| app.arc.documento(*id).cloned())
            .collect();
        let uno = sel.len() == 1;
        ui.add_enabled_ui(uno, |ui| {
            if pulsante(ui, "✏ Modifica") {
                app.doc_ui = StatoDoc::default();
                app.editor = Editor::Documento(Box::new(sel[0].clone()));
            }
            if puo_creare && pulsante(ui, "🗐 Duplica") {
                let mut d = sel[0].clone();
                d.id = 0;
                d.data = app.oggi();
                d.numero = app.arc.prossimo_numero(d.tipo, d.data.year(), &d.sezionale, 0);
                d.incluso_in = None;
                d.origine.clear();
                d.riepilogo_fissato.clear();
                d.scadenze.clear();
                d.stato_ordine = StatoOrdine::default();
                d.data_consegna = None;
                for r in &mut d.righe {
                    r.gia_movimentata = false;
                }
                app.arc.ricalcola_scadenze(&mut d);
                app.doc_ui = StatoDoc::default();
                app.editor = Editor::Documento(Box::new(d));
            }
            if pulsante(ui, "🖶 Stampa") {
                stampa(app, &sel[0]);
            }
        });
        ui.add_enabled_ui(!sel.is_empty(), |ui| {
            if ui
                .button("📄 PDF")
                .on_hover_text("Esporta in PDF i documenti selezionati")
                .clicked()
            {
                esporta_pdf(app, &sel);
            }
        });
        ui.add_enabled_ui(uno, |ui| {
            if tipo.is_fattura_elettronica() && pulsante(ui, "Crea XML") {
                esporta_xml(app, &sel[0]);
            }
        });
        ui.add_enabled_ui(!sel.is_empty(), |ui| {
            if pulsante(ui, "🗑 Elimina") {
                let ids: Vec<u64> = sel.iter().map(|d| d.id).collect();
                app.conferma = Some((
                    format!("Eliminare {} documento/i selezionato/i?", ids.len()),
                    Azione::EliminaDocumenti(ids),
                ));
            }
        });
        ui.add_enabled_ui(!sel.is_empty() && app.archivio_disponibile(), |ui| {
            let incl: Vec<_> = tipo
                .info()
                .includibile_in
                .iter()
                .copied()
                .filter(|t| !app.tipi_nascosti.contains(t))
                .collect();
            if !incl.is_empty() {
                ui.menu_button("Trasforma", |ui| {
                    for t in incl {
                        if ui.button(t.info().nome).clicked() {
                            let ids: Vec<u64> = sel.iter().map(|d| d.id).collect();
                            let today = app.oggi();
                            match app.arc.includi_in(&ids, t, today) {
                                Ok(id) => {
                                    app.salva();
                                    let d = app.arc.documento(id).cloned().unwrap();
                                    app.info(format!("Creato: {}", d.titolo()));
                                    app.doc_ui = StatoDoc::default();
                                    if d.tipo.info().area == Area::Vendite {
                                        app.tipo_vendite = d.tipo;
                                    } else {
                                        app.tipo_acquisti = d.tipo;
                                    }
                                    app.sel_docs = vec![id];
                                    app.editor = Editor::Documento(Box::new(d));
                                }
                                Err(e) => app.errore(e),
                            }
                            ui.close();
                        }
                    }
                });
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut app.tutti_anni, "Tutti gli anni");
        ui.add_enabled_ui(!app.tutti_anni, |ui| {
            ui.label("Anno");
            ui.add(egui::DragValue::new(&mut app.anno).range(2000..=2100));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.cerca)
                    .hint_text("🔍 Cerca cliente, numero...")
                    .desired_width(220.0),
            );
        });
    });
    ui.add_space(4.0);

    let mut elenco: Vec<&Documento> = app
        .arc
        .documenti
        .iter()
        .filter(|d| d.tipo == tipo && (app.tutti_anni || d.data.year() == app.anno))
        .filter(|d| corrisponde_ricerca(d, &app.cerca))
        .collect();
    elenco.sort_by(|a, b| b.data.cmp(&a.data).then(b.numero.cmp(&a.numero)));
    let righe: Vec<(Documento, fattura_core::calc::Totali, String)> = elenco
        .into_iter()
        .map(|d| {
            let t = app.arc.totali(d);
            let stato = stato_doc(app, d);
            (d.clone(), t, stato)
        })
        .collect();
    let mut apri: Option<Documento> = None;
    let mut tot_imp = 0.0;
    let mut tot_doc = 0.0;
    ui.vertical(|ui| {
        scheda(ui, |ui| {
            let h = ui.available_height() - 36.0;
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .max_height(h)
                .show(ui, |ui| {
                    egui::Grid::new("docs")
                        .striped(true)
                        .num_columns(7)
                        .min_col_width(60.0)
                        .show(ui, |ui| {
                            for h in [
                                "Numero",
                                "Data",
                                if vendite { "Cliente" } else { "Fornitore" },
                                "Città",
                                "Imponibile",
                                "Totale",
                                "Stato",
                            ] {
                                ui.label(RichText::new(h).strong().color(BLU));
                            }
                            ui.end_row();
                            for (d, t, stato) in &righe {
                                let sel = app.sel_docs.contains(&d.id);
                                let r = ui.selectable_label(sel, RichText::new(d.numero_completo()).strong());
                                ui.label(data_it(d.data));
                                let r2 = ui.selectable_label(sel, &d.cliente.denominazione);
                                ui.label(&d.cliente.citta);
                                ui.label(euro(t.tot_netto));
                                ui.label(RichText::new(euro(t.tot_doc)).strong());
                                let col = if stato.starts_with("Pagat")
                                    || stato.starts_with("Evas")
                                    || stato.starts_with("Inclus")
                                {
                                    VERDE
                                } else if stato.starts_with("Scadut") {
                                    ROSSO
                                } else {
                                    GRIGIO
                                };
                                ui.label(RichText::new(stato).color(col));
                                ui.end_row();
                                tot_imp += t.tot_netto;
                                tot_doc += t.tot_doc;
                                for rr in [&r, &r2] {
                                    if rr.clicked() {
                                        let multi = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                                        if multi {
                                            if sel {
                                                app.sel_docs.retain(|x| *x != d.id);
                                            } else {
                                                app.sel_docs.push(d.id);
                                            }
                                        } else {
                                            app.sel_docs = vec![d.id];
                                        }
                                    }
                                    if rr.double_clicked() {
                                        apri = Some(d.clone());
                                    }
                                }
                            }
                        });
                    if righe.is_empty() {
                        let testo = if visibile && app.cerca.is_empty() && app.tutti_anni {
                            "Nessun documento. Premi «Nuovo» per crearne uno."
                        } else if app.cerca.is_empty() && app.tutti_anni {
                            "Nessun documento."
                        } else {
                            "Nessun documento corrisponde ai filtri."
                        };
                        ui.label(RichText::new(testo).color(GRIGIO));
                    }
                });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} documenti", righe.len())).color(GRIGIO));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("Totale {}", euro(tot_doc))).strong());
                    ui.label(format!("Imponibile {}", euro(tot_imp)));
                    ui.label(
                        RichText::new("Ctrl+clic per selezionarne più di uno")
                            .small()
                            .color(GRIGIO),
                    );
                });
            });
        });
    });
    if let Some(d) = apri {
        app.doc_ui = StatoDoc::default();
        app.editor = Editor::Documento(Box::new(d));
    }
}

fn stato_doc(app: &App, d: &Documento) -> String {
    if let Some(id) = d.incluso_in {
        if let Some(x) = app.arc.documento(id) {
            return format!("Incluso in {} {}", x.tipo.info().breve, x.numero_completo());
        }
    }
    if d.tipo.is_ordine() {
        let mut s = d.stato_ordine.label().to_string();
        if let Some(c) = d.data_consegna {
            if !d.stato_ordine.chiuso() {
                s.push_str(&format!(" · consegna {}", data_it(c)));
            }
        }
        return s;
    }
    if d.scadenze.is_empty() {
        return String::new();
    }
    if d.scadenze.iter().all(|s| s.pagata) {
        return "Pagato".into();
    }
    let oggi = app.oggi();
    if d.scadenze.iter().any(|s| !s.pagata && s.data < oggi) {
        return "Scaduto".into();
    }
    if d.scadenze.iter().any(|s| s.pagata) {
        return "Pagato in parte".into();
    }
    "Da pagare".into()
}

/// Nome del file di stampa: tipo, numero e data del documento («FT_12_20261121.pdf»).
fn nome_file(d: &Documento, estensione: &str) -> String {
    crate::sistema::nome_file_sicuro(&format!(
        "{}_{}_{}.{estensione}",
        d.tipo.info().breve,
        d.numero_completo(),
        d.data.format("%Y%m%d")
    ))
}

pub fn stampa(app: &mut App, d: &Documento) {
    let html = fattura_core::stampa::documento_html(&app.arc, d);
    let p = crate::sistema::file_temporaneo(&nome_file(d, "html"));
    match std::fs::write(&p, html) {
        Ok(_) => match crate::sistema::apri_file(&p) {
            Ok(_) => app.info("Anteprima di stampa aperta nel browser (Ctrl+P per stampare o salvare in PDF)"),
            Err(e) => app.errore(format!("Impossibile aprire {}: {e}", p.display())),
        },
        Err(e) => app.errore(e.to_string()),
    }
}

fn crea_pdf(app: &App, d: &Documento) -> Result<Vec<u8>, String> {
    crate::pdf::documento_pdf(&fattura_core::stampa::documento_stampa(&app.arc, d))
}

/// Scrive il PDF in `cartella` senza sovrascrivere niente: se il nome è già preso (da un file
/// che c'era già o da uno di questa esportazione, anche solo per maiuscole/minuscole su
/// filesystem che non le distinguono) prova `nome_2.pdf`, `nome_3.pdf`…
fn scrivi_pdf_nuovo(cartella: &std::path::Path, base: &str, pdf: &[u8]) -> Result<std::path::PathBuf, String> {
    use std::io::Write;
    let radice = base.trim_end_matches(".pdf");
    for n in 1.. {
        let nome = if n == 1 {
            base.to_string()
        } else {
            format!("{radice}_{n}.pdf")
        };
        let p = cartella.join(nome);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                return f.write_all(pdf).map(|_| p.clone()).map_err(|e| {
                    let _ = std::fs::remove_file(&p);
                    format!("{}: {e}", p.display())
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("{}: {e}", p.display())),
        }
    }
    unreachable!()
}

/// Esporta in PDF: un documento con «Salva con nome», più documenti in una cartella
/// (un file per documento, con lo stesso nome della stampa).
pub fn esporta_pdf(app: &mut App, docs: &[Documento]) {
    match docs {
        [] => {}
        [d] => {
            let Some(p) = rfd::FileDialog::new()
                .set_file_name(nome_file(d, "pdf"))
                .add_filter("PDF", &["pdf"])
                .save_file()
            else {
                return;
            };
            // il percorso l'ha scelto l'utente con «Salva con nome», che chiede già se sovrascrivere
            let scritto =
                crea_pdf(app, d).and_then(|pdf| std::fs::write(&p, pdf).map_err(|e| format!("{}: {e}", p.display())));
            match scritto {
                Ok(_) => app.info(format!("PDF salvato: {}", p.display())),
                Err(e) => app.errore(format!("PDF non creato: {e}")),
            }
        }
        _ => {
            let Some(cartella) = rfd::FileDialog::new()
                .set_title("Cartella in cui salvare i PDF")
                .pick_folder()
            else {
                return;
            };
            let mut errori = Vec::new();
            let mut creati = 0;
            for d in docs {
                match crea_pdf(app, d).and_then(|pdf| scrivi_pdf_nuovo(&cartella, &nome_file(d, "pdf"), &pdf)) {
                    Ok(_) => creati += 1,
                    Err(e) => errori.push(format!("{}: {e}", d.titolo())),
                }
            }
            if errori.is_empty() {
                app.info(format!("{creati} PDF salvati in {}", cartella.display()));
            } else {
                app.errore(format!(
                    "{} PDF su {} non creati: {}",
                    errori.len(),
                    docs.len(),
                    errori.join("; ")
                ));
            }
        }
    }
}

pub fn esporta_xml(app: &mut App, d: &Documento) {
    let errori = fattura_core::fatturapa::verifica(&app.arc, d);
    if !errori.is_empty() {
        app.errore(format!("Fattura elettronica non generata: {}", errori.join("; ")));
        return;
    }
    let prog = app.arc.progressivo_sdi + 1;
    let xml = fattura_core::fatturapa::genera_xml(&app.arc, d, prog);
    let nome = fattura_core::fatturapa::nome_file(&app.arc, prog);
    if let Some(p) = rfd::FileDialog::new()
        .set_file_name(&nome)
        .add_filter("Fattura elettronica", &["xml"])
        .save_file()
    {
        match std::fs::write(&p, xml) {
            Ok(_) => {
                app.arc.progressivo_sdi = prog;
                app.salva();
                app.info(format!("Fattura elettronica salvata: {}", p.display()));
            }
            Err(e) => app.errore(e.to_string()),
        }
    }
}

pub fn scheda_documento(app: &mut App, ui: &mut Ui) {
    let Editor::Documento(doc) = &mut app.editor else {
        return;
    };
    let mut d: Documento = (**doc).clone();
    let info = d.tipo.info();
    let vendita = info.area == Area::Vendite;
    let tot = app.arc.totali(&d);
    let mut salva = false;
    let mut annulla = false;
    let mut azione_stampa = false;
    let mut azione_pdf = false;
    let mut azione_xml = false;
    let compatto = ui.available_width() < 900.0;

    // intestazione
    let titolo = if d.id == 0 {
        format!("Nuovo documento: {}", info.nome)
    } else {
        format!("{} n. {}", info.nome, d.numero_completo())
    };
    titolo_sezione(ui, &titolo);
    ui.horizontal_wrapped(|ui| {
        if pulsante_primario(ui, "✔ Salva") {
            salva = true;
        }
        if pulsante(ui, "Annulla") {
            annulla = true;
        }
        ui.separator();
        if pulsante(ui, "🖶 Salva e stampa") {
            salva = true;
            azione_stampa = true;
        }
        if pulsante(ui, "📄 Salva ed esporta PDF") {
            salva = true;
            azione_pdf = true;
        }
        if d.tipo.is_fattura_elettronica() && pulsante(ui, "📤 Salva e crea XML") {
            salva = true;
            azione_xml = true;
        }
        if compatto {
            let testo = if tot.bollo_suggerito && !d.bollo_addebitato {
                RichText::new("Totali e bollo").color(ARANCIO)
            } else if info.scadenze {
                RichText::new("Totali e pagamento")
            } else {
                RichText::new("Totali")
            };
            if ui
                .add(egui::Button::selectable(app.doc_ui.mostra_totali, testo).frame_when_inactive(true))
                .clicked()
            {
                app.doc_ui.mostra_totali = !app.doc_ui.mostra_totali;
            }
        }
    });
    ui.add_space(4.0);

    let arc = &app.arc;
    let st = &mut app.doc_ui;
    let mostra_totali = !compatto || st.mostra_totali;

    // Aggiorna le scadenze anche quando il riepilogo è chiuso.
    let differenza_scadenze =
        info.scadenze && (d.scadenze.iter().map(|s| s.importo).sum::<f64>() - tot.netto_a_pagare).abs() > 0.005;
    let aggiorna_scadenze = differenza_scadenze && !d.scadenze.iter().any(|s| s.pagata);
    if !mostra_totali && aggiorna_scadenze {
        arc.ricalcola_scadenze(&mut d);
    }

    if mostra_totali {
        egui::Panel::right("totali_doc")
            .exact_size(316.0)
            .resizable(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                left: 10,
                ..Default::default()
            }))
            .show(ui, |ui| {
                egui::ScrollArea::both().show(ui, |ui| {
                    scheda(ui, |ui| {
                        ui.set_width(276.0);
                        ui.label(RichText::new("Totali").strong().color(BLU));
                        egui::Grid::new("tot")
                            .num_columns(2)
                            .spacing([10.0, 4.0])
                            .show(ui, |ui| {
                                let r = |ui: &mut Ui, k: &str, v: f64, forte: bool| {
                                    ui.label(k);
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        let t = RichText::new(euro(v));
                                        ui.label(if forte { t.strong().size(18.0) } else { t });
                                    });
                                    ui.end_row();
                                };
                                r(ui, "Totale merce/servizi", tot.totale_merce, false);
                                if tot.cassa_prev != 0.0 {
                                    r(ui, "Contributo cassa", tot.cassa_prev, false);
                                }
                                if tot.spese != 0.0 {
                                    r(ui, "Spese", tot.spese, false);
                                }
                                r(ui, "Imponibile", tot.tot_netto, false);
                                r(ui, "Iva", tot.tot_iva, false);
                                if tot.bollo != 0.0 {
                                    r(ui, "Bollo", tot.bollo, false);
                                }
                                r(ui, "Totale documento", tot.tot_doc, true);
                                if tot.ritenuta != 0.0 {
                                    r(ui, "Ritenuta d'acconto", -tot.ritenuta, false);
                                }
                                if tot.iva_non_dovuta != 0.0 {
                                    r(
                                        ui,
                                        if vendita {
                                            "Iva split payment"
                                        } else {
                                            "Iva non dovuta (rev. charge)"
                                        },
                                        -tot.iva_non_dovuta,
                                        false,
                                    );
                                }
                                if tot.ritenuta != 0.0 || tot.iva_non_dovuta != 0.0 {
                                    r(ui, "Netto a pagare", tot.netto_a_pagare, true);
                                }
                                if !vendita && (tot.iva_detraibile - tot.tot_iva).abs() > 0.005 {
                                    r(ui, "di cui Iva detraibile", tot.iva_detraibile, false);
                                }
                            });
                        ui.separator();
                        ui.label(RichText::new("Riepilogo Iva").strong().color(BLU));
                        egui::Grid::new("riep").striped(true).num_columns(3).show(ui, |ui| {
                            ui.label(RichText::new("Cod.").small());
                            ui.label(RichText::new("Imponibile").small());
                            ui.label(RichText::new("Imposta").small());
                            ui.end_row();
                            for r in &tot.riepilogo {
                                ui.label(&r.cod_iva).on_hover_text(&r.descrizione);
                                ui.label(euro(r.imponibile));
                                ui.label(euro(r.imposta));
                                ui.end_row();
                            }
                        });
                        if !d.riepilogo_fissato.is_empty() {
                            ui.label(
                        RichText::new(
                            "Imponibile e Iva come nel documento importato. Se cambi righe o importi si ricalcolano.",
                        )
                        .small()
                        .color(GRIGIO),
                    );
                        }
                        if tot.bollo_suggerito && !d.bollo_addebitato {
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "Importi non soggetti a Iva oltre € 77,47: è dovuto il bollo ({}).",
                                    euro(d.bollo_virtuale)
                                ))
                                .color(ARANCIO),
                            );
                            if ui.button("Applica bollo").clicked() {
                                d.bollo_addebitato = true;
                            }
                        }
                    });
                    if info.scadenze {
                        ui.add_space(6.0);
                        scheda(ui, |ui| {
                            ui.set_width(276.0);
                            ui.label(RichText::new("Pagamento").strong().color(BLU));
                            let prima = d.pagamento.clone();
                            egui::ComboBox::from_id_salt("pag_doc")
                                .width(250.0)
                                .selected_text(d.pagamento.clone())
                                .show_ui(ui, |ui| {
                                    for p in &arc.pagamenti {
                                        ui.selectable_value(&mut d.pagamento, p.nome.clone(), &p.nome);
                                    }
                                });
                            if prima != d.pagamento || aggiorna_scadenze {
                                arc.ricalcola_scadenze(&mut d);
                            }
                            egui::Grid::new("scad").striped(true).num_columns(3).show(ui, |ui| {
                                for (i, s) in d.scadenze.iter_mut().enumerate() {
                                    data(ui, egui::Id::unique(("scad", i)), &mut s.data);
                                    ui.label(euro(s.importo));
                                    ui.label(RichText::new(if s.pagata { "pagata" } else { "" }).color(VERDE));
                                    ui.end_row();
                                }
                            });
                            if differenza_scadenze && d.scadenze.iter().any(|s| s.pagata) {
                                ui.label(
                                    RichText::new(
                                        "Le scadenze non corrispondono al totale (alcune risultano già pagate).",
                                    )
                                    .color(ROSSO)
                                    .small(),
                                );
                            }
                        });
                    }
                })
            });
    }

    egui::CentralPanel::default_margins()
        .frame(egui::Frame::new())
        .show(ui, |ui| {
            scheda(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Numero");
                    let mut n = d.numero as f64;
                    if ui
                        .add(
                            egui::DragValue::new(&mut n)
                                .range(1.0..=999999.0)
                                .speed(0.0)
                                .fixed_decimals(0),
                        )
                        .changed()
                    {
                        d.numero = n as u32;
                    }
                    testo(ui, &mut d.sezionale, 40.0).on_hover_text("Sezionale (es. /A)");
                    ui.label("del");
                    let prima = d.data;
                    data(ui, egui::Id::unique("data_doc"), &mut d.data);
                    if prima.year() != d.data.year() && d.id == 0 {
                        d.numero = arc.prossimo_numero(d.tipo, d.data.year(), &d.sezionale, d.id);
                    }
                    if prima != d.data && !d.scadenze.iter().any(|s| s.pagata) {
                        arc.ricalcola_scadenze(&mut d);
                    }
                    if arc.numero_duplicato(&d) {
                        ui.label(RichText::new("⚠ numero già usato").color(ROSSO));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(if vendita { "Cliente" } else { "Fornitore" });
                    let elenco: Vec<(u64, String, String)> = arc
                        .anagrafiche
                        .iter()
                        .filter(|a| {
                            if vendita {
                                a.tipo.is_cliente()
                            } else {
                                a.tipo.is_fornitore()
                            }
                        })
                        .filter(|a| contiene(&a.denominazione, &st.cerca_cliente))
                        .map(|a| (a.id, a.denominazione.clone(), a.citta.clone()))
                        .collect();
                    let mut scelto: Option<u64> = None;
                    egui::ComboBox::from_id_salt("cliente_doc")
                        .width(300.0)
                        .selected_text(if d.cliente.denominazione.is_empty() {
                            "(scegli...)".to_string()
                        } else {
                            d.cliente.denominazione.clone()
                        })
                        .show_ui(ui, |ui| {
                            ui.add(egui::TextEdit::singleline(&mut st.cerca_cliente).hint_text("cerca..."));
                            for (id, n, c) in elenco.iter().take(200) {
                                if ui
                                    .selectable_label(d.id_anagrafica == Some(*id), format!("{n}  ·  {c}"))
                                    .clicked()
                                {
                                    scelto = Some(*id);
                                }
                            }
                        });
                    if let Some(id) = scelto {
                        arc.imposta_cliente(&mut d, id);
                        arc.ricalcola_scadenze(&mut d);
                    }
                });
                if !d.cliente.denominazione.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "{}   P.IVA {}   C.F. {}",
                            d.cliente.indirizzo_completo(),
                            d.cliente.partita_iva,
                            d.cliente.codice_fiscale
                        ))
                        .small()
                        .color(GRIGIO),
                    );
                }
                if d.tipo.is_ordine() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Stato ordine");
                        egui::ComboBox::from_id_salt("stato_ord")
                            .width(140.0)
                            .selected_text(d.stato_ordine.label())
                            .show_ui(ui, |ui| {
                                for s in StatoOrdine::ALL {
                                    ui.selectable_value(&mut d.stato_ordine, s, s.label());
                                }
                            });
                        ui.add_space(12.0);
                        ui.label("Consegna prevista");
                        data_facoltativa(ui, egui::Id::unique("consegna_ord"), &mut d.data_consegna);
                        if d.incluso_in.is_some() {
                            ui.label(
                                RichText::new("già trasformato in un altro documento")
                                    .small()
                                    .color(GRIGIO),
                            );
                        }
                    });
                }
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let mut schede = vec![
                    "Righe",
                    if info.trasporto { "Trasporto" } else { "Destinazione" },
                    "Note e opzioni",
                ];
                if vendita {
                    schede.push(if d.riferimenti_fe.is_empty() {
                        "Rif. fattura elettronica"
                    } else {
                        "Rif. fattura elettronica •"
                    });
                }
                for (i, n) in schede.iter().enumerate() {
                    if ui
                        .add(egui::Button::selectable(st.tab == i as u8, RichText::new(*n).strong()))
                        .clicked()
                    {
                        st.tab = i as u8;
                    }
                }
            });
            if st.tab == 0 {
                righe_ui(ui, arc, st, &mut d, vendita);
            } else {
                egui::ScrollArea::both().id_salt(st.tab).show(ui, |ui| match st.tab {
                1 => scheda(ui, |ui| {
                    egui::Grid::new("trasp")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Destinazione merce");
                            ui.add(
                                egui::TextEdit::multiline(&mut d.dest_merce)
                                    .desired_rows(3)
                                    .desired_width(380.0),
                            );
                            ui.end_row();
                            if info.trasporto {
                                ui.label("Causale trasporto");
                                egui::ComboBox::from_id_salt("caus")
                                    .width(200.0)
                                    .selected_text(d.causale_trasporto.clone())
                                    .show_ui(ui, |ui| {
                                        for c in fattura_core::defaults::CAUSALI_TRASPORTO {
                                            ui.selectable_value(&mut d.causale_trasporto, c.to_string(), c);
                                        }
                                    });
                                ui.end_row();
                                ui.label("Aspetto dei beni");
                                testo(ui, &mut d.aspetto_beni, 200.0);
                                ui.end_row();
                                ui.label("N. colli");
                                testo(ui, &mut d.num_colli, 80.0);
                                ui.end_row();
                                ui.label("Peso");
                                testo(ui, &mut d.peso, 80.0);
                                ui.end_row();
                                ui.label("Porto");
                                testo(ui, &mut d.porto, 160.0);
                                ui.end_row();
                                ui.label("Vettore");
                                testo(ui, &mut d.vettore, 260.0);
                                ui.end_row();
                            }
                        });
                }),
                3 if vendita => riferimenti_ui(ui, &mut d),
                _ => scheda(ui, |ui| {
                    egui::Grid::new("opz")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Prezzi");
                            let mut ivati = d.prezzi_ivati;
                            if ui
                                .checkbox(&mut ivati, "Prezzi Iva inclusa")
                                .on_hover_text("Nelle righe si scrive il prezzo Iva inclusa; l'Iva si scorpora dal totale di ogni aliquota")
                                .changed()
                            {
                                arc.imposta_prezzi_ivati(&mut d, ivati);
                            }
                            ui.end_row();
                            ui.label("Note (stampate)");
                            ui.add(
                                egui::TextEdit::multiline(&mut d.note)
                                    .desired_rows(3)
                                    .desired_width(420.0),
                            );
                            ui.end_row();
                            ui.label("Note interne");
                            ui.add(
                                egui::TextEdit::multiline(&mut d.note_interne)
                                    .desired_rows(2)
                                    .desired_width(420.0),
                            );
                            ui.end_row();
                            ui.label(if d.prezzi_ivati { "Spese (Iva incl.)" } else { "Spese" });
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut d.spese_descrizione)
                                        .hint_text("Spese")
                                        .desired_width(200.0),
                                );
                                importo(ui, &mut d.spese_importo);
                                ui.label("Iva");
                                iva_combo(ui, "spese_iva", arc, &mut d.spese_cod_iva);
                            });
                            ui.end_row();
                            if vendita {
                                ui.label("Ritenuta d'acconto");
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut d.ritenuta_attiva, "Applica");
                                    percentuale(ui, &mut d.perc_ritenuta);
                                    ui.label(RichText::new("sulle righe segnate \"Rit.\"").small().color(GRIGIO));
                                });
                                ui.end_row();
                                ui.label("Cassa previdenziale");
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut d.cassa_prev_attiva, "Applica");
                                    percentuale(ui, &mut d.perc_cassa_prev);
                                });
                                ui.end_row();
                                ui.label("Bollo virtuale");
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut d.bollo_addebitato, "Addebita al cliente");
                                    importo(ui, &mut d.bollo_virtuale);
                                });
                                ui.end_row();
                                if d.tipo == TipoDoc::M {
                                    ui.label("Tipo documento SDI");
                                    egui::ComboBox::from_id_salt("tdsdi")
                                        .selected_text(if d.tipo_doc_sdi.is_empty() {
                                            "TD01".to_string()
                                        } else {
                                            d.tipo_doc_sdi.clone()
                                        })
                                        .show_ui(ui, |ui| {
                                            for t in ["TD01", "TD16", "TD17", "TD18", "TD19", "TD20", "TD21", "TD27"] {
                                                ui.selectable_value(&mut d.tipo_doc_sdi, t.to_string(), t);
                                            }
                                        });
                                    ui.end_row();
                                }
                            }
                            if !d.origine.is_empty() {
                                ui.label("Documenti d'origine");
                                let s: Vec<String> = d
                                    .origine
                                    .iter()
                                    .filter_map(|id| arc.documento(*id))
                                    .map(|x| x.titolo())
                                    .collect();
                                ui.label(s.join(", "));
                                ui.end_row();
                            }
                        });
                }),
                });
            }
        });

    // il prezzo non in uso (netto o ivato) segue quello che si modifica
    app.arc.allinea_prezzi(&mut d);

    // riporta le modifiche nella scheda aperta
    if let Editor::Documento(doc) = &mut app.editor {
        **doc = d.clone();
    }

    if salva {
        if !app.archivio_disponibile() {
            app.errore("Impossibile salvare: nessun archivio aperto.");
            return;
        }
        if d.cliente.denominazione.trim().is_empty() {
            app.errore(if vendita {
                "Scegli il cliente"
            } else {
                "Scegli il fornitore"
            });
            return;
        }
        if let Some(r) = d.righe.iter().find(|r| parse_sconti(&r.sconti).is_err()) {
            app.errore(format!(
                "Riga \"{}\": sconto non valido; esempi validi: \"10%\", \"10+5+7%\"",
                r.descrizione
            ));
            return;
        }
        if app.arc.numero_duplicato(&d) {
            app.errore("Il numero è già usato da un altro documento dello stesso tipo e anno");
            return;
        }
        for r in &mut d.righe {
            r.sconti = parse_sconti(&r.sconti).map(|x| x.1).unwrap_or_default();
        }
        let id = app.arc.salva_documento(d);
        app.sel_docs = vec![id];
        let saved = app.arc.documento(id).cloned().unwrap();
        if !app.salva() {
            // la scheda resta aperta per riprovare; con l'id assegnato, così un nuovo
            // documento non viene duplicato al secondo tentativo
            app.editor = Editor::Documento(Box::new(saved));
            return;
        }
        if !app.tutti_anni && matches!(app.sezione, Sezione::Vendite | Sezione::Acquisti) {
            app.anno = saved.data.year();
        }
        app.info("Documento salvato");
        if azione_stampa {
            stampa(app, &saved);
        }
        if azione_pdf {
            esporta_pdf(app, std::slice::from_ref(&saved));
        }
        if azione_xml {
            esporta_xml(app, &saved);
        }
    }
    if salva || annulla {
        app.editor = app
            .doc_ui
            .storico_cliente
            .take()
            .map_or(Editor::Nessuno, Editor::StoricoCliente);
    }
}

/// Riferimenti per la fattura elettronica: ordine d'acquisto, contratto, convenzione,
/// ricezione, fattura collegata (con CIG, CUP e commessa per la P.A.).
fn riferimenti_ui(ui: &mut Ui, d: &mut Documento) {
    scheda(ui, |ui| {
        ui.horizontal(|ui| {
            if pulsante(ui, "+ Aggiungi riferimento") {
                d.riferimenti_fe.push(RiferimentoFe::default());
            }
            ui.label(
                RichText::new(if d.tipo.is_fattura_elettronica() {
                    "Vanno nell'XML della fattura elettronica (blocchi DatiOrdineAcquisto, DatiContratto...)."
                } else {
                    "Passano alla fattura quando trasformi questo documento."
                })
                .small()
                .color(GRIGIO),
            );
        });
        ui.add_space(4.0);
        let mut elimina = None;
        egui::Grid::new("rif_fe")
            .striped(true)
            .num_columns(7)
            .spacing([6.0, 4.0])
            .show(ui, |ui| {
                for h in ["Tipo", "Numero documento", "Data", "CIG", "CUP", "Commessa/conv.", ""] {
                    ui.label(RichText::new(h).strong().color(BLU));
                }
                ui.end_row();
                for (i, r) in d.riferimenti_fe.iter_mut().enumerate() {
                    egui::ComboBox::from_id_salt(("rif_tipo", i))
                        .width(130.0)
                        .selected_text(r.tipo.label())
                        .show_ui(ui, |ui| {
                            for t in TipoRiferimentoFe::ALL {
                                ui.selectable_value(&mut r.tipo, t, t.label());
                            }
                        });
                    let lungo = r.numero.trim().chars().count() > 20;
                    ui.add_sized(
                        [130.0, 22.0],
                        egui::TextEdit::singleline(&mut r.numero)
                            .hint_text("obbligatorio")
                            .text_color(if lungo { ROSSO } else { Color32::BLACK }),
                    )
                    .on_hover_text("Massimo 20 caratteri");
                    data_facoltativa(ui, egui::Id::unique(("rif_data", i)), &mut r.data);
                    testo(ui, &mut r.cig, 108.0).on_hover_text("Codice identificativo gara (10 caratteri)");
                    testo(ui, &mut r.cup, 142.0).on_hover_text("Codice unitario progetto (15 caratteri)");
                    testo(ui, &mut r.commessa, 100.0);
                    if ui.small_button("🗑").clicked() {
                        elimina = Some(i);
                    }
                    ui.end_row();
                }
            });
        if let Some(i) = elimina {
            d.riferimenti_fe.remove(i);
        }
        if d.riferimenti_fe.is_empty() {
            ui.label(
                RichText::new(
                    "Nessun riferimento. Per le fatture alla P.A. di solito serve l'ordine d'acquisto con il CIG.",
                )
                .color(GRIGIO),
            );
        }
    });
}

fn iva_combo(ui: &mut Ui, id: &str, arc: &fattura_core::Archivio, v: &mut String) {
    egui::ComboBox::from_id_salt(id)
        .width(70.0)
        .selected_text(v.clone())
        .show_ui(ui, |ui| {
            ui.selectable_value(v, String::new(), "(nessuna)");
            for c in &arc.codici_iva {
                ui.selectable_value(v, c.codice.clone(), format!("{} - {}", c.codice, c.descrizione));
            }
        });
}

fn righe_ui(ui: &mut Ui, arc: &fattura_core::Archivio, st: &mut StatoDoc, d: &mut Documento, vendita: bool) {
    scheda(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mut scelto: Option<u64> = None;
            egui::ComboBox::from_id_salt("add_prod")
                .width(260.0)
                .selected_text("+ Aggiungi prodotto...")
                .show_ui(ui, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut st.cerca_prodotto).hint_text("codice o descrizione"));
                    for a in arc
                        .articoli
                        .iter()
                        .filter(|a| contiene(&format!("{} {}", a.codice, a.descrizione), &st.cerca_prodotto))
                        .take(200)
                    {
                        if ui
                            .selectable_label(
                                false,
                                format!("{}  ·  {}  ·  {}", a.codice, a.descrizione, euro(a.prezzo_netto[0])),
                            )
                            .clicked()
                        {
                            scelto = Some(a.id);
                        }
                    }
                });
            if let Some(id) = scelto {
                if let Some(a) = arc.articolo(id) {
                    let cl = d.id_anagrafica.and_then(|i| arc.anagrafica(i));
                    d.righe.push(arc.riga_da_articolo(a, cl, !vendita));
                }
            }
            if pulsante(ui, "+ Riga libera") {
                d.righe.push(RigaDoc {
                    qta: 1.0,
                    udm: "pz".into(),
                    cod_iva: arc.cod_iva_default.clone(),
                    ritenuta: arc.azienda.usa_ritenuta && vendita,
                    ..Default::default()
                });
            }
            if pulsante(ui, "+ Riga descrittiva") {
                d.righe.push(RigaDoc {
                    descrizione: String::new(),
                    ..Default::default()
                });
            }
            if let Some(i) = st.riga_sel.filter(|i| *i < d.righe.len()) {
                ui.separator();
                if ui.button("⬆").clicked() && i > 0 {
                    d.righe.swap(i, i - 1);
                    st.riga_sel = Some(i - 1);
                }
                if ui.button("⬇").clicked() && i + 1 < d.righe.len() {
                    d.righe.swap(i, i + 1);
                    st.riga_sel = Some(i + 1);
                }
                if ui.button("🗑 Elimina riga").clicked() {
                    d.righe.remove(i);
                    st.riga_sel = None;
                }
            }
        });
        ui.add_space(4.0);
        let larghezza_descrizione = (ui.available_width() - 575.0).clamp(170.0, 270.0);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("righe")
                .striped(true)
                .num_columns(10)
                .min_col_width(32.0)
                .spacing([6.0, 4.0])
                .show(ui, |ui| {
                    for h in [
                        "",
                        "Codice",
                        "Descrizione",
                        "Q.tà",
                        "U.m.",
                        if d.prezzi_ivati { "Prezzo ivato" } else { "Prezzo" },
                        "Sconti",
                        "Importo",
                        "Iva",
                        "Rit.",
                    ] {
                        ui.label(RichText::new(h).strong().color(BLU));
                    }
                    ui.end_row();
                    let n = d.righe.len();
                    for i in 0..n {
                        let sel = st.riga_sel == Some(i);
                        if ui.selectable_label(sel, format!("{}", i + 1)).clicked() {
                            st.riga_sel = if sel { None } else { Some(i) };
                        }
                        let r = &mut d.righe[i];
                        let rc = testo(ui, &mut r.codice, 90.0);
                        if rc.lost_focus()
                            && !r.codice.is_empty()
                            && r.id_articolo
                                .map(|id| arc.articolo(id).map(|a| a.codice != r.codice).unwrap_or(true))
                                .unwrap_or(true)
                        {
                            if let Some(a) = arc.articolo_per_codice(&r.codice) {
                                let cl = d.id_anagrafica.and_then(|i| arc.anagrafica(i));
                                let mut nr = arc.riga_da_articolo(a, cl, !vendita);
                                nr.qta = if r.qta == 0.0 { 1.0 } else { r.qta };
                                *r = nr;
                            }
                        }
                        let r = &mut d.righe[i];
                        testo(ui, &mut r.descrizione, larghezza_descrizione).on_hover_text(&r.descrizione);
                        if r.cod_iva.is_empty() {
                            // riga descrittiva
                            for _ in 0..4 {
                                ui.label("");
                            }
                            ui.label("");
                            iva_combo(ui, &format!("iva_r{i}"), arc, &mut r.cod_iva);
                            ui.label("");
                        } else {
                            quantita(ui, &mut r.qta);
                            testo(ui, &mut r.udm, 40.0);
                            if d.prezzi_ivati {
                                prezzo(ui, &mut r.prezzo_ivato).on_hover_text("Prezzo Iva inclusa");
                            } else {
                                prezzo(ui, &mut r.prezzo_netto);
                            }
                            let ok = parse_sconti(&r.sconti).is_ok();
                            let te = egui::TextEdit::singleline(&mut r.sconti).text_color(if ok {
                                Color32::BLACK
                            } else {
                                ROSSO
                            });
                            ui.add_sized([64.0, ui.spacing().interact_size.y], te)
                                .on_hover_text("Esempi: 10  oppure  10+5+7%");
                            let imp = if d.prezzi_ivati {
                                importo_ivato_riga(r)
                            } else {
                                importo_riga(r)
                            };
                            ui.label(RichText::new(euro(imp)).strong());
                            iva_combo(ui, &format!("iva_r{i}"), arc, &mut r.cod_iva);
                            ui.checkbox(&mut r.ritenuta, "");
                        }
                        ui.end_row();
                    }
                });
            if d.righe.is_empty() {
                ui.label(RichText::new("Aggiungi un prodotto o una riga libera.").color(GRIGIO));
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dopo_il_salvataggio_la_lista_mostra_l_anno_del_nuovo_documento() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = App::new(&cc, None, Some("non-salvato.png".into()), Some("home".into()));
        app.arc = Default::default();
        app.anno = 2023;
        app.tutti_anni = false;
        let data = chrono::NaiveDate::from_ymd_opt(2026, 1, 15).unwrap();
        let mut d = app.arc.nuovo_documento(TipoDoc::I, data);
        d.cliente.denominazione = "Cliente di prova".into();
        app.apri_documento(d);

        let fotogramma = |app: &mut App, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1366.0, 820.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| scheda_documento(app, ui));
            output.textures_delta.clear();
            output.shapes.into_iter().find_map(|s| match s.shape {
                egui::Shape::Text(t) if t.galley.text() == "✔ Salva" => {
                    Some(t.pos + t.galley.rect.center().to_vec2())
                }
                _ => None,
            })
        };
        let pos = fotogramma(&mut app, vec![]).unwrap();
        fotogramma(&mut app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            fotogramma(
                &mut app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
        assert!(matches!(app.editor, Editor::Nessuno));
        assert_eq!(app.anno, 2026);
        assert_eq!(app.arc.documenti[0].data, data);
    }

    #[test]
    fn esportazione_in_cartella_non_sovrascrive() {
        let dir = std::env::temp_dir().join(format!("fattura-rs-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("FT_1_20261121.pdf"), b"vecchio").unwrap();
        let p = scrivi_pdf_nuovo(&dir, "FT_1_20261121.pdf", b"nuovo").unwrap();
        assert_eq!(p, dir.join("FT_1_20261121_2.pdf"));
        let p = scrivi_pdf_nuovo(&dir, "FT_1_20261121.pdf", b"altro").unwrap();
        assert_eq!(p, dir.join("FT_1_20261121_3.pdf"));
        assert_eq!(std::fs::read(dir.join("FT_1_20261121.pdf")).unwrap(), b"vecchio");
        assert_eq!(std::fs::read(dir.join("FT_1_20261121_2.pdf")).unwrap(), b"nuovo");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn nascondere_tipi_filtra_le_liste_ma_lascia_consultare_i_documenti() {
        for larghezza in [800.0, 1366.0] {
            let ctx = egui::Context::default();
            let cc = eframe::CreationContext::_new_kittest(ctx.clone());
            let mut app = App::new(&cc, None, Some("non-salvato.png".into()), None);
            app.arc = Default::default();
            let id = app.arc.salva_documento(Documento::nuovo(TipoDoc::I, app.oggi()));
            app.tipi_nascosti.insert(TipoDoc::I);
            app.sel_docs = vec![id];

            let mostra_vendite = |app: &mut App| {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(larghezza, 820.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| sezione(app, ui, true));
                output.textures_delta.clear();
                output
                    .shapes
                    .into_iter()
                    .filter_map(|s| match s.shape {
                        egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };

            let testi = mostra_vendite(&mut app);
            assert_eq!(app.tipo_vendite, TipoDoc::Q);
            assert!(app.sel_docs.is_empty());
            assert!(!testi.iter().any(|t| t == "Fatture"));

            app.tipi_nascosti.extend(TipoDoc::VENDITE);
            let testi = mostra_vendite(&mut app);
            assert!(testi.iter().any(|t| t == "Mostra tipi nascosti"));
            assert!(testi
                .iter()
                .any(|t| t == "Tutti i tipi di documento di questa sezione sono nascosti."));

            app.mostra_tipi_nascosti = true;
            app.tipo_vendite = TipoDoc::I;
            let testi = mostra_vendite(&mut app);
            assert!(testi.iter().any(|t| t == "Fatture"));
            assert!(testi.iter().any(|t| t == "1 documenti"));
            assert!(testi.iter().any(|t| t == "✏ Modifica"));
            assert!(!testi
                .iter()
                .any(|t| t == "+ Nuovo" || t == "🗐 Duplica" || t == "Trasforma"));
        }
    }
}
