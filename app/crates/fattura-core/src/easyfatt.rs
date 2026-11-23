//! Importazione da Danea Easyfatt (archivio `.eft`, database Firebird 2.5).
//!
//! Qui c'è solo la conversione: le tabelle di Easyfatt arrivano già lette come righe
//! generiche (nome colonna → valore) e diventano un `Archivio`. La lettura del file
//! Firebird sta nell'app desktop (`src/easyfatt.rs`), così questo crate resta senza I/O.
//!
//! Insieme all'archivio esce un `Rapporto` con quello che non è stato importato
//! e il confronto dei totali ricalcolati con quelli salvati da Easyfatt.

use std::collections::{BTreeMap, HashMap};

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

use crate::archivio::Archivio;
use crate::calc::{parse_sconti, round2};
use crate::model::*;
use crate::tipi::{Area, TipoDoc};

/// Valore di una colonna
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Valore {
    Nullo,
    Testo(String),
    Intero(i64),
    Numero(f64),
    Data(NaiveDate),
    DataOra(NaiveDateTime),
}

/// Una riga di tabella: nome colonna → valore
pub type Riga = BTreeMap<String, Valore>;

/// Le tabelle di Easyfatt che servono all'importazione
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DatiEasyfatt {
    pub tabelle: BTreeMap<String, Vec<Riga>>,
}

/// Tabelle lette dal file `.eft`
pub const TABELLE: [&str; 12] = [
    "TConfig",
    "TIva",
    "TPagamenti",
    "TRisorse",
    "TAnagrafica",
    "TArticoli",
    "TArticoliMagazz",
    "TDocTestate",
    "TDocRighe",
    "TDocIva",
    "TPrimaNota",
    "TMovMagazz",
];

impl DatiEasyfatt {
    pub fn tabella(&self, nome: &str) -> &[Riga] {
        self.tabelle.get(nome).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

// ---------------- lettura dei campi ----------------

fn testo(r: &Riga, k: &str) -> String {
    match r.get(k) {
        Some(Valore::Testo(s)) => s.trim_end().to_string(),
        Some(Valore::Intero(i)) => i.to_string(),
        Some(Valore::Numero(f)) => f.to_string(),
        _ => String::new(),
    }
}

fn numero(r: &Riga, k: &str) -> f64 {
    match r.get(k) {
        // i numerici di Easyfatt hanno 4 decimali
        Some(Valore::Numero(f)) => (f * 10000.0).round() / 10000.0,
        Some(Valore::Intero(i)) => *i as f64,
        Some(Valore::Testo(s)) => s.trim().replace(',', ".").parse().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn numero_opz(r: &Riga, k: &str) -> Option<f64> {
    match r.get(k) {
        None | Some(Valore::Nullo) => None,
        _ => Some(numero(r, k)),
    }
}

fn intero(r: &Riga, k: &str) -> Option<i64> {
    match r.get(k) {
        Some(Valore::Intero(i)) => Some(*i),
        Some(Valore::Numero(f)) => Some(f.round() as i64),
        Some(Valore::Testo(s)) => s.trim().parse().ok(),
        _ => None,
    }
}

fn flag(r: &Riga, k: &str) -> bool {
    intero(r, k).unwrap_or(0) != 0
}

fn data(r: &Riga, k: &str) -> Option<NaiveDate> {
    match r.get(k) {
        Some(Valore::Data(d)) => Some(*d),
        Some(Valore::DataOra(d)) => Some(d.date()),
        _ => None,
    }
}

// ---------------- conversioni ----------------

/// Classe di Easyfatt ("NonImponibile.1", "VendRevCharge.3"...) → classe e natura FE
pub fn classe_iva(classe: &str) -> Option<(ClasseIva, String)> {
    let (base, sotto) = match classe.split_once('.') {
        Some((b, s)) => (b, s.split('.').next().unwrap_or("")),
        None => (classe, ""),
    };
    let nat = |n: &str| {
        if sotto.is_empty() {
            n.to_string()
        } else {
            format!("{n}.{sotto}")
        }
    };
    Some(match base {
        "Imponibile" => (ClasseIva::Imponibile, String::new()),
        "AcqRevCharge" => (ClasseIva::AcqRevCharge, String::new()),
        "SplitPayment" => (ClasseIva::SplitPayment, String::new()),
        "EsclusoArt15" => (ClasseIva::Escluso, "N1".into()),
        "NonSoggetto" => (ClasseIva::FuoriCampo, nat("N2")),
        "NonImponibile" => (ClasseIva::NonImponibile, nat("N3")),
        "Esente" => (ClasseIva::Esente, "N4".into()),
        "IvaNonEsposta" => (ClasseIva::RegimeMargine, "N5".into()),
        "VendRevCharge" => (ClasseIva::RevCharge, nat("N6")),
        _ => return None,
    })
}

/// Rate dei pagamenti: "[30|50|T][60|50|T]" = giorni | percentuale | fine mese (T/F)
pub fn rate(s: &str) -> Vec<Rata> {
    s.split(']')
        .filter_map(|p| {
            let p = p.trim().trim_start_matches('[');
            let mut it = p.split('|');
            let giorni = it.next()?.trim().parse().ok()?;
            let perc = it.next()?.trim().replace(',', ".").parse().ok()?;
            let fine_mese = it.next().map(|f| f.trim().eq_ignore_ascii_case("T")).unwrap_or(false);
            Some(Rata {
                giorni,
                perc,
                fine_mese,
            })
        })
        .collect()
}

/// Categoria di pagamento di Easyfatt → categoria di Fattura RS
fn categoria_pagamento(c: &str) -> &'static str {
    match c {
        "Contanti" => "Contanti",
        "Assegno" => "Assegno",
        "Riba" => "Riba",
        "Bonifico" => "Bonifico",
        "Rid" | "Sdd" | "SddB2b" => "Rid",
        "CartaDiCredito" | "Bancomat" => "CartaDiCredito",
        _ => "Altro",
    }
}

/// Nome della nazione (come la scrive Easyfatt) → codice ISO a 2 lettere
pub fn codice_nazione(n: &str) -> Option<&'static str> {
    let n = n.trim().to_lowercase();
    if n.is_empty() {
        return Some("IT");
    }
    const NAZ: &[(&str, &str)] = &[
        ("italia", "IT"),
        ("san marino", "SM"),
        ("città del vaticano", "VA"),
        ("vaticano", "VA"),
        ("svizzera", "CH"),
        ("francia", "FR"),
        ("germania", "DE"),
        ("spagna", "ES"),
        ("portogallo", "PT"),
        ("austria", "AT"),
        ("belgio", "BE"),
        ("paesi bassi", "NL"),
        ("olanda", "NL"),
        ("lussemburgo", "LU"),
        ("irlanda", "IE"),
        ("regno unito", "GB"),
        ("gran bretagna", "GB"),
        ("danimarca", "DK"),
        ("svezia", "SE"),
        ("norvegia", "NO"),
        ("finlandia", "FI"),
        ("polonia", "PL"),
        ("repubblica ceca", "CZ"),
        ("slovacchia", "SK"),
        ("slovenia", "SI"),
        ("croazia", "HR"),
        ("ungheria", "HU"),
        ("romania", "RO"),
        ("bulgaria", "BG"),
        ("grecia", "GR"),
        ("malta", "MT"),
        ("cipro", "CY"),
        ("estonia", "EE"),
        ("lettonia", "LV"),
        ("lituania", "LT"),
        ("albania", "AL"),
        ("serbia", "RS"),
        ("turchia", "TR"),
        ("russia", "RU"),
        ("ucraina", "UA"),
        ("stati uniti", "US"),
        ("stati uniti d'america", "US"),
        ("canada", "CA"),
        ("messico", "MX"),
        ("brasile", "BR"),
        ("argentina", "AR"),
        ("cina", "CN"),
        ("giappone", "JP"),
        ("corea del sud", "KR"),
        ("india", "IN"),
        ("hong kong", "HK"),
        ("taiwan", "TW"),
        ("singapore", "SG"),
        ("australia", "AU"),
        ("israele", "IL"),
        ("emirati arabi uniti", "AE"),
        ("marocco", "MA"),
        ("tunisia", "TN"),
        ("egitto", "EG"),
        ("sudafrica", "ZA"),
    ];
    if n.len() == 2 && n.chars().all(|c| c.is_ascii_alphabetic()) {
        // già un codice
        return NAZ.iter().map(|x| x.1).find(|c| c.eq_ignore_ascii_case(&n));
    }
    NAZ.iter().find(|x| x.0 == n).map(|x| x.1)
}

/// "Banca Sella - IBAN IT72 J032 ..." → (banca, iban senza spazi)
fn banca_iban(s: &str) -> (String, String) {
    let s = s.trim();
    match s.find("IBAN") {
        Some(i) => {
            let banca = s[..i].trim().trim_end_matches('-').trim().to_string();
            let resto = s[i + 4..].trim().trim_start_matches(':').trim();
            let iban: String = resto
                .split(" - ")
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            (banca, iban)
        }
        None => (s.to_string(), String::new()),
    }
}

fn stato_ordine(s: &str) -> StatoOrdine {
    match s {
        "DaConf" => StatoOrdine::DaConfermare,
        "ParzConcl" => StatoOrdine::EvasoInParte,
        "Concl" => StatoOrdine::Evaso,
        "ConclForzato" => StatoOrdine::ChiusoAMano,
        "Ann" => StatoOrdine::Annullato,
        _ => StatoOrdine::Confermato,
    }
}

fn tipo_riferimento(s: &str) -> Option<TipoRiferimentoFe> {
    Some(match s {
        "OrdineAcquisto" => TipoRiferimentoFe::OrdineAcquisto,
        "Contratto" => TipoRiferimentoFe::Contratto,
        "Convenzione" => TipoRiferimentoFe::Convenzione,
        "Ricezione" => TipoRiferimentoFe::Ricezione,
        "FattureCollegate" => TipoRiferimentoFe::FattureCollegate,
        _ => return None,
    })
}

// ---------------- rapporto ----------------

/// Documento il cui totale ricalcolato non coincide con quello salvato da Easyfatt
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DifferenzaTotale {
    pub id_doc: Id,
    pub titolo: String,
    pub prezzi_ivati: bool,
    pub easyfatt_imponibile: f64,
    pub easyfatt_iva: f64,
    pub easyfatt_totale: f64,
    pub imponibile: f64,
    pub iva: f64,
    pub totale: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Rapporto {
    /// (cosa, quanti importati)
    pub conteggi: Vec<(String, usize)>,
    /// Avvisi raggruppati: messaggio → (quante volte, primi esempi)
    pub avvisi: BTreeMap<String, (usize, Vec<String>)>,
    pub differenze_totali: Vec<DifferenzaTotale>,
    /// Documenti con totali confrontati
    pub documenti_confrontati: usize,
    /// Documenti in cui imponibile e Iva sono stati fissati come in Easyfatt
    /// perché il ricalcolo differiva di qualche centesimo
    pub riepiloghi_fissati: usize,
    /// Articoli la cui giacenza ricalcolata differisce da quella di Easyfatt: (codice, Easyfatt, Fattura RS)
    pub differenze_giacenze: Vec<(String, f64, f64)>,
}

impl Rapporto {
    fn avviso(&mut self, msg: &str, esempio: impl Into<String>) {
        let e = self.avvisi.entry(msg.to_string()).or_default();
        e.0 += 1;
        if e.1.len() < 5 {
            e.1.push(esempio.into());
        }
    }

    /// Testo leggibile del rapporto
    pub fn testo(&self) -> String {
        let mut s = String::from("Importazione da Easyfatt\n\nImportati:\n");
        for (k, n) in &self.conteggi {
            s.push_str(&format!("  {k}: {n}\n"));
        }
        let ivati = self.differenze_totali.iter().filter(|d| d.prezzi_ivati).count();
        s.push_str(&format!(
            "\nRiepilogo Iva fissato come in Easyfatt (il ricalcolo differiva): {} documenti\n",
            self.riepiloghi_fissati
        ));
        s.push_str(&format!(
            "Totali: {} documenti su {} coincidono con Easyfatt, {} differiscono ({} con prezzi Iva inclusa)\n",
            self.documenti_confrontati - self.differenze_totali.len(),
            self.documenti_confrontati,
            self.differenze_totali.len(),
            ivati
        ));
        for d in self.differenze_totali.iter().take(30) {
            s.push_str(&format!(
                "  {}{}: Easyfatt {:.2} + {:.2} = {:.2}; Fattura RS {:.2} + {:.2} = {:.2}\n",
                d.titolo,
                if d.prezzi_ivati { " (prezzi ivati)" } else { "" },
                d.easyfatt_imponibile,
                d.easyfatt_iva,
                d.easyfatt_totale,
                d.imponibile,
                d.iva,
                d.totale
            ));
        }
        if self.differenze_totali.len() > 30 {
            s.push_str(&format!("  ... e altri {}\n", self.differenze_totali.len() - 30));
        }
        if !self.differenze_giacenze.is_empty() {
            s.push_str(&format!(
                "\nGiacenze diverse da Easyfatt: {} articoli\n",
                self.differenze_giacenze.len()
            ));
            for (c, e, n) in self.differenze_giacenze.iter().take(20) {
                s.push_str(&format!("  {c}: Easyfatt {e}, Fattura RS {n}\n"));
            }
        }
        if !self.avvisi.is_empty() {
            s.push_str("\nAvvisi:\n");
            for (m, (n, es)) in &self.avvisi {
                s.push_str(&format!("  {m} ({n})"));
                if !es.is_empty() {
                    s.push_str(&format!(": {}", es.join("; ")));
                }
                s.push('\n');
            }
        }
        s
    }
}

// ---------------- importazione ----------------

/// Converte le tabelle di Easyfatt in un archivio nuovo.
pub fn importa(dati: &DatiEasyfatt) -> (Archivio, Rapporto) {
    let mut arc = Archivio::default();
    let mut rap = Rapporto::default();
    arc.anagrafiche.clear();
    arc.articoli.clear();

    importa_config(dati, &mut arc);
    importa_iva(dati, &mut arc, &mut rap);
    importa_pagamenti(dati, &mut arc, &mut rap);
    let id_anag = importa_anagrafiche(dati, &mut arc, &mut rap);
    let id_art = importa_articoli(dati, &mut arc, &mut rap, &id_anag);
    let id_doc = importa_documenti(dati, &mut arc, &mut rap, &id_anag, &id_art);
    importa_prima_nota(dati, &mut arc, &mut rap, &id_doc);
    importa_movimenti(dati, &mut arc, &mut rap, &id_art);

    fissa_riepiloghi(dati, &mut arc, &mut rap, &id_doc);
    // prezzi Iva inclusa nei nuovi documenti di vendita se in Easyfatt erano la maggioranza
    let vendite: Vec<&Documento> = arc
        .documenti
        .iter()
        .filter(|d| d.tipo.info().area == Area::Vendite)
        .collect();
    arc.azienda.prezzi_ivati_vendite = vendite.iter().filter(|d| d.prezzi_ivati).count() * 2 > vendite.len();
    confronta_totali(dati, &arc, &mut rap, &id_doc);
    confronta_giacenze(dati, &arc, &mut rap, &id_art);

    rap.conteggi = vec![
        ("Codici Iva".into(), arc.codici_iva.len()),
        ("Pagamenti".into(), arc.pagamenti.len()),
        ("Clienti e fornitori".into(), arc.anagrafiche.len()),
        ("Articoli".into(), arc.articoli.len()),
        ("Documenti".into(), arc.documenti.len()),
        (
            "Righe di documento".into(),
            arc.documenti.iter().map(|d| d.righe.len()).sum(),
        ),
        ("Scadenze".into(), arc.documenti.iter().map(|d| d.scadenze.len()).sum()),
        ("Movimenti di prima nota".into(), arc.prima_nota.len()),
        ("Movimenti di magazzino manuali".into(), arc.movimenti.len()),
    ];
    arc.modifiche.tutto = true;
    (arc, rap)
}

fn importa_config(dati: &DatiEasyfatt, arc: &mut Archivio) {
    if let Some(c) = dati.tabella("TConfig").first() {
        let az = &mut arc.azienda;
        az.nome = testo(c, "Az_Nome");
        az.nome2 = testo(c, "Az_Nome2");
        az.indirizzo = testo(c, "Az_Indirizzo");
        az.cap = testo(c, "Az_Cap");
        az.citta = testo(c, "Az_Citta");
        az.prov = testo(c, "Az_Prov");
        az.nazione = codice_nazione(&testo(c, "Az_Nazione")).unwrap_or("IT").into();
        az.codice_fiscale = testo(c, "Az_CodiceFiscale");
        az.partita_iva = testo(c, "Az_PartitaIva");
        az.tel = testo(c, "Az_Tel");
        az.email = testo(c, "Az_Email");
        az.pec = testo(c, "Az_Pec");
        az.registro_imprese = testo(c, "Az_RegistroImprese");
        az.usa_ritenuta = flag(c, "DocT_UsaRitAcconto");
        if let Some(p) = numero_opz(c, "DocT_PercRitAccontoDefault") {
            az.perc_ritenuta_default = p;
        }
        if let Some(p) = numero_opz(c, "DocT_PercRitAcconto2Default") {
            az.perc_imponibile_ritenuta = p;
        }
        az.usa_cassa_prev = flag(c, "ContrPrev_Enabled");
        if let Some(p) = numero_opz(c, "ContrPrev_Perc") {
            az.perc_cassa_prev_default = p;
        }
        let iva = testo(c, "Art_CodIvaDefault");
        if !iva.is_empty() {
            arc.cod_iva_default = iva;
        }
    }
    // risorse (cassa, banche) e IBAN dell'azienda dalla banca predefinita
    let ris = dati.tabella("TRisorse");
    if !ris.is_empty() {
        arc.risorse = ris
            .iter()
            .map(|r| testo(r, "Risorsa"))
            .filter(|s| !s.is_empty())
            .collect();
        let banca = ris
            .iter()
            .filter(|r| testo(r, "TipoRisorsa") == "Banca")
            .max_by_key(|r| flag(r, "RisorsaDefault"));
        if let Some(b) = banca {
            arc.azienda.iban = banca_iban(&testo(b, "CoordBancarie")).1;
        }
    }
}

fn importa_iva(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto) {
    let righe = dati.tabella("TIva");
    if righe.is_empty() {
        return;
    }
    arc.codici_iva.clear();
    for r in righe {
        let codice = testo(r, "CodIva");
        let cl = testo(r, "ClasseIva");
        let (classe, natura) = classe_iva(&cl).unwrap_or_else(|| {
            rap.avviso(
                "Classe Iva sconosciuta, importata come imponibile",
                format!("{codice} ({cl})"),
            );
            (ClasseIva::Imponibile, String::new())
        });
        let perc = numero(r, "PercIva");
        let descrizione = testo(r, "DescIva");
        arc.codici_iva.push(CodiceIva {
            riferimento_normativo: if perc == 0.0 || classe == ClasseIva::RevCharge {
                descrizione.clone()
            } else {
                String::new()
            },
            codice,
            descrizione,
            perc,
            classe,
            natura,
            perc_indetraibile: numero(r, "PercIvaIndetr"),
            note: testo(r, "Note"),
        });
    }
}

fn importa_pagamenti(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto) {
    let righe = dati.tabella("TPagamenti");
    if righe.is_empty() {
        return;
    }
    arc.pagamenti.clear();
    for r in righe {
        let nome = testo(r, "NomePagamento");
        let cat = testo(r, "CategPagamento");
        let c = categoria_pagamento(&cat);
        if c == "Altro" && cat != "Altro" {
            rap.avviso(
                "Categoria di pagamento importata come \"Altro\"",
                format!("{nome} ({cat})"),
            );
        }
        if c == "Rid" && cat != "Rid" {
            rap.avviso("Pagamento SDD importato come RID", nome.clone());
        }
        arc.pagamenti.push(Pagamento {
            nome,
            categoria: c.into(),
            rate: rate(&testo(r, "Rate")),
        });
    }
}

fn importa_anagrafiche(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto) -> HashMap<i64, Id> {
    let mut map = HashMap::new();
    for r in dati.tabella("TAnagrafica") {
        let Some(id_ef) = intero(r, "IDAnagr") else { continue };
        let a = anagrafica_da_riga(r, rap);
        let id = arc.alloc_id();
        map.insert(id_ef, id);
        arc.anagrafiche.push(Anagrafica { id, ..a });
    }
    map
}

fn anagrafica_da_riga(r: &Riga, rap: &mut Rapporto) -> Anagrafica {
    let nome = testo(r, "Nome");
    let tipo = match (flag(r, "Cliente"), flag(r, "Fornitore")) {
        (true, true) => TipoAnagrafica::ClienteFornitore,
        (false, true) => TipoAnagrafica::Fornitore,
        _ => TipoAnagrafica::Cliente,
    };
    let naz = testo(r, "Nazione");
    let nazione = match codice_nazione(&naz) {
        Some(c) => c.to_string(),
        None => {
            rap.avviso("Nazione non riconosciuta (lasciata com'è)", format!("{nome}: {naz}"));
            naz
        }
    };
    // FE_CodUfficio: codice destinatario (7), codice ufficio P.A. (6) oppure una PEC
    let cod = testo(r, "FE_CodUfficio");
    let mut pec = testo(r, "Pec");
    let mut codice_sdi = String::new();
    let mut pa = false;
    if cod.contains('@') {
        if pec.is_empty() {
            pec = cod.trim().to_string();
        }
        codice_sdi = "0000000".into();
    } else if !cod.trim().is_empty() {
        codice_sdi = cod.trim().to_uppercase();
        pa = codice_sdi.len() == 6;
    }
    let (banca, iban) = banca_iban(&testo(r, "CoordBancarieDefault"));
    let mut note = testo(r, "Note");
    let tel2 = testo(r, "Fax");
    if !tel2.is_empty() {
        note = format!("{note}{}Fax: {tel2}", if note.is_empty() { "" } else { "\n" });
    }
    Anagrafica {
        id: 0,
        codice: testo(r, "CodAnagr"),
        tipo,
        denominazione: nome,
        referente: testo(r, "Referente"),
        indirizzo: testo(r, "Indirizzo"),
        cap: testo(r, "Cap"),
        citta: testo(r, "Citta"),
        prov: testo(r, "Prov"),
        nazione,
        partita_iva: testo(r, "PartitaIva"),
        codice_fiscale: testo(r, "CodiceFiscale"),
        tel: testo(r, "Tel"),
        cell: testo(r, "Cell"),
        email: testo(r, "Email"),
        pec,
        codice_sdi,
        pubblica_amministrazione: pa,
        pagamento: testo(r, "PagamentoDefault"),
        sconti_default: testo(r, "ScontiDefault"),
        cod_iva_default: testo(r, "CodIvaDefault"),
        banca,
        iban,
        note,
    }
}

fn importa_articoli(
    dati: &DatiEasyfatt,
    arc: &mut Archivio,
    rap: &mut Rapporto,
    id_anag: &HashMap<i64, Id>,
) -> HashMap<i64, Id> {
    // scorta minima e ubicazione (uno o più magazzini per articolo)
    let mut mag: HashMap<i64, (f64, String)> = HashMap::new();
    for r in dati.tabella("TArticoliMagazz") {
        let Some(id) = intero(r, "IDArticolo") else { continue };
        if riga_totale_magazzini(r) {
            continue;
        }
        let e = mag.entry(id).or_default();
        e.0 = e.0.max(numero(r, "ScortaMin"));
        let ub = testo(r, "Ubicazione");
        if e.1.is_empty() && !ub.is_empty() {
            e.1 = ub;
        }
    }
    let mut map = HashMap::new();
    for r in dati.tabella("TArticoli") {
        let Some(id_ef) = intero(r, "IDArticolo") else { continue };
        let codice = testo(r, "CodArticolo");
        if (4..=9).any(|i| numero(r, &format!("PrezzoNetto{i}")) != 0.0) {
            rap.avviso(
                "Listini dal 4° al 9° non importati (Fattura RS ne ha 3)",
                codice.clone(),
            );
        }
        let (scorta_min, ubicazione) = mag.get(&id_ef).cloned().unwrap_or_default();
        let id = arc.alloc_id();
        map.insert(id_ef, id);
        let costo = match numero(r, "PrezzoNettoForn") {
            0.0 => numero(r, "PrezzoUltimoCarico"),
            c => c,
        };
        arc.articoli.push(Articolo {
            id,
            codice,
            descrizione: testo(r, "Desc"),
            categoria: testo(r, "NomeCategoria"),
            sottocategoria: testo(r, "NomeSottocategoria"),
            udm: testo(r, "Udm"),
            cod_iva: testo(r, "CodIva"),
            prezzo_netto: [
                numero(r, "PrezzoNetto1"),
                numero(r, "PrezzoNetto2"),
                numero(r, "PrezzoNetto3"),
            ],
            costo,
            cod_barre: testo(r, "CodBarre"),
            produttore: testo(r, "Produttore"),
            id_fornitore: intero(r, "IDFornitore").and_then(|i| id_anag.get(&i).copied()),
            cod_articolo_forn: testo(r, "CodArticoloForn"),
            gestione_magazzino: flag(r, "GestMagazzino"),
            scorta_min,
            ubicazione,
            note: testo(r, "Note"),
        });
    }
    map
}

fn importa_documenti(
    dati: &DatiEasyfatt,
    arc: &mut Archivio,
    rap: &mut Rapporto,
    id_anag: &HashMap<i64, Id>,
    id_art: &HashMap<i64, Id>,
) -> HashMap<i64, Id> {
    // righe raggruppate per documento, nell'ordine di inserimento
    let mut righe: HashMap<i64, Vec<&Riga>> = HashMap::new();
    for r in dati.tabella("TDocRighe") {
        if let Some(id) = intero(r, "IDDoc") {
            righe.entry(id).or_default().push(r);
        }
    }
    for v in righe.values_mut() {
        v.sort_by_key(|r| intero(r, "IDDocRiga").unwrap_or(0));
    }

    let mut map = HashMap::new();
    let mut inclusi: Vec<(i64, i64)> = Vec::new();
    let mut testate: Vec<&Riga> = dati.tabella("TDocTestate").iter().collect();
    testate.sort_by_key(|r| intero(r, "IDDoc").unwrap_or(0));
    for t in testate {
        let Some(id_ef) = intero(t, "IDDoc") else { continue };
        let lettera = testo(t, "TipoDoc");
        let Some(tipo) = lettera
            .chars()
            .next()
            .filter(|_| lettera.len() == 1)
            .and_then(TipoDoc::from_char)
        else {
            rap.avviso(
                "Tipo di documento non gestito, documento saltato",
                format!("{lettera} id {id_ef}"),
            );
            continue;
        };
        let Some(data_doc) = data(t, "Data") else {
            rap.avviso("Documento senza data, saltato", format!("id {id_ef}"));
            continue;
        };
        let info = tipo.info();
        let mut d = Documento::nuovo(tipo, data_doc);
        d.id = arc.alloc_id();
        map.insert(id_ef, d.id);
        d.numero = intero(t, "Num").unwrap_or(0).max(0) as u32;
        d.sezionale = testo(t, "Numeraz");

        // cliente / fornitore: dati copiati nel documento, il resto dall'anagrafica
        d.id_anagrafica = intero(t, "IDAnagr").and_then(|i| id_anag.get(&i).copied());
        let mut cl = d
            .id_anagrafica
            .and_then(|id| arc.anagrafica(id).cloned())
            .unwrap_or_default();
        for (campo, k) in [
            (&mut cl.denominazione, "Anagr_Nome"),
            (&mut cl.indirizzo, "Anagr_Indirizzo"),
            (&mut cl.cap, "Anagr_Cap"),
            (&mut cl.citta, "Anagr_Citta"),
            (&mut cl.prov, "Anagr_Prov"),
            (&mut cl.codice_fiscale, "Anagr_CodiceFiscale"),
            (&mut cl.partita_iva, "Anagr_PartitaIva"),
        ] {
            let v = testo(t, k);
            if !v.is_empty() || d.id_anagrafica.is_none() {
                *campo = v;
            }
        }
        let naz = testo(t, "Anagr_Nazione");
        if !naz.is_empty() {
            cl.nazione = codice_nazione(&naz).map(String::from).unwrap_or(naz);
        }
        d.cliente = cl;
        let dest: Vec<String> = [
            testo(t, "Anagr_DestNome"),
            testo(t, "Anagr_DestIndirizzo"),
            format!(
                "{} {} {}",
                testo(t, "Anagr_DestCap"),
                testo(t, "Anagr_DestCitta"),
                match testo(t, "Anagr_DestProv") {
                    p if p.is_empty() => p,
                    p => format!("({p})"),
                }
            )
            .trim()
            .to_string(),
            testo(t, "Anagr_DestNazione"),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
        d.dest_merce = dest.join("\n");

        d.pagamento = testo(t, "Pagamento");
        d.note = testo(t, "Note");
        d.note_interne = testo(t, "NoteInterne");
        let desc = testo(t, "DescDoc");
        if !desc.is_empty() {
            d.note_interne = format!(
                "{desc}{}{}",
                if d.note_interne.is_empty() { "" } else { "\n" },
                d.note_interne
            );
        }
        d.causale_trasporto = testo(t, "CausaleTrasporto");
        d.aspetto_beni = testo(t, "AspettoBeni");
        d.num_colli = testo(t, "NumColli");
        d.peso = testo(t, "Trasp_Peso");
        d.vettore = testo(t, "Vettore");
        d.porto = testo(t, "Porto");

        d.perc_ritenuta = numero(t, "PercRitAcconto");
        d.ritenuta_attiva = numero(t, "TotRitAcconto") != 0.0;
        d.perc_cassa_prev = numero(t, "ContrPrev_Perc");
        d.cassa_prev_attiva = numero(t, "ContrPrev_ImportoNetto") != 0.0;
        if numero(t, "TotRitVarie") != 0.0 {
            rap.avviso("Ritenute varie (Enasarco...) non importate", d.titolo());
        }
        if numero(t, "TotEcoContribNetto") != 0.0 {
            rap.avviso("Contributo ambientale non importato", d.titolo());
        }
        d.bollo_virtuale = numero(t, "FE_Bollo");
        d.prezzi_ivati = flag(t, "UsaPrezzoIvato");
        d.spese_importo = numero(
            t,
            if d.prezzi_ivati {
                "Spese_ImportoIvato"
            } else {
                "Spese_ImportoNetto"
            },
        );
        d.spese_cod_iva = testo(t, "Spese_CodIva");
        d.spese_descrizione = testo(t, "Spese_Nome");
        d.tipo_doc_sdi = testo(t, "FE_TipoDoc");

        if tipo.is_ordine() {
            d.stato_ordine = stato_ordine(&testo(t, "StatoOrdine"));
            d.data_consegna = data(t, "DataPrevistaConclOrdine");
        }
        for p in ["FE_Src", "FE_Src2", "FE_Src3"] {
            let tr = testo(t, &format!("{p}_TipoDoc"));
            if tr.is_empty() {
                continue;
            }
            let Some(tipo_rif) = tipo_riferimento(&tr) else {
                rap.avviso("Tipo di riferimento fattura elettronica sconosciuto", tr);
                continue;
            };
            d.riferimenti_fe.push(RiferimentoFe {
                tipo: tipo_rif,
                numero: testo(t, &format!("{p}_Num")),
                data: data(t, &format!("{p}_Data")),
                cig: testo(t, &format!("{p}_Cig")),
                cup: testo(t, &format!("{p}_Cup")),
                commessa: testo(t, &format!("{p}_Commessa")),
            });
        }
        if let Some(dest) = intero(t, "InclusoInIDDoc") {
            inclusi.push((id_ef, dest));
        }

        // righe: Easyfatt salva le note di credito con quantità negative,
        // Fattura RS con quantità positive (il segno è nel tipo documento)
        let segno = if info.segno < 0.0 { -1.0 } else { 1.0 };
        for r in righe.get(&id_ef).map(|v| v.as_slice()).unwrap_or(&[]) {
            let qta = numero_opz(r, "Qta");
            let prezzo = numero_opz(r, "PrezzoNetto");
            let mut cod_iva = testo(r, "CodIva");
            if qta.is_none() && prezzo.is_none() {
                cod_iva.clear(); // riga descrittiva
            }
            let mut sconti = testo(r, "Sconti");
            match parse_sconti(&sconti) {
                Ok((_, s)) => sconti = s,
                Err(_) => rap.avviso("Sconto non valido lasciato com'è", format!("{}: {sconti}", d.titolo())),
            }
            let mut descrizione = testo(r, "Desc");
            let nota = testo(r, "Note");
            if !nota.is_empty() {
                descrizione = format!("{descrizione}\n{nota}");
            }
            let id_articolo = intero(r, "IDArticoloScaricato").and_then(|i| id_art.get(&i).copied());
            d.righe.push(RigaDoc {
                id_articolo,
                codice: testo(r, "CodArticolo"),
                descrizione,
                qta: qta.unwrap_or(0.0) * segno,
                udm: testo(r, "Udm"),
                prezzo_netto: prezzo.unwrap_or(0.0),
                prezzo_ivato: numero(r, "PrezzoIvato"),
                sconti,
                cod_iva,
                ritenuta: flag(r, "RitAcconto"),
                // le righe che in Easyfatt non movimentano il magazzino non devono movimentare nemmeno qui
                gia_movimentata: id_articolo.is_some() && !flag(r, "MovMagazz"),
                iva_forzata: numero_opz(r, "IvaForzataRiga").map(|v| v * segno),
            });
        }
        arc.documenti.push(d);
    }
    // documenti inclusi in altri (DDT → fattura, ordine → DDT...)
    for (src, dest) in inclusi {
        let (Some(s), Some(t)) = (map.get(&src).copied(), map.get(&dest).copied()) else {
            continue;
        };
        if let Some(x) = arc.documenti.iter_mut().find(|x| x.id == s) {
            x.incluso_in = Some(t);
        }
        if let Some(x) = arc.documenti.iter_mut().find(|x| x.id == t) {
            x.origine.push(s);
        }
    }
    map
}

fn importa_prima_nota(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto, id_doc: &HashMap<i64, Id>) {
    let mut pn: Vec<&Riga> = dati.tabella("TPrimaNota").iter().collect();
    pn.sort_by_key(|r| (data(r, "DataScad"), testo(r, "Ordinam"), intero(r, "IDPrimaNota")));
    let pos: HashMap<Id, usize> = arc.documenti.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
    for r in pn {
        let importo = numero(r, "Importo");
        let saldato = flag(r, "Saldato");
        let data_pag = data(r, "DataPagam");
        let risorsa = testo(r, "Risorsa");
        let doc = intero(r, "IDDoc").and_then(|i| id_doc.get(&i).copied());
        let Some(doc) = doc else {
            // movimento libero di prima nota
            let Some(dt) = data_pag.or(data(r, "DataScad")) else {
                continue;
            };
            let id = arc.alloc_id();
            arc.prima_nota.push(MovimentoPrimaNota {
                id,
                data: dt,
                descrizione: testo(r, "Desc"),
                risorsa,
                entrata: importo.max(0.0),
                uscita: (-importo).max(0.0),
                id_doc: None,
            });
            continue;
        };
        let d = &mut arc.documenti[pos[&doc]];
        let info = d.tipo.info();
        // Easyfatt: + = incasso, − = pagamento. Fattura RS: importo della scadenza nel verso del documento.
        let mut verso = if info.area == Area::Vendite { 1.0 } else { -1.0 };
        if info.segno < 0.0 {
            verso = -verso;
        }
        let Some(data_scad) = data(r, "DataScad").or(data_pag) else {
            rap.avviso("Scadenza senza data, saltata", d.titolo());
            continue;
        };
        d.scadenze.push(Scadenza {
            data: data_scad,
            importo: round2(importo * verso),
            pagata: saldato,
            data_pagamento: if saldato { data_pag } else { None },
        });
        if saldato {
            let descr = format!("Pagamento {} - {}", d.titolo(), d.cliente.denominazione);
            let id = arc.alloc_id();
            arc.prima_nota.push(MovimentoPrimaNota {
                id,
                data: data_pag.unwrap_or(data_scad),
                descrizione: descr,
                risorsa,
                entrata: importo.max(0.0),
                uscita: (-importo).max(0.0),
                id_doc: Some(doc),
            });
        }
    }
}

fn importa_movimenti(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto, id_art: &HashMap<i64, Id>) {
    for r in dati.tabella("TMovMagazz") {
        if intero(r, "IDDocRiga").is_some() {
            continue; // movimento generato da un documento: lo ricalcola Fattura RS
        }
        let Some(art) = intero(r, "IDArticolo").and_then(|i| id_art.get(&i).copied()) else {
            continue;
        };
        let Some(dt) = data(r, "Data") else { continue };
        if numero(r, "QtaImpegnata") != 0.0 || numero(r, "QtaInArrivo") != 0.0 {
            rap.avviso(
                "Impegni / arrivi manuali di magazzino non importati",
                format!("{}", dt.format("%d/%m/%Y")),
            );
        }
        let car = numero(r, "QtaCaricata");
        let sca = numero(r, "QtaScaricata");
        if car == 0.0 && sca == 0.0 {
            continue;
        }
        let id = arc.alloc_id();
        let causale = match testo(r, "Note") {
            n if n.is_empty() => "Movimento importato da Easyfatt".to_string(),
            n => n,
        };
        arc.movimenti.push(MovimentoManuale {
            id,
            data: dt,
            id_articolo: art,
            qta_caricata: car,
            qta_scaricata: sca,
            causale,
        });
    }
}

/// Riga "  -  Tutti  -" di TArticoliMagazz: è la somma dei magazzini, non un magazzino
fn riga_totale_magazzini(r: &Riga) -> bool {
    testo(r, "Magazz").trim().trim_matches('-').trim() == "Tutti"
}

/// Dove imponibile e Iva ricalcolati differiscono da quelli salvati da Easyfatt (TDocIva),
/// il documento tiene i valori di Easyfatt: sono documenti già emessi.
fn fissa_riepiloghi(dati: &DatiEasyfatt, arc: &mut Archivio, rap: &mut Rapporto, id_doc: &HashMap<i64, Id>) {
    let mut per_doc: HashMap<Id, Vec<IvaFissata>> = HashMap::new();
    for r in dati.tabella("TDocIva") {
        let Some(id) = intero(r, "IDDoc").and_then(|i| id_doc.get(&i).copied()) else {
            continue;
        };
        per_doc.entry(id).or_default().push(IvaFissata {
            cod_iva: testo(r, "CodIva"),
            imponibile: numero(r, "ImportoNetto"),
            imposta: numero(r, "Iva"),
        });
    }
    for i in 0..arc.documenti.len() {
        let Some(mut ef) = per_doc.remove(&arc.documenti[i].id) else {
            continue;
        };
        let d = &arc.documenti[i];
        if d.tipo.info().segno < 0.0 {
            for f in &mut ef {
                f.imponibile = -f.imponibile;
                f.imposta = -f.imposta;
            }
        }
        ef.retain(|f| f.imponibile != 0.0 || f.imposta != 0.0);
        let tot = arc.totali(d);
        let uguale = ef.len()
            == tot
                .riepilogo
                .iter()
                .filter(|r| r.imponibile != 0.0 || r.imposta != 0.0)
                .count()
            && ef.iter().all(|f| {
                tot.riepilogo.iter().any(|r| {
                    r.cod_iva.eq_ignore_ascii_case(&f.cod_iva)
                        && (r.imponibile - f.imponibile).abs() < 0.005
                        && (r.imposta - f.imposta).abs() < 0.005
                })
            });
        if !uguale {
            arc.documenti[i].riepilogo_fissato = ef;
            rap.riepiloghi_fissati += 1;
        }
    }
}

fn confronta_totali(dati: &DatiEasyfatt, arc: &Archivio, rap: &mut Rapporto, id_doc: &HashMap<i64, Id>) {
    let pos: HashMap<Id, usize> = arc.documenti.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
    for t in dati.tabella("TDocTestate") {
        let Some(id) = intero(t, "IDDoc").and_then(|i| id_doc.get(&i).copied()) else {
            continue;
        };
        let d = &arc.documenti[pos[&id]];
        let tot = arc.totali(d);
        let segno = if d.tipo.info().segno < 0.0 { -1.0 } else { 1.0 };
        let ef_imp = numero(t, "TotNetto") * segno;
        let ef_iva = numero(t, "TotIva") * segno;
        let ef_tot = numero(t, "TotDoc") * segno;
        rap.documenti_confrontati += 1;
        let diversi = |a: f64, b: f64| (a - b).abs() > 0.005;
        if diversi(ef_imp, tot.tot_netto) || diversi(ef_iva, tot.tot_iva) || diversi(ef_tot, tot.tot_doc) {
            rap.differenze_totali.push(DifferenzaTotale {
                id_doc: id,
                titolo: d.titolo(),
                prezzi_ivati: flag(t, "UsaPrezzoIvato"),
                easyfatt_imponibile: ef_imp,
                easyfatt_iva: ef_iva,
                easyfatt_totale: ef_tot,
                imponibile: tot.tot_netto,
                iva: tot.tot_iva,
                totale: tot.tot_doc,
            });
        }
    }
}

fn confronta_giacenze(dati: &DatiEasyfatt, arc: &Archivio, rap: &mut Rapporto, id_art: &HashMap<i64, Id>) {
    let mut ef: HashMap<Id, f64> = HashMap::new();
    for r in dati.tabella("TArticoliMagazz") {
        if riga_totale_magazzini(r) {
            continue;
        }
        if let Some(id) = intero(r, "IDArticolo").and_then(|i| id_art.get(&i).copied()) {
            *ef.entry(id).or_default() += numero(r, "QtaCaricata") - numero(r, "QtaScaricata");
        }
    }
    let nostre = arc.giacenze();
    for a in &arc.articoli {
        let e = ef.get(&a.id).copied().unwrap_or(0.0);
        let n = nostre.get(&a.id).map(|g| g.giacenza()).unwrap_or(0.0);
        if (e - n).abs() > 1e-6 {
            rap.differenze_giacenze.push((a.codice.clone(), e, n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(campi: &[(&str, Valore)]) -> Riga {
        campi.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }
    fn t(s: &str) -> Valore {
        Valore::Testo(s.into())
    }
    fn i(x: i64) -> Valore {
        Valore::Intero(x)
    }
    fn n(x: f64) -> Valore {
        Valore::Numero(x)
    }
    fn g(a: i32, m: u32, d: u32) -> Valore {
        Valore::Data(NaiveDate::from_ymd_opt(a, m, d).unwrap())
    }

    /// Archivio Easyfatt inventato con i casi visti negli archivi veri
    fn dati() -> DatiEasyfatt {
        let mut d = DatiEasyfatt::default();
        let mut tab = |nome: &str, righe: Vec<Riga>| {
            d.tabelle.insert(nome.into(), righe);
        };
        tab(
            "TConfig",
            vec![r(&[
                ("Az_Nome", t("Prova S.r.l.")),
                ("Az_PartitaIva", t("01234567890")),
                ("Art_CodIvaDefault", t("22")),
            ])],
        );
        tab(
            "TIva",
            vec![
                r(&[
                    ("CodIva", t("22")),
                    ("PercIva", n(22.0)),
                    ("ClasseIva", t("Imponibile")),
                    ("DescIva", t("Imponibile 22%")),
                ]),
                r(&[
                    ("CodIva", t("22d")),
                    ("PercIva", n(22.0)),
                    ("PercIvaIndetr", n(50.0)),
                    ("ClasseIva", t("Imponibile")),
                    ("DescIva", t("Imp. 22% detr. al 50%")),
                ]),
                r(&[
                    ("CodIva", t("N8c")),
                    ("PercIva", n(0.0)),
                    ("ClasseIva", t("NonImponibile.5")),
                    ("DescIva", t("Non imp. art. 8 c. 1 lett. c")),
                ]),
                r(&[
                    ("CodIva", t("R17a")),
                    ("PercIva", n(0.0)),
                    ("ClasseIva", t("VendRevCharge.3")),
                    ("DescIva", t("Rev. charge art. 17 c. 6/a")),
                ]),
                r(&[
                    ("CodIva", t("RF")),
                    ("PercIva", n(0.0)),
                    ("ClasseIva", t("NonSoggetto.2.TotOperaz")),
                    ("DescIva", t("Reg. forfettario")),
                ]),
            ],
        );
        tab(
            "TPagamenti",
            vec![
                r(&[
                    ("NomePagamento", t("Bonifico 30 gg F.M.")),
                    ("CategPagamento", t("Bonifico")),
                    ("Rate", t("[30|100|T]")),
                ]),
                r(&[
                    ("NomePagamento", t("Bancomat")),
                    ("CategPagamento", t("Bancomat")),
                    ("Rate", t("[0|100|F]")),
                ]),
            ],
        );
        tab(
            "TRisorse",
            vec![
                r(&[("Risorsa", t("Cassa")), ("TipoRisorsa", t("Cassa"))]),
                r(&[
                    ("Risorsa", t("Banca X")),
                    ("TipoRisorsa", t("Banca")),
                    ("RisorsaDefault", i(1)),
                    ("CoordBancarie", t("Banca X - IBAN IT60 X054 2811 1010 0000 0123 456")),
                ]),
            ],
        );
        tab(
            "TAnagrafica",
            vec![
                r(&[
                    ("IDAnagr", i(1)),
                    ("CodAnagr", t("0001")),
                    ("Nome", t("Cliente Uno")),
                    ("Nazione", t("Italia")),
                    ("Cliente", i(1)),
                    ("FE_CodUfficio", t("cliente@pec.it")),
                ]),
                r(&[
                    ("IDAnagr", i(2)),
                    ("Nome", t("Ente Pubblico")),
                    ("Cliente", i(1)),
                    ("FE_CodUfficio", t("uf1234")),
                ]),
                r(&[
                    ("IDAnagr", i(3)),
                    ("Nome", t("Fornitore Tre")),
                    ("Nazione", t("Germania")),
                    ("Fornitore", i(1)),
                    ("Cliente", i(0)),
                ]),
            ],
        );
        tab(
            "TArticoli",
            vec![r(&[
                ("IDArticolo", i(10)),
                ("CodArticolo", t("A1")),
                ("Desc", t("Risma A4")),
                ("CodIva", t("22")),
                ("PrezzoNetto1", n(4.0984)),
                ("GestMagazzino", i(1)),
            ])],
        );
        tab(
            "TArticoliMagazz",
            vec![
                r(&[
                    ("IDArticolo", i(10)),
                    ("Magazz", t("  -  Tutti  -")),
                    ("QtaCaricata", n(20.0)),
                    ("QtaScaricata", n(6.0)),
                ]),
                r(&[
                    ("IDArticolo", i(10)),
                    ("Magazz", t("Principale")),
                    ("QtaCaricata", n(10.0)),
                    ("QtaScaricata", n(3.0)),
                    ("ScortaMin", n(2.0)),
                ]),
            ],
        );
        tab(
            "TDocTestate",
            vec![
                // DDT a prezzi ivati, poi incluso nella fattura 101
                r(&[
                    ("IDDoc", i(100)),
                    ("TipoDoc", t("D")),
                    ("IDAnagr", i(1)),
                    ("Data", g(2025, 3, 1)),
                    ("Num", i(5)),
                    ("Anagr_Nome", t("Cliente Uno")),
                    ("UsaPrezzoIvato", i(1)),
                    ("InclusoInIDDoc", i(101)),
                    ("TotNetto", n(12.29)),
                    ("TotIva", n(2.71)),
                    ("TotDoc", n(15.0)),
                ]),
                // fattura a prezzi ivati: Easyfatt ha diviso 15,00 in 12,29 + 2,71
                r(&[
                    ("IDDoc", i(101)),
                    ("TipoDoc", t("I")),
                    ("IDAnagr", i(1)),
                    ("Data", g(2025, 3, 31)),
                    ("Num", i(7)),
                    ("Numeraz", t("/D")),
                    ("Anagr_Nome", t("Cliente Uno")),
                    ("UsaPrezzoIvato", i(1)),
                    ("Pagamento", t("Bonifico 30 gg F.M.")),
                    ("FE_Src_TipoDoc", t("OrdineAcquisto")),
                    ("FE_Src_Num", t("ODA 12")),
                    ("FE_Src_Data", g(2025, 2, 20)),
                    ("FE_Src_Cig", t("Z0000000AA")),
                    ("TotNetto", n(12.29)),
                    ("TotIva", n(2.71)),
                    ("TotDoc", n(15.0)),
                ]),
                // nota di credito: in Easyfatt quantità e importi negativi
                r(&[
                    ("IDDoc", i(102)),
                    ("TipoDoc", t("N")),
                    ("IDAnagr", i(1)),
                    ("Data", g(2025, 4, 2)),
                    ("Num", i(1)),
                    ("Anagr_Nome", t("Cliente Uno")),
                    ("TotNetto", n(-10.0)),
                    ("TotIva", n(-2.2)),
                    ("TotDoc", n(-12.2)),
                ]),
                // ordine cliente annullato con consegna prevista
                r(&[
                    ("IDDoc", i(103)),
                    ("TipoDoc", t("C")),
                    ("IDAnagr", i(2)),
                    ("Data", g(2025, 5, 1)),
                    ("Num", i(3)),
                    ("Anagr_Nome", t("Ente Pubblico")),
                    ("StatoOrdine", t("Ann")),
                    ("DataPrevistaConclOrdine", g(2025, 6, 1)),
                    ("UsaPrezzoIvato", i(1)),
                    ("TotNetto", n(0.0)),
                    ("TotIva", n(0.0)),
                    ("TotDoc", n(0.0)),
                ]),
                // tipo che Fattura RS non conosce
                r(&[("IDDoc", i(104)), ("TipoDoc", t("Z")), ("Data", g(2025, 5, 1))]),
            ],
        );
        tab(
            "TDocRighe",
            vec![
                r(&[
                    ("IDDocRiga", i(1)),
                    ("IDDoc", i(100)),
                    ("IDArticoloScaricato", i(10)),
                    ("CodArticolo", t("A1")),
                    ("Desc", t("Risma A4")),
                    ("Qta", n(1.0)),
                    ("PrezzoNetto", n(12.295)),
                    ("PrezzoIvato", n(15.0)),
                    ("CodIva", t("22")),
                    ("MovMagazz", i(1)),
                ]),
                r(&[("IDDocRiga", i(2)), ("IDDoc", i(101)), ("Desc", t("Rif. DDT n. 5"))]),
                r(&[
                    ("IDDocRiga", i(3)),
                    ("IDDoc", i(101)),
                    ("IDArticoloScaricato", i(10)),
                    ("CodArticolo", t("A1")),
                    ("Desc", t("Risma A4")),
                    ("Qta", n(1.0)),
                    ("PrezzoNetto", n(12.295)),
                    ("PrezzoIvato", n(15.0)),
                    ("CodIva", t("22")),
                    ("MovMagazz", i(0)),
                ]),
                r(&[
                    ("IDDocRiga", i(4)),
                    ("IDDoc", i(102)),
                    ("Desc", t("Reso")),
                    ("Qta", n(-1.0)),
                    ("PrezzoNetto", n(10.0)),
                    ("PrezzoIvato", n(12.2)),
                    ("CodIva", t("22")),
                    ("Sconti", t("0")),
                ]),
            ],
        );
        tab(
            "TDocIva",
            vec![
                r(&[
                    ("IDDoc", i(100)),
                    ("CodIva", t("22")),
                    ("ImportoNetto", n(12.29)),
                    ("Iva", n(2.71)),
                ]),
                r(&[
                    ("IDDoc", i(101)),
                    ("CodIva", t("22")),
                    ("ImportoNetto", n(12.29)),
                    ("Iva", n(2.71)),
                ]),
                r(&[
                    ("IDDoc", i(102)),
                    ("CodIva", t("22")),
                    ("ImportoNetto", n(-10.0)),
                    ("Iva", n(-2.2)),
                ]),
            ],
        );
        tab(
            "TPrimaNota",
            vec![
                r(&[
                    ("IDPrimaNota", i(1)),
                    ("IDDoc", i(101)),
                    ("DataScad", g(2025, 4, 30)),
                    ("DataPagam", g(2025, 5, 2)),
                    ("Importo", n(15.0)),
                    ("Saldato", i(1)),
                    ("Risorsa", t("Banca X")),
                ]),
                r(&[
                    ("IDPrimaNota", i(2)),
                    ("IDDoc", i(102)),
                    ("DataScad", g(2025, 4, 2)),
                    ("DataPagam", g(2025, 4, 2)),
                    ("Importo", n(-12.2)),
                    ("Saldato", i(0)),
                ]),
            ],
        );
        tab(
            "TMovMagazz",
            vec![
                r(&[
                    ("IDMovMagazz", i(1)),
                    ("IDArticolo", i(10)),
                    ("Data", g(2025, 1, 2)),
                    ("QtaCaricata", n(10.0)),
                    ("Note", t("Inventario")),
                ]),
                r(&[
                    ("IDMovMagazz", i(2)),
                    ("IDArticolo", i(10)),
                    ("Data", g(2025, 3, 1)),
                    ("QtaScaricata", n(1.0)),
                    ("IDDocRiga", i(1)),
                ]),
                r(&[
                    ("IDMovMagazz", i(3)),
                    ("IDArticolo", i(10)),
                    ("Data", g(2025, 3, 5)),
                    ("QtaScaricata", n(2.0)),
                ]),
            ],
        );
        d
    }

    #[test]
    fn conversioni_di_base() {
        assert_eq!(
            classe_iva("NonImponibile.5"),
            Some((ClasseIva::NonImponibile, "N3.5".into()))
        );
        assert_eq!(
            classe_iva("NonSoggetto.2.TotOperaz"),
            Some((ClasseIva::FuoriCampo, "N2.2".into()))
        );
        assert_eq!(
            classe_iva("VendRevCharge.3"),
            Some((ClasseIva::RevCharge, "N6.3".into()))
        );
        assert_eq!(
            classe_iva("IvaNonEsposta"),
            Some((ClasseIva::RegimeMargine, "N5".into()))
        );
        assert_eq!(classe_iva("Boh"), None);
        let rr = rate("[30|50|T][60|50|T]");
        assert_eq!(rr.len(), 2);
        assert!(rr[1].fine_mese && rr[1].giorni == 60 && rr[1].perc == 50.0);
        assert!(!rate("[0|100|F]")[0].fine_mese);
        assert_eq!(codice_nazione("Germania"), Some("DE"));
        assert_eq!(codice_nazione(""), Some("IT"));
        assert_eq!(codice_nazione("Atlantide"), None);
        assert_eq!(
            banca_iban("Banca X - IBAN IT60 X054 2811 1010 0000 0123 456"),
            ("Banca X".into(), "IT60X0542811101000000123456".into())
        );
    }

    #[test]
    fn importazione_completa() {
        let (a, rap) = importa(&dati());
        // azienda, codici, pagamenti, risorse
        assert_eq!(a.azienda.nome, "Prova S.r.l.");
        assert_eq!(a.azienda.iban, "IT60X0542811101000000123456");
        assert_eq!(a.codici_iva.len(), 5);
        let c = a.codici_iva.iter().find(|c| c.codice == "22d").unwrap();
        assert_eq!(c.perc_indetraibile, 50.0);
        assert_eq!(
            a.codici_iva
                .iter()
                .find(|c| c.codice == "N8c")
                .unwrap()
                .riferimento_normativo,
            "Non imp. art. 8 c. 1 lett. c"
        );
        assert_eq!(a.pagamento("Bancomat").unwrap().categoria, "CartaDiCredito");
        assert_eq!(a.risorse, vec!["Cassa".to_string(), "Banca X".to_string()]);

        // anagrafiche: PEC nel codice ufficio, P.A. con codice a 6 caratteri, nazione in ISO
        let c1 = a.anagrafiche.iter().find(|x| x.denominazione == "Cliente Uno").unwrap();
        assert_eq!((c1.pec.as_str(), c1.codice_sdi.as_str()), ("cliente@pec.it", "0000000"));
        let pa = a
            .anagrafiche
            .iter()
            .find(|x| x.denominazione == "Ente Pubblico")
            .unwrap();
        assert!(pa.pubblica_amministrazione && pa.codice_sdi == "UF1234");
        let f3 = a
            .anagrafiche
            .iter()
            .find(|x| x.denominazione == "Fornitore Tre")
            .unwrap();
        assert_eq!((f3.tipo, f3.nazione.as_str()), (TipoAnagrafica::Fornitore, "DE"));

        // documenti: il tipo sconosciuto è saltato e segnalato
        assert_eq!(a.documenti.len(), 4);
        assert!(rap.avvisi.keys().any(|k| k.contains("Tipo di documento non gestito")));
        let doc = |t: TipoDoc| a.documenti.iter().find(|d| d.tipo == t).unwrap();
        let ddt = doc(TipoDoc::D);
        let fatt = doc(TipoDoc::I);
        assert!(ddt.prezzi_ivati && fatt.prezzi_ivati);
        assert_eq!(fatt.numero_completo(), "7/D");
        assert_eq!(ddt.incluso_in, Some(fatt.id));
        assert_eq!(fatt.origine, vec![ddt.id]);
        assert_eq!(fatt.righe.len(), 2);
        assert!(fatt.righe[0].cod_iva.is_empty()); // riga descrittiva
        assert!(fatt.righe[1].gia_movimentata); // in Easyfatt non movimentava
        assert!(!ddt.righe[0].gia_movimentata);
        assert_eq!(fatt.riferimenti_fe.len(), 1);
        assert_eq!(fatt.riferimenti_fe[0].cig, "Z0000000AA");
        assert_eq!(fatt.pagamento, "Bonifico 30 gg F.M.");

        // totali: Easyfatt divide 15,00 in 12,29 + 2,71, lo scorporo darebbe 12,30 + 2,70:
        // il riepilogo viene fissato come in Easyfatt
        assert_eq!(fatt.riepilogo_fissato.len(), 1);
        let tf = a.totali(fatt);
        assert_eq!((tf.tot_netto, tf.tot_iva, tf.tot_doc), (12.29, 2.71, 15.0));
        assert_eq!(rap.riepiloghi_fissati, 2);
        assert!(rap.differenze_totali.is_empty());
        assert_eq!(rap.documenti_confrontati, 4);

        // nota di credito: quantità positiva, totale positivo nel verso del documento
        let nc = doc(TipoDoc::N);
        assert_eq!(nc.righe[0].qta, 1.0);
        assert!(nc.riepilogo_fissato.is_empty());
        assert_eq!(a.totali(nc).tot_doc, 12.2);
        assert_eq!(nc.scadenze[0].importo, 12.2);
        assert!(!nc.scadenze[0].pagata);

        // scadenza pagata della fattura → movimento di prima nota in entrata
        assert_eq!(fatt.scadenze.len(), 1);
        assert!(fatt.scadenze[0].pagata);
        assert_eq!(fatt.scadenze[0].data_pagamento, NaiveDate::from_ymd_opt(2025, 5, 2));
        let pn: Vec<_> = a.prima_nota.iter().filter(|p| p.id_doc == Some(fatt.id)).collect();
        assert_eq!(pn.len(), 1);
        assert_eq!(
            (pn[0].entrata, pn[0].uscita, pn[0].risorsa.as_str()),
            (15.0, 0.0, "Banca X")
        );

        // ordine annullato
        let ord = doc(TipoDoc::C);
        assert_eq!(ord.stato_ordine, StatoOrdine::Annullato);
        assert_eq!(ord.data_consegna, NaiveDate::from_ymd_opt(2025, 6, 1));

        // magazzino: movimenti manuali (non quelli dei documenti), giacenza come Easyfatt
        // (la riga "Tutti" non conta: 10 caricati − 1 DDT − 2 manuale = 7)
        assert_eq!(a.movimenti.len(), 2);
        let art = &a.articoli[0];
        assert_eq!((art.scorta_min, art.gestione_magazzino), (2.0, true));
        assert_eq!(a.giacenze().get(&art.id).unwrap().giacenza(), 7.0);
        assert!(rap.differenze_giacenze.is_empty());

        // nuove vendite a prezzi ivati come nella maggioranza dei documenti
        assert!(a.azienda.prezzi_ivati_vendite);
        assert!(rap.testo().contains("Documenti: 4"));
    }

    #[test]
    fn dati_serializzabili() {
        // il dump JSON delle tabelle si rilegge uguale
        let d = dati();
        let j = serde_json::to_string(&d).unwrap();
        let d2: DatiEasyfatt = serde_json::from_str(&j).unwrap();
        assert_eq!(d2.tabella("TDocRighe"), d.tabella("TDocRighe"));
    }
}
