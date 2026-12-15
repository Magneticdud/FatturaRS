//! Home, Magazzino, Pagamenti (scadenziario), Prima nota, Analisi, Impostazioni.

use chrono::{Datelike, NaiveDate};
use egui::{Color32, RichText, Ui};
use fattura_core::model::{ClasseIva, CodiceIva, MovimentoManuale, MovimentoPrimaNota, Pagamento, Rata};
use fattura_core::TipoDoc;

use crate::app::{App, Editor, Sezione};
use crate::widgets::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RicercaHome {
    Clienti,
    Documenti,
}

pub struct StatoAltro {
    pub ricerca_home: Option<RicercaHome>,
    pub mov_art: Option<u64>,
    pub mov_qta: f64,
    pub mov_carico: bool,
    pub mov_causale: String,
    pub mov_data: NaiveDate,
    pub pn_data: NaiveDate,
    pub pn_descr: String,
    pub pn_importo: f64,
    pub pn_entrata: bool,
    pub pn_risorsa: String,
    pub pag_data: NaiveDate,
    pub pag_risorsa: String,
    pub imp_tab: u8,
    pub nuova_risorsa: String,
}

impl Default for StatoAltro {
    fn default() -> Self {
        let oggi = chrono::Local::now().date_naive();
        Self {
            ricerca_home: None,
            mov_art: None,
            mov_qta: 1.0,
            mov_carico: true,
            mov_causale: "Rettifica inventario".into(),
            mov_data: oggi,
            pn_data: oggi,
            pn_descr: String::new(),
            pn_importo: 0.0,
            pn_entrata: false,
            pn_risorsa: "Cassa".into(),
            pag_data: oggi,
            pag_risorsa: "Banca".into(),
            imp_tab: 0,
            nuova_risorsa: String::new(),
        }
    }
}

fn card(ui: &mut Ui, titolo: &str, valore: String, colore: Color32) {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0xc8, 0xd3, 0xe0)))
        .corner_radius(6)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.set_width(200.0);
                ui.label(RichText::new(titolo).color(GRIGIO));
                ui.label(RichText::new(valore).size(22.0).strong().color(colore));
            });
        });
}

pub fn home(app: &mut App, ui: &mut Ui) {
    ui.horizontal_wrapped(|ui| {
        let titolo = if app.arc.azienda.nome.is_empty() {
            "Home"
        } else {
            &app.arc.azienda.nome
        };
        titolo_sezione(ui, titolo);
        if pulsante(ui, "Riepilogo") {
            app.vai(Sezione::Riepilogo);
        }
    });
    if app.sezione != Sezione::Home {
        return;
    }
    ui.label(RichText::new(data_it(app.oggi())).color(GRIGIO));
    ui.add_space(12.0);

    if !app.archivio_disponibile() {
        ui.label("Apri un archivio per creare e consultare i documenti.");
        if pulsante_primario(ui, "Apri archivio…") {
            app.seleziona_archivio();
        }
        return;
    }

    let mut cerca = None;
    ui.horizontal_wrapped(|ui| {
        for (titolo, tipo) in [("Nuova fattura", TipoDoc::I), ("Nuovo preventivo", TipoDoc::Q)] {
            let visibile = !app.tipi_nascosti.contains(&tipo);
            ui.add_enabled_ui(visibile, |ui| {
                if pulsante_primario(ui, titolo) {
                    let d = app.arc.nuovo_documento(tipo, app.oggi());
                    app.apri_documento(d);
                }
            })
            .response
            .on_disabled_hover_text("Tipo di documento nascosto nelle impostazioni");
        }
        for (titolo, ricerca) in [
            ("Cerca cliente", RicercaHome::Clienti),
            ("Cerca documento", RicercaHome::Documenti),
        ] {
            if pulsante(ui, titolo) {
                cerca = Some(ricerca);
            }
        }
    });
    if let Some(ricerca) = cerca {
        if app.stato.ricerca_home != Some(ricerca) {
            app.cerca.clear();
        }
        app.stato.ricerca_home = Some(ricerca);
    }
    if let Some(ricerca) = app.stato.ricerca_home {
        ui.add_space(8.0);
        ricerca_home(app, ui, ricerca, cerca.is_some());
    }
}

fn ricerca_home(app: &mut App, ui: &mut Ui, ricerca: RicercaHome, focus: bool) {
    scheda(ui, |ui| {
        let suggerimento = match ricerca {
            RicercaHome::Clienti => "Cerca per nome, codice, città…",
            RicercaHome::Documenti => "Cerca per cliente o numero…",
        };
        let chiudi = ui
            .horizontal_wrapped(|ui| {
                let campo = ui.add(
                    egui::TextEdit::singleline(&mut app.cerca)
                        .hint_text(suggerimento)
                        .desired_width(300.0),
                );
                if focus {
                    campo.request_focus();
                }
                pulsante(ui, "Chiudi ricerca")
            })
            .inner;
        if chiudi {
            app.cerca.clear();
            app.stato.ricerca_home = None;
            return;
        }
        if app.cerca.trim().is_empty() {
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| match ricerca {
            RicercaHome::Clienti => {
                let cerca = app.cerca.trim();
                let mut risultati = app
                    .arc
                    .anagrafiche
                    .iter()
                    .filter(|a| a.tipo.is_cliente() && crate::ui_anag::corrisponde_ricerca(a, cerca))
                    .peekable();
                if risultati.peek().is_none() {
                    ui.label("Nessun cliente trovato.");
                }
                for a in risultati {
                    let apri = ui
                        .horizontal_wrapped(|ui| {
                            let apri = ui.link(&a.denominazione).clicked();
                            ui.label(&a.citta);
                            apri
                        })
                        .inner;
                    if apri {
                        let a = a.clone();
                        app.vai(Sezione::Clienti);
                        app.sel_anag = Some(a.id);
                        app.editor = Editor::Anagrafica(Box::new(a));
                        break;
                    }
                }
            }
            RicercaHome::Documenti => {
                let cerca = app.cerca.trim();
                let mut risultati: Vec<_> = app
                    .arc
                    .documenti
                    .iter()
                    .filter(|d| !app.tipi_nascosti.contains(&d.tipo) && crate::ui_doc::corrisponde_ricerca(d, cerca))
                    .collect();
                risultati.sort_by(|a, b| b.data.cmp(&a.data).then(b.id.cmp(&a.id)));
                if risultati.is_empty() {
                    ui.label("Nessun documento trovato.");
                }
                for d in risultati {
                    let apri = ui
                        .horizontal_wrapped(|ui| {
                            let apri = ui.link(d.titolo()).clicked();
                            ui.label(data_it(d.data));
                            ui.label(&d.cliente.denominazione);
                            apri
                        })
                        .inner;
                    if apri {
                        app.apri_documento(d.clone());
                        break;
                    }
                }
            }
        });
    });
}

pub fn riepilogo(app: &mut App, ui: &mut Ui) {
    let oggi = app.oggi();
    let anno = oggi.year();
    ui.horizontal_wrapped(|ui| {
        titolo_sezione(ui, "Riepilogo");
        if pulsante(ui, "Home operativa") {
            app.vai(Sezione::Home);
        }
    });
    if app.sezione != Sezione::Riepilogo {
        return;
    }
    ui.label(RichText::new(format!("Oggi è {}", data_it(oggi))).color(GRIGIO));
    ui.add_space(10.0);
    let fatt: f64 = app.arc.fatturato_mensile(anno).iter().sum();
    let aperte = app.arc.scadenze_aperte();
    let da_incassare: f64 = aperte.iter().filter(|x| !x.2.pagata && x.5).map(|x| x.2.importo).sum();
    let scaduto: f64 = aperte
        .iter()
        .filter(|x| !x.2.pagata && x.5 && x.2.data < oggi)
        .map(|x| x.2.importo)
        .sum();
    let da_pagare: f64 = aperte.iter().filter(|x| !x.2.pagata && !x.5).map(|x| x.2.importo).sum();
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        let titolo_fatturato = format!("Fatturato {anno} (imponibile)");
        let indicatori = [
            (titolo_fatturato.as_str(), fatt, BLU),
            ("Da incassare", da_incassare, VERDE),
            ("Incassi scaduti", scaduto, ROSSO),
            ("Da pagare a fornitori", da_pagare, ARANCIO),
        ];
        let per_riga = if ui.available_width() >= 950.0 {
            4
        } else if ui.available_width() >= 480.0 {
            2
        } else {
            1
        };
        for riga in indicatori.chunks(per_riga) {
            ui.horizontal(|ui| {
                for &(titolo, valore, colore) in riga {
                    card(ui, titolo, euro(valore), colore);
                }
            });
        }
        ui.add_space(12.0);
        let layout = if ui.available_width() >= 1120.0 {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            scheda(ui, |ui| {
                ui.set_width(520.0);
                ui.label(RichText::new("Ultimi documenti").strong().color(BLU));
                let mut docs: Vec<_> = app.arc.documenti.iter().collect();
                docs.sort_by(|a, b| b.data.cmp(&a.data).then(b.id.cmp(&a.id)));
                let mut apri = None;
                egui::Grid::new("ultimi").striped(true).num_columns(3).show(ui, |ui| {
                    for d in docs.iter().take(10) {
                        if ui.link(d.titolo()).clicked() {
                            apri = Some((*d).clone());
                        }
                        ui.label(&d.cliente.denominazione);
                        ui.label(euro(app.arc.totali(d).tot_doc));
                        ui.end_row();
                    }
                });
                if docs.is_empty() {
                    ui.label(RichText::new("Nessun documento: vai in Vendite e premi Nuovo.").color(GRIGIO));
                }
                if let Some(d) = apri {
                    app.apri_documento(d);
                }
            });
            scheda(ui, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new("Prossime scadenze").strong().color(BLU));
                egui::Grid::new("prox").striped(true).num_columns(3).show(ui, |ui| {
                    for (_, _, s, cli, _, incasso) in aperte.iter().filter(|x| !x.2.pagata).take(10) {
                        let col = if s.data < oggi { ROSSO } else { Color32::BLACK };
                        ui.label(RichText::new(data_it(s.data)).color(col));
                        ui.label(cli);
                        ui.label(
                            RichText::new(format!("{}{}", if *incasso { "+" } else { "-" }, euro(s.importo)))
                                .color(if *incasso { VERDE } else { ARANCIO }),
                        );
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                let g = app.arc.giacenze();
                let sotto: Vec<_> = app
                    .arc
                    .articoli
                    .iter()
                    .filter(|a| {
                        a.gestione_magazzino && g.get(&a.id).map(|x| x.giacenza()).unwrap_or(0.0) < a.scorta_min
                    })
                    .collect();
                if !sotto.is_empty() {
                    ui.label(RichText::new("Prodotti sotto scorta").strong().color(ROSSO));
                    for a in sotto.iter().take(6) {
                        ui.label(format!(
                            "{}  {}  (giacenza {})",
                            a.codice,
                            a.descrizione,
                            fattura_core::stampa::qta(g.get(&a.id).map(|x| x.giacenza()).unwrap_or(0.0))
                        ));
                    }
                }
            });
        });
    });
}

pub fn magazzino(app: &mut App, ui: &mut Ui) {
    titolo_sezione(ui, "Magazzino");
    ui.add_space(4.0);
    let g = app.arc.giacenze();
    let st = &mut app.stato;
    let mut registra = false;
    scheda(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Movimento manuale").strong().color(BLU));
            let nome = st
                .mov_art
                .and_then(|id| app.arc.articolo(id))
                .map(|a| format!("{} {}", a.codice, a.descrizione))
                .unwrap_or_else(|| "(prodotto)".into());
            egui::ComboBox::from_id_salt("mov_art")
                .width(260.0)
                .selected_text(nome)
                .show_ui(ui, |ui| {
                    for a in app.arc.articoli.iter().filter(|a| a.gestione_magazzino) {
                        ui.selectable_value(&mut st.mov_art, Some(a.id), format!("{} {}", a.codice, a.descrizione));
                    }
                });
            data(ui, egui::Id::unique("mov_data"), &mut st.mov_data);
            ui.selectable_value(&mut st.mov_carico, true, "Carico");
            ui.selectable_value(&mut st.mov_carico, false, "Scarico");
            ui.label("Q.tà");
            quantita(ui, &mut st.mov_qta);
            testo(ui, &mut st.mov_causale, 160.0);
            if pulsante_primario(ui, "Registra") {
                registra = true;
            }
        });
    });
    if registra {
        if let Some(id) = app.stato.mov_art {
            let st = &app.stato;
            let mov = MovimentoManuale {
                id: 0,
                data: st.mov_data,
                id_articolo: id,
                qta_caricata: if st.mov_carico { st.mov_qta } else { 0.0 },
                qta_scaricata: if st.mov_carico { 0.0 } else { st.mov_qta },
                causale: st.mov_causale.clone(),
            };
            app.arc.aggiungi_movimento(mov);
            app.salva();
            app.info("Movimento registrato");
        } else {
            app.errore("Scegli il prodotto");
        }
    }
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        scheda(ui, |ui| {
            ui.set_width(660.0);
            ui.label(RichText::new("Giacenze").strong().color(BLU));
            egui::ScrollArea::vertical()
                .id_salt("giac")
                .max_height(ui.available_height() - 10.0)
                .show(ui, |ui| {
                    egui::Grid::new("giac_g").striped(true).num_columns(7).show(ui, |ui| {
                        for h in [
                            "Codice",
                            "Descrizione",
                            "Caricata",
                            "Scaricata",
                            "Giacenza",
                            "Impegnata",
                            "Disponibile",
                        ] {
                            ui.label(RichText::new(h).strong().color(BLU));
                        }
                        ui.end_row();
                        for a in app.arc.articoli.iter().filter(|a| a.gestione_magazzino) {
                            let x = g.get(&a.id).cloned().unwrap_or_default();
                            if ui
                                .selectable_label(app.stato.mov_art == Some(a.id), &a.codice)
                                .clicked()
                            {
                                app.stato.mov_art = Some(a.id);
                            }
                            ui.label(&a.descrizione);
                            ui.label(fattura_core::stampa::qta(x.caricata));
                            ui.label(fattura_core::stampa::qta(x.scaricata));
                            let col = if x.giacenza() < a.scorta_min {
                                ROSSO
                            } else {
                                Color32::BLACK
                            };
                            ui.label(
                                RichText::new(fattura_core::stampa::qta(x.giacenza()))
                                    .strong()
                                    .color(col),
                            );
                            ui.label(fattura_core::stampa::qta(x.impegnata));
                            ui.label(fattura_core::stampa::qta(x.disponibile()));
                            ui.end_row();
                        }
                    });
                });
        });
        scheda(ui, |ui| {
            ui.set_width(ui.available_width().max(300.0));
            ui.label(RichText::new("Movimenti del prodotto selezionato").strong().color(BLU));
            if let Some(id) = app.stato.mov_art {
                egui::ScrollArea::vertical().id_salt("movs").show(ui, |ui| {
                    egui::Grid::new("mov_g").striped(true).num_columns(4).show(ui, |ui| {
                        for h in ["Data", "Descrizione", "Carico", "Scarico"] {
                            ui.label(RichText::new(h).strong());
                        }
                        ui.end_row();
                        for (d, s, c, sc) in app.arc.movimenti_articolo(id) {
                            ui.label(data_it(d));
                            ui.label(s);
                            ui.label(if c != 0.0 {
                                fattura_core::stampa::qta(c)
                            } else {
                                String::new()
                            });
                            ui.label(if sc != 0.0 {
                                fattura_core::stampa::qta(sc)
                            } else {
                                String::new()
                            });
                            ui.end_row();
                        }
                    });
                });
            } else {
                ui.label(RichText::new("Clicca un codice nell'elenco delle giacenze.").color(GRIGIO));
            }
        });
    });
}

pub fn scadenze(app: &mut App, ui: &mut Ui) {
    let oggi = app.oggi();
    ui.horizontal(|ui| {
        titolo_sezione(ui, "Pagamenti e scadenze");
        ui.add_space(20.0);
        for (i, n) in ["Da incassare", "Da pagare", "Scaduti", "Pagati", "Tutti"]
            .iter()
            .enumerate()
        {
            ui.selectable_value(&mut app.filtro_scad, i as u8, *n);
        }
        ui.separator();
        ui.label("Data pagamento");
        data(ui, egui::Id::unique("pag_data"), &mut app.stato.pag_data);
        egui::ComboBox::from_id_salt("pag_ris")
            .selected_text(app.stato.pag_risorsa.clone())
            .show_ui(ui, |ui| {
                for r in &app.arc.risorse {
                    ui.selectable_value(&mut app.stato.pag_risorsa, r.clone(), r);
                }
            });
    });
    ui.add_space(6.0);
    let elenco = app.arc.scadenze_aperte();
    let f = app.filtro_scad;
    let mut azione: Option<(u64, usize, bool)> = None;
    let mut tot = 0.0;
    scheda(ui, |ui| {
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .max_height(ui.available_height() - 30.0)
            .show(ui, |ui| {
                egui::Grid::new("scad_g")
                    .striped(true)
                    .num_columns(6)
                    .min_col_width(70.0)
                    .show(ui, |ui| {
                        for h in ["Scadenza", "Documento", "Cliente / Fornitore", "Importo", "Stato", ""] {
                            ui.label(RichText::new(h).strong().color(BLU));
                        }
                        ui.end_row();
                        for (id, idx, s, cli, tit, incasso) in &elenco {
                            let ok = match f {
                                0 => *incasso && !s.pagata,
                                1 => !*incasso && !s.pagata,
                                2 => !s.pagata && s.data < oggi,
                                3 => s.pagata,
                                _ => true,
                            };
                            if !ok {
                                continue;
                            }
                            tot += s.importo;
                            let col = if !s.pagata && s.data < oggi {
                                ROSSO
                            } else {
                                Color32::BLACK
                            };
                            ui.label(RichText::new(data_it(s.data)).color(col));
                            ui.label(tit);
                            ui.label(cli);
                            ui.label(
                                RichText::new(format!("{}{}", if *incasso { "+" } else { "-" }, euro(s.importo)))
                                    .strong()
                                    .color(if *incasso { VERDE } else { ARANCIO }),
                            );
                            if s.pagata {
                                ui.label(
                                    RichText::new(format!(
                                        "Pagata il {}",
                                        s.data_pagamento.map(data_it).unwrap_or_default()
                                    ))
                                    .color(VERDE),
                                );
                                if ui.small_button("Annulla pagamento").clicked() {
                                    azione = Some((*id, *idx, false));
                                }
                            } else {
                                ui.label(if s.data < oggi {
                                    RichText::new("Scaduta").color(ROSSO)
                                } else {
                                    RichText::new("Da pagare").color(GRIGIO)
                                });
                                if ui
                                    .small_button(if *incasso { "✔ Incassata" } else { "✔ Pagata" })
                                    .clicked()
                                {
                                    azione = Some((*id, *idx, true));
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        ui.separator();
        ui.label(RichText::new(format!("Totale elenco: {}", euro(tot))).strong());
    });
    if let Some((id, idx, paga)) = azione {
        if paga {
            let d = app.stato.pag_data;
            let r = app.stato.pag_risorsa.clone();
            app.arc.segna_pagata(id, idx, d, &r);
            app.info("Pagamento registrato in prima nota");
        } else {
            app.arc.annulla_pagamento(id, idx);
            app.info("Pagamento annullato");
        }
        app.salva();
    }
}

pub fn prima_nota(app: &mut App, ui: &mut Ui) {
    titolo_sezione(ui, "Prima nota");
    ui.add_space(4.0);
    let mut registra = false;
    {
        let st = &mut app.stato;
        scheda(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Nuovo movimento").strong().color(BLU));
                data(ui, egui::Id::unique("pn_data"), &mut st.pn_data);
                ui.add(
                    egui::TextEdit::singleline(&mut st.pn_descr)
                        .hint_text("Descrizione")
                        .desired_width(260.0),
                );
                ui.selectable_value(&mut st.pn_entrata, true, "Entrata");
                ui.selectable_value(&mut st.pn_entrata, false, "Uscita");
                importo(ui, &mut st.pn_importo);
                egui::ComboBox::from_id_salt("pn_ris")
                    .selected_text(st.pn_risorsa.clone())
                    .show_ui(ui, |ui| {
                        for r in &app.arc.risorse {
                            ui.selectable_value(&mut st.pn_risorsa, r.clone(), r);
                        }
                    });
                if pulsante_primario(ui, "Registra") {
                    registra = true;
                }
            });
        });
    }
    if registra {
        let st = &app.stato;
        if st.pn_descr.trim().is_empty() || st.pn_importo == 0.0 {
            app.errore("Inserisci descrizione e importo");
        } else {
            let st = &app.stato;
            let mov = MovimentoPrimaNota {
                id: 0,
                data: st.pn_data,
                descrizione: st.pn_descr.clone(),
                risorsa: st.pn_risorsa.clone(),
                entrata: if st.pn_entrata { st.pn_importo } else { 0.0 },
                uscita: if st.pn_entrata { 0.0 } else { st.pn_importo },
                id_doc: None,
            };
            app.arc.aggiungi_prima_nota(mov);
            app.stato.pn_descr.clear();
            app.stato.pn_importo = 0.0;
            app.salva();
        }
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for r in app.arc.risorse.clone() {
            card(ui, &format!("Saldo {r}"), euro(app.arc.saldo_risorsa(&r)), BLU);
        }
    });
    ui.add_space(6.0);
    let mut elenco = app.arc.prima_nota.clone();
    elenco.sort_by(|a, b| b.data.cmp(&a.data).then(b.id.cmp(&a.id)));
    let mut elimina = None;
    scheda(ui, |ui| {
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("pn_g")
                .striped(true)
                .num_columns(6)
                .min_col_width(70.0)
                .show(ui, |ui| {
                    for h in ["Data", "Descrizione", "Risorsa", "Entrate", "Uscite", ""] {
                        ui.label(RichText::new(h).strong().color(BLU));
                    }
                    ui.end_row();
                    for m in &elenco {
                        ui.label(data_it(m.data));
                        ui.label(&m.descrizione);
                        ui.label(&m.risorsa);
                        ui.label(if m.entrata != 0.0 {
                            RichText::new(euro(m.entrata)).color(VERDE)
                        } else {
                            RichText::new("")
                        });
                        ui.label(if m.uscita != 0.0 {
                            RichText::new(euro(m.uscita)).color(ROSSO)
                        } else {
                            RichText::new("")
                        });
                        if m.id_doc.is_none() {
                            if ui.small_button("🗑").clicked() {
                                elimina = Some(m.id);
                            }
                        } else {
                            ui.label(RichText::new("da pagamento").small().color(GRIGIO));
                        }
                        ui.end_row();
                    }
                });
        });
    });
    if let Some(id) = elimina {
        app.arc.elimina_prima_nota(id);
        app.salva();
    }
}

pub fn analisi(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        titolo_sezione(ui, "Analisi vendite");
        ui.add_space(20.0);
        ui.label("Anno");
        ui.add(egui::DragValue::new(&mut app.anno).range(2000..=2100));
    });
    let mesi = app.arc.fatturato_mensile(app.anno);
    let prec = app.arc.fatturato_mensile(app.anno - 1);
    let tot: f64 = mesi.iter().sum();
    let tot_p: f64 = prec.iter().sum();
    ui.horizontal(|ui| {
        card(ui, &format!("Fatturato {}", app.anno), euro(tot), BLU);
        card(ui, &format!("Fatturato {}", app.anno - 1), euro(tot_p), GRIGIO);
        let var = if tot_p != 0.0 {
            format!("{} %", fmt_num((tot / tot_p - 1.0) * 100.0, 1))
        } else {
            "-".into()
        };
        card(ui, "Variazione", var, if tot >= tot_p { VERDE } else { ROSSO });
    });
    ui.add_space(8.0);
    scheda(ui, |ui| {
        ui.label(RichText::new("Fatturato mensile (imponibile)").strong().color(BLU));
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width().min(900.0), 220.0), egui::Sense::hover());
        let p = ui.painter_at(rect);
        let max = mesi.iter().chain(prec.iter()).cloned().fold(1.0, f64::max);
        let w = rect.width() / 12.0;
        let nomi = [
            "Gen", "Feb", "Mar", "Apr", "Mag", "Giu", "Lug", "Ago", "Set", "Ott", "Nov", "Dic",
        ];
        for i in 0..12 {
            let x0 = rect.left() + i as f32 * w;
            let base = rect.bottom() - 18.0;
            let hh = |v: f64| ((v.max(0.0) / max) as f32) * (rect.height() - 40.0);
            let r1 = egui::Rect::from_min_max(
                egui::pos2(x0 + w * 0.18, base - hh(prec[i])),
                egui::pos2(x0 + w * 0.46, base),
            );
            let r2 = egui::Rect::from_min_max(
                egui::pos2(x0 + w * 0.5, base - hh(mesi[i])),
                egui::pos2(x0 + w * 0.82, base),
            );
            p.rect_filled(r1, 2.0, Color32::from_rgb(0xc0, 0xcc, 0xdc));
            p.rect_filled(r2, 2.0, BLU);
            p.text(
                egui::pos2(x0 + w / 2.0, rect.bottom() - 8.0),
                egui::Align2::CENTER_CENTER,
                nomi[i],
                egui::TextStyle::Small.resolve(ui.style()),
                GRIGIO,
            );
            if mesi[i] > 0.0 {
                p.text(
                    egui::pos2(x0 + w * 0.66, base - hh(mesi[i]) - 8.0),
                    egui::Align2::CENTER_CENTER,
                    format!("{:.0}", mesi[i]),
                    egui::TextStyle::Small.resolve(ui.style()),
                    BLU,
                );
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("■").color(BLU));
            ui.label(format!("{}", app.anno));
            ui.label(RichText::new("■").color(Color32::from_rgb(0xc0, 0xcc, 0xdc)));
            ui.label(format!("{}", app.anno - 1));
        });
    });
    ui.add_space(6.0);
    ui.horizontal_top(|ui| {
        scheda(ui, |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Migliori clienti").strong().color(BLU));
            egui::Grid::new("top_cli").striped(true).num_columns(2).show(ui, |ui| {
                for (c, v) in app.arc.fatturato_clienti(app.anno).iter().take(10) {
                    ui.label(c);
                    ui.label(euro(*v));
                    ui.end_row();
                }
            });
        });
        scheda(ui, |ui| {
            ui.set_width(520.0);
            ui.label(RichText::new("Prodotti più venduti").strong().color(BLU));
            egui::Grid::new("top_art").striped(true).num_columns(3).show(ui, |ui| {
                for (c, q, v) in app.arc.venduto_articoli(app.anno).iter().take(10) {
                    ui.label(c);
                    ui.label(fattura_core::stampa::qta(*q));
                    ui.label(euro(*v));
                    ui.end_row();
                }
            });
        });
    });
}

pub fn impostazioni(app: &mut App, ui: &mut Ui) {
    titolo_sezione(ui, "Impostazioni");
    ui.horizontal_wrapped(|ui| {
        for (i, n) in [
            "Azienda",
            "Opzioni fiscali",
            "Codici Iva",
            "Pagamenti",
            "Archivio",
            "Tipi di documento",
            "Home",
        ]
        .iter()
        .enumerate()
        {
            if ui
                .add(egui::Button::selectable(
                    app.stato.imp_tab == i as u8,
                    RichText::new(*n).strong(),
                ))
                .clicked()
            {
                app.stato.imp_tab = i as u8;
            }
        }
    });
    ui.add_space(6.0);
    let mut cambiato = false;
    let tab = app.stato.imp_tab;
    let mut contenuto = |ui: &mut Ui| match tab {
        0 => {
            let az = &mut app.arc.azienda;
            scheda(ui, |ui| {
                egui::Grid::new("az")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        let mut r = |ui: &mut Ui, k: &str, v: &mut String, w: f32| {
                            ui.label(k);
                            if testo(ui, v, w).lost_focus() {
                                cambiato = true;
                            }
                            ui.end_row();
                        };
                        r(ui, "Ragione sociale", &mut az.nome, 340.0);
                        r(ui, "Ragione sociale (2ª riga)", &mut az.nome2, 340.0);
                        r(ui, "Indirizzo", &mut az.indirizzo, 340.0);
                        r(ui, "CAP", &mut az.cap, 70.0);
                        r(ui, "Città", &mut az.citta, 220.0);
                        r(ui, "Provincia", &mut az.prov, 40.0);
                        r(ui, "Nazione", &mut az.nazione, 40.0);
                        r(ui, "Partita IVA", &mut az.partita_iva, 160.0);
                        r(ui, "Codice fiscale", &mut az.codice_fiscale, 200.0);
                        r(ui, "Telefono", &mut az.tel, 200.0);
                        r(ui, "E-mail", &mut az.email, 260.0);
                        r(ui, "PEC", &mut az.pec, 260.0);
                        r(ui, "Registro imprese / REA", &mut az.registro_imprese, 260.0);
                        r(ui, "IBAN", &mut az.iban, 300.0);
                    });
            });
        }
        1 => {
            let az = &mut app.arc.azienda;
            scheda(ui, |ui| {
                egui::Grid::new("fisc")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Regime fiscale");
                        egui::ComboBox::from_id_salt("rf")
                            .width(300.0)
                            .selected_text(az.regime_fiscale.clone())
                            .show_ui(ui, |ui| {
                                for (c, n) in [
                                    ("RF01", "Ordinario"),
                                    ("RF02", "Contribuenti minimi"),
                                    ("RF19", "Regime forfettario"),
                                ] {
                                    if ui
                                        .selectable_value(&mut az.regime_fiscale, c.to_string(), format!("{c} - {n}"))
                                        .changed()
                                    {
                                        cambiato = true;
                                    }
                                }
                            });
                        ui.end_row();
                        ui.label("Ritenuta d'acconto");
                        ui.horizontal(|ui| {
                            cambiato |= ui
                                .checkbox(&mut az.usa_ritenuta, "Applica nei nuovi documenti")
                                .changed();
                            cambiato |= percentuale(ui, &mut az.perc_ritenuta_default).changed();
                            ui.label("su");
                            cambiato |= percentuale(ui, &mut az.perc_imponibile_ritenuta).changed();
                            ui.label("dell'imponibile");
                        });
                        ui.end_row();
                        ui.label("Cassa previdenziale / rivalsa");
                        ui.horizontal(|ui| {
                            cambiato |= ui
                                .checkbox(&mut az.usa_cassa_prev, "Applica nei nuovi documenti")
                                .changed();
                            cambiato |= percentuale(ui, &mut az.perc_cassa_prev_default).changed();
                            ui.label("Tipo");
                            cambiato |= testo(ui, &mut az.tipo_cassa_prev, 60.0).changed();
                        });
                        ui.end_row();
                        ui.label("Bollo virtuale");
                        ui.horizontal(|ui| {
                            cambiato |= ui
                                .checkbox(&mut az.proponi_bollo, "Proponi oltre € 77,47 non soggetti a Iva")
                                .changed();
                            cambiato |= importo(ui, &mut az.importo_bollo).changed();
                        });
                        ui.end_row();
                        ui.label("Prezzi nelle vendite");
                        cambiato |= ui
                            .checkbox(
                                &mut az.prezzi_ivati_vendite,
                                "Nuovi documenti di vendita con prezzi Iva inclusa",
                            )
                            .changed();
                        ui.end_row();
                        ui.label("Codice Iva predefinito");
                        egui::ComboBox::from_id_salt("ivadef")
                            .selected_text(app.arc.cod_iva_default.clone())
                            .show_ui(ui, |ui| {
                                for c in &app.arc.codici_iva {
                                    cambiato |= ui
                                        .selectable_value(
                                            &mut app.arc.cod_iva_default,
                                            c.codice.clone(),
                                            format!("{} - {}", c.codice, c.descrizione),
                                        )
                                        .changed();
                                }
                            });
                        ui.end_row();
                    });
            });
        }
        2 => {
            let mut elimina = None;
            scheda(ui, |ui| {
                if pulsante(ui, "+ Nuovo codice Iva") {
                    app.arc.codici_iva.push(CodiceIva {
                        codice: format!("C{}", app.arc.codici_iva.len() + 1),
                        descrizione: "Nuovo".into(),
                        classe: ClasseIva::Imponibile,
                        ..Default::default()
                    });
                    cambiato = true;
                }
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    egui::Grid::new("iva_g").striped(true).num_columns(9).show(ui, |ui| {
                        for h in [
                            "Codice",
                            "Descrizione",
                            "%",
                            "Tipo",
                            "Natura (FE)",
                            "% indetr.",
                            "Riferimento normativo",
                            "Note",
                            "",
                        ] {
                            ui.label(RichText::new(h).strong().color(BLU));
                        }
                        ui.end_row();
                        for (i, c) in app.arc.codici_iva.iter_mut().enumerate() {
                            cambiato |= testo(ui, &mut c.codice, 50.0).changed();
                            cambiato |= testo(ui, &mut c.descrizione, 220.0).changed();
                            cambiato |= percentuale(ui, &mut c.perc).changed();
                            egui::ComboBox::from_id_salt(("cl", i))
                                .width(210.0)
                                .selected_text(c.classe.label())
                                .show_ui(ui, |ui| {
                                    for k in ClasseIva::ALL {
                                        cambiato |= ui.selectable_value(&mut c.classe, k, k.label()).changed();
                                    }
                                });
                            cambiato |= testo(ui, &mut c.natura, 50.0).changed();
                            cambiato |= percentuale(ui, &mut c.perc_indetraibile)
                                .on_hover_text("Parte dell'Iva sugli acquisti che non si può detrarre (100 = tutta)")
                                .changed();
                            cambiato |= testo(ui, &mut c.riferimento_normativo, 260.0).changed();
                            cambiato |= testo(ui, &mut c.note, 180.0).changed();
                            if ui.small_button("🗑").clicked() {
                                elimina = Some(i);
                            }
                            ui.end_row();
                        }
                    });
                });
            });
            if let Some(i) = elimina {
                let cod = app.arc.codici_iva[i].codice.clone();
                if app
                    .arc
                    .documenti
                    .iter()
                    .any(|d| d.righe.iter().any(|r| r.cod_iva == cod))
                {
                    app.errore("Codice usato nei documenti: non si può eliminare");
                } else {
                    app.arc.codici_iva.remove(i);
                    cambiato = true;
                }
            }
        }
        3 => {
            let mut elimina = None;
            scheda(ui, |ui| {
                if pulsante(ui, "+ Nuovo pagamento") {
                    app.arc.pagamenti.push(Pagamento {
                        nome: "Nuovo pagamento".into(),
                        categoria: "Bonifico".into(),
                        rate: vec![Rata {
                            giorni: 30,
                            perc: 100.0,
                            fine_mese: true,
                        }],
                    });
                    cambiato = true;
                }
                egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, p) in app.arc.pagamenti.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            cambiato |= testo(ui, &mut p.nome, 220.0).changed();
                            egui::ComboBox::from_id_salt(("pc", i))
                                .selected_text(p.categoria.clone())
                                .show_ui(ui, |ui| {
                                    for c in fattura_core::defaults::CATEGORIE_PAGAMENTO {
                                        cambiato |= ui.selectable_value(&mut p.categoria, c.to_string(), c).changed();
                                    }
                                });
                            let mut rimuovi = None;
                            for (j, r) in p.rate.iter_mut().enumerate() {
                                ui.separator();
                                ui.label(format!("Rata {}:", j + 1));
                                let mut g = r.giorni as f64;
                                if ui
                                    .add(egui::DragValue::new(&mut g).range(0.0..=720.0).speed(0.0).suffix(" gg"))
                                    .changed()
                                {
                                    r.giorni = g as i64;
                                    cambiato = true;
                                }
                                cambiato |= percentuale(ui, &mut r.perc).changed();
                                cambiato |= ui.checkbox(&mut r.fine_mese, "F.M.").changed();
                                if ui.small_button("✕").clicked() {
                                    rimuovi = Some(j);
                                }
                            }
                            if let Some(j) = rimuovi {
                                p.rate.remove(j);
                                cambiato = true;
                            }
                            if p.rate.len() < 8 && ui.small_button("+ rata").clicked() {
                                let g = p.rate.last().map(|r| r.giorni + 30).unwrap_or(0);
                                p.rate.push(Rata {
                                    giorni: g,
                                    perc: 0.0,
                                    fine_mese: true,
                                });
                                let n = p.rate.len() as f64;
                                for r in &mut p.rate {
                                    r.perc = 100.0 / n;
                                }
                                cambiato = true;
                            }
                            if ui.small_button("🗑").clicked() {
                                elimina = Some(i);
                            }
                        });
                    }
                });
            });
            if let Some(i) = elimina {
                app.arc.pagamenti.remove(i);
                cambiato = true;
            }
        }
        5 => {
            if let Some(errore) = app.tipi_nascosti_errore.clone() {
                let mut azione = 0;
                scheda(ui, |ui| {
                    ui.label(RichText::new(errore).color(Color32::from_rgb(180, 40, 40)));
                    ui.label("Le spunte restano bloccate per non perdere la scelta salvata.");
                    ui.horizontal(|ui| {
                        if ui.button("Riprova a leggere").clicked() {
                            azione = 1;
                        }
                        if ui.button("Azzera (mostra tutti i tipi)").clicked() {
                            azione = 2;
                        }
                    });
                });
                match azione {
                    1 => app.rileggi_tipi_nascosti(),
                    2 => app.azzera_tipi_nascosti(),
                    _ => {}
                }
            }
            let bloccato = app.tipi_nascosti_errore.is_some();
            let mut nascosti = app.tipi_nascosti.clone();
            scheda(ui, |ui| {
                if bloccato {
                    ui.disable();
                }
                ui.label("Togli la spunta ai tipi che vuoi nascondere.");
                ui.label("Puoi consultare i documenti esistenti con «Mostra tipi nascosti» in Vendite e Acquisti.");
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (titolo, tipi) in [
                        ("Vendite", TipoDoc::VENDITE.as_slice()),
                        ("Acquisti", TipoDoc::ACQUISTI.as_slice()),
                    ] {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(titolo).strong().color(BLU));
                            for tipo in tipi {
                                let mut visibile = !nascosti.contains(tipo);
                                if ui.checkbox(&mut visibile, tipo.info().nome).changed() {
                                    if visibile {
                                        nascosti.remove(tipo);
                                    } else {
                                        nascosti.insert(*tipo);
                                    }
                                }
                            }
                        });
                    }
                });
            });
            if nascosti != app.tipi_nascosti {
                app.imposta_tipi_nascosti(nascosti);
            }
        }
        6 => {
            scheda(ui, |ui| {
                ui.label(RichText::new("Vista all’avvio").strong().color(BLU));
                let mut riepilogo = app.riepilogo_all_avvio;
                ui.horizontal_wrapped(|ui| {
                    ui.radio_value(&mut riepilogo, false, "Home operativa");
                    ui.radio_value(&mut riepilogo, true, "Riepilogo");
                });
                if riepilogo != app.riepilogo_all_avvio {
                    app.imposta_riepilogo_all_avvio(riepilogo);
                }
            });
        }
        _ => {
            scheda(ui, |ui| {
                ui.label(RichText::new("Archivio in uso").strong().color(BLU));
                ui.label(
                    app.percorso
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "(non salvato)".into()),
                );
                ui.add_space(4.0);
                let righe_db: Vec<(&str, i64)> = app.store.as_ref().map(|s| s.conteggi()).unwrap_or_default();
                egui::Grid::new("db_info").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                    ui.label("Database");
                    ui.label(RichText::new("SQLite (file .sqlite), nessun server da installare").strong());
                    ui.end_row();
                    ui.label("Struttura");
                    ui.label("Una tabella per anagrafiche, prodotti, documenti, righe, scadenze, magazzino e prima nota, con indici per le ricerche");
                    ui.end_row();
                    ui.label("Salvataggio");
                    ui.label("A ogni modifica si scrivono solo i record cambiati, in una transazione");
                    ui.end_row();
                    ui.label("Contenuto");
                    let testo = if righe_db.is_empty() {
                        format!("{} anagrafiche, {} prodotti, {} documenti (archivio d'esempio in memoria)", app.arc.anagrafiche.len(), app.arc.articoli.len(), app.arc.documenti.len())
                    } else {
                        righe_db.iter().map(|(n, c)| format!("{c} {n}")).collect::<Vec<_>>().join(", ")
                    };
                    ui.label(testo);
                    ui.end_row();
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if pulsante(ui, "📂 Apri archivio...") {
                        app.seleziona_archivio();
                    }
                    if pulsante(ui, "🗋 Nuovo archivio vuoto...") {
                        if let Some(p) = rfd::FileDialog::new().set_file_name("archivio.sqlite").save_file() {
                            app.nuovo_archivio(p, false);
                        }
                    }
                    if pulsante(ui, "🗋 Nuovo archivio d'esempio...") {
                        if let Some(p) = rfd::FileDialog::new().set_file_name("esempio.sqlite").save_file() {
                            app.nuovo_archivio(p, true);
                        }
                    }
                    if pulsante(ui, "📥 Importa da Easyfatt...") {
                        crate::ui_import::apri(app);
                    }
                    if pulsante(ui, "🗐 Copia di sicurezza...") {
                        let nome = format!("backup_{}.sqlite", app.oggi().format("%Y%m%d"));
                        if let Some(p) = rfd::FileDialog::new().set_file_name(&nome).save_file() {
                            let r = match &app.store {
                                Some(st) => st.copia_in(&p),
                                None => Err("Nessun database aperto".into()),
                            };
                            match r {
                                Ok(_) => app.info(format!("Copia salvata in {}", p.display())),
                                Err(e) => app.errore(e),
                            }
                        }
                    }
                });
                ui.add_space(10.0);
                ui.label(RichText::new("Risorse (cassa, conti bancari)").strong().color(BLU));
                ui.horizontal(|ui| {
                    for r in &app.arc.risorse {
                        ui.label(RichText::new(r).strong());
                    }
                    testo(ui, &mut app.stato.nuova_risorsa, 140.0);
                    if ui.button("Aggiungi").clicked() && !app.stato.nuova_risorsa.trim().is_empty() {
                        app.arc.risorse.push(app.stato.nuova_risorsa.trim().to_string());
                        app.stato.nuova_risorsa.clear();
                        cambiato = true;
                    }
                });
            });
        }
    };
    if matches!(tab, 2 | 3) {
        contenuto(ui);
    } else {
        egui::ScrollArea::both().id_salt(tab).show(ui, contenuto);
    }
    if cambiato {
        app.salva();
    }
}

#[cfg(test)]
mod tests_home {
    use super::*;
    use fattura_core::{Anagrafica, Documento};

    #[test]
    fn home_mostra_i_dati_dei_documenti_solo_dopo_una_ricerca() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = App::new(&cc, None, Some("non-salvato.png".into()), Some("home".into()));
        app.arc = Default::default();
        let cliente = "Cliente riservato";
        let id = app.arc.salva_anagrafica(Anagrafica {
            denominazione: cliente.into(),
            ..Default::default()
        });
        let mut d = Documento::nuovo(TipoDoc::Q, NaiveDate::from_ymd_opt(2023, 1, 15).unwrap());
        app.arc.imposta_cliente(&mut d, id);
        app.arc.salva_documento(d);

        let testi = |app: &mut App| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| match app.sezione {
                Sezione::Home => home(app, ui),
                Sezione::Riepilogo => riepilogo(app, ui),
                _ => panic!("Vista inattesa"),
            });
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
        let iniziale = testi(&mut app);
        assert!(iniziale.iter().any(|t| t == "Nuovo preventivo"));
        assert!(!iniziale.iter().any(|t| t == cliente || t.starts_with("Fatturato")));

        app.stato.ricerca_home = Some(RicercaHome::Documenti);
        assert!(!testi(&mut app).iter().any(|t| t == cliente));
        app.cerca = "riservato".into();
        assert!(testi(&mut app).iter().any(|t| t == cliente));

        app.vai(Sezione::Riepilogo);
        assert!(testi(&mut app).iter().any(|t| t.starts_with("Fatturato")));
        app.info("PDF salvato: preventivo.pdf");
        app.vai(Sezione::Home);
        assert!(app.messaggio.is_none());
        assert!(app.cerca.is_empty());
        assert!(app.stato.ricerca_home.is_none());
        assert!(!testi(&mut app).iter().any(|t| t == cliente));

        app.tutti_anni = false;
        app.anno = 2026;
        app.apri_documento(app.arc.documenti[0].clone());
        assert_eq!(app.anno, 2023);
    }
}
