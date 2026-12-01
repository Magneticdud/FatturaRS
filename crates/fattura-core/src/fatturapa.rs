//! Fattura elettronica (formato FatturaPA 1.2.x, FPR12 per privati / FPA12 per la PA).

use crate::archivio::Archivio;
use crate::calc::{importo_netto_riga, prezzo_netto_unitario, round2};
use crate::defaults::modalita_sdi;
use crate::model::{ClasseIva, Documento, TipoRiferimentoFe};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn n2(x: f64) -> String {
    format!("{:.2}", round2(x))
}

fn n8(x: f64) -> String {
    let s = format!("{:.8}", x);
    // almeno 2 decimali, togli zeri finali
    let s = s.trim_end_matches('0').to_string();
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() == 2 && parts[1].len() < 2 {
        format!("{}.{:0<2}", parts[0], parts[1])
    } else {
        s
    }
}

fn tag(out: &mut String, ind: usize, name: &str, val: &str) {
    if val.trim().is_empty() {
        return;
    }
    out.push_str(&" ".repeat(ind * 2));
    out.push_str(&format!("<{name}>{}</{name}>\n", esc(val.trim())));
}

fn open(out: &mut String, ind: usize, name: &str) {
    out.push_str(&" ".repeat(ind * 2));
    out.push_str(&format!("<{name}>\n"));
}

fn close(out: &mut String, ind: usize, name: &str) {
    out.push_str(&" ".repeat(ind * 2));
    out.push_str(&format!("</{name}>\n"));
}

/// Nome file: IT + partita IVA + "_" + progressivo (5 caratteri alfanumerici)
pub fn nome_file(arc: &Archivio, progressivo: u32) -> String {
    let piva = if arc.azienda.partita_iva.is_empty() {
        "00000000000".to_string()
    } else {
        arc.azienda.partita_iva.clone()
    };
    format!("IT{}_{}.xml", piva, base36(progressivo))
}

fn base36(mut n: u32) -> String {
    const D: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let mut s = Vec::new();
    for _ in 0..5 {
        s.push(D[(n % 36) as usize]);
        n /= 36;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

/// Controlli minimi prima dell'esportazione
pub fn verifica(arc: &Archivio, d: &Documento) -> Vec<String> {
    let mut e = Vec::new();
    if !d.tipo.is_fattura_elettronica() {
        e.push(format!("{} non è un documento da inviare allo SDI", d.tipo.info().nome));
    }
    if arc.azienda.partita_iva.trim().is_empty() {
        e.push("Manca la partita IVA dell'azienda (Impostazioni)".into());
    }
    if d.cliente.denominazione.trim().is_empty() {
        e.push("Manca il cliente".into());
    }
    if d.cliente.partita_iva.trim().is_empty() && d.cliente.codice_fiscale.trim().is_empty() {
        e.push("Il cliente non ha né partita IVA né codice fiscale".into());
    }
    if d.cliente.indirizzo.trim().is_empty() || d.cliente.cap.trim().is_empty() || d.cliente.citta.trim().is_empty() {
        e.push("Indirizzo del cliente incompleto (indirizzo, CAP, città)".into());
    }
    if d.righe.iter().all(|r| r.cod_iva.is_empty()) {
        e.push("Il documento non ha righe con importo".into());
    }
    for r in &d.righe {
        if crate::calc::parse_sconti(&r.sconti).is_err() {
            e.push(format!("Sconto non valido nella riga \"{}\"", r.descrizione));
        }
    }
    for rif in &d.riferimenti_fe {
        if rif.numero.trim().is_empty() {
            e.push(format!("Riferimento \"{}\" senza numero documento", rif.tipo.label()));
        } else if rif.numero.trim().chars().count() > 20 {
            e.push(format!(
                "Riferimento \"{}\": il numero documento supera i 20 caratteri",
                rif.tipo.label()
            ));
        }
    }
    e
}

pub fn genera_xml(arc: &Archivio, d: &Documento, progressivo: u32) -> String {
    let az = &arc.azienda;
    let cl = &d.cliente;
    let tot = arc.totali(d);
    let pa = cl.pubblica_amministrazione;
    let formato = if pa { "FPA12" } else { "FPR12" };
    let mut x = String::new();
    x.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    x.push_str(&format!(
        "<p:FatturaElettronica versione=\"{formato}\" xmlns:ds=\"http://www.w3.org/2000/09/xmldsig#\" xmlns:p=\"http://ivaservizi.agenziaentrate.gov.it/docs/xsd/fatture/v1.2\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n"
    ));
    open(&mut x, 1, "FatturaElettronicaHeader");
    open(&mut x, 2, "DatiTrasmissione");
    open(&mut x, 3, "IdTrasmittente");
    tag(&mut x, 4, "IdPaese", "IT");
    tag(
        &mut x,
        4,
        "IdCodice",
        if az.codice_fiscale.is_empty() {
            &az.partita_iva
        } else {
            &az.codice_fiscale
        },
    );
    close(&mut x, 3, "IdTrasmittente");
    tag(&mut x, 3, "ProgressivoInvio", &base36(progressivo));
    tag(&mut x, 3, "FormatoTrasmissione", formato);
    let sdi = if cl.codice_sdi.trim().is_empty() {
        if pa { "000000" } else { "0000000" }.to_string()
    } else {
        cl.codice_sdi.trim().to_uppercase()
    };
    tag(&mut x, 3, "CodiceDestinatario", &sdi);
    if sdi == "0000000" && !cl.pec.is_empty() {
        tag(&mut x, 3, "PECDestinatario", &cl.pec);
    }
    close(&mut x, 2, "DatiTrasmissione");

    open(&mut x, 2, "CedentePrestatore");
    open(&mut x, 3, "DatiAnagrafici");
    open(&mut x, 4, "IdFiscaleIVA");
    tag(&mut x, 5, "IdPaese", "IT");
    tag(&mut x, 5, "IdCodice", &az.partita_iva);
    close(&mut x, 4, "IdFiscaleIVA");
    tag(&mut x, 4, "CodiceFiscale", &az.codice_fiscale);
    open(&mut x, 4, "Anagrafica");
    tag(&mut x, 5, "Denominazione", &format!("{} {}", az.nome, az.nome2));
    close(&mut x, 4, "Anagrafica");
    tag(&mut x, 4, "RegimeFiscale", &az.regime_fiscale);
    close(&mut x, 3, "DatiAnagrafici");
    open(&mut x, 3, "Sede");
    tag(&mut x, 4, "Indirizzo", &az.indirizzo);
    tag(&mut x, 4, "CAP", &az.cap);
    tag(&mut x, 4, "Comune", &az.citta);
    tag(&mut x, 4, "Provincia", &az.prov.to_uppercase());
    tag(
        &mut x,
        4,
        "Nazione",
        if az.nazione.is_empty() { "IT" } else { &az.nazione },
    );
    close(&mut x, 3, "Sede");
    if !az.tel.is_empty() || !az.email.is_empty() {
        open(&mut x, 3, "Contatti");
        tag(&mut x, 4, "Telefono", &az.tel);
        tag(&mut x, 4, "Email", &az.email);
        close(&mut x, 3, "Contatti");
    }
    close(&mut x, 2, "CedentePrestatore");

    open(&mut x, 2, "CessionarioCommittente");
    open(&mut x, 3, "DatiAnagrafici");
    if !cl.partita_iva.trim().is_empty() {
        open(&mut x, 4, "IdFiscaleIVA");
        tag(
            &mut x,
            5,
            "IdPaese",
            if cl.nazione.is_empty() { "IT" } else { &cl.nazione },
        );
        tag(&mut x, 5, "IdCodice", &cl.partita_iva);
        close(&mut x, 4, "IdFiscaleIVA");
    }
    tag(&mut x, 4, "CodiceFiscale", &cl.codice_fiscale.to_uppercase());
    open(&mut x, 4, "Anagrafica");
    tag(&mut x, 5, "Denominazione", &cl.denominazione);
    close(&mut x, 4, "Anagrafica");
    close(&mut x, 3, "DatiAnagrafici");
    open(&mut x, 3, "Sede");
    tag(&mut x, 4, "Indirizzo", &cl.indirizzo);
    tag(&mut x, 4, "CAP", &cl.cap);
    tag(&mut x, 4, "Comune", &cl.citta);
    tag(&mut x, 4, "Provincia", &cl.prov.to_uppercase());
    tag(
        &mut x,
        4,
        "Nazione",
        if cl.nazione.is_empty() { "IT" } else { &cl.nazione },
    );
    close(&mut x, 3, "Sede");
    close(&mut x, 2, "CessionarioCommittente");
    close(&mut x, 1, "FatturaElettronicaHeader");

    open(&mut x, 1, "FatturaElettronicaBody");
    open(&mut x, 2, "DatiGenerali");
    open(&mut x, 3, "DatiGeneraliDocumento");
    let td = if !d.tipo_doc_sdi.is_empty() {
        d.tipo_doc_sdi.clone()
    } else {
        d.tipo.info().tipo_sdi.unwrap_or("TD01").to_string()
    };
    tag(&mut x, 4, "TipoDocumento", &td);
    tag(&mut x, 4, "Divisa", "EUR");
    tag(&mut x, 4, "Data", &d.data.format("%Y-%m-%d").to_string());
    tag(&mut x, 4, "Numero", &d.numero_completo());
    if d.ritenuta_attiva && tot.ritenuta > 0.0 {
        open(&mut x, 4, "DatiRitenuta");
        tag(
            &mut x,
            5,
            "TipoRitenuta",
            if cl.partita_iva.is_empty() { "RT01" } else { "RT02" },
        );
        tag(&mut x, 5, "ImportoRitenuta", &n2(tot.ritenuta));
        tag(&mut x, 5, "AliquotaRitenuta", &n2(d.perc_ritenuta));
        tag(&mut x, 5, "CausalePagamento", "A");
        close(&mut x, 4, "DatiRitenuta");
    }
    if d.bollo_virtuale > 0.0 && (d.bollo_addebitato || tot.bollo_suggerito) {
        open(&mut x, 4, "DatiBollo");
        tag(&mut x, 5, "BolloVirtuale", "SI");
        tag(&mut x, 5, "ImportoBollo", &n2(d.bollo_virtuale));
        close(&mut x, 4, "DatiBollo");
    }
    if tot.cassa_prev != 0.0 {
        let perc = arc
            .codici_iva
            .iter()
            .find(|c| c.codice == tot.cassa_prev_cod_iva)
            .map(|c| c.perc)
            .unwrap_or(0.0);
        open(&mut x, 4, "DatiCassaPrevidenziale");
        tag(&mut x, 5, "TipoCassa", &az.tipo_cassa_prev);
        tag(&mut x, 5, "AlCassa", &n2(d.perc_cassa_prev));
        tag(&mut x, 5, "ImportoContributoCassa", &n2(tot.cassa_prev));
        tag(&mut x, 5, "ImponibileCassa", &n2(tot.tot_netto - tot.cassa_prev));
        tag(&mut x, 5, "AliquotaIVA", &n2(perc));
        if perc == 0.0 {
            let nat = arc
                .codici_iva
                .iter()
                .find(|c| c.codice == tot.cassa_prev_cod_iva)
                .map(|c| c.natura.clone())
                .unwrap_or_default();
            tag(&mut x, 5, "Natura", &nat);
        }
        close(&mut x, 4, "DatiCassaPrevidenziale");
    }
    tag(&mut x, 4, "ImportoTotaleDocumento", &n2(tot.tot_doc));
    let causale: String = d.note.chars().take(200).collect();
    tag(&mut x, 4, "Causale", &causale);
    close(&mut x, 3, "DatiGeneraliDocumento");
    // 2.1.2 - 2.1.6: riferimenti, nell'ordine richiesto dallo schema
    for tipo in TipoRiferimentoFe::ALL {
        for rif in d.riferimenti_fe.iter().filter(|r| r.tipo == tipo) {
            open(&mut x, 3, tipo.tag_xml());
            tag(&mut x, 4, "IdDocumento", &rif.numero);
            if let Some(data) = rif.data {
                tag(&mut x, 4, "Data", &data.format("%Y-%m-%d").to_string());
            }
            tag(&mut x, 4, "CodiceCommessaConvenzione", &rif.commessa);
            tag(&mut x, 4, "CodiceCUP", &rif.cup);
            tag(&mut x, 4, "CodiceCIG", &rif.cig);
            close(&mut x, 3, tipo.tag_xml());
        }
    }
    close(&mut x, 2, "DatiGenerali");

    open(&mut x, 2, "DatiBeniServizi");
    let mut n = 0;
    for r in &d.righe {
        n += 1;
        open(&mut x, 3, "DettaglioLinee");
        tag(&mut x, 4, "NumeroLinea", &n.to_string());
        if !r.codice.is_empty() {
            open(&mut x, 4, "CodiceArticolo");
            tag(&mut x, 5, "CodiceTipo", "INTERNO");
            tag(&mut x, 5, "CodiceValore", &r.codice);
            close(&mut x, 4, "CodiceArticolo");
        }
        tag(
            &mut x,
            4,
            "Descrizione",
            if r.descrizione.is_empty() { "." } else { &r.descrizione },
        );
        let ci = arc.codici_iva.iter().find(|c| c.codice == r.cod_iva);
        if r.cod_iva.is_empty() {
            tag(&mut x, 4, "PrezzoUnitario", "0.00");
            tag(&mut x, 4, "PrezzoTotale", "0.00");
            tag(&mut x, 4, "AliquotaIVA", "0.00");
            tag(&mut x, 4, "Natura", "N2.2");
        } else {
            tag(&mut x, 4, "Quantita", &n8(r.qta));
            tag(&mut x, 4, "UnitaMisura", &r.udm);
            // con i prezzi ivati il prezzo unitario è lo scorporo del prezzo ivato
            let prezzo = prezzo_netto_unitario(r, d, &arc.codici_iva);
            tag(&mut x, 4, "PrezzoUnitario", &n8(prezzo));
            let f = crate::calc::fattore_sconto(&r.sconti);
            if f != 1.0 && prezzo != 0.0 {
                // un solo sconto equivalente (in FE massimo 2 decimali sulla percentuale)
                open(&mut x, 4, "ScontoMaggiorazione");
                tag(&mut x, 5, "Tipo", "SC");
                tag(&mut x, 5, "Importo", &n8(prezzo - prezzo * f));
                close(&mut x, 4, "ScontoMaggiorazione");
            }
            tag(
                &mut x,
                4,
                "PrezzoTotale",
                &n2(importo_netto_riga(r, d, &arc.codici_iva)),
            );
            tag(&mut x, 4, "AliquotaIVA", &n2(ci.map(|c| c.perc).unwrap_or(0.0)));
            if r.ritenuta && d.ritenuta_attiva {
                tag(&mut x, 4, "Ritenuta", "SI");
            }
            if let Some(c) = ci {
                if c.perc == 0.0 {
                    tag(&mut x, 4, "Natura", &c.natura);
                }
            }
        }
        close(&mut x, 3, "DettaglioLinee");
    }
    if tot.spese != 0.0 {
        n += 1;
        let ci = arc.codici_iva.iter().find(|c| c.codice == d.spese_cod_iva);
        open(&mut x, 3, "DettaglioLinee");
        tag(&mut x, 4, "NumeroLinea", &n.to_string());
        tag(&mut x, 4, "Descrizione", d.descrizione_spese());
        tag(&mut x, 4, "PrezzoUnitario", &n8(tot.spese));
        tag(&mut x, 4, "PrezzoTotale", &n2(tot.spese));
        tag(&mut x, 4, "AliquotaIVA", &n2(ci.map(|c| c.perc).unwrap_or(0.0)));
        if let Some(c) = ci.filter(|c| c.perc == 0.0) {
            tag(&mut x, 4, "Natura", &c.natura);
        }
        close(&mut x, 3, "DettaglioLinee");
    }
    for r in &tot.riepilogo {
        open(&mut x, 3, "DatiRiepilogo");
        tag(&mut x, 4, "AliquotaIVA", &n2(r.perc));
        if r.perc == 0.0 {
            tag(
                &mut x,
                4,
                "Natura",
                if r.natura.is_empty() { "N2.2" } else { &r.natura },
            );
        }
        tag(&mut x, 4, "ImponibileImporto", &n2(r.imponibile));
        tag(&mut x, 4, "Imposta", &n2(r.imposta));
        if r.perc > 0.0 {
            // S = scissione dei pagamenti (codici Iva split payment), I = immediata
            tag(
                &mut x,
                4,
                "EsigibilitaIVA",
                if r.classe == ClasseIva::SplitPayment { "S" } else { "I" },
            );
        }
        if r.perc == 0.0 || r.classe == ClasseIva::RevCharge {
            tag(
                &mut x,
                4,
                "RiferimentoNormativo",
                &r.rif_normativo.chars().take(100).collect::<String>(),
            );
        }
        close(&mut x, 3, "DatiRiepilogo");
    }
    close(&mut x, 2, "DatiBeniServizi");

    if !d.scadenze.is_empty() {
        let cat = arc
            .pagamento(&d.pagamento)
            .map(|p| p.categoria.clone())
            .unwrap_or_else(|| "Bonifico".into());
        open(&mut x, 2, "DatiPagamento");
        tag(
            &mut x,
            3,
            "CondizioniPagamento",
            if d.scadenze.len() > 1 { "TP01" } else { "TP02" },
        );
        for s in &d.scadenze {
            open(&mut x, 3, "DettaglioPagamento");
            tag(&mut x, 4, "ModalitaPagamento", modalita_sdi(&cat));
            tag(
                &mut x,
                4,
                "DataScadenzaPagamento",
                &s.data.format("%Y-%m-%d").to_string(),
            );
            tag(&mut x, 4, "ImportoPagamento", &n2(s.importo));
            if cat == "Bonifico" {
                tag(&mut x, 4, "IBAN", &az.iban.replace(' ', ""));
            }
            close(&mut x, 3, "DettaglioPagamento");
        }
        close(&mut x, 2, "DatiPagamento");
    }
    close(&mut x, 1, "FatturaElettronicaBody");
    x.push_str("</p:FatturaElettronica>\n");
    x
}
