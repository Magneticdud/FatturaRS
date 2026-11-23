//! Valori predefiniti di un archivio nuovo: codici IVA e pagamenti
//! (codici Iva come in Easyfatt e pagamenti più comuni).

use crate::model::{ClasseIva, CodiceIva, Pagamento, Rata};

/// Codice Iva: (codice, descrizione, %, classe, natura FE, note).
/// Per i codici senza Iva la descrizione fa anche da riferimento normativo.
fn iva(codice: &str, descrizione: &str, perc: f64, classe: ClasseIva, natura: &str, note: &str) -> CodiceIva {
    CodiceIva {
        codice: codice.into(),
        descrizione: descrizione.into(),
        perc,
        classe,
        natura: natura.into(),
        riferimento_normativo: if perc == 0.0 || classe == ClasseIva::RevCharge {
            descrizione.into()
        } else {
            String::new()
        },
        perc_indetraibile: 0.0,
        note: note.into(),
    }
}

fn indetraibile(mut c: CodiceIva, perc: f64) -> CodiceIva {
    c.perc_indetraibile = perc;
    c
}

/// Codici Iva predefiniti: stesso elenco (e stessi codici) di Easyfatt.
pub fn codici_iva() -> Vec<CodiceIva> {
    use ClasseIva::*;
    vec![
        // Imponibile
        iva("22", "Imponibile 22%", 22.0, Imponibile, "", ""),
        indetraibile(iva("22d", "Imp. 22% detr. al 50%", 22.0, Imponibile, "", ""), 50.0),
        indetraibile(iva("22d40", "Imp. 22% detr. al 40%", 22.0, Imponibile, "", ""), 60.0),
        indetraibile(iva("22i", "Imp. 22% indetraibile", 22.0, Imponibile, "", ""), 100.0),
        iva("10", "Imponibile 10%", 10.0, Imponibile, "", ""),
        iva("5", "Imponibile 5%", 5.0, Imponibile, "", ""),
        iva("4", "Imponibile 4%", 4.0, Imponibile, "", ""),
        // Acquisti in reverse charge
        iva(
            "22r",
            "Imp. 22% acquisti rev. charge art. 17",
            22.0,
            AcqRevCharge,
            "",
            "",
        ),
        iva(
            "22r74",
            "Imp. 22% acquisti rev. charge art. 74",
            22.0,
            AcqRevCharge,
            "",
            "",
        ),
        iva("22u", "Imp. 22% acquisti UE", 22.0, AcqRevCharge, "", ""),
        iva("22x", "Imp. 22% acquisti extra-UE", 22.0, AcqRevCharge, "", ""),
        iva("10u", "Imp. 10% acquisti UE", 10.0, AcqRevCharge, "", ""),
        iva("10x", "Imp. 10% acquisti extra-UE", 10.0, AcqRevCharge, "", ""),
        iva("4u", "Imp. 4% acquisti UE", 4.0, AcqRevCharge, "", ""),
        iva("4x", "Imp. 4% acquisti extra-UE", 4.0, AcqRevCharge, "", ""),
        // Split payment
        iva(
            "22sp",
            "Imp. 22% con scissione pagamenti",
            22.0,
            SplitPayment,
            "",
            "Split payment verso P.A.",
        ),
        iva(
            "10sp",
            "Imp. 10% con scissione pagamenti",
            10.0,
            SplitPayment,
            "",
            "Split payment verso P.A.",
        ),
        iva(
            "5sp",
            "Imp. 5% con scissione pagamenti",
            5.0,
            SplitPayment,
            "",
            "Split payment verso P.A.",
        ),
        iva(
            "4sp",
            "Imp. 4% con scissione pagamenti",
            4.0,
            SplitPayment,
            "",
            "Split payment verso P.A.",
        ),
        // N1
        iva(
            "X15",
            "Escluso art. 15 DPR 633/72",
            0.0,
            Escluso,
            "N1",
            "Spese per conto dei clienti",
        ),
        // N2
        iva(
            "NS7u",
            "Inv. contabile art. 7-ter DPR 633/72 UE",
            0.0,
            FuoriCampo,
            "N2.1",
            "Prestaz. servizi UE",
        ),
        iva(
            "NS7x",
            "Non sogg. art. 7-ter DPR 633/72 extra-UE",
            0.0,
            FuoriCampo,
            "N2.1",
            "Prestaz. servizi extra-UE",
        ),
        iva(
            "FC",
            "Fuori campo IVA",
            0.0,
            FuoriCampo,
            "N2.2",
            "(Riservato alle Spese fuori campo Iva)",
        ),
        iva(
            "FC13",
            "Fuori campo art. 13 c. 5 DPR 633/72",
            0.0,
            FuoriCampo,
            "N2.2",
            "Cessione di acquisti con Iva parz. indetraibile",
        ),
        iva(
            "NS26",
            "Non sogg. art. 26 c. 3 DPR 633/72",
            0.0,
            FuoriCampo,
            "N2.2",
            "Nota di credito del solo imponibile",
        ),
        iva(
            "NS74",
            "Non sogg. art. 74 c. 1 DPR 633/72",
            0.0,
            FuoriCampo,
            "N2.2",
            "Tabacchi, editoria, ric. telefoniche",
        ),
        iva(
            "RF",
            "Art.1 c.54-89 L.190/2014 Reg. forfettario",
            0.0,
            FuoriCampo,
            "N2.2",
            "Regime forfettario",
        ),
        // N3
        iva(
            "N8a",
            "Non imp. art. 8 c. 1 lett. a DPR 633/72",
            0.0,
            NonImponibile,
            "N3.1",
            "Cessioni extra-UE",
        ),
        iva(
            "N8b",
            "Non imp. art. 8 c. 1 lett. b DPR 633/72",
            0.0,
            NonImponibile,
            "N3.1",
            "Cessioni extra-UE (trasp. a cura del cliente)",
        ),
        iva(
            "N41",
            "Non imp. art. 41 D.L. 331/93",
            0.0,
            NonImponibile,
            "N3.2",
            "Cessioni UE",
        ),
        iva(
            "N71",
            "Non imp. art. 71 DPR 633/72 S. Marino",
            0.0,
            NonImponibile,
            "N3.3",
            "Cessioni San Marino",
        ),
        iva(
            "N9",
            "Non imp. art. 9 DPR 633/72",
            0.0,
            NonImponibile,
            "N3.4",
            "Trasporti extra-UE",
        ),
        iva(
            "N8c",
            "Non imp. art. 8 c. 1 lett. c DPR 633/72",
            0.0,
            NonImponibile,
            "N3.5",
            "Dichiarazione d'intento",
        ),
        // N4
        iva("E10", "Esente art. 10 DPR 633/72", 0.0, Esente, "N4", ""),
        iva(
            "E124",
            "Esente art. 124 D.L. 34/2020",
            0.0,
            Esente,
            "N4",
            "Cessione beni emergenza Covid-19",
        ),
        iva(
            "OMG",
            "Omaggi art. 2 c. 2 n. 4 DPR 633/72",
            0.0,
            Esente,
            "N4",
            "Cessione gratuita beni oggetto dell'attività",
        ),
        // N5
        iva(
            "N5",
            "Rivendita beni usati (art.36, DL 41/95)",
            0.0,
            RegimeMargine,
            "N5",
            "",
        ),
        iva(
            "RM",
            "Regime del margine art. 36 DL 41/95",
            0.0,
            RegimeMargine,
            "N5",
            "Regime del margine",
        ),
        // N6
        iva(
            "R74",
            "Rev. charge art. 74 c. 7-8 DPR 633/72",
            0.0,
            RevCharge,
            "N6.1",
            "Cessione rottami",
        ),
        iva(
            "R17a",
            "Rev. charge art. 17 c. 6/a DPR 633/72",
            0.0,
            RevCharge,
            "N6.3",
            "Subappalto edilizia",
        ),
        iva(
            "R17s",
            "Rev. charge art. 17 c. 6/a-bis DPR 633/72",
            0.0,
            RevCharge,
            "N6.4",
            "Cessione fabbricati",
        ),
        iva(
            "R17b",
            "Rev. charge art. 17 c. 6/b DPR 633/72",
            0.0,
            RevCharge,
            "N6.5",
            "Cessione cellulari",
        ),
        iva(
            "R17c",
            "Rev. charge art. 17 c. 6/c DPR 633/72",
            0.0,
            RevCharge,
            "N6.6",
            "Cessione microprocessori",
        ),
        iva(
            "R17t",
            "Rev. charge art. 17 c. 6/a-ter DPR 633/72",
            0.0,
            RevCharge,
            "N6.7",
            "Prestaz. servizi su edifici",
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
