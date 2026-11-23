//! Modelli dati: anagrafiche, articoli, documenti, codici Iva, pagamenti, prima nota, magazzino.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::tipi::TipoDoc;

pub type Id = u64;

/// Dati dell'azienda.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Azienda {
    pub nome: String,
    pub nome2: String,
    pub indirizzo: String,
    pub cap: String,
    pub citta: String,
    pub prov: String,
    pub nazione: String,
    pub partita_iva: String,
    pub codice_fiscale: String,
    pub tel: String,
    pub email: String,
    pub pec: String,
    pub registro_imprese: String,
    pub iban: String,
    /// RF01 ordinario, RF19 forfettario ...
    pub regime_fiscale: String,
    /// Ritenuta d'acconto: attiva e percentuale predefinita
    pub usa_ritenuta: bool,
    pub perc_ritenuta_default: f64,
    /// Percentuale dell'imponibile su cui si calcola la ritenuta (di norma 100)
    pub perc_imponibile_ritenuta: f64,
    /// Cassa previdenziale / rivalsa INPS
    pub usa_cassa_prev: bool,
    pub perc_cassa_prev_default: f64,
    pub tipo_cassa_prev: String,
    /// Proponi bollo virtuale
    pub proponi_bollo: bool,
    pub importo_bollo: f64,
    pub bollo_a_carico_cliente: bool,
    /// I nuovi documenti di vendita partono con i prezzi Iva inclusa
    #[serde(default)]
    pub prezzi_ivati_vendite: bool,
}

impl Default for Azienda {
    fn default() -> Self {
        Self {
            nome: "La mia azienda".into(),
            nome2: String::new(),
            indirizzo: String::new(),
            cap: String::new(),
            citta: String::new(),
            prov: String::new(),
            nazione: "IT".into(),
            partita_iva: String::new(),
            codice_fiscale: String::new(),
            tel: String::new(),
            email: String::new(),
            pec: String::new(),
            registro_imprese: String::new(),
            iban: String::new(),
            regime_fiscale: "RF01".into(),
            usa_ritenuta: false,
            perc_ritenuta_default: 20.0,
            perc_imponibile_ritenuta: 100.0,
            usa_cassa_prev: false,
            perc_cassa_prev_default: 4.0,
            tipo_cassa_prev: "TC22".into(),
            proponi_bollo: true,
            importo_bollo: 2.0,
            bollo_a_carico_cliente: true,
            prezzi_ivati_vendite: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TipoAnagrafica {
    #[default]
    Cliente,
    Fornitore,
    ClienteFornitore,
}

impl TipoAnagrafica {
    pub fn is_cliente(self) -> bool {
        matches!(self, Self::Cliente | Self::ClienteFornitore)
    }
    pub fn is_fornitore(self) -> bool {
        matches!(self, Self::Fornitore | Self::ClienteFornitore)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Cliente => "Cliente",
            Self::Fornitore => "Fornitore",
            Self::ClienteFornitore => "Cliente e fornitore",
        }
    }
}

/// Cliente o fornitore
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Anagrafica {
    pub id: Id,
    pub codice: String,
    pub tipo: TipoAnagrafica,
    pub denominazione: String,
    pub referente: String,
    pub indirizzo: String,
    pub cap: String,
    pub citta: String,
    pub prov: String,
    pub nazione: String,
    pub partita_iva: String,
    pub codice_fiscale: String,
    pub tel: String,
    pub cell: String,
    pub email: String,
    pub pec: String,
    /// Codice destinatario SDI (7 caratteri), "0000000" se si usa la PEC
    pub codice_sdi: String,
    pub pubblica_amministrazione: bool,
    pub pagamento: String,
    pub sconti_default: String,
    pub cod_iva_default: String,
    pub banca: String,
    pub iban: String,
    pub note: String,
}

impl Anagrafica {
    pub fn indirizzo_completo(&self) -> String {
        let mut s = self.indirizzo.clone();
        let loc = format!(
            "{} {} {}",
            self.cap,
            self.citta,
            if self.prov.is_empty() {
                String::new()
            } else {
                format!("({})", self.prov)
            }
        );
        let loc = loc.trim().to_string();
        if !loc.is_empty() {
            if !s.is_empty() {
                s.push_str(" - ");
            }
            s.push_str(&loc);
        }
        s
    }
}

/// Articolo di magazzino
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Articolo {
    pub id: Id,
    pub codice: String,
    pub descrizione: String,
    pub categoria: String,
    pub sottocategoria: String,
    pub udm: String,
    pub cod_iva: String,
    /// Listini: 3 prezzi netti
    pub prezzo_netto: [f64; 3],
    pub costo: f64,
    pub cod_barre: String,
    pub produttore: String,
    pub id_fornitore: Option<Id>,
    pub cod_articolo_forn: String,
    pub gestione_magazzino: bool,
    pub scorta_min: f64,
    pub ubicazione: String,
    pub note: String,
}

/// Codice Iva
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CodiceIva {
    pub codice: String,
    pub descrizione: String,
    pub perc: f64,
    pub classe: ClasseIva,
    /// Natura per la fattura elettronica (N1..N7) se non imponibile
    pub natura: String,
    pub riferimento_normativo: String,
    /// Percentuale di Iva indetraibile (acquisti): 0 = tutta detraibile, 100 = indetraibile
    #[serde(default)]
    pub perc_indetraibile: f64,
    #[serde(default)]
    pub note: String,
}

/// Natura del codice Iva (raggruppamento come nell'elenco aliquote).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ClasseIva {
    #[default]
    Imponibile,
    /// Acquisti in reverse charge (integrazione/autofattura): l'Iva non si paga al fornitore
    AcqRevCharge,
    /// Scissione dei pagamenti: l'Iva la versa il cliente (P.A.)
    SplitPayment,
    /// N1
    Escluso,
    /// N2
    FuoriCampo,
    /// N3
    NonImponibile,
    /// N4
    Esente,
    /// N5 regime del margine / Iva non esposta
    RegimeMargine,
    /// N6 vendite in reverse charge
    RevCharge,
}

impl ClasseIva {
    pub fn label(self) -> &'static str {
        match self {
            Self::Imponibile => "Imponibile",
            Self::AcqRevCharge => "Acq. reverse charge",
            Self::SplitPayment => "Split payment",
            Self::Escluso => "N1: Escluso art. 15",
            Self::FuoriCampo => "N2: Non soggetto / Fuori campo",
            Self::NonImponibile => "N3: Non imponibile",
            Self::Esente => "N4: Esente",
            Self::RegimeMargine => "N5: Regime del margine",
            Self::RevCharge => "N6: Vend. reverse charge",
        }
    }
    pub const ALL: [ClasseIva; 9] = [
        Self::Imponibile,
        Self::AcqRevCharge,
        Self::SplitPayment,
        Self::Escluso,
        Self::FuoriCampo,
        Self::NonImponibile,
        Self::Esente,
        Self::RegimeMargine,
        Self::RevCharge,
    ];
    /// L'Iva è nel totale documento ma non va pagata alla controparte
    /// (split payment e acquisti in reverse charge).
    pub fn iva_non_dovuta(self) -> bool {
        matches!(self, Self::SplitPayment | Self::AcqRevCharge)
    }
    /// Importi senza Iva che contano per la soglia del bollo
    pub fn soggetta_a_bollo(self) -> bool {
        matches!(
            self,
            Self::NonImponibile | Self::Esente | Self::FuoriCampo | Self::Escluso
        )
    }
}

/// Pagamento: fino a 8 rate (giorni, percentuale, fine mese)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pagamento {
    pub nome: String,
    /// Contanti | Assegno | Riba | Bonifico | Rid | CartaDiCredito | Altro
    pub categoria: String,
    pub rate: Vec<Rata>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rata {
    pub giorni: i64,
    pub perc: f64,
    pub fine_mese: bool,
}

/// Riga di documento
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RigaDoc {
    pub id_articolo: Option<Id>,
    pub codice: String,
    pub descrizione: String,
    pub qta: f64,
    pub udm: String,
    pub prezzo_netto: f64,
    /// Prezzo Iva inclusa: usato al posto del netto nei documenti con `prezzi_ivati`
    #[serde(default)]
    pub prezzo_ivato: f64,
    /// es. "10+5%"
    pub sconti: String,
    pub cod_iva: String,
    /// Riga soggetta a ritenuta
    pub ritenuta: bool,
    /// Riga già movimentata a magazzino dal documento d'origine (es. DDT incluso in fattura)
    #[serde(default)]
    pub gia_movimentata: bool,
    /// Iva indicata a mano per la riga
    #[serde(default)]
    pub iva_forzata: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scadenza {
    pub data: NaiveDate,
    pub importo: f64,
    pub pagata: bool,
    pub data_pagamento: Option<NaiveDate>,
}

/// Documento (testata)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Documento {
    pub id: Id,
    pub tipo: TipoDoc,
    pub numero: u32,
    /// Sezionale / suffisso numerazione (es. "/A")
    pub sezionale: String,
    pub data: NaiveDate,
    pub id_anagrafica: Option<Id>,
    /// Dati del cliente copiati nel documento
    pub cliente: Anagrafica,
    pub righe: Vec<RigaDoc>,
    pub pagamento: String,
    pub scadenze: Vec<Scadenza>,
    pub note: String,
    pub note_interne: String,
    // Trasporto (DDT / fattura accompagnatoria)
    pub causale_trasporto: String,
    pub aspetto_beni: String,
    pub num_colli: String,
    pub peso: String,
    pub vettore: String,
    pub porto: String,
    pub dest_merce: String,
    // Ritenuta, cassa, bollo
    pub ritenuta_attiva: bool,
    pub perc_ritenuta: f64,
    pub cassa_prev_attiva: bool,
    pub perc_cassa_prev: f64,
    pub bollo_virtuale: f64,
    pub bollo_addebitato: bool,
    /// Spese di incasso/trasporto (importo e codice Iva)
    pub spese_importo: f64,
    pub spese_cod_iva: String,
    /// Descrizione delle spese (es. "Spedizione tramite corriere"); vuota = "Spese"
    #[serde(default)]
    pub spese_descrizione: String,
    /// Tipo documento SDI per autofatture (TD16..TD27); vuoto = da tipo
    pub tipo_doc_sdi: String,
    /// Ordini: stato evasione; documenti inclusi in un altro
    pub incluso_in: Option<Id>,
    pub origine: Vec<Id>,
    /// Ordini clienti/fornitori: stato e data di consegna prevista
    #[serde(default)]
    pub stato_ordine: StatoOrdine,
    #[serde(default)]
    pub data_consegna: Option<NaiveDate>,
    /// Riferimenti per la fattura elettronica (ordine d'acquisto, contratto, CIG/CUP...)
    #[serde(default)]
    pub riferimenti_fe: Vec<RiferimentoFe>,
    /// Prezzi Iva inclusa: le righe usano `prezzo_ivato` e l'Iva si scorpora dal totale per codice
    #[serde(default)]
    pub prezzi_ivati: bool,
    /// Riepilogo Iva fissato (documenti importati): imponibile e imposta per codice Iva come
    /// li aveva calcolati il programma d'origine. Vale finché le righe non cambiano.
    #[serde(default)]
    pub riepilogo_fissato: Vec<IvaFissata>,
}

/// Imponibile e imposta di un codice Iva fissati nel documento
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IvaFissata {
    pub cod_iva: String,
    pub imponibile: f64,
    pub imposta: f64,
}

/// Stato di un ordine
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StatoOrdine {
    DaConfermare,
    #[default]
    Confermato,
    EvasoInParte,
    Evaso,
    /// Chiuso a mano senza evadere tutto
    ChiusoAMano,
    Annullato,
}

impl StatoOrdine {
    pub const ALL: [StatoOrdine; 6] = [
        Self::DaConfermare,
        Self::Confermato,
        Self::EvasoInParte,
        Self::Evaso,
        Self::ChiusoAMano,
        Self::Annullato,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::DaConfermare => "Da confermare",
            Self::Confermato => "Confermato",
            Self::EvasoInParte => "Evaso in parte",
            Self::Evaso => "Evaso",
            Self::ChiusoAMano => "Chiuso a mano",
            Self::Annullato => "Annullato",
        }
    }
    /// L'ordine non impegna più la merce
    pub fn chiuso(self) -> bool {
        matches!(self, Self::Evaso | Self::ChiusoAMano | Self::Annullato)
    }
}

/// Tipo di documento a cui fa riferimento la fattura elettronica
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum TipoRiferimentoFe {
    #[default]
    OrdineAcquisto,
    Contratto,
    Convenzione,
    Ricezione,
    FattureCollegate,
}

impl TipoRiferimentoFe {
    pub const ALL: [TipoRiferimentoFe; 5] = [
        Self::OrdineAcquisto,
        Self::Contratto,
        Self::Convenzione,
        Self::Ricezione,
        Self::FattureCollegate,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::OrdineAcquisto => "Ordine d'acquisto",
            Self::Contratto => "Contratto",
            Self::Convenzione => "Convenzione",
            Self::Ricezione => "Ricezione",
            Self::FattureCollegate => "Fattura collegata",
        }
    }
    /// Blocco XML della FatturaPA (2.1.2 .. 2.1.6)
    pub fn tag_xml(self) -> &'static str {
        match self {
            Self::OrdineAcquisto => "DatiOrdineAcquisto",
            Self::Contratto => "DatiContratto",
            Self::Convenzione => "DatiConvenzione",
            Self::Ricezione => "DatiRicezione",
            Self::FattureCollegate => "DatiFattureCollegate",
        }
    }
}

/// Riferimento a un documento esterno (ordine d'acquisto della P.A., contratto...)
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RiferimentoFe {
    pub tipo: TipoRiferimentoFe,
    /// Numero del documento (IdDocumento, max 20 caratteri)
    pub numero: String,
    pub data: Option<NaiveDate>,
    pub cig: String,
    pub cup: String,
    /// Codice commessa o convenzione
    pub commessa: String,
}

impl Documento {
    /// Il riepilogo fissato vale ancora dopo la modifica da `prima` a `self`?
    /// Sì se non è cambiato nulla di ciò che entra nel calcolo di imponibile e Iva.
    pub fn stessa_base_di_calcolo(&self, prima: &Documento) -> bool {
        let riga = |d: &Documento, r: &RigaDoc| {
            (
                r.qta,
                if d.prezzi_ivati { r.prezzo_ivato } else { r.prezzo_netto },
                r.sconti.clone(),
                r.cod_iva.clone(),
                r.iva_forzata,
            )
        };
        self.prezzi_ivati == prima.prezzi_ivati
            && self.spese_importo == prima.spese_importo
            && self.spese_cod_iva == prima.spese_cod_iva
            && self.cassa_prev_attiva == prima.cassa_prev_attiva
            && self.perc_cassa_prev == prima.perc_cassa_prev
            && self.righe.len() == prima.righe.len()
            && self
                .righe
                .iter()
                .zip(&prima.righe)
                .all(|(a, b)| riga(self, a) == riga(prima, b))
    }

    pub fn nuovo(tipo: TipoDoc, data: NaiveDate) -> Self {
        Self {
            id: 0,
            tipo,
            numero: 0,
            sezionale: String::new(),
            data,
            id_anagrafica: None,
            cliente: Anagrafica::default(),
            righe: Vec::new(),
            pagamento: String::new(),
            scadenze: Vec::new(),
            note: String::new(),
            note_interne: String::new(),
            causale_trasporto: String::new(),
            aspetto_beni: String::new(),
            num_colli: String::new(),
            peso: String::new(),
            vettore: String::new(),
            porto: String::new(),
            dest_merce: String::new(),
            ritenuta_attiva: false,
            perc_ritenuta: 20.0,
            cassa_prev_attiva: false,
            perc_cassa_prev: 4.0,
            bollo_virtuale: 0.0,
            bollo_addebitato: false,
            spese_importo: 0.0,
            spese_cod_iva: String::new(),
            spese_descrizione: String::new(),
            tipo_doc_sdi: String::new(),
            incluso_in: None,
            origine: Vec::new(),
            stato_ordine: StatoOrdine::default(),
            data_consegna: None,
            riferimenti_fe: Vec::new(),
            prezzi_ivati: false,
            riepilogo_fissato: Vec::new(),
        }
    }

    /// Descrizione delle spese per stampa e fattura elettronica
    pub fn descrizione_spese(&self) -> &str {
        if self.spese_descrizione.trim().is_empty() {
            "Spese"
        } else {
            self.spese_descrizione.trim()
        }
    }

    pub fn numero_completo(&self) -> String {
        format!("{}{}", self.numero, self.sezionale)
    }

    pub fn titolo(&self) -> String {
        format!(
            "{} n. {} del {}",
            self.tipo.info().nome,
            self.numero_completo(),
            self.data.format("%d/%m/%Y")
        )
    }
}

/// Movimento di magazzino (solo movimenti manuali; quelli da documento sono derivati)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MovimentoManuale {
    pub id: Id,
    pub data: NaiveDate,
    pub id_articolo: Id,
    pub qta_caricata: f64,
    pub qta_scaricata: f64,
    pub causale: String,
}

/// Movimento di prima nota
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MovimentoPrimaNota {
    pub id: Id,
    pub data: NaiveDate,
    pub descrizione: String,
    /// Risorsa: cassa, banca...
    pub risorsa: String,
    pub entrata: f64,
    pub uscita: f64,
    pub id_doc: Option<Id>,
}
