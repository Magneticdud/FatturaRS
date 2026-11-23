//! Finestra "Importa da Easyfatt": sceglie file, archivio di destinazione e cartella di
//! Firebird 2.5, poi lancia l'importazione (`--importa-easyfatt`) in un processo separato,
//! così l'interfaccia resta libera e l'ambiente di Firebird non tocca l'app.
//! Alla fine apre l'archivio importato e mostra il rapporto.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use egui::RichText;

use crate::app::App;
use crate::widgets::*;

#[derive(Default)]
pub struct StatoImport {
    pub aperta: bool,
    pub eft: Option<PathBuf>,
    pub destinazione: Option<PathBuf>,
    pub firebird: Option<PathBuf>,
    pub lavoro: Option<(mpsc::Receiver<Result<String, String>>, Instant)>,
    /// Esito dell'ultima importazione: (riuscita, testo)
    pub esito: Option<(bool, String)>,
}

/// Apre la finestra con i valori proposti
pub fn apri(app: &mut App) {
    let vuoto = app.arc.anagrafiche.is_empty() && app.arc.articoli.is_empty() && app.arc.documenti.is_empty();
    let st = &mut app.import;
    st.aperta = true;
    st.esito = None;
    if st.destinazione.is_none() && vuoto {
        // l'archivio aperto è vuoto: si importa lì
        st.destinazione = app.percorso.clone();
    }
    if st.firebird.is_none() {
        let p = crate::sistema::cartella_firebird();
        if p.exists() {
            st.firebird = Some(p);
        }
    }
}

fn nome(p: &Option<PathBuf>) -> String {
    p.as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(da scegliere)".into())
}

pub fn finestra(app: &mut App, ctx: &egui::Context) {
    // importazione finita?
    if let Some((rx, _)) = &app.import.lavoro {
        if let Ok(r) = rx.try_recv() {
            app.import.lavoro = None;
            let dest = app.import.destinazione.clone();
            match r {
                Ok(rapporto) => {
                    if let Some(d) = dest {
                        app.apri_archivio(d);
                    }
                    app.import.esito = Some((true, rapporto));
                    app.info("Importazione da Easyfatt completata");
                }
                Err(e) => {
                    // riapre l'archivio che era aperto (se l'importazione lo usava)
                    if app.store.is_none() {
                        if let Some(p) = app.percorso.clone() {
                            app.apri_archivio(p);
                        }
                    }
                    app.import.esito = Some((false, e));
                }
            }
        }
    }
    if !app.import.aperta {
        return;
    }
    let in_corso = app.import.lavoro.is_some();
    let mut avvia = false;
    let mut chiudi = false;
    egui::Modal::new(egui::Id::unique("importa_easyfatt")).show(ctx, |ui| {
        ui.set_width(620.0);
        ui.label(RichText::new("Importa da Easyfatt").strong().size(18.0).color(BLU));
        ui.add_space(6.0);
        let st = &mut app.import;
        if let Some((ok, testo)) = &st.esito {
            ui.label(
                RichText::new(if *ok {
                    "Importazione completata: l'archivio importato è ora aperto."
                } else {
                    "Importazione non riuscita."
                })
                .strong()
                .color(if *ok { VERDE } else { ROSSO }),
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut testo.as_str())
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY),
                );
            });
            ui.add_space(8.0);
            if pulsante_primario(ui, "Chiudi") {
                chiudi = true;
            }
            return;
        }
        if in_corso {
            ui.horizontal(|ui| {
                ui.spinner();
                let secondi = st.lavoro.as_ref().map(|l| l.1.elapsed().as_secs()).unwrap_or(0);
                ui.label(format!("Importazione in corso... ({secondi} s)"));
            });
            ui.label(
                RichText::new("Con decine di migliaia di documenti ci vogliono alcuni secondi.")
                    .small()
                    .color(GRIGIO),
            );
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        }
        ui.label("Il file di Easyfatt non viene modificato. L'archivio di destinazione deve essere nuovo o vuoto.");
        ui.add_space(8.0);
        egui::Grid::new("imp_g").num_columns(3).spacing([10.0, 8.0]).show(ui, |ui| {
            ui.label("Archivio Easyfatt");
            ui.label(nome(&st.eft));
            if ui.button("Scegli...").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Archivio Easyfatt", &["eft", "EFT"])
                    .add_filter("Tabelle esportate", &["json"])
                    .pick_file()
                {
                    st.eft = Some(p);
                }
            }
            ui.end_row();
            ui.label("Archivio di destinazione");
            ui.label(nome(&st.destinazione));
            if ui.button("Scegli...").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("Archivio", &["sqlite"])
                    .set_file_name("archivio.sqlite")
                    .save_file()
                {
                    st.destinazione = Some(if p.extension().is_none() {
                        p.with_extension("sqlite")
                    } else {
                        p
                    });
                }
            }
            ui.end_row();
            ui.label("Cartella Firebird 2.5");
            ui.label(nome(&st.firebird));
            if ui.button("Scegli...").clicked() {
                if let Some(p) = rfd::FileDialog::new().pick_folder() {
                    st.firebird = Some(p);
                }
            }
            ui.end_row();
        });
        let serve_firebird = !st
            .eft
            .as_ref()
            .and_then(|p| p.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        if serve_firebird && st.firebird.is_none() {
            ui.label(
                RichText::new(
                    "Serve la libreria di Firebird 2.5: su Linux si prepara una volta con scripts/prepara-firebird25.sh; \
                     su Windows è la cartella firebird25 distribuita con il programma (contiene fbembed.dll).",
                )
                .small()
                .color(ARANCIO),
            );
        }
        if st.destinazione.is_some() && st.destinazione == app.percorso {
            ui.label(
                RichText::new("Si importa nell'archivio aperto ora (è vuoto).")
                    .small()
                    .color(GRIGIO),
            );
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let pronto = st.eft.is_some() && st.destinazione.is_some() && (!serve_firebird || st.firebird.is_some());
            if ui
                .add_enabled(pronto, egui::Button::new(RichText::new("Importa").strong()))
                .clicked()
            {
                avvia = true;
            }
            if pulsante(ui, "Annulla") {
                chiudi = true;
            }
        });
    });
    if chiudi {
        app.import.aperta = false;
        app.import.esito = None;
    }
    if avvia {
        avvia_importazione(app);
    }
}

fn avvia_importazione(app: &mut App) {
    let st = &app.import;
    let (Some(eft), Some(dest)) = (st.eft.clone(), st.destinazione.clone()) else {
        return;
    };
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            app.errore(e.to_string());
            return;
        }
    };
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--importa-easyfatt").arg(&eft).arg(&dest);
    if let Some(fb) = &st.firebird {
        cmd.arg("--firebird").arg(fb);
    }
    // se si importa nell'archivio aperto, l'app lo lascia libero finché l'importazione non finisce
    if app.percorso.as_ref() == Some(&dest) {
        app.store = None;
    }
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let r = match cmd.output() {
            Ok(out) if out.status.success() => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
            Ok(out) => {
                // il processo scrive "Errore: ..." su stderr; se manca si mostra tutto stderr
                let err = String::from_utf8_lossy(&out.stderr);
                let righe: Vec<&str> = err.lines().filter_map(|l| l.strip_prefix("Errore: ")).collect();
                Err(if righe.is_empty() {
                    err.trim().to_string()
                } else {
                    righe.join("\n")
                })
            }
            Err(e) => Err(format!("Impossibile avviare l'importazione: {e}")),
        };
        let _ = tx.send(r);
    });
    app.import.lavoro = Some((rx, Instant::now()));
}
