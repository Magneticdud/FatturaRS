//! Archivio d'esempio con dati inventati (per provare il programma).

use chrono::NaiveDate;

use crate::archivio::Archivio;
use crate::model::*;
use crate::tipi::TipoDoc;

pub fn archivio_esempio(oggi: NaiveDate) -> Archivio {
    let mut a = Archivio::default();
    a.azienda = Azienda {
        nome: "Ufficio Modello S.r.l.".into(),
        indirizzo: "Via delle Rose 12".into(),
        cap: "35100".into(),
        citta: "Padova".into(),
        prov: "PD".into(),
        partita_iva: "01234567897".into(),
        codice_fiscale: "01234567897".into(),
        tel: "049 000000".into(),
        email: "info@esempio.it".into(),
        iban: "IT60 X054 2811 1010 0000 0123 456".into(),
        ..Azienda::default()
    };
    let cli = |a: &mut Archivio,
               nome: &str,
               ind: &str,
               cap: &str,
               citta: &str,
               prov: &str,
               piva: &str,
               pag: &str,
               sconti: &str| {
        a.salva_anagrafica(Anagrafica {
            tipo: TipoAnagrafica::Cliente,
            denominazione: nome.into(),
            indirizzo: ind.into(),
            cap: cap.into(),
            citta: citta.into(),
            prov: prov.into(),
            nazione: "IT".into(),
            partita_iva: piva.into(),
            codice_sdi: "0000000".into(),
            pagamento: pag.into(),
            sconti_default: sconti.into(),
            email: format!(
                "amministrazione@{}.it",
                nome.split_whitespace().next().unwrap_or("cliente").to_lowercase()
            ),
            ..Default::default()
        })
    };
    let c1 = cli(
        &mut a,
        "Studio Verdi Associati",
        "Corso Italia 45",
        "20122",
        "Milano",
        "MI",
        "09876543210",
        "Bonifico 30 gg F.M.",
        "",
    );
    let c2 = cli(
        &mut a,
        "Bianchi Arredamenti S.n.c.",
        "Via Garibaldi 8",
        "37121",
        "Verona",
        "VR",
        "11223344556",
        "RIBA 30-60 gg F.M.",
        "5",
    );
    let c3 = cli(
        &mut a,
        "Hotel Lago Azzurro",
        "Lungolago 3",
        "25019",
        "Sirmione",
        "BS",
        "22334455667",
        "Bonifico vista fattura",
        "",
    );
    let _ = a.salva_anagrafica(Anagrafica {
        tipo: TipoAnagrafica::Fornitore,
        denominazione: "Forniture Ufficio Nord S.p.A.".into(),
        indirizzo: "Via dell'Industria 100".into(),
        cap: "10100".into(),
        citta: "Torino".into(),
        prov: "TO".into(),
        nazione: "IT".into(),
        partita_iva: "33445566778".into(),
        pagamento: "Bonifico 60 gg F.M.".into(),
        ..Default::default()
    });
    let art = |a: &mut Archivio, cod: &str, desc: &str, cat: &str, udm: &str, prezzo: f64, costo: f64| {
        a.salva_articolo(Articolo {
            codice: cod.into(),
            descrizione: desc.into(),
            categoria: cat.into(),
            udm: udm.into(),
            cod_iva: "22".into(),
            prezzo_netto: [prezzo, prezzo * 0.95, prezzo * 0.9],
            costo,
            gestione_magazzino: true,
            scorta_min: 5.0,
            ..Default::default()
        })
    };
    let a1 = art(
        &mut a,
        "SCR-120",
        "Scrivania operativa 120x80",
        "Scrivanie",
        "pz",
        289.0,
        160.0,
    );
    let a2 = art(
        &mut a,
        "SED-ERG",
        "Seduta ergonomica con braccioli",
        "Sedute",
        "pz",
        199.0,
        110.0,
    );
    let a3 = art(
        &mut a,
        "CAS-3C",
        "Cassettiera 3 cassetti su ruote",
        "Contenitori",
        "pz",
        149.0,
        80.0,
    );
    let a4 = art(
        &mut a,
        "LAM-LED",
        "Lampada da tavolo LED",
        "Illuminazione",
        "pz",
        59.9,
        28.0,
    );
    let a5 = a.salva_articolo(Articolo {
        codice: "MONT".into(),
        descrizione: "Montaggio e installazione".into(),
        categoria: "Servizi".into(),
        udm: "h".into(),
        cod_iva: "22".into(),
        prezzo_netto: [35.0, 35.0, 35.0],
        ..Default::default()
    });

    // Carico iniziale di magazzino
    let forn = a
        .anagrafiche
        .iter()
        .find(|x| x.tipo == TipoAnagrafica::Fornitore)
        .map(|x| x.id)
        .unwrap();
    let d0 = oggi - chrono::Duration::days(60);
    let mut arr = a.nuovo_documento(TipoDoc::H, d0);
    a.imposta_cliente(&mut arr, forn);
    for (id, q) in [(a1, 20.0), (a2, 30.0), (a3, 15.0), (a4, 40.0)] {
        let art = a.articolo(id).unwrap().clone();
        let mut r = a.riga_da_articolo(&art, None, true);
        r.qta = q;
        arr.righe.push(r);
    }
    a.salva_documento(arr);

    let mk = |a: &mut Archivio, tipo: TipoDoc, giorni: i64, cli: Id, righe: &[(Id, f64)]| -> Id {
        let data = oggi - chrono::Duration::days(giorni);
        let mut d = a.nuovo_documento(tipo, data);
        a.imposta_cliente(&mut d, cli);
        let cl = a.anagrafica(cli).cloned();
        for (id, q) in righe {
            let art = a.articolo(*id).unwrap().clone();
            let mut r = a.riga_da_articolo(&art, cl.as_ref(), false);
            r.qta = *q;
            d.righe.push(r);
        }
        a.ricalcola_scadenze(&mut d);
        a.salva_documento(d)
    };
    let f1 = mk(&mut a, TipoDoc::I, 40, c1, &[(a1, 4.0), (a2, 4.0), (a5, 3.0)]);
    mk(&mut a, TipoDoc::I, 20, c2, &[(a3, 6.0), (a4, 10.0)]);
    let ddt = mk(&mut a, TipoDoc::D, 10, c3, &[(a2, 8.0), (a4, 8.0)]);
    mk(&mut a, TipoDoc::Q, 3, c3, &[(a1, 10.0), (a2, 10.0), (a5, 6.0)]);
    mk(&mut a, TipoDoc::C, 1, c2, &[(a1, 2.0)]);
    let _ = ddt;
    // la prima fattura risulta pagata
    a.segna_pagata(f1, 0, oggi - chrono::Duration::days(5), "Banca");
    a
}
