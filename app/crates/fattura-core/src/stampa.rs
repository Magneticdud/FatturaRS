//! Stampa del documento come pagina HTML autonoma (si apre nel browser e si stampa o salva in PDF).
//! La stessa funzione potrà servire la versione web.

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

pub fn qta(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 {
        format!("{}", x.round() as i64)
    } else {
        format!("{}", x).replace('.', ",")
    }
}

pub fn documento_html(arc: &Archivio, d: &Documento) -> String {
    let az = &arc.azienda;
    let t = arc.totali(d);
    let info = d.tipo.info();
    let mut righe = String::new();
    for r in &d.righe {
        if r.cod_iva.is_empty() {
            righe.push_str(&format!(
                "<tr><td>{}</td><td colspan=6>{}</td></tr>",
                h(&r.codice),
                h(&r.descrizione)
            ));
        } else {
            righe.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td><td class=n>{}</td><td class=c>{}</td></tr>",
                h(&r.codice),
                h(&r.descrizione),
                qta(r.qta),
                h(&r.udm),
                // nei documenti a prezzi ivati si stampano prezzi e importi Iva inclusa
                euro(if d.prezzi_ivati { r.prezzo_ivato } else { r.prezzo_netto }),
                h(&r.sconti),
                euro(if d.prezzi_ivati {
                    importo_ivato_riga(r)
                } else {
                    importo_riga(r)
                }),
                h(&r.cod_iva)
            ));
        }
    }
    let mut riep = String::new();
    for r in &t.riepilogo {
        riep.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td class=n>{}</td><td class=n>{}</td></tr>",
            h(&r.cod_iva),
            h(&r.descrizione),
            euro(r.imponibile),
            euro(r.imposta)
        ));
    }
    let mut scad = String::new();
    for s in &d.scadenze {
        scad.push_str(&format!(
            "<tr><td>{}</td><td class=n>{}</td></tr>",
            s.data.format("%d/%m/%Y"),
            euro(s.importo)
        ));
    }
    let trasporto = if info.trasporto {
        format!(
            "<table class=box><tr><th>Causale trasporto</th><th>Aspetto beni</th><th>Colli</th><th>Peso</th><th>Porto</th><th>Vettore</th></tr><tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr></table>",
            h(&d.causale_trasporto), h(&d.aspetto_beni), h(&d.num_colli), h(&d.peso), h(&d.porto), h(&d.vettore)
        )
    } else {
        String::new()
    };
    let dest = if d.dest_merce.trim().is_empty() {
        String::new()
    } else {
        format!(
            "<div class=dest><b>Destinazione merce</b><br>{}</div>",
            h(&d.dest_merce).replace('\n', "<br>")
        )
    };
    let extra_tot = {
        let mut s = String::new();
        if t.cassa_prev != 0.0 {
            s.push_str(&format!(
                "<tr><td>Contributo cassa {}%</td><td class=n>{}</td></tr>",
                qta(d.perc_cassa_prev),
                euro(t.cassa_prev)
            ));
        }
        if t.spese != 0.0 {
            s.push_str(&format!(
                "<tr><td>{}</td><td class=n>{}</td></tr>",
                h(d.descrizione_spese()),
                euro(t.spese)
            ));
        }
        if t.bollo != 0.0 {
            s.push_str(&format!("<tr><td>Bollo</td><td class=n>{}</td></tr>", euro(t.bollo)));
        }
        if t.ritenuta != 0.0 {
            s.push_str(&format!(
                "<tr><td>Ritenuta d'acconto {}%</td><td class=n>-{}</td></tr>",
                qta(d.perc_ritenuta),
                euro(t.ritenuta)
            ));
        }
        if t.iva_non_dovuta != 0.0 {
            let etichetta = if info.area == crate::tipi::Area::Vendite {
                "Iva scissione pagamenti (art. 17-ter DPR 633/72)"
            } else {
                "Iva in reverse charge / scissione pagamenti"
            };
            s.push_str(&format!(
                "<tr><td>{etichetta}</td><td class=n>-{}</td></tr>",
                euro(t.iva_non_dovuta)
            ));
        }
        if t.ritenuta != 0.0 || t.iva_non_dovuta != 0.0 {
            s.push_str(&format!(
                "<tr class=tot><td>Netto a pagare</td><td class=n>€ {}</td></tr>",
                euro(t.netto_a_pagare)
            ));
        }
        s
    };
    let mut rif = String::new();
    if d.tipo.is_ordine() {
        if let Some(c) = d.data_consegna {
            rif.push_str(&format!("<p><b>Consegna prevista:</b> {}</p>", c.format("%d/%m/%Y")));
        }
    }
    for r in &d.riferimenti_fe {
        let mut parti = vec![format!("<b>Rif. {}</b> n. {}", h(r.tipo.label()), h(&r.numero))];
        if let Some(data) = r.data {
            parti.push(format!("del {}", data.format("%d/%m/%Y")));
        }
        for (k, v) in [("CIG", &r.cig), ("CUP", &r.cup), ("Commessa", &r.commessa)] {
            if !v.trim().is_empty() {
                parti.push(format!("- {k} {}", h(v)));
            }
        }
        rif.push_str(&format!("<p class=rif>{}</p>", parti.join(" ")));
    }
    let bollo_nota = if d.bollo_virtuale > 0.0 && (d.bollo_addebitato || t.bollo_suggerito) {
        "<p class=small>Bollo assolto virtualmente ai sensi dell'art. 6 D.M. 17 giugno 2014</p>"
    } else {
        ""
    };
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
<div class=top><div class=az><b>{az_nome}</b><br>{az_ind}<br>{az_loc}<br>P.IVA {az_piva} {az_cf}<br>{az_cont}</div>
<div class=cl><span class=small>Spett.le</span><br><b>{cl_nome}</b><br>{cl_ind}<br>{cl_loc}<br>{cl_piva}</div></div>
{dest}
<h1>{titolo}</h1>
{rif}{trasporto}
<table><tr><th>Codice</th><th>Descrizione</th><th class=n>Q.tà</th><th>U.m.</th><th class=n>{th_prezzo}</th><th class=n>Sconti</th><th class=n>Importo</th><th class=c>Iva</th></tr>{righe}</table>
<div class=bottom>
<div><table><tr><th>Iva</th><th>Descrizione</th><th class=n>Imponibile</th><th class=n>Imposta</th></tr>{riep}</table>
<p><b>Pagamento:</b> {pag}</p>{scad_tab}{iban}</div>
<div><table><tr><td>Totale imponibile</td><td class=n>{netto}</td></tr><tr><td>Totale Iva</td><td class=n>{iva}</td></tr>
<tr class=tot><td>Totale documento</td><td class=n>€ {totdoc}</td></tr>{extra_tot}</table>{bollo_nota}</div>
</div>
<p>{note}</p>
</body></html>"#,
        titolo = h(&d.titolo()),
        az_nome = h(&az.nome),
        az_ind = h(&az.indirizzo),
        az_loc = h(&format!("{} {} {}", az.cap, az.citta, az.prov)),
        az_piva = h(&az.partita_iva),
        az_cf = if az.codice_fiscale.is_empty() {
            String::new()
        } else {
            format!("- C.F. {}", h(&az.codice_fiscale))
        },
        az_cont = h(&[az.tel.as_str(), az.email.as_str()]
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" - ")),
        cl_nome = h(&d.cliente.denominazione),
        cl_ind = h(&d.cliente.indirizzo),
        cl_loc = h(&format!("{} {} {}", d.cliente.cap, d.cliente.citta, d.cliente.prov)),
        cl_piva = if d.cliente.partita_iva.is_empty() {
            format!("C.F. {}", h(&d.cliente.codice_fiscale))
        } else {
            format!("P.IVA {}", h(&d.cliente.partita_iva))
        },
        dest = dest,
        rif = rif,
        th_prezzo = if d.prezzi_ivati { "Prezzo Iva incl." } else { "Prezzo" },
        trasporto = trasporto,
        righe = righe,
        riep = riep,
        pag = h(&d.pagamento),
        scad_tab = if scad.is_empty() {
            String::new()
        } else {
            format!("<table><tr><th>Scadenza</th><th class=n>Importo</th></tr>{scad}</table>")
        },
        iban = if az.iban.is_empty() {
            String::new()
        } else {
            format!("<p>IBAN: {}</p>", h(&az.iban))
        },
        netto = euro(t.tot_netto),
        iva = euro(t.tot_iva),
        totdoc = euro(t.tot_doc),
        extra_tot = extra_tot,
        bollo_nota = bollo_nota,
        note = h(&d.note).replace('\n', "<br>"),
    )
}
