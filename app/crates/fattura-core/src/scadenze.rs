//! Calcolo automatico delle scadenze:
//! per ogni rata data = data documento + giorni della rata, portata a fine mese se richiesto;
//! importo = netto a pagare × percentuale della rata, l'ultima rata assorbe gli arrotondamenti.

use chrono::{Datelike, Duration, NaiveDate};

use crate::calc::round2;
use crate::model::{Pagamento, Scadenza};

pub fn fine_mese(d: NaiveDate) -> NaiveDate {
    let (y, m) = if d.month() == 12 {
        (d.year() + 1, 1)
    } else {
        (d.year(), d.month() + 1)
    };
    NaiveDate::from_ymd_opt(y, m, 1).unwrap() - Duration::days(1)
}

pub fn aggiungi_mesi(d: NaiveDate, mesi: u32) -> NaiveDate {
    d.checked_add_months(chrono::Months::new(mesi)).unwrap_or(d)
}

pub fn calcola_scadenze(data_doc: NaiveDate, totale: f64, pag: Option<&Pagamento>) -> Vec<Scadenza> {
    let rate: Vec<(i64, f64, bool)> = match pag {
        Some(p) if !p.rate.is_empty() => p.rate.iter().map(|r| (r.giorni, r.perc, r.fine_mese)).collect(),
        _ => vec![(0, 100.0, false)],
    };
    let mut out = Vec::new();
    let mut assegnato = 0.0;
    let n = rate.len();
    for (i, (gg, perc, fm)) in rate.into_iter().enumerate() {
        let d = if fm && gg > 0 && gg % 30 == 0 {
            // "30/60/90 gg fine mese": multipli di 30 contati come mesi interi (stima, vedi MECHANICS.md)
            fine_mese(aggiungi_mesi(data_doc, (gg / 30) as u32))
        } else if fm {
            fine_mese(data_doc + Duration::days(gg))
        } else {
            data_doc + Duration::days(gg)
        };
        let importo = if i + 1 == n {
            round2(totale - assegnato)
        } else {
            round2(totale * perc / 100.0)
        };
        assegnato += importo;
        out.push(Scadenza {
            data: d,
            importo,
            pagata: false,
            data_pagamento: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::pagamenti;

    #[test]
    fn riba_30_60() {
        let p = pagamenti()
            .into_iter()
            .find(|p| p.nome == "RIBA 30-60 gg F.M.")
            .unwrap();
        let s = calcola_scadenze(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(), 100.01, Some(&p));
        let s2 = calcola_scadenze(NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(), 10.0, Some(&p));
        assert_eq!(s2[1].data, NaiveDate::from_ymd_opt(2027, 1, 31).unwrap());
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].data, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(s[1].data, NaiveDate::from_ymd_opt(2026, 3, 31).unwrap());
        assert!((s[0].importo + s[1].importo - 100.01).abs() < 1e-9);
    }
}
