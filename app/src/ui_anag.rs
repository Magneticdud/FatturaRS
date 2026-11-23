//! Clienti e fornitori: elenco e scheda.

use egui::{RichText, Ui};
use fattura_core::{Anagrafica, TipoAnagrafica};

use crate::app::{App, Azione, Editor};
use crate::widgets::*;

pub fn sezione(app: &mut App, ui: &mut Ui, clienti: bool) {
    if let Editor::Anagrafica(_) = &app.editor {
        scheda_anagrafica(app, ui);
        return;
    }
    let nome = if clienti { "Clienti" } else { "Fornitori" };
    ui.horizontal(|ui| {
        titolo_sezione(ui, nome);
        ui.add_space(20.0);
        if pulsante_primario(ui, "+ Nuovo") {
            let codice = app.arc.prossimo_codice_anagrafica();
            app.editor = Editor::Anagrafica(Box::new(Anagrafica {
                tipo: if clienti {
                    TipoAnagrafica::Cliente
                } else {
                    TipoAnagrafica::Fornitore
                },
                codice,
                nazione: "IT".into(),
                ..Default::default()
            }));
        }
        let sel = app.sel_anag.and_then(|id| app.arc.anagrafica(id).cloned());
        ui.add_enabled_ui(sel.is_some(), |ui| {
            if pulsante(ui, "✏ Modifica") {
                if let Some(a) = sel.clone() {
                    app.editor = Editor::Anagrafica(Box::new(a));
                }
            }
            if pulsante(ui, "🗑 Elimina") {
                if let Some(a) = &sel {
                    if app.arc.anagrafica_usata(a.id) {
                        app.errore("Non si può eliminare: ci sono documenti intestati a questa anagrafica");
                    } else {
                        app.conferma = Some((
                            format!("Eliminare \"{}\"?", a.denominazione),
                            Azione::EliminaAnagrafica(a.id),
                        ));
                    }
                }
            }
            if pulsante(ui, "🗋 Nuovo documento") {
                if let Some(a) = &sel {
                    let tipo = if clienti {
                        fattura_core::TipoDoc::I
                    } else {
                        fattura_core::TipoDoc::H
                    };
                    let mut d = app.arc.nuovo_documento(tipo, app.oggi());
                    app.arc.imposta_cliente(&mut d, a.id);
                    app.editor = Editor::Documento(Box::new(d));
                    app.vai(if clienti {
                        crate::app::Sezione::Vendite
                    } else {
                        crate::app::Sezione::Acquisti
                    });
                }
            }
        });
        if pulsante(ui, "💾 Esporta CSV") {
            esporta_csv(app, clienti);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.cerca)
                    .hint_text("🔍 Cerca...")
                    .desired_width(220.0),
            );
        });
    });
    ui.add_space(6.0);

    let elenco: Vec<Anagrafica> = app
        .arc
        .anagrafiche
        .iter()
        .filter(|a| {
            if clienti {
                a.tipo.is_cliente()
            } else {
                a.tipo.is_fornitore()
            }
        })
        .filter(|a| {
            contiene(
                &format!(
                    "{} {} {} {} {}",
                    a.codice, a.denominazione, a.citta, a.partita_iva, a.email
                ),
                &app.cerca,
            )
        })
        .cloned()
        .collect();

    scheda(ui, |ui| {
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("anag")
                .striped(true)
                .num_columns(7)
                .min_col_width(60.0)
                .show(ui, |ui| {
                    for h in [
                        "Cod.",
                        "Denominazione",
                        "Città",
                        "Prov.",
                        "Partita IVA",
                        "Telefono",
                        "E-mail",
                    ] {
                        ui.label(RichText::new(h).strong().color(BLU));
                    }
                    ui.end_row();
                    for a in &elenco {
                        let sel = app.sel_anag == Some(a.id);
                        let r = ui.selectable_label(sel, &a.codice);
                        let r2 = ui.selectable_label(sel, RichText::new(&a.denominazione).strong());
                        ui.label(&a.citta);
                        ui.label(&a.prov);
                        ui.label(&a.partita_iva);
                        ui.label(if a.tel.is_empty() { &a.cell } else { &a.tel });
                        ui.label(&a.email);
                        ui.end_row();
                        if r.clicked() || r2.clicked() {
                            app.sel_anag = Some(a.id);
                        }
                        if r.double_clicked() || r2.double_clicked() {
                            app.editor = Editor::Anagrafica(Box::new(a.clone()));
                        }
                    }
                });
            if elenco.is_empty() {
                ui.label(RichText::new("Nessuna anagrafica. Premi \"Nuovo\" per inserirne una.").color(GRIGIO));
            }
        });
    });
}

fn esporta_csv(app: &mut App, clienti: bool) {
    let rows: Vec<Vec<String>> = app
        .arc
        .anagrafiche
        .iter()
        .filter(|a| {
            if clienti {
                a.tipo.is_cliente()
            } else {
                a.tipo.is_fornitore()
            }
        })
        .map(|a| {
            vec![
                a.codice.clone(),
                a.denominazione.clone(),
                a.indirizzo.clone(),
                a.cap.clone(),
                a.citta.clone(),
                a.prov.clone(),
                a.partita_iva.clone(),
                a.codice_fiscale.clone(),
                a.tel.clone(),
                a.email.clone(),
                a.pec.clone(),
                a.codice_sdi.clone(),
            ]
        })
        .collect();
    let csv = fattura_core::store::csv(
        &[
            "Codice",
            "Denominazione",
            "Indirizzo",
            "CAP",
            "Città",
            "Prov",
            "Partita IVA",
            "Codice fiscale",
            "Telefono",
            "Email",
            "PEC",
            "Codice SDI",
        ],
        &rows,
    );
    salva_testo(app, if clienti { "clienti.csv" } else { "fornitori.csv" }, &csv);
}

pub fn salva_testo(app: &mut App, nome: &str, contenuto: &str) {
    if let Some(p) = rfd::FileDialog::new().set_file_name(nome).save_file() {
        match std::fs::write(&p, contenuto) {
            Ok(_) => app.info(format!("Salvato {}", p.display())),
            Err(e) => app.errore(e.to_string()),
        }
    }
}

fn riga(ui: &mut Ui, etichetta: &str, s: &mut String, w: f32) {
    ui.label(etichetta);
    testo(ui, s, w);
    ui.end_row();
}

fn scheda_anagrafica(app: &mut App, ui: &mut Ui) {
    let Editor::Anagrafica(a) = &mut app.editor else { return };
    let mut salva = false;
    let mut annulla = false;
    let pagamenti: Vec<String> = app.arc.pagamenti.iter().map(|p| p.nome.clone()).collect();
    let iva: Vec<(String, String)> = app
        .arc
        .codici_iva
        .iter()
        .map(|c| (c.codice.clone(), c.descrizione.clone()))
        .collect();
    ui.horizontal(|ui| {
        titolo_sezione(
            ui,
            if a.id == 0 {
                "Nuova anagrafica"
            } else {
                "Scheda anagrafica"
            },
        );
        ui.add_space(20.0);
        if pulsante_primario(ui, "✔ Salva") {
            salva = true;
        }
        if pulsante(ui, "Annulla") {
            annulla = true;
        }
    });
    ui.add_space(6.0);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            scheda(ui, |ui| {
                ui.set_width(460.0);
                ui.label(RichText::new("Dati principali").strong().color(BLU));
                egui::Grid::new("anag_g1")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        riga(ui, "Codice", &mut a.codice, 120.0);
                        ui.label("Tipo");
                        egui::ComboBox::from_id_salt("tipo_anag")
                            .selected_text(a.tipo.label())
                            .show_ui(ui, |ui| {
                                for t in [
                                    TipoAnagrafica::Cliente,
                                    TipoAnagrafica::Fornitore,
                                    TipoAnagrafica::ClienteFornitore,
                                ] {
                                    ui.selectable_value(&mut a.tipo, t, t.label());
                                }
                            });
                        ui.end_row();
                        riga(ui, "Denominazione", &mut a.denominazione, 320.0);
                        riga(ui, "Referente", &mut a.referente, 320.0);
                        riga(ui, "Indirizzo", &mut a.indirizzo, 320.0);
                        ui.label("CAP / Città / Prov.");
                        ui.horizontal(|ui| {
                            testo(ui, &mut a.cap, 60.0);
                            testo(ui, &mut a.citta, 180.0);
                            testo(ui, &mut a.prov, 36.0);
                        });
                        ui.end_row();
                        riga(ui, "Nazione", &mut a.nazione, 60.0);
                        riga(ui, "Partita IVA", &mut a.partita_iva, 160.0);
                        riga(ui, "Codice fiscale", &mut a.codice_fiscale, 200.0);
                    });
            });
            scheda(ui, |ui| {
                ui.set_width(420.0);
                ui.label(RichText::new("Contatti e fatturazione elettronica").strong().color(BLU));
                egui::Grid::new("anag_g2")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        riga(ui, "Telefono", &mut a.tel, 200.0);
                        riga(ui, "Cellulare", &mut a.cell, 200.0);
                        riga(ui, "E-mail", &mut a.email, 260.0);
                        riga(ui, "PEC", &mut a.pec, 260.0);
                        riga(ui, "Codice destinatario", &mut a.codice_sdi, 100.0);
                        ui.label("Pubblica amm.");
                        ui.checkbox(&mut a.pubblica_amministrazione, "Fattura verso la PA (FPA12)");
                        ui.end_row();
                    });
                ui.add_space(8.0);
                ui.label(RichText::new("Condizioni commerciali").strong().color(BLU));
                egui::Grid::new("anag_g3")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Pagamento");
                        egui::ComboBox::from_id_salt("pag_anag")
                            .width(240.0)
                            .selected_text(a.pagamento.clone())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut a.pagamento, String::new(), "(nessuno)");
                                for p in &pagamenti {
                                    ui.selectable_value(&mut a.pagamento, p.clone(), p);
                                }
                            });
                        ui.end_row();
                        riga(ui, "Sconti", &mut a.sconti_default, 100.0);
                        ui.label("IVA predefinita");
                        egui::ComboBox::from_id_salt("iva_anag")
                            .width(240.0)
                            .selected_text(a.cod_iva_default.clone())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut a.cod_iva_default, String::new(), "(da prodotto)");
                                for (c, d) in &iva {
                                    ui.selectable_value(&mut a.cod_iva_default, c.clone(), format!("{c} - {d}"));
                                }
                            });
                        ui.end_row();
                        riga(ui, "Banca", &mut a.banca, 260.0);
                        riga(ui, "IBAN", &mut a.iban, 260.0);
                    });
            });
        });
        scheda(ui, |ui| {
            ui.label(RichText::new("Note").strong().color(BLU));
            ui.add(
                egui::TextEdit::multiline(&mut a.note)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );
        });
    });
    if salva {
        let mut a = (**a).clone();
        a.denominazione = a.denominazione.trim().to_string();
        if a.denominazione.is_empty() {
            app.errore("Inserisci la denominazione");
            return;
        }
        if let Err(e) = fattura_core::calc::parse_sconti(&a.sconti_default) {
            app.errore(e.to_string());
            return;
        }
        a.sconti_default = fattura_core::calc::parse_sconti(&a.sconti_default).unwrap().1;
        let id = app.arc.salva_anagrafica(a);
        app.sel_anag = Some(id);
        app.editor = Editor::Nessuno;
        app.salva();
        app.info("Anagrafica salvata");
    } else if annulla {
        app.editor = Editor::Nessuno;
    }
}
