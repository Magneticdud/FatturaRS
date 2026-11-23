//! Calcoli del documento: sconti di riga, importi, riepilogo IVA, cassa
//! previdenziale, ritenuta d'acconto, bollo virtuale e totali.
//! Regole scritte a partire da MECHANICS.md.

use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::model::IvaFissata;
use crate::model::{Azienda, ClasseIva, CodiceIva, Documento, RigaDoc};

/// Arrotondamento a 2 decimali, metà lontano da zero (valuta).
pub fn round2(x: f64) -> f64 {
    let v = (x * 100.0).abs() + 1e-9;
    v.round().copysign(x) / 100.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScontoErr;

impl std::fmt::Display for ScontoErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Sconto non valido; esempi di sconti validi: \"10%\", \"10+5+7%\"")
    }
}

/// Interpreta il testo degli sconti ("10+5+7%"). Restituisce il fattore moltiplicativo
/// (prodotto di 1 - s/100) e il testo normalizzato. Fattore 1 → testo vuoto.
pub fn parse_sconti(s: &str) -> Result<(f64, String), ScontoErr> {
    let cleaned: String = s
        .chars()
        .filter(|c| *c != ' ' && *c != '%')
        .map(|c| if c == ',' { '.' } else { c })
        .collect();
    let cleaned = cleaned.replace("+-", "-");
    if cleaned.is_empty() {
        return Ok((1.0, String::new()));
    }
    let mut factor = 1.0;
    let mut parts = Vec::new();
    for tok in cleaned.split('+') {
        if tok.is_empty() {
            return Err(ScontoErr);
        }
        let v: f64 = tok.parse().map_err(|_| ScontoErr)?;
        if v < 0.0 {
            // "Gli sconti negativi non sono supportati"
            return Err(ScontoErr);
        }
        factor *= 1.0 - v / 100.0;
        parts.push(tok.replace('.', ","));
    }
    if (factor - 1.0).abs() < 1e-12 {
        return Ok((1.0, String::new()));
    }
    Ok((factor, format!("{}%", parts.join("+"))))
}

pub fn fattore_sconto(s: &str) -> f64 {
    parse_sconti(s).map(|r| r.0).unwrap_or(1.0)
}

/// Importo netto di riga = quantità × prezzo netto × fattore sconti, arrotondato al centesimo.
pub fn importo_riga(r: &RigaDoc) -> f64 {
    round2(r.qta * r.prezzo_netto * fattore_sconto(&r.sconti))
}

/// Prezzo unitario dopo gli sconti (per stampa / XML)
pub fn prezzo_scontato(r: &RigaDoc) -> f64 {
    r.prezzo_netto * fattore_sconto(&r.sconti)
}

/// Importo Iva inclusa di riga (documenti con prezzi ivati) =
/// quantità × prezzo ivato × fattore sconti, arrotondato al centesimo.
pub fn importo_ivato_riga(r: &RigaDoc) -> f64 {
    round2(r.qta * r.prezzo_ivato * fattore_sconto(&r.sconti))
}

/// Scorporo: imponibile contenuto in un importo Iva inclusa, arrotondato al centesimo.
pub fn scorporo(ivato: f64, perc: f64) -> f64 {
    round2(ivato * 100.0 / (100.0 + perc))
}

fn perc_iva(codici: &[CodiceIva], cod: &str) -> f64 {
    trova_iva(codici, cod).map(|c| c.perc).unwrap_or(0.0)
}

/// Importo netto della riga nel suo documento: con i prezzi ivati è lo scorporo
/// dell'importo ivato della riga (il riepilogo invece scorpora il totale per codice Iva).
pub fn importo_netto_riga(r: &RigaDoc, doc: &Documento, codici: &[CodiceIva]) -> f64 {
    if doc.prezzi_ivati {
        scorporo(importo_ivato_riga(r), perc_iva(codici, &r.cod_iva))
    } else {
        importo_riga(r)
    }
}

/// Prezzo unitario netto (prima degli sconti) della riga nel suo documento
pub fn prezzo_netto_unitario(r: &RigaDoc, doc: &Documento, codici: &[CodiceIva]) -> f64 {
    if doc.prezzi_ivati {
        r.prezzo_ivato * 100.0 / (100.0 + perc_iva(codici, &r.cod_iva))
    } else {
        r.prezzo_netto
    }
}

/// Prezzo netto a 4 decimali da un prezzo ivato (e viceversa), per tenere allineati i due prezzi
pub fn netto_da_ivato(ivato: f64, perc: f64) -> f64 {
    (ivato * 100.0 / (100.0 + perc) * 10000.0).round() / 10000.0
}

pub fn ivato_da_netto(netto: f64, perc: f64) -> f64 {
    (netto * (100.0 + perc) / 100.0 * 10000.0).round() / 10000.0
}

/// Una riga del riepilogo Iva
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RiepilogoIva {
    pub cod_iva: String,
    pub descrizione: String,
    pub perc: f64,
    pub classe: ClasseIva,
    pub natura: String,
    pub rif_normativo: String,
    pub imponibile: f64,
    pub imposta: f64,
    /// Parte detraibile dell'imposta (acquisti): imposta × (1 − % indetraibile)
    pub imposta_detraibile: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Totali {
    pub riepilogo: Vec<RiepilogoIva>,
    /// Imponibile delle sole righe (senza cassa e spese)
    pub totale_merce: f64,
    pub cassa_prev: f64,
    pub cassa_prev_cod_iva: String,
    pub spese: f64,
    /// Totale imponibile
    pub tot_netto: f64,
    /// Totale Iva
    pub tot_iva: f64,
    /// Iva compresa nel totale ma non da pagare alla controparte (split payment, acquisti in reverse charge)
    pub iva_non_dovuta: f64,
    /// Iva detraibile (somma delle parti detraibili del riepilogo)
    pub iva_detraibile: f64,
    pub bollo: f64,
    /// Totale documento (= netto + iva + bollo addebitato)
    pub tot_doc: f64,
    pub imponibile_ritenuta: f64,
    /// Ritenuta d'acconto
    pub ritenuta: f64,
    /// Netto a pagare (totale documento − ritenuta − Iva non dovuta)
    pub netto_a_pagare: f64,
    /// Somma imponibili non soggetti a IVA (per la regola del bollo)
    pub non_soggetto: f64,
    pub bollo_suggerito: bool,
}

pub fn trova_iva<'a>(codici: &'a [CodiceIva], cod: &str) -> Option<&'a CodiceIva> {
    codici.iter().find(|c| c.codice.eq_ignore_ascii_case(cod))
}

/// Soglia oltre la quale è dovuto il bollo su importi non soggetti a IVA (€ 77,47).
pub const SOGLIA_BOLLO: f64 = 77.47;

struct Acc {
    cod: String,
    netto: f64,
    iva_forzata: f64,
    has_forzata: bool,
    netto_non_forzato: f64,
    /// Totale Iva inclusa (documenti con prezzi ivati) e imposta che ne risulta dallo scorporo
    ivato: f64,
    imposta_da_ivato: f64,
}

fn gruppo<'a>(gruppi: &'a mut Vec<Acc>, cod: &str) -> &'a mut Acc {
    match gruppi.iter().position(|g| g.cod.eq_ignore_ascii_case(cod)) {
        Some(p) => &mut gruppi[p],
        None => {
            gruppi.push(Acc {
                cod: cod.to_string(),
                netto: 0.0,
                iva_forzata: 0.0,
                has_forzata: false,
                netto_non_forzato: 0.0,
                ivato: 0.0,
                imposta_da_ivato: 0.0,
            });
            gruppi.last_mut().unwrap()
        }
    }
}

fn add(gruppi: &mut Vec<Acc>, cod: &str, importo: f64, forzata: Option<f64>) {
    let g = gruppo(gruppi, cod);
    g.netto += importo;
    match forzata {
        Some(v) => {
            g.iva_forzata += v;
            g.has_forzata = true;
        }
        None => g.netto_non_forzato += importo,
    }
}

pub fn calcola_totali(doc: &Documento, codici: &[CodiceIva], az: &Azienda) -> Totali {
    let perc_of = |cod: &str| perc_iva(codici, cod);
    let mut gruppi: Vec<Acc> = Vec::new();
    let mut tot_merce = 0.0;
    let mut imp_ra = 0.0;
    for r in &doc.righe {
        if r.cod_iva.is_empty() {
            continue; // riga descrittiva
        }
        if doc.prezzi_ivati {
            // prezzi Iva inclusa: si sommano gli importi ivati, lo scorporo è per codice Iva
            gruppo(&mut gruppi, &r.cod_iva).ivato += importo_ivato_riga(r);
            if r.ritenuta {
                imp_ra += importo_netto_riga(r, doc, codici);
            }
            continue;
        }
        let imp = importo_riga(r);
        tot_merce += imp;
        if r.ritenuta {
            imp_ra += imp;
        }
        add(&mut gruppi, &r.cod_iva, imp, r.iva_forzata);
    }
    if doc.prezzi_ivati {
        for g in &mut gruppi {
            let netto = scorporo(g.ivato, perc_of(&g.cod));
            g.netto += netto;
            g.imposta_da_ivato = round2(g.ivato - netto);
            tot_merce += netto;
        }
    }
    // spese: con i prezzi ivati l'importo delle spese è Iva inclusa
    let mut spese = round2(doc.spese_importo);
    if spese != 0.0 && !doc.spese_cod_iva.is_empty() {
        if doc.prezzi_ivati {
            let p = perc_of(&doc.spese_cod_iva);
            let g = gruppo(&mut gruppi, &doc.spese_cod_iva);
            let prima = scorporo(g.ivato, p);
            g.ivato += spese;
            let dopo = scorporo(g.ivato, p);
            g.netto += dopo - prima;
            g.imposta_da_ivato = round2(g.ivato - dopo);
            spese = round2(dopo - prima);
        } else {
            add(&mut gruppi, &doc.spese_cod_iva, spese, None);
        }
    }

    // Cassa previdenziale: codice Iva del gruppo con aliquota più alta, poi |imponibile| più alto
    let mut cassa = 0.0;
    let mut cassa_cod = String::new();
    if doc.cassa_prev_attiva && doc.perc_cassa_prev != 0.0 {
        let mut ordinati: Vec<(String, f64)> = gruppi.iter().map(|g| (g.cod.clone(), g.netto)).collect();
        ordinati.sort_by(|a, b| {
            perc_of(&b.0)
                .partial_cmp(&perc_of(&a.0))
                .unwrap()
                .then(b.1.abs().partial_cmp(&a.1.abs()).unwrap())
                .then(a.0.cmp(&b.0))
        });
        if let Some((cod, _)) = ordinati.first() {
            let base: f64 = gruppi.iter().map(|g| g.netto).sum();
            cassa = round2(base * doc.perc_cassa_prev / 100.0);
            cassa_cod = cod.clone();
            add(&mut gruppi, &cassa_cod, cassa, None);
        }
    }

    // riepilogo fissato (documenti importati) oppure calcolato dai gruppi
    let voci: Vec<(String, f64, f64)> = if !doc.riepilogo_fissato.is_empty() {
        doc.riepilogo_fissato
            .iter()
            .map(|f| (f.cod_iva.clone(), round2(f.imponibile), round2(f.imposta)))
            .collect()
    } else {
        gruppi
            .iter()
            .map(|g| {
                let perc = perc_of(&g.cod);
                let imponibile = round2(g.netto);
                let imposta = if g.has_forzata {
                    round2(g.imposta_da_ivato + g.netto_non_forzato * perc / 100.0 + g.iva_forzata)
                } else {
                    round2(g.imposta_da_ivato + round2(g.netto_non_forzato) * perc / 100.0)
                };
                (g.cod.clone(), imponibile, imposta)
            })
            .collect()
    };
    let mut riep: Vec<RiepilogoIva> = voci
        .into_iter()
        .map(|(cod, imponibile, imposta)| {
            let ci = trova_iva(codici, &cod);
            let perc = ci.map(|c| c.perc).unwrap_or(0.0);
            let indetr = ci.map(|c| c.perc_indetraibile).unwrap_or(0.0);
            let imposta_detraibile = round2(imposta * (100.0 - indetr) / 100.0);
            RiepilogoIva {
                cod_iva: cod.clone(),
                descrizione: ci
                    .map(|c| c.descrizione.clone())
                    .unwrap_or_else(|| format!("Codice {cod} sconosciuto")),
                perc,
                classe: ci.map(|c| c.classe).unwrap_or(ClasseIva::Imponibile),
                natura: ci.map(|c| c.natura.clone()).unwrap_or_default(),
                rif_normativo: ci.map(|c| c.riferimento_normativo.clone()).unwrap_or_default(),
                imponibile,
                imposta,
                imposta_detraibile,
            }
        })
        .collect();
    // Aliquota decrescente, poi codice Iva
    riep.sort_by(|a, b| b.perc.partial_cmp(&a.perc).unwrap().then(a.cod_iva.cmp(&b.cod_iva)));

    let tot_netto = round2(riep.iter().map(|r| r.imponibile).sum());
    let tot_iva = round2(riep.iter().map(|r| r.imposta).sum());
    let iva_non_dovuta = round2(
        riep.iter()
            .filter(|r| r.classe.iva_non_dovuta())
            .map(|r| r.imposta)
            .sum(),
    );
    let iva_detraibile = round2(riep.iter().map(|r| r.imposta_detraibile).sum());
    let non_soggetto: f64 = riep
        .iter()
        .filter(|r| r.classe.soggetta_a_bollo() || az.regime_fiscale == "RF19")
        .map(|r| r.imponibile)
        .sum();
    let bollo_suggerito = az.proponi_bollo && doc.tipo.is_fattura_elettronica() && non_soggetto > SOGLIA_BOLLO;

    let bollo = if doc.bollo_addebitato {
        round2(doc.bollo_virtuale)
    } else {
        0.0
    };
    let tot_doc = round2(tot_netto + tot_iva + bollo);

    let imponibile_ritenuta = round2(imp_ra * az.perc_imponibile_ritenuta / 100.0);
    let ritenuta = if doc.ritenuta_attiva {
        round2(imponibile_ritenuta * doc.perc_ritenuta / 100.0)
    } else {
        0.0
    };
    let netto_a_pagare = round2(tot_doc - ritenuta - iva_non_dovuta);

    Totali {
        riepilogo: riep,
        totale_merce: round2(tot_merce),
        cassa_prev: cassa,
        cassa_prev_cod_iva: cassa_cod,
        spese,
        tot_netto,
        tot_iva,
        iva_non_dovuta,
        iva_detraibile,
        bollo,
        tot_doc,
        imponibile_ritenuta,
        ritenuta,
        netto_a_pagare,
        non_soggetto: round2(non_soggetto),
        bollo_suggerito,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults;
    use crate::tipi::TipoDoc;

    #[test]
    fn sconti() {
        assert_eq!(parse_sconti("").unwrap().0, 1.0);
        let (f, t) = parse_sconti("10+5").unwrap();
        assert!((f - 0.855).abs() < 1e-9);
        assert_eq!(t, "10+5%");
        assert!(parse_sconti("abc").is_err());
        assert!(parse_sconti("10,5 %").is_ok());
        assert!(parse_sconti("0").unwrap().1.is_empty());
    }

    #[test]
    fn totali_base() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::I, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.righe.push(RigaDoc {
            descrizione: "A".into(),
            qta: 3.0,
            prezzo_netto: 10.0,
            sconti: "10".into(),
            cod_iva: "22".into(),
            ..Default::default()
        });
        d.righe.push(RigaDoc {
            descrizione: "B".into(),
            qta: 1.0,
            prezzo_netto: 0.33,
            cod_iva: "22".into(),
            ..Default::default()
        });
        d.righe.push(RigaDoc {
            descrizione: "C".into(),
            qta: 1.0,
            prezzo_netto: 100.0,
            cod_iva: "4".into(),
            ..Default::default()
        });
        let t = calcola_totali(&d, &iva, &az);
        assert_eq!(t.riepilogo[0].cod_iva, "22");
        assert!((t.riepilogo[0].imponibile - 27.33).abs() < 1e-9);
        assert!((t.riepilogo[0].imposta - 6.01).abs() < 1e-9);
        assert!((t.tot_doc - (127.33 + 6.01 + 4.0)).abs() < 1e-9);
        assert_eq!(t.iva_non_dovuta, 0.0);
        assert!((t.netto_a_pagare - t.tot_doc).abs() < 1e-9);
    }

    fn riga(qta: f64, prezzo: f64, iva: &str) -> RigaDoc {
        RigaDoc {
            descrizione: "x".into(),
            qta,
            prezzo_netto: prezzo,
            cod_iva: iva.into(),
            ..Default::default()
        }
    }

    /// Split payment (caso reale): imponibile 1024,59, Iva 225,41, totale 1250,00,
    /// scadenze sul solo imponibile.
    #[test]
    fn split_payment() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::I, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.righe.push(riga(1.0, 1024.59, "22sp"));
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_iva - 225.41).abs() < 1e-9);
        assert!((t.tot_doc - 1250.0).abs() < 1e-9);
        assert!((t.iva_non_dovuta - 225.41).abs() < 1e-9);
        assert!((t.netto_a_pagare - 1024.59).abs() < 1e-9);
    }

    /// Split payment con ritenuta: si tolgono entrambe dal netto a pagare
    #[test]
    fn split_payment_e_ritenuta() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::I, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        let mut r = riga(1.0, 100.0, "22sp");
        r.ritenuta = true;
        d.righe.push(r);
        d.ritenuta_attiva = true;
        d.perc_ritenuta = 20.0;
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_doc - 122.0).abs() < 1e-9);
        assert!((t.netto_a_pagare - 80.0).abs() < 1e-9);
    }

    /// Fattura fornitore UE in reverse charge (caso reale): 1849,56 + Iva 406,90,
    /// totale 2256,46, da pagare al fornitore 1849,56.
    #[test]
    fn acquisto_reverse_charge() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::U, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.righe.push(riga(1.0, 1849.56, "22u"));
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_iva - 406.90).abs() < 1e-9);
        assert!((t.tot_doc - 2256.46).abs() < 1e-9);
        assert!((t.netto_a_pagare - 1849.56).abs() < 1e-9);
        assert!((t.iva_detraibile - 406.90).abs() < 1e-9);
    }

    /// Iva detraibile al 50% / 40% / indetraibile
    #[test]
    fn iva_indetraibile() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::U, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.righe.push(riga(1.0, 100.05, "22d")); // Iva 22,01 → detraibile 11,01 (11,005 arrotondato)
        d.righe.push(riga(1.0, 100.0, "22d40")); // Iva 22,00 → detraibile 8,80
        d.righe.push(riga(1.0, 100.0, "22i")); // Iva 22,00 → detraibile 0
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_iva - 66.01).abs() < 1e-9);
        assert!((t.iva_detraibile - 19.81).abs() < 1e-9);
        // l'indetraibilità non cambia il totale né quanto si paga
        assert!((t.netto_a_pagare - t.tot_doc).abs() < 1e-9);
    }

    /// Prezzi Iva inclusa (caso reale di DDT): sei righe al 22% per 1250,00 Iva inclusa.
    /// Lo scorporo è sul totale del codice Iva: 1250 / 1,22 = 1024,59, Iva 225,41.
    #[test]
    fn prezzi_ivati_scorporo_per_codice() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::D, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.prezzi_ivati = true;
        for (q, p) in [
            (300.0, 1.7),
            (200.0, 0.4),
            (1.0, 50.0),
            (1.0, 300.0),
            (3.0, 70.0),
            (1.0, 100.0),
        ] {
            let mut r = riga(q, 0.0, "22");
            r.prezzo_ivato = p;
            d.righe.push(r);
        }
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_doc - 1250.0).abs() < 1e-9);
        assert!((t.tot_netto - 1024.59).abs() < 1e-9);
        assert!((t.tot_iva - 225.41).abs() < 1e-9);
        assert!((t.totale_merce - 1024.59).abs() < 1e-9);
        // il netto di riga è lo scorporo dell'importo ivato della riga
        assert!((importo_netto_riga(&d.righe[0], &d, &iva) - 418.03).abs() < 1e-9);
    }

    /// Prezzi ivati con sconto, due aliquote e spese Iva inclusa
    #[test]
    fn prezzi_ivati_sconti_aliquote_spese() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::B, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.prezzi_ivati = true;
        let mut r = riga(30.0, 0.0, "22");
        r.prezzo_ivato = 3.0;
        r.sconti = "50%".into(); // 45,00
        d.righe.push(r);
        let mut r = riga(1.0, 0.0, "4");
        r.prezzo_ivato = 10.40; // 10,00 + 0,40
        d.righe.push(r);
        d.spese_importo = 5.0; // Iva inclusa
        d.spese_cod_iva = "22".into();
        let t = calcola_totali(&d, &iva, &az);
        // 22%: 50,00 ivati → 40,98 + 9,02; 4%: 10,00 + 0,40
        assert!((t.tot_doc - 60.40).abs() < 1e-9);
        assert!((t.tot_netto - 50.98).abs() < 1e-9);
        assert!((t.tot_iva - 9.42).abs() < 1e-9);
        // spese nette = scorporo(50) − scorporo(45) = 40,98 − 36,89
        assert!((t.spese - 4.09).abs() < 1e-9);
    }

    /// Riepilogo fissato (documento importato): sostituisce il calcolo
    #[test]
    fn riepilogo_fissato() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::B, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.prezzi_ivati = true;
        let mut r = riga(1.0, 0.0, "22");
        r.prezzo_ivato = 15.0;
        d.righe.push(r);
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_netto - 12.30).abs() < 1e-9);
        d.riepilogo_fissato = vec![IvaFissata {
            cod_iva: "22".into(),
            imponibile: 12.29,
            imposta: 2.71,
        }];
        let t = calcola_totali(&d, &iva, &az);
        assert!((t.tot_netto - 12.29).abs() < 1e-9);
        assert!((t.tot_iva - 2.71).abs() < 1e-9);
        assert!((t.tot_doc - 15.0).abs() < 1e-9);
    }

    /// Regime del margine e reverse charge in vendita non fanno scattare il bollo
    #[test]
    fn bollo_solo_su_non_soggetti() {
        let iva = defaults::codici_iva();
        let az = Azienda::default();
        let mut d = Documento::nuovo(TipoDoc::I, chrono::NaiveDate::from_ymd_opt(2026, 1, 10).unwrap());
        d.righe.push(riga(1.0, 500.0, "RM"));
        d.righe.push(riga(1.0, 500.0, "R17a"));
        assert!(!calcola_totali(&d, &iva, &az).bollo_suggerito);
        d.righe.push(riga(1.0, 100.0, "N8a"));
        assert!(calcola_totali(&d, &iva, &az).bollo_suggerito);
    }
}
