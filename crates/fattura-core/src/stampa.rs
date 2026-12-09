//! Stampa del documento. [`documento_stampa`] decide cosa va stampato e lo formatta in testi
//! pronti ([`Stampa`]); [`documento_html`] ne fa una pagina HTML autonoma (anteprima nel browser,
//! servirà anche alla versione web), mentre l'app desktop ne ricava il PDF con la stessa struttura.

use serde::Serialize;

use crate::archivio::Archivio;
use crate::calc::{importo_ivato_riga, importo_riga, round2};
use crate::model::Documento;

fn h(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn euro(x: f64) -> String {
    let v = round2(x);
    let neg = v < 0.0;
    let s = format!("{:.2}", v.abs());
    let (int, dec) = s.split_once('.').unwrap();
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{}{},{}", if neg { "-" } else { "" }, out, dec)
}

/// Importo che si toglie dal totale (ritenuta, Iva non dovuta): «-22,00». Se l'importo è
/// negativo (righe in negativo) si aggiunge al totale e si stampa senza segno, mai «--».
/// `round2` arrotonda in modo simmetrico, quindi `euro(-x)` è esatto quanto `euro(x)`.
fn detrazione(x: f64) -> String {
    euro(-x)
}

pub fn qta(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        format!("{}", x).replace('.', ",")
    }
}

/// Contenuto di un documento da stampare, con tutti i testi già formattati
/// (importi all'italiana, date gg/mm/aaaa). Non contiene markup: chi lo impagina
/// (HTML, PDF) deve solo disporlo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stampa {
    /// «Fattura n. 3 del 21/11/2026»
    pub titolo: String,
    pub azienda_nome: String,
    /// Righe sotto la ragione sociale: indirizzo, località, partita Iva, contatti.
    pub azienda: Vec<String>,
    pub cliente_nome: String,
    /// Righe sotto il nome del cliente: indirizzo, località, partita Iva o codice fiscale.
    pub cliente: Vec<String>,
    /// Destinazione della merce, una voce per riga; vuota se non indicata.
    pub destinazione: Vec<String>,
    /// Data di consegna prevista (solo ordini).
    pub consegna: Option<String>,
    pub riferimenti: Vec<RiferimentoStampa>,
    /// Coppie (intestazione, valore) dei dati di trasporto; vuoto se il tipo non li prevede.
    pub trasporto: Vec<(String, String)>,
    /// Intestazione della colonna prezzo («Prezzo» o «Prezzo Iva incl.»).
    pub intestazione_prezzo: String,
    pub righe: Vec<RigaStampa>,
    pub riepilogo_iva: Vec<RiepilogoStampa>,
    pub pagamento: String,
    /// Coppie (data, importo).
    pub scadenze: Vec<(String, String)>,
    /// Vuoto se l'azienda non ha IBAN.
    pub iban: String,
    pub totali: Vec<VoceTotale>,
    pub nota_bollo: Option<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RiferimentoStampa {
    /// «Rif. Ordine d'acquisto»
    pub etichetta: String,
    /// «n. 12 del 01/10/2026 - CIG …»
    pub testo: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum RigaStampa {
    /// Riga senza Iva: solo testo.
    Descrittiva { codice: String, descrizione: String },
    Articolo {
        codice: String,
        descrizione: String,
        qta: String,
        udm: String,
        prezzo: String,
        sconti: String,
        importo: String,
        iva: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RiepilogoStampa {
    pub cod_iva: String,
    pub descrizione: String,
    pub imponibile: String,
    pub imposta: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VoceTotale {
    pub etichetta: String,
    pub importo: String,
    /// Totale principale (documento, netto a pagare): va evidenziato.
    pub evidenziato: bool,
}

impl VoceTotale {
    fn new(etichetta: impl Into<String>, importo: String) -> Self {
        VoceTotale {
            etichetta: etichetta.into(),
            importo,
            evidenziato: false,
        }
    }
    fn evidenziato(etichetta: impl Into<String>, importo: String) -> Self {
        VoceTotale {
            evidenziato: true,
            ..VoceTotale::new(etichetta, importo)
        }
    }
}

pub fn documento_stampa(arc: &Archivio, d: &Documento) -> Stampa {
    let az = &arc.azienda;
    let t = arc.totali(d);
    let info = d.tipo.info();
    let righe = d
        .righe
        .iter()
        .map(|r| {
            if r.cod_iva.is_empty() {
                RigaStampa::Descrittiva {
                    codice: r.codice.clone(),
                    descrizione: r.descrizione.clone(),
                }
            } else {
                RigaStampa::Articolo {
                    codice: r.codice.clone(),
                    descrizione: r.descrizione.clone(),
                    qta: qta(r.qta),
                    udm: r.udm.clone(),
                    // nei documenti a prezzi ivati si stampano prezzi e importi Iva inclusa
                    prezzo: euro(if d.prezzi_ivati { r.prezzo_ivato } else { r.prezzo_netto }),
                    sconti: r.sconti.clone(),
                    importo: euro(if d.prezzi_ivati {
                        importo_ivato_riga(r)
                    } else {
                        importo_riga(r)
                    }),
                    iva: r.cod_iva.clone(),
                }
            }
        })
        .collect();
    let riepilogo_iva = t
        .riepilogo
        .iter()
        .map(|r| RiepilogoStampa {
            cod_iva: r.cod_iva.clone(),
            descrizione: r.descrizione.clone(),
            imponibile: euro(r.imponibile),
            imposta: euro(r.imposta),
        })
        .collect();
    let scadenze = d
        .scadenze
        .iter()
        .map(|s| (s.data.format("%d/%m/%Y").to_string(), euro(s.importo)))
        .collect();
    let trasporto = if info.trasporto {
        [
            ("Causale trasporto", &d.causale_trasporto),
            ("Aspetto beni", &d.aspetto_beni),
            ("Colli", &d.num_colli),
            ("Peso", &d.peso),
            ("Porto", &d.porto),
            ("Vettore", &d.vettore),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
    } else {
        Vec::new()
    };
    let destinazione = if d.dest_merce.trim().is_empty() {
        Vec::new()
    } else {
        d.dest_merce.split('\n').map(str::to_string).collect()
    };
    let mut totali = vec![
        VoceTotale::new("Totale imponibile", euro(t.tot_netto)),
        VoceTotale::new("Totale Iva", euro(t.tot_iva)),
        VoceTotale::evidenziato("Totale documento", format!("€ {}", euro(t.tot_doc))),
    ];
    if t.cassa_prev != 0.0 {
        totali.push(VoceTotale::new(
            format!("Contributo cassa {}%", qta(d.perc_cassa_prev)),
            euro(t.cassa_prev),
        ));
    }
    if t.spese != 0.0 {
        totali.push(VoceTotale::new(d.descrizione_spese(), euro(t.spese)));
    }
    if t.bollo != 0.0 {
        totali.push(VoceTotale::new("Bollo", euro(t.bollo)));
    }
    if t.ritenuta != 0.0 {
        totali.push(VoceTotale::new(
            format!("Ritenuta d'acconto {}%", qta(d.perc_ritenuta)),
            detrazione(t.ritenuta),
        ));
    }
    if t.iva_non_dovuta != 0.0 {
        let etichetta = if info.area == crate::tipi::Area::Vendite {
            "Iva scissione pagamenti (art. 17-ter DPR 633/72)"
        } else {
            "Iva in reverse charge / scissione pagamenti"
        };
        totali.push(VoceTotale::new(etichetta, detrazione(t.iva_non_dovuta)));
    }
    if t.ritenuta != 0.0 || t.iva_non_dovuta != 0.0 {
        totali.push(VoceTotale::evidenziato(
            "Netto a pagare",
            format!("€ {}", euro(t.netto_a_pagare)),
        ));
    }
    let consegna = if d.tipo.is_ordine() {
        d.data_consegna.map(|c| c.format("%d/%m/%Y").to_string())
    } else {
        None
    };
    let riferimenti = d
        .riferimenti_fe
        .iter()
        .map(|r| {
            let mut parti = vec![format!("n. {}", r.numero)];
            if let Some(data) = r.data {
                parti.push(format!("del {}", data.format("%d/%m/%Y")));
            }
            for (k, v) in [("CIG", &r.cig), ("CUP", &r.cup), ("Commessa", &r.commessa)] {
                if !v.trim().is_empty() {
                    parti.push(format!("- {k} {v}"));
                }
            }
            RiferimentoStampa {
                etichetta: format!("Rif. {}", r.tipo.label()),
                testo: parti.join(" "),
            }
        })
        .collect();
    let nota_bollo = (d.bollo_virtuale > 0.0 && (d.bollo_addebitato || t.bollo_suggerito))
        .then(|| "Bollo assolto virtualmente ai sensi dell'art. 6 D.M. 17 giugno 2014".to_string());
    let az_cf = if az.codice_fiscale.is_empty() {
        String::new()
    } else {
        format!("- C.F. {}", az.codice_fiscale)
    };
    let az_cont = [az.tel.as_str(), az.email.as_str()]
        .iter()
        .filter(|s| !s.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" - ");
    Stampa {
        titolo: d.titolo(),
        azienda_nome: az.nome.clone(),
        azienda: vec![
            az.indirizzo.clone(),
            format!("{} {} {}", az.cap, az.citta, az.prov),
            format!("P.IVA {} {}", az.partita_iva, az_cf),
            az_cont,
        ],
        cliente_nome: d.cliente.denominazione.clone(),
        cliente: vec![
            d.cliente.indirizzo.clone(),
            format!("{} {} {}", d.cliente.cap, d.cliente.citta, d.cliente.prov),
            if d.cliente.partita_iva.is_empty() {
                format!("C.F. {}", d.cliente.codice_fiscale)
            } else {
                format!("P.IVA {}", d.cliente.partita_iva)
            },
        ],
        destinazione,
        consegna,
        riferimenti,
        trasporto,
        intestazione_prezzo: if d.prezzi_ivati { "Prezzo Iva incl." } else { "Prezzo" }.to_string(),
        righe,
        riepilogo_iva,
        pagamento: d.pagamento.clone(),
        scadenze,
        iban: az.iban.clone(),
        totali,
        nota_bollo,
        note: d.note.clone(),
    }
}

pub fn documento_html(arc: &Archivio, d: &Documento) -> String {
    stampa_html(&documento_stampa(arc, d))
}

fn righe_br(v: &[String]) -> String {
    v.iter().map(|s| h(s)).collect::<Vec<_>>().join("<br>")
}

pub fn stampa_html(s: &Stampa) -> String {
    let mut righe = String::new();
    for r in &s.righe {
        match r {
            RigaStampa::Descrittiva { codice, descrizione } => righe.push_str(&format!(
                "<tr><td>{}</td><td colspan=6>{}</td></tr>",
                h(codice),
                h(descrizione)
            )),
            RigaStampa::Articolo {
                codice,
                descrizione,
                qta,
                udm,
                prezzo,
                sconti,
                importo,
                iva,
            } => righe.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td class=c>{}</td></tr>",
                h(codice), h(descrizione), qta, h(udm), prezzo, h(sconti), importo, h(iva)
            )),
        }
    }
    let mut riep = String::new();
    for r in &s.riepilogo_iva {
        riep.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td></tr>",
            h(&r.cod_iva),
            h(&r.descrizione),
            r.imponibile,
            r.imposta
        ));
    }
    let mut scad = String::new();
    for (data, importo) in &s.scadenze {
        scad.push_str(&format!("<tr><td>{data}</td><td class=n>{importo}</td></tr>"));
    }
    let trasporto = if s.trasporto.is_empty() {
        String::new()
    } else {
        let th: String = s.trasporto.iter().map(|(k, _)| format!("<th>{}</th>", h(k))).collect();
        let td: String = s.trasporto.iter().map(|(_, v)| format!("<td>{}</td>", h(v))).collect();
        format!("<table class=box><tr>{th}</tr><tr>{td}</tr></table>")
    };
    let dest = if s.destinazione.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=dest><b>Destinazione merce</b><br>{}</div>",
            righe_br(&s.destinazione)
        )
    };
    let mut totali = String::new();
    for v in &s.totali {
        totali.push_str(&format!(
            "<tr{}><td>{}</td><td class=n>{}</td></tr>",
            if v.evidenziato { " class=tot" } else { "" },
            h(&v.etichetta),
            h(&v.importo)
        ));
    }
    let mut rif = String::new();
    if let Some(c) = &s.consegna {
        rif.push_str(&format!("<p><b>Consegna prevista:</b> {c}</p>"));
    }
    for r in &s.riferimenti {
        rif.push_str(&format!("<p class=rif><b>{}</b> {}</p>", h(&r.etichetta), h(&r.testo)));
    }
    let bollo_nota = s
        .nota_bollo
        .as_ref()
        .map(|n| format!("<p class=small>{}</p>", h(n)))
        .unwrap_or_default();
    format!(
        r#"<!DOCTYPE html><html lang=it><head><meta charset=utf-8><title>{titolo}</title>
<style>
body{{font-family:Arial,Helvetica,sans-serif;font-size:12px;color:#222;margin:24px}}
.top{{display:flex;justify-content:space-between;gap:24px}}
.az b{{font-size:16px;color:#1d4f91}}
.cl{{border:1px solid #9bb;padding:8px 12px;min-width:260px;border-radius:4px}}
h1{{font-size:18px;color:#1d4f91;margin:18px 0 8px}}
table{{border-collapse:collapse;width:100%;margin:8px 0}}
th{{background:#e4ecf6;text-align:left;padding:4px;border-bottom:1px solid #9bb}}
td{{padding:4px;border-bottom:1px solid #e3e3e3;vertical-align:top}}
.n{{text-align:right;white-space:nowrap}} .c{{text-align:center}}
.bottom{{display:flex;gap:24px;justify-content:space-between}}
.bottom>div{{flex:1}}
tr.tot td{{font-weight:bold;font-size:14px;border-top:2px solid #1d4f91}}
.small{{font-size:10px;color:#555}} .dest{{margin-top:8px}} .rif{{margin:2px 0}}
@media print{{body{{margin:0}}}}
</style></head><body>
<div class=top><div class=az><b>{az_nome}</b><br>{az}</div>
<div class=cl><span class=small>Spett.le</span><br><b>{cl_nome}</b><br>{cl}</div></div>
{dest}
<h1>{titolo}</h1>
{rif}{trasporto}
<table><tr><th>Codice</th><th>Descrizione</th><th class=n>Q.tà</th><th>U.m.</th><th class=n>{th_prezzo}</th><th class=n>Sconti</th><th class=n>Importo</th><th class=c>Iva</th></tr>{righe}</table>
<div class=bottom>
<div><table><tr><th>Iva</th><th>Descrizione</th><th class=n>Imponibile</th><th class=n>Imposta</th></tr>{riep}</table>
<p><b>Pagamento:</b> {pag}</p>{scad_tab}{iban}</div>
<div><table>{totali}</table>{bollo_nota}</div>
</div>
<p>{note}</p>
</body></html>"#,
        titolo = h(&s.titolo),
        az_nome = h(&s.azienda_nome),
        az = righe_br(&s.azienda),
        cl_nome = h(&s.cliente_nome),
        cl = righe_br(&s.cliente),
        th_prezzo = h(&s.intestazione_prezzo),
        pag = h(&s.pagamento),
        scad_tab = if scad.is_empty() {
            String::new()
        } else {
            format!("<table><tr><th>Scadenza</th><th class=n>Importo</th></tr>{scad}</table>")
        },
        iban = if s.iban.is_empty() {
            String::new()
        } else {
            format!("<p>IBAN: {}</p>", h(&s.iban))
        },
        note = h(&s.note).replace('\n', "<br>"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{RiferimentoFe, TipoRiferimentoFe};
    use crate::tipi::TipoDoc;
    use chrono::NaiveDate;

    fn fattura_esempio() -> (Archivio, Documento) {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let a = crate::esempio::archivio_esempio(oggi);
        let d = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        (a, d)
    }

    #[test]
    fn stampa_ha_totali_e_righe_formattati() {
        let (a, d) = fattura_esempio();
        let s = documento_stampa(&a, &d);
        let t = a.totali(&d);
        assert_eq!(s.titolo, d.titolo());
        assert_eq!(s.righe.len(), d.righe.len());
        let principale: Vec<_> = s.totali.iter().filter(|v| v.evidenziato).collect();
        assert_eq!(principale.len(), 1);
        assert_eq!(principale[0].etichetta, "Totale documento");
        assert_eq!(principale[0].importo, format!("€ {}", euro(t.tot_doc)));
        assert!(s.totali.iter().all(|v| v.etichetta != "Netto a pagare"));
    }

    #[test]
    fn stampa_con_ritenuta_e_riferimenti() {
        let (a, mut d) = fattura_esempio();
        for r in &mut d.righe {
            r.ritenuta = true;
        }
        d.ritenuta_attiva = true;
        d.perc_ritenuta = 20.0;
        d.riferimenti_fe.push(RiferimentoFe {
            tipo: TipoRiferimentoFe::OrdineAcquisto,
            numero: "ODA-77".into(),
            data: NaiveDate::from_ymd_opt(2026, 11, 2),
            cig: "Z1234567AB".into(),
            cup: String::new(),
            commessa: String::new(),
        });
        d.dest_merce = "Magazzino nord\nVia Roma 1".into();
        let t = a.totali(&d);
        assert!(t.ritenuta > 0.0);
        let s = documento_stampa(&a, &d);
        let rit = s
            .totali
            .iter()
            .find(|v| v.etichetta == "Ritenuta d'acconto 20%")
            .unwrap();
        assert_eq!(rit.importo, format!("-{}", euro(t.ritenuta)));
        let netto = s.totali.last().unwrap();
        assert_eq!(netto.etichetta, "Netto a pagare");
        assert!(netto.evidenziato);
        assert_eq!(netto.importo, format!("€ {}", euro(t.netto_a_pagare)));
        assert_eq!(s.riferimenti[0].testo, "n. ODA-77 del 02/11/2026 - CIG Z1234567AB");
        assert_eq!(s.destinazione, ["Magazzino nord", "Via Roma 1"]);

        let html = stampa_html(&s);
        assert!(html.contains("<tr class=tot><td>Netto a pagare</td>"));
        assert!(html.contains("<b>Rif. "));
        assert!(html.contains("Magazzino nord<br>Via Roma 1"));
    }

    #[test]
    fn ritenuta_negativa_ha_un_solo_segno() {
        let (a, mut d) = fattura_esempio();
        for r in &mut d.righe {
            r.ritenuta = true;
            r.qta = -r.qta.abs();
        }
        d.ritenuta_attiva = true;
        d.perc_ritenuta = 20.0;
        let t = a.totali(&d);
        assert!(t.ritenuta < 0.0);
        let s = documento_stampa(&a, &d);
        let rit = s
            .totali
            .iter()
            .find(|v| v.etichetta == "Ritenuta d'acconto 20%")
            .unwrap();
        // la ritenuta negativa aumenta il netto: si stampa senza segno
        assert_eq!(rit.importo, euro(t.ritenuta.abs()));
        assert!(!rit.importo.starts_with('-'));
        assert!(stampa_html(&s).contains(&format!("<td class=n>{}</td>", rit.importo)));
        assert_eq!(detrazione(22.0), "-22,00");
    }

    #[test]
    fn html_esegue_escape_dei_testi() {
        let (a, mut d) = fattura_esempio();
        d.note = "<script>&".into();
        let html = documento_html(&a, &d);
        assert!(html.contains("&lt;script&gt;&amp;"));
        assert!(!html.contains("<script>"));
    }
}
