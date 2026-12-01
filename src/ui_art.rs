//! Prodotti: elenco con giacenza e scheda.

use egui::{RichText, Ui};
use fattura_core::Articolo;

use crate::app::{App, Azione, Editor};
use crate::widgets::*;

pub fn sezione(app: &mut App, ui: &mut Ui) {
    if let Editor::Articolo(_) = &app.editor {
        scheda_articolo(app, ui);
        return;
    }
    ui.horizontal(|ui| {
        titolo_sezione(ui, "Prodotti");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.cerca)
                    .hint_text("Cerca per codice o descrizione…")
                    .desired_width(250.0),
            );
        });
    });
    ui.horizontal_wrapped(|ui| {
        if pulsante_primario(ui, "+ Nuovo") {
            let codice = app.arc.prossimo_codice_articolo();
            app.editor = Editor::Articolo(Box::new(Articolo {
                codice,
                udm: "pz".into(),
                cod_iva: app.arc.cod_iva_default.clone(),
                gestione_magazzino: true,
                ..Default::default()
            }));
        }
        let sel = app.sel_art.and_then(|id| app.arc.articolo(id).cloned());
        ui.add_enabled_ui(sel.is_some(), |ui| {
            if pulsante(ui, "✏ Modifica") {
                if let Some(a) = sel.clone() {
                    app.editor = Editor::Articolo(Box::new(a));
                }
            }
            if pulsante(ui, "🗐 Duplica") {
                if let Some(mut a) = sel.clone() {
                    a.id = 0;
                    a.codice = app.arc.prossimo_codice_articolo();
                    app.editor = Editor::Articolo(Box::new(a));
                }
            }
            if pulsante(ui, "🗑 Elimina") {
                if let Some(a) = &sel {
                    if app.arc.articolo_usato(a.id) {
                        app.errore("Non si può eliminare: il prodotto è usato in documenti o movimenti");
                    } else {
                        app.conferma = Some((
                            format!("Eliminare \"{}\"?", a.descrizione),
                            Azione::EliminaArticolo(a.id),
                        ));
                    }
                }
            }
        });
        if pulsante(ui, "💾 Esporta CSV") {
            let g = app.arc.giacenze();
            let rows: Vec<Vec<String>> = app
                .arc
                .articoli
                .iter()
                .map(|a| {
                    vec![
                        a.codice.clone(),
                        a.descrizione.clone(),
                        a.categoria.clone(),
                        a.udm.clone(),
                        a.cod_iva.clone(),
                        fmt_num(a.prezzo_netto[0], 2),
                        fmt_num(a.costo, 2),
                        fattura_core::stampa::qta(g.get(&a.id).map(|g| g.giacenza()).unwrap_or(0.0)),
                    ]
                })
                .collect();
            let csv = fattura_core::store::csv(
                &[
                    "Codice",
                    "Descrizione",
                    "Categoria",
                    "U.m.",
                    "Cod. IVA",
                    "Listino 1",
                    "Costo",
                    "Giacenza",
                ],
                &rows,
            );
            crate::ui_anag::salva_testo(app, "prodotti.csv", &csv);
        }
    });
    ui.add_space(6.0);
    let giac = app.arc.giacenze();
    let elenco: Vec<Articolo> = app
        .arc
        .articoli
        .iter()
        .filter(|a| {
            contiene(
                &format!("{} {} {} {}", a.codice, a.descrizione, a.categoria, a.cod_barre),
                &app.cerca,
            )
        })
        .cloned()
        .collect();
    scheda(ui, |ui| {
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("art")
                .striped(true)
                .num_columns(8)
                .min_col_width(50.0)
                .show(ui, |ui| {
                    for h in [
                        "Codice",
                        "Descrizione",
                        "Categoria",
                        "U.m.",
                        "Iva",
                        "Listino 1",
                        "Costo",
                        "Giacenza",
                    ] {
                        ui.label(RichText::new(h).strong().color(BLU));
                    }
                    ui.end_row();
                    for a in &elenco {
                        let sel = app.sel_art == Some(a.id);
                        let r = ui.selectable_label(sel, &a.codice);
                        let r2 = ui.selectable_label(sel, &a.descrizione);
                        ui.label(&a.categoria);
                        ui.label(&a.udm);
                        ui.label(&a.cod_iva);
                        ui.label(euro(a.prezzo_netto[0]));
                        ui.label(euro(a.costo));
                        if a.gestione_magazzino {
                            let g = giac.get(&a.id).map(|g| g.giacenza()).unwrap_or(0.0);
                            let col = if g < a.scorta_min { ROSSO } else { egui::Color32::BLACK };
                            ui.label(RichText::new(fattura_core::stampa::qta(g)).color(col));
                        } else {
                            ui.label(RichText::new("-").color(GRIGIO));
                        }
                        ui.end_row();
                        if r.clicked() || r2.clicked() {
                            app.sel_art = Some(a.id);
                        }
                        if r.double_clicked() || r2.double_clicked() {
                            app.editor = Editor::Articolo(Box::new(a.clone()));
                        }
                    }
                });
            if elenco.is_empty() {
                ui.label(RichText::new("Nessun prodotto. Premi \"Nuovo\" per inserirne uno.").color(GRIGIO));
            }
        });
    });
}

fn scheda_articolo(app: &mut App, ui: &mut Ui) {
    let iva: Vec<(String, String, f64)> = app
        .arc
        .codici_iva
        .iter()
        .map(|c| (c.codice.clone(), c.descrizione.clone(), c.perc))
        .collect();
    let fornitori: Vec<(u64, String)> = app
        .arc
        .anagrafiche
        .iter()
        .filter(|a| a.tipo.is_fornitore())
        .map(|a| (a.id, a.denominazione.clone()))
        .collect();
    let giac = app.arc.giacenze();
    let Editor::Articolo(a) = &mut app.editor else { return };
    let mut salva = false;
    let mut annulla = false;
    ui.horizontal(|ui| {
        titolo_sezione(ui, if a.id == 0 { "Nuovo prodotto" } else { "Scheda prodotto" });
        ui.add_space(20.0);
        if pulsante_primario(ui, "✔ Salva") {
            salva = true;
        }
        if pulsante(ui, "Annulla") {
            annulla = true;
        }
    });
    ui.add_space(6.0);
    let perc = iva.iter().find(|c| c.0 == a.cod_iva).map(|c| c.2).unwrap_or(0.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        let layout = if ui.available_width() >= 930.0 {
            egui::Layout::left_to_right(egui::Align::Min)
        } else {
            egui::Layout::top_down(egui::Align::Min)
        };
        ui.with_layout(layout, |ui| {
            scheda(ui, |ui| {
                ui.set_width(470.0);
                egui::Grid::new("art_g")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Codice");
                        testo(ui, &mut a.codice, 140.0);
                        ui.end_row();
                        ui.label("Descrizione");
                        ui.add(
                            egui::TextEdit::multiline(&mut a.descrizione)
                                .desired_rows(2)
                                .desired_width(320.0),
                        );
                        ui.end_row();
                        ui.label("Categoria");
                        testo(ui, &mut a.categoria, 200.0);
                        ui.end_row();
                        ui.label("Sottocategoria");
                        testo(ui, &mut a.sottocategoria, 200.0);
                        ui.end_row();
                        ui.label("Unità di misura");
                        egui::ComboBox::from_id_salt("udm")
                            .selected_text(a.udm.clone())
                            .show_ui(ui, |ui| {
                                for u in fattura_core::defaults::UNITA_MISURA {
                                    ui.selectable_value(&mut a.udm, u.to_string(), u);
                                }
                            });
                        ui.end_row();
                        ui.label("Codice IVA");
                        egui::ComboBox::from_id_salt("art_iva")
                            .width(260.0)
                            .selected_text(a.cod_iva.clone())
                            .show_ui(ui, |ui| {
                                for (c, d, _) in &iva {
                                    ui.selectable_value(&mut a.cod_iva, c.clone(), format!("{c} - {d}"));
                                }
                            });
                        ui.end_row();
                        ui.label("Codice a barre");
                        testo(ui, &mut a.cod_barre, 200.0);
                        ui.end_row();
                        ui.label("Produttore");
                        testo(ui, &mut a.produttore, 200.0);
                        ui.end_row();
                    });
            });
            scheda(ui, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new("Prezzi").strong().color(BLU));
                egui::Grid::new("art_p")
                    .num_columns(3)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("");
                        ui.label("Netto");
                        ui.label("Ivato");
                        ui.end_row();
                        for i in 0..3 {
                            ui.label(format!("Listino {}", i + 1));
                            prezzo(ui, &mut a.prezzo_netto[i]);
                            let mut ivato = fattura_core::calc::round2(a.prezzo_netto[i] * (1.0 + perc / 100.0));
                            if importo(ui, &mut ivato).changed() {
                                a.prezzo_netto[i] = ivato / (1.0 + perc / 100.0);
                            }
                            ui.end_row();
                        }
                        ui.label("Costo d'acquisto");
                        prezzo(ui, &mut a.costo);
                        ui.end_row();
                        if a.costo > 0.0 && a.prezzo_netto[0] > 0.0 {
                            ui.label("Ricarico");
                            ui.label(format!("{} %", fmt_num((a.prezzo_netto[0] / a.costo - 1.0) * 100.0, 1)));
                            ui.end_row();
                        }
                    });
                ui.add_space(8.0);
                ui.label(RichText::new("Fornitore e magazzino").strong().color(BLU));
                egui::Grid::new("art_m")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Fornitore");
                        let nome = a
                            .id_fornitore
                            .and_then(|id| fornitori.iter().find(|f| f.0 == id))
                            .map(|f| f.1.clone())
                            .unwrap_or_default();
                        egui::ComboBox::from_id_salt("forn")
                            .width(220.0)
                            .selected_text(nome)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut a.id_fornitore, None, "(nessuno)");
                                for (id, n) in &fornitori {
                                    ui.selectable_value(&mut a.id_fornitore, Some(*id), n);
                                }
                            });
                        ui.end_row();
                        ui.label("Cod. fornitore");
                        testo(ui, &mut a.cod_articolo_forn, 140.0);
                        ui.end_row();
                        ui.label("Magazzino");
                        ui.checkbox(&mut a.gestione_magazzino, "Gestisci giacenza");
                        ui.end_row();
                        ui.label("Scorta minima");
                        quantita(ui, &mut a.scorta_min);
                        ui.end_row();
                        ui.label("Ubicazione");
                        testo(ui, &mut a.ubicazione, 140.0);
                        ui.end_row();
                        if a.id != 0 {
                            let g = giac.get(&a.id).cloned().unwrap_or_default();
                            ui.label("Giacenza");
                            ui.label(
                                RichText::new(format!(
                                    "{}  (impegnata {}, in arrivo {})",
                                    fattura_core::stampa::qta(g.giacenza()),
                                    fattura_core::stampa::qta(g.impegnata),
                                    fattura_core::stampa::qta(g.in_arrivo)
                                ))
                                .strong(),
                            );
                            ui.end_row();
                        }
                    });
            });
        });
        scheda(ui, |ui| {
            ui.label(RichText::new("Note").strong().color(BLU));
            ui.add(
                egui::TextEdit::multiline(&mut a.note)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
        });
    });
    if salva {
        let a = (**a).clone();
        if a.descrizione.trim().is_empty() {
            app.errore("Inserisci la descrizione");
            return;
        }
        if app
            .arc
            .articoli
            .iter()
            .any(|x| x.id != a.id && x.codice.eq_ignore_ascii_case(&a.codice))
        {
            app.errore("Esiste già un prodotto con questo codice");
            return;
        }
        let id = app.arc.salva_articolo(a);
        app.sel_art = Some(id);
        app.editor = Editor::Nessuno;
        app.salva();
        app.info("Prodotto salvato");
    } else if annulla {
        app.editor = Editor::Nessuno;
    }
}
