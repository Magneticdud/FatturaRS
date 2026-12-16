//! Clienti e fornitori: elenco e scheda.

use egui::{RichText, Ui};
use fattura_core::{Anagrafica, TipoAnagrafica, TipoDoc};

use crate::app::{App, Azione, Editor, StoricoCliente};
use crate::widgets::*;

pub fn corrisponde_ricerca(a: &Anagrafica, cerca: &str) -> bool {
    contiene(
        &format!(
            "{} {} {} {} {}",
            a.codice, a.denominazione, a.citta, a.partita_iva, a.email
        ),
        cerca,
    )
}

pub fn sezione(app: &mut App, ui: &mut Ui, clienti: bool) {
    match &app.editor {
        Editor::Anagrafica(_) => return scheda_anagrafica(app, ui, clienti),
        Editor::StoricoCliente(storico) => return documenti_cliente(app, ui, storico.id),
        Editor::Documento(_) => return crate::ui_doc::scheda_documento(app, ui),
        _ => {}
    }
    let nome = if clienti { "Clienti" } else { "Fornitori" };
    ui.horizontal(|ui| {
        titolo_sezione(ui, nome);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut app.cerca)
                    .hint_text("Cerca per nome, codice, città…")
                    .desired_width(250.0),
            );
        });
    });
    ui.horizontal_wrapped(|ui| {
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
            if clienti && pulsante(ui, "Documenti") {
                if let Some(a) = &sel {
                    app.editor = Editor::StoricoCliente(StoricoCliente {
                        id: a.id,
                        scheda: None,
                        filtro_tipo: None,
                    });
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
            let tipo = if clienti { TipoDoc::I } else { TipoDoc::H };
            if app.archivio_disponibile() && !app.tipi_nascosti.contains(&tipo) && pulsante(ui, "🗋 Nuovo documento")
            {
                if let Some(a) = &sel {
                    let mut d = app.arc.nuovo_documento(tipo, app.oggi());
                    app.arc.imposta_cliente(&mut d, a.id);
                    app.apri_documento(d);
                }
            }
        });
        if pulsante(ui, "💾 Esporta CSV") {
            esporta_csv(app, clienti);
        }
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
        .filter(|a| corrisponde_ricerca(a, &app.cerca))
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

fn documenti_cliente(app: &mut App, ui: &mut Ui, id: u64) {
    let Some(cliente) = app.arc.anagrafica(id) else {
        app.editor = Editor::Nessuno;
        return;
    };
    let mut indietro = false;
    ui.horizontal(|ui| {
        if pulsante(ui, "Indietro") {
            indietro = true;
        }
        titolo_sezione(ui, "Documenti");
    });
    if indietro {
        if let Editor::StoricoCliente(storico) = &mut app.editor {
            app.editor = storico.scheda.take().map_or(Editor::Nessuno, Editor::Anagrafica);
        }
        return;
    }
    ui.label(RichText::new(&cliente.denominazione).strong());
    ui.add_space(6.0);

    let Editor::StoricoCliente(storico) = &mut app.editor else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.label("Tipo documento");
        egui::ComboBox::from_id_salt(("tipo_documento_cliente", id))
            .selected_text(storico.filtro_tipo.map_or("Tutti", |tipo| tipo.info().nome))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut storico.filtro_tipo, None, "Tutti");
                for tipo in TipoDoc::ALL {
                    ui.selectable_value(&mut storico.filtro_tipo, Some(tipo), tipo.info().nome);
                }
            });
    });
    let filtro_tipo = storico.filtro_tipo;

    let mut documenti: Vec<_> = app
        .arc
        .documenti
        .iter()
        .filter(|d| d.id_anagrafica == Some(id) && filtro_tipo.is_none_or(|tipo| d.tipo == tipo))
        .collect();
    documenti.sort_unstable_by_key(|d| std::cmp::Reverse((d.data, d.numero, d.id)));
    let mut apri = None;
    scheda(ui, |ui| {
        if documenti.is_empty() {
            ui.label(
                RichText::new(if filtro_tipo.is_some() {
                    "Nessun documento di questo tipo per questo cliente."
                } else {
                    "Nessun documento per questo cliente."
                })
                .color(GRIGIO),
            );
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt(("documenti_cliente", id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("storico_cliente")
                    .striped(true)
                    .spacing([20.0, 4.0])
                    .show(ui, |ui| {
                        for titolo in ["Data", "Tipo", "Numero", "Totale", ""] {
                            ui.label(RichText::new(titolo).strong().color(BLU));
                        }
                        ui.end_row();
                        for d in documenti {
                            ui.label(data_it(d.data));
                            ui.label(d.tipo.info().nome);
                            ui.label(d.numero_completo());
                            ui.label(euro(app.arc.totali(d).tot_doc));
                            if ui.push_id(d.id, |ui| pulsante(ui, "Apri")).inner {
                                apri = Some(d.clone());
                            }
                            ui.end_row();
                        }
                    });
            });
    });
    if let Some(d) = apri {
        let editor = std::mem::replace(&mut app.editor, Editor::Documento(Box::new(d)));
        app.doc_ui = Default::default();
        if let Editor::StoricoCliente(storico) = editor {
            app.doc_ui.storico_cliente = Some(storico);
        }
    }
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

fn scheda_anagrafica(app: &mut App, ui: &mut Ui, clienti: bool) {
    let Editor::Anagrafica(a) = &mut app.editor else { return };
    let mut salva = false;
    let mut annulla = false;
    let mut storico = false;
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
        if clienti && a.id != 0 && pulsante(ui, "Documenti") {
            storico = true;
        }
    });
    if storico {
        let id = a.id;
        if let Editor::Anagrafica(scheda) = std::mem::replace(&mut app.editor, Editor::Nessuno) {
            app.editor = Editor::StoricoCliente(StoricoCliente {
                id,
                scheda: Some(scheda),
                filtro_tipo: None,
            });
        }
        return;
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};
    use fattura_core::{Documento, TipoDoc};

    fn fotogramma(app: &mut App, ctx: &egui::Context, eventi: Vec<Event>) -> Vec<(String, Pos2)> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1366.0, 820.0))),
            events: eventi,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| sezione(app, ui, true));
        output.textures_delta.clear();
        output
            .shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + t.galley.rect.center().to_vec2())),
                _ => None,
            })
            .collect()
    }

    fn premi(app: &mut App, ctx: &egui::Context, testo: &str) {
        premi_voce(app, ctx, testo, false);
    }

    fn premi_voce(app: &mut App, ctx: &egui::Context, testo: &str, ultima: bool) {
        let mut voci = fotogramma(app, ctx, vec![]);
        if ultima {
            voci.reverse();
        }
        let pos = voci
            .into_iter()
            .find(|(t, _)| t == testo)
            .unwrap_or_else(|| panic!("Pulsante non trovato: {testo}"))
            .1;
        fotogramma(app, ctx, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            fotogramma(
                app,
                ctx,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }

    #[test]
    fn storico_cliente_mostra_tutti_gli_anni_e_torna_alla_scheda() {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let mut app = App::new(&cc, None, Some("non-salvato.png".into()), Some("clienti".into()));
        app.arc = Default::default();
        app.tutti_anni = false;
        app.anno = 2026;
        let cliente = app.arc.salva_anagrafica(Anagrafica {
            denominazione: "Cliente di prova".into(),
            ..Default::default()
        });
        let altro = app.arc.salva_anagrafica(Anagrafica {
            denominazione: "Altro cliente".into(),
            ..Default::default()
        });
        for (tipo, anno, id_anagrafica) in [
            (TipoDoc::Q, 2023, cliente),
            (TipoDoc::I, 2026, cliente),
            (TipoDoc::D, 2026, altro),
        ] {
            let mut d = Documento::nuovo(tipo, NaiveDate::from_ymd_opt(anno, 1, 15).unwrap());
            app.arc.imposta_cliente(&mut d, id_anagrafica);
            app.arc.salva_documento(d);
        }
        app.sel_anag = Some(cliente);
        premi(&mut app, &ctx, "Documenti");
        let testi: Vec<_> = fotogramma(&mut app, &ctx, vec![]).into_iter().map(|(t, _)| t).collect();
        let fattura = testi.iter().position(|t| t == "Fattura").unwrap();
        let preventivo = testi.iter().position(|t| t == "Preventivo").unwrap();
        assert!(fattura < preventivo);
        assert_eq!(testi.iter().filter(|t| *t == "Apri").count(), 2);
        premi(&mut app, &ctx, "Tutti");
        premi_voce(&mut app, &ctx, "Preventivo", true);
        let testi = fotogramma(&mut app, &ctx, vec![]);
        assert_eq!(testi.iter().filter(|(t, _)| t == "Apri").count(), 1);
        assert!(!testi.iter().any(|(t, _)| t == "Fattura"));
        premi(&mut app, &ctx, "Apri");
        assert!(matches!(&app.editor, Editor::Documento(d) if d.tipo == TipoDoc::Q));
        premi(&mut app, &ctx, "Annulla");
        assert!(matches!(&app.editor, Editor::StoricoCliente(s) if s.filtro_tipo == Some(TipoDoc::Q)));
        premi(&mut app, &ctx, "Preventivo");
        premi(&mut app, &ctx, "Tutti");
        assert_eq!(
            fotogramma(&mut app, &ctx, vec![])
                .iter()
                .filter(|(t, _)| t == "Apri")
                .count(),
            2
        );
        premi(&mut app, &ctx, "Indietro");
        premi(&mut app, &ctx, "✏ Modifica");
        if let Editor::Anagrafica(a) = &mut app.editor {
            a.note = "Modifica in corso".into();
        } else {
            panic!("Scheda cliente non aperta");
        }
        premi(&mut app, &ctx, "Documenti");
        premi(&mut app, &ctx, "Apri");
        assert!(matches!(&app.editor, Editor::Documento(d) if d.tipo == TipoDoc::I));
        premi(&mut app, &ctx, "Annulla");
        assert!(matches!(&app.editor, Editor::StoricoCliente(_)));
        premi(&mut app, &ctx, "Indietro");
        assert!(matches!(&app.editor, Editor::Anagrafica(a) if a.note == "Modifica in corso"));
    }
}
