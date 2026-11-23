//! Valori predefiniti di un archivio nuovo: codici IVA e pagamenti
//! (codici Iva alle aliquote attuali e pagamenti più comuni).

use crate::model::{ClasseIva, CodiceIva, Pagamento, Rata};

fn iva(codice: &str, descrizione: &str, perc: f64, classe: ClasseIva, natura: &str, rif: &str) -> CodiceIva {
    CodiceIva {
        codice: codice.into(),
        descrizione: descrizione.into(),
        perc,
        classe,
        natura: natura.into(),
        riferimento_normativo: rif.into(),
    }
}

pub fn codici_iva() -> Vec<CodiceIva> {
    use ClasseIva::*;
    vec![
        iva("22", "Aliquota 22%", 22.0, Imponibile, "", ""),
        iva("10", "Aliquota 10%", 10.0, Imponibile, "", ""),
        iva("5", "Aliquota 5%", 5.0, Imponibile, "", ""),
        iva("4", "Aliquota 4%", 4.0, Imponibile, "", ""),
        iva(
            "N8",
            "Non imp. art. 8 DPR 633/72",
            0.0,
            NonImponibile,
            "N3.1",
            "Non imp. art. 8 DPR 633/72",
        ),
        iva(
            "N9",
            "Non imp. art. 9 DPR 633/72",
            0.0,
            NonImponibile,
            "N3.4",
            "Non imp. art. 9 DPR 633/72",
        ),
        iva(
            "N71",
            "Non imp. art. 71 DPR 633/72",
            0.0,
            NonImponibile,
            "N3.3",
            "Non imp. art. 71 DPR 633/72",
        ),
        iva(
            "8c",
            "Non imp. art. 8 c.1 lett. c (dich. d'intento)",
            0.0,
            NonImponibile,
            "N3.5",
            "Non imp. art. 8 c.1 lett.C DPR 633/72",
        ),
        iva(
            "E10",
            "Esente art. 10 DPR 633/72",
            0.0,
            Esente,
            "N4",
            "Esente art. 10 DPR 633/72",
        ),
        iva(
            "E71",
            "Esente art. 71 DPR 633/72",
            0.0,
            Esente,
            "N4",
            "Esente art. 71 DPR 633/72",
        ),
        iva("FC", "Fuori campo IVA", 0.0, FuoriCampo, "N2.2", "Fuori campo IVA"),
        iva(
            "X15",
            "Escl. art. 15 DPR 633/72",
            0.0,
            Escluso,
            "N1",
            "Escl. art. 15 DPR 633/72",
        ),
        iva(
            "FOR",
            "Regime forfettario",
            0.0,
            FuoriCampo,
            "N2.2",
            "Operazione non soggetta ad IVA ai sensi dell'art. 1 c. 54-89 Legge 190/2014 (regime forfettario)",
        ),
        iva(
            "RC",
            "Reverse charge art. 17 c.6",
            0.0,
            RevCharge,
            "N6.9",
            "Inversione contabile art. 17 c.6 DPR 633/72",
        ),
    ]
}

fn pag(nome: &str, cat: &str, rate: &[(i64, bool)]) -> Pagamento {
    let n = rate.len().max(1) as f64;
    Pagamento {
        nome: nome.into(),
        categoria: cat.into(),
        rate: rate
            .iter()
            .map(|(g, fm)| Rata {
                giorni: *g,
                perc: 100.0 / n,
                fine_mese: *fm,
            })
            .collect(),
    }
}

pub fn pagamenti() -> Vec<Pagamento> {
    vec![
        pag("Contanti", "Contanti", &[(0, false)]),
        pag("Rimessa diretta", "Contanti", &[(0, false)]),
        pag("Bonifico vista fattura", "Bonifico", &[(0, false)]),
        pag("Bonifico 30 gg F.M.", "Bonifico", &[(30, true)]),
        pag("Bonifico 60 gg F.M.", "Bonifico", &[(60, true)]),
        pag("RIBA 30 gg F.M.", "Riba", &[(30, true)]),
        pag("RIBA 60 gg F.M.", "Riba", &[(60, true)]),
        pag("RIBA 90 gg F.M.", "Riba", &[(90, true)]),
        pag("RIBA 30-60 gg F.M.", "Riba", &[(30, true), (60, true)]),
        pag("RIBA 30-60-90 gg F.M.", "Riba", &[(30, true), (60, true), (90, true)]),
        pag("Carta di credito", "CartaDiCredito", &[(0, false)]),
    ]
}

pub const CATEGORIE_PAGAMENTO: [&str; 7] = [
    "Contanti",
    "Assegno",
    "Riba",
    "Bonifico",
    "Rid",
    "CartaDiCredito",
    "Altro",
];

/// ModalitaPagamento della fattura elettronica
pub fn modalita_sdi(categoria: &str) -> &'static str {
    match categoria {
        "Contanti" => "MP01",
        "Assegno" => "MP02",
        "Bonifico" => "MP05",
        "Rid" => "MP09",
        "Riba" => "MP12",
        "CartaDiCredito" => "MP08",
        _ => "MP05",
    }
}

pub const CAUSALI_TRASPORTO: [&str; 6] = [
    "Vendita",
    "Conto visione",
    "Reso",
    "Riparazione",
    "Omaggio",
    "Conto lavorazione",
];
pub const UNITA_MISURA: [&str; 8] = ["pz", "nr", "kg", "m", "mq", "h", "lt", "conf"];
