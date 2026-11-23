//! L'archivio e le operazioni sui dati.
//! Non dipende dall'interfaccia: la stessa logica può servire un'app desktop,
//! un server web (API JSON) o una build wasm nel browser.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate};

use crate::calc::{calcola_totali, importo_riga, Totali};
use crate::defaults;
use crate::model::*;
use crate::scadenze::calcola_scadenze;
use crate::tipi::{Area, Magazzino, TipoDoc};

#[derive(Clone, Debug)]
pub struct Archivio {
    pub versione: u32,
    pub azienda: Azienda,
    pub codici_iva: Vec<CodiceIva>,
    pub pagamenti: Vec<Pagamento>,
    pub anagrafiche: Vec<Anagrafica>,
    pub articoli: Vec<Articolo>,
    pub documenti: Vec<Documento>,
    pub movimenti: Vec<MovimentoManuale>,
    pub prima_nota: Vec<MovimentoPrimaNota>,
    pub risorse: Vec<String>,
    pub next_id: Id,
    pub cod_iva_default: String,
    /// Progressivo invio fatture elettroniche
    pub progressivo_sdi: u32,
    /// Record cambiati dall'ultimo salvataggio (il database salva solo questi)
    pub modifiche: Modifiche,
}

/// Id dei record aggiunti, modificati o eliminati dall'ultimo salvataggio.
/// Se l'id esiste ancora in memoria il record va scritto, altrimenti cancellato.
#[derive(Clone, Debug, Default)]
pub struct Modifiche {
    pub tutto: bool,
    pub anagrafiche: BTreeSet<Id>,
    pub articoli: BTreeSet<Id>,
    pub documenti: BTreeSet<Id>,
    pub movimenti: BTreeSet<Id>,
    pub prima_nota: BTreeSet<Id>,
}

impl Modifiche {
    pub fn vuote(&self) -> bool {
        !self.tutto
            && self.anagrafiche.is_empty()
            && self.articoli.is_empty()
            && self.documenti.is_empty()
            && self.movimenti.is_empty()
            && self.prima_nota.is_empty()
    }
}

impl Default for Archivio {
    fn default() -> Self {
        Self {
            versione: 1,
            azienda: Azienda::default(),
            codici_iva: defaults::codici_iva(),
            pagamenti: defaults::pagamenti(),
            anagrafiche: Vec::new(),
            articoli: Vec::new(),
            documenti: Vec::new(),
            movimenti: Vec::new(),
            prima_nota: Vec::new(),
            risorse: vec!["Cassa".into(), "Banca".into()],
            next_id: 1,
            cod_iva_default: "22".into(),
            progressivo_sdi: 0,
            modifiche: Modifiche {
                tutto: true,
                ..Default::default()
            },
        }
    }
}

/// Giacenza calcolata di un articolo (caricato / scaricato / impegnato / in arrivo)
#[derive(Clone, Debug, Default)]
pub struct Giacenza {
    pub caricata: f64,
    pub scaricata: f64,
    pub impegnata: f64,
    pub in_arrivo: f64,
}

impl Giacenza {
    pub fn giacenza(&self) -> f64 {
        self.caricata - self.scaricata
    }
    pub fn disponibile(&self) -> f64 {
        self.giacenza() - self.impegnata + self.in_arrivo
    }
}

impl Archivio {
    pub fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    // ---------------- anagrafiche / articoli ----------------

    pub fn anagrafica(&self, id: Id) -> Option<&Anagrafica> {
        self.anagrafiche.iter().find(|a| a.id == id)
    }

    pub fn articolo(&self, id: Id) -> Option<&Articolo> {
        self.articoli.iter().find(|a| a.id == id)
    }

    pub fn articolo_per_codice(&self, cod: &str) -> Option<&Articolo> {
        if cod.is_empty() {
            return None;
        }
        self.articoli
            .iter()
            .find(|a| a.codice.eq_ignore_ascii_case(cod) || (!a.cod_barre.is_empty() && a.cod_barre == cod))
    }

    /// Codice automatico di anagrafiche e articoli: numero successivo al più alto numerico
    pub fn prossimo_codice_anagrafica(&self) -> String {
        let max = self
            .anagrafiche
            .iter()
            .filter_map(|a| a.codice.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("{:04}", max + 1)
    }

    pub fn prossimo_codice_articolo(&self) -> String {
        let max = self
            .articoli
            .iter()
            .filter_map(|a| a.codice.trim_start_matches("ART").parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        format!("ART{:04}", max + 1)
    }

    pub fn salva_anagrafica(&mut self, a: Anagrafica) -> Id {
        let id = self.salva_anagrafica_int(a);
        self.modifiche.anagrafiche.insert(id);
        id
    }

    pub fn elimina_anagrafica(&mut self, id: Id) {
        self.anagrafiche.retain(|a| a.id != id);
        self.modifiche.anagrafiche.insert(id);
    }

    fn salva_anagrafica_int(&mut self, mut a: Anagrafica) -> Id {
        if a.id == 0 {
            a.id = self.alloc_id();
            if a.codice.is_empty() {
                a.codice = self.prossimo_codice_anagrafica();
            }
            let id = a.id;
            self.anagrafiche.push(a);
            id
        } else {
            let id = a.id;
            if let Some(x) = self.anagrafiche.iter_mut().find(|x| x.id == id) {
                *x = a;
            }
            id
        }
    }

    pub fn salva_articolo(&mut self, a: Articolo) -> Id {
        let id = self.salva_articolo_int(a);
        self.modifiche.articoli.insert(id);
        id
    }

    pub fn elimina_articolo(&mut self, id: Id) {
        self.articoli.retain(|a| a.id != id);
        self.modifiche.articoli.insert(id);
    }

    pub fn aggiungi_movimento(&mut self, mut m: MovimentoManuale) -> Id {
        m.id = self.alloc_id();
        let id = m.id;
        self.movimenti.push(m);
        self.modifiche.movimenti.insert(id);
        id
    }

    pub fn aggiungi_prima_nota(&mut self, mut m: MovimentoPrimaNota) -> Id {
        m.id = self.alloc_id();
        let id = m.id;
        self.prima_nota.push(m);
        self.modifiche.prima_nota.insert(id);
        id
    }

    pub fn elimina_prima_nota(&mut self, id: Id) {
        self.prima_nota.retain(|m| m.id != id);
        self.modifiche.prima_nota.insert(id);
    }

    fn salva_articolo_int(&mut self, mut a: Articolo) -> Id {
        if a.id == 0 {
            a.id = self.alloc_id();
            if a.codice.is_empty() {
                a.codice = self.prossimo_codice_articolo();
            }
            let id = a.id;
            self.articoli.push(a);
            id
        } else {
            let id = a.id;
            if let Some(x) = self.articoli.iter_mut().find(|x| x.id == id) {
                *x = a;
            }
            id
        }
    }

    pub fn anagrafica_usata(&self, id: Id) -> bool {
        self.documenti.iter().any(|d| d.id_anagrafica == Some(id))
    }

    pub fn articolo_usato(&self, id: Id) -> bool {
        self.documenti
            .iter()
            .any(|d| d.righe.iter().any(|r| r.id_articolo == Some(id)))
            || self.movimenti.iter().any(|m| m.id_articolo == id)
    }

    // ---------------- documenti ----------------

    pub fn documento(&self, id: Id) -> Option<&Documento> {
        self.documenti.iter().find(|d| d.id == id)
    }

    pub fn totali(&self, d: &Documento) -> Totali {
        calcola_totali(d, &self.codici_iva, &self.azienda)
    }

    pub fn pagamento(&self, nome: &str) -> Option<&Pagamento> {
        self.pagamenti.iter().find(|p| p.nome == nome)
    }

    /// Numero successivo nel gruppo di numerazione, per anno e sezionale.
    pub fn prossimo_numero(&self, tipo: TipoDoc, anno: i32, sezionale: &str, escludi: Id) -> u32 {
        let gruppo = tipo.info().gruppo_numeraz;
        self.documenti
            .iter()
            .filter(|d| {
                d.id != escludi
                    && d.tipo.info().gruppo_numeraz == gruppo
                    && d.data.year() == anno
                    && d.sezionale == sezionale
            })
            .map(|d| d.numero)
            .max()
            .unwrap_or(0)
            + 1
    }

    /// Controlla che il numero non sia già usato nello stesso gruppo/anno/sezionale
    pub fn numero_duplicato(&self, d: &Documento) -> bool {
        let gruppo = d.tipo.info().gruppo_numeraz;
        self.documenti.iter().any(|x| {
            x.id != d.id
                && x.tipo.info().gruppo_numeraz == gruppo
                && x.data.year() == d.data.year()
                && x.sezionale == d.sezionale
                && x.numero == d.numero
        })
    }

    /// Ricalcola le scadenze se non ce n'è nessuna già pagata.
    pub fn ricalcola_scadenze(&self, d: &mut Documento) {
        if !d.tipo.info().scadenze {
            d.scadenze.clear();
            return;
        }
        if d.scadenze.iter().any(|s| s.pagata) {
            return;
        }
        let tot = self.totali(d).netto_a_pagare;
        d.scadenze = calcola_scadenze(d.data, tot, self.pagamento(&d.pagamento));
    }

    pub fn salva_documento(&mut self, d: Documento) -> Id {
        let id = self.salva_documento_int(d);
        self.modifiche.documenti.insert(id);
        id
    }

    fn salva_documento_int(&mut self, mut d: Documento) -> Id {
        // il riepilogo fissato (documenti importati) decade se cambiano righe o importi
        if !d.riepilogo_fissato.is_empty() {
            let valido = self
                .documenti
                .iter()
                .find(|x| x.id == d.id && d.id != 0)
                .is_some_and(|prima| d.stessa_base_di_calcolo(prima));
            if !valido {
                d.riepilogo_fissato.clear();
            }
        }
        if d.numero == 0 {
            d.numero = self.prossimo_numero(d.tipo, d.data.year(), &d.sezionale, d.id);
        }
        if d.id == 0 {
            d.id = self.alloc_id();
            let id = d.id;
            self.documenti.push(d);
            id
        } else {
            let id = d.id;
            if let Some(x) = self.documenti.iter_mut().find(|x| x.id == id) {
                *x = d;
            }
            id
        }
    }

    pub fn elimina_documento(&mut self, id: Id) {
        self.documenti.retain(|d| d.id != id);
        self.modifiche.documenti.insert(id);
        for d in &mut self.documenti {
            if d.incluso_in == Some(id) || d.origine.contains(&id) {
                if d.incluso_in == Some(id) && d.stato_ordine == StatoOrdine::Evaso {
                    // l'ordine torna da evadere
                    d.stato_ordine = StatoOrdine::Confermato;
                }
                d.incluso_in = d.incluso_in.filter(|x| *x != id);
                d.origine.retain(|o| *o != id);
                self.modifiche.documenti.insert(d.id);
            }
        }
        for p in self.prima_nota.iter().filter(|p| p.id_doc == Some(id)) {
            self.modifiche.prima_nota.insert(p.id);
        }
        self.prima_nota.retain(|p| p.id_doc != Some(id));
    }

    /// Nuovo documento vuoto con i valori predefiniti dell'azienda
    pub fn nuovo_documento(&self, tipo: TipoDoc, data: NaiveDate) -> Documento {
        let mut d = Documento::nuovo(tipo, data);
        d.numero = self.prossimo_numero(tipo, data.year(), "", 0);
        d.ritenuta_attiva = self.azienda.usa_ritenuta && tipo.info().area == Area::Vendite;
        d.perc_ritenuta = self.azienda.perc_ritenuta_default;
        d.cassa_prev_attiva = self.azienda.usa_cassa_prev && tipo.info().area == Area::Vendite;
        d.perc_cassa_prev = self.azienda.perc_cassa_prev_default;
        d.bollo_virtuale = self.azienda.importo_bollo;
        d.prezzi_ivati = self.azienda.prezzi_ivati_vendite && tipo.info().area == Area::Vendite;
        if tipo.info().trasporto {
            d.causale_trasporto = "Vendita".into();
            d.aspetto_beni = "A vista".into();
            d.porto = "Franco".into();
        }
        d
    }

    /// Imposta il cliente del documento copiandone i dati.
    pub fn imposta_cliente(&self, d: &mut Documento, id: Id) {
        if let Some(a) = self.anagrafica(id) {
            d.id_anagrafica = Some(id);
            d.cliente = a.clone();
            if !a.pagamento.is_empty() {
                d.pagamento = a.pagamento.clone();
            }
        }
    }

    /// Riga da articolo (prezzo dal listino 1, sconti predefiniti del cliente)
    pub fn riga_da_articolo(&self, art: &Articolo, cliente: Option<&Anagrafica>, acquisto: bool) -> RigaDoc {
        let cod_iva = cliente
            .filter(|c| !c.cod_iva_default.is_empty())
            .map(|c| c.cod_iva_default.clone())
            .unwrap_or_else(|| {
                if art.cod_iva.is_empty() {
                    self.cod_iva_default.clone()
                } else {
                    art.cod_iva.clone()
                }
            });
        let prezzo_netto = if acquisto && art.costo > 0.0 {
            art.costo
        } else {
            art.prezzo_netto[0]
        };
        RigaDoc {
            id_articolo: Some(art.id),
            codice: art.codice.clone(),
            descrizione: art.descrizione.clone(),
            qta: 1.0,
            udm: art.udm.clone(),
            prezzo_netto,
            prezzo_ivato: crate::calc::ivato_da_netto(prezzo_netto, self.perc_iva(&cod_iva)),
            sconti: cliente.map(|c| c.sconti_default.clone()).unwrap_or_default(),
            cod_iva,
            ritenuta: self.azienda.usa_ritenuta,
            gia_movimentata: false,
            iva_forzata: None,
        }
    }

    /// Aliquota di un codice Iva (0 se non esiste)
    pub fn perc_iva(&self, cod: &str) -> f64 {
        crate::calc::trova_iva(&self.codici_iva, cod)
            .map(|c| c.perc)
            .unwrap_or(0.0)
    }

    /// Passa il documento a prezzi Iva inclusa (o netti): il prezzo che non si usa
    /// viene ricalcolato da quello in uso, così i due restano allineati.
    pub fn imposta_prezzi_ivati(&self, d: &mut Documento, ivati: bool) {
        if d.prezzi_ivati == ivati {
            return;
        }
        for r in &mut d.righe {
            let p = self.perc_iva(&r.cod_iva);
            if ivati {
                r.prezzo_ivato = crate::calc::ivato_da_netto(r.prezzo_netto, p);
            } else {
                r.prezzo_netto = crate::calc::netto_da_ivato(r.prezzo_ivato, p);
            }
        }
        d.prezzi_ivati = ivati;
        d.riepilogo_fissato.clear();
    }

    /// Dopo una modifica alle righe: riallinea il prezzo non in uso a quello in uso
    pub fn allinea_prezzi(&self, d: &mut Documento) {
        for r in &mut d.righe {
            let p = self.perc_iva(&r.cod_iva);
            if d.prezzi_ivati {
                r.prezzo_netto = crate::calc::netto_da_ivato(r.prezzo_ivato, p);
            } else {
                r.prezzo_ivato = crate::calc::ivato_da_netto(r.prezzo_netto, p);
            }
        }
    }

    /// Converte/include uno o più documenti in un nuovo documento di tipo `tipo`
    /// (es. preventivo → fattura, DDT → fattura differita).
    pub fn includi_in(&mut self, ids: &[Id], tipo: TipoDoc, data: NaiveDate) -> Result<Id, String> {
        let srcs: Vec<Documento> = ids.iter().filter_map(|id| self.documento(*id).cloned()).collect();
        if srcs.is_empty() {
            return Err("Nessun documento selezionato".into());
        }
        for s in &srcs {
            if !s.tipo.info().includibile_in.contains(&tipo) {
                return Err(format!(
                    "{} non può essere incluso in {}",
                    s.tipo.info().nome,
                    tipo.info().nome
                ));
            }
            if s.incluso_in.is_some() {
                return Err(format!("{} è già stato incluso in un altro documento", s.titolo()));
            }
        }
        let first = &srcs[0];
        if srcs.iter().any(|s| s.id_anagrafica != first.id_anagrafica) {
            return Err("I documenti devono essere dello stesso cliente".into());
        }
        let mut d = self.nuovo_documento(tipo, data);
        d.id_anagrafica = first.id_anagrafica;
        d.cliente = first.cliente.clone();
        d.pagamento = first.pagamento.clone();
        d.ritenuta_attiva = first.ritenuta_attiva;
        d.perc_ritenuta = first.perc_ritenuta;
        d.cassa_prev_attiva = first.cassa_prev_attiva;
        d.perc_cassa_prev = first.perc_cassa_prev;
        // stessi prezzi (netti o Iva inclusa) del primo documento incluso
        d.prezzi_ivati = first.prezzi_ivati;
        for s in &srcs {
            let movimentato = matches!(s.tipo.info().magazzino, Magazzino::Scarico | Magazzino::Carico);
            if srcs.len() > 1 || s.tipo == TipoDoc::D {
                d.righe.push(RigaDoc {
                    descrizione: format!("Rif. {}", s.titolo()),
                    ..Default::default()
                });
            }
            for r in &s.righe {
                let mut r = r.clone();
                r.gia_movimentata = r.gia_movimentata || movimentato;
                d.righe.push(r);
            }
            for rif in &s.riferimenti_fe {
                if !d.riferimenti_fe.contains(rif) {
                    d.riferimenti_fe.push(rif.clone());
                }
            }
            d.origine.push(s.id);
        }
        self.ricalcola_scadenze(&mut d);
        let new_id = self.salva_documento(d);
        for id in ids {
            if let Some(s) = self.documenti.iter_mut().find(|x| x.id == *id) {
                s.incluso_in = Some(new_id);
                if s.tipo.is_ordine() {
                    s.stato_ordine = StatoOrdine::Evaso;
                }
                self.modifiche.documenti.insert(*id);
            }
        }
        Ok(new_id)
    }

    // ---------------- magazzino ----------------

    pub fn giacenze(&self) -> BTreeMap<Id, Giacenza> {
        let mut m: BTreeMap<Id, Giacenza> = BTreeMap::new();
        for d in &self.documenti {
            let info = d.tipo.info();
            // Gli impegni/ordini già evasi (o chiusi, annullati) non impegnano più
            let evaso = d.incluso_in.is_some() || (d.tipo.is_ordine() && d.stato_ordine.chiuso());
            for r in &d.righe {
                let Some(id) = r.id_articolo else { continue };
                if r.gia_movimentata {
                    continue;
                }
                let q = r.qta * info.segno;
                let g = m.entry(id).or_default();
                match info.magazzino {
                    Magazzino::Scarico => g.scaricata += q,
                    Magazzino::Carico => g.caricata += q,
                    Magazzino::Impegno if !evaso => g.impegnata += q,
                    Magazzino::InArrivo if !evaso => g.in_arrivo += q,
                    _ => {}
                }
            }
        }
        for mv in &self.movimenti {
            let g = m.entry(mv.id_articolo).or_default();
            g.caricata += mv.qta_caricata;
            g.scaricata += mv.qta_scaricata;
        }
        m
    }

    /// Movimenti di un articolo: (data, descrizione, carico, scarico)
    pub fn movimenti_articolo(&self, id: Id) -> Vec<(NaiveDate, String, f64, f64)> {
        let mut out = Vec::new();
        for d in &self.documenti {
            let info = d.tipo.info();
            for r in d
                .righe
                .iter()
                .filter(|r| r.id_articolo == Some(id) && !r.gia_movimentata)
            {
                let q = r.qta * info.segno;
                match info.magazzino {
                    Magazzino::Scarico => {
                        out.push((d.data, format!("{} - {}", d.titolo(), d.cliente.denominazione), 0.0, q))
                    }
                    Magazzino::Carico => {
                        out.push((d.data, format!("{} - {}", d.titolo(), d.cliente.denominazione), q, 0.0))
                    }
                    _ => {}
                }
            }
        }
        for m in self.movimenti.iter().filter(|m| m.id_articolo == id) {
            out.push((m.data, m.causale.clone(), m.qta_caricata, m.qta_scaricata));
        }
        out.sort_by_key(|x| x.0);
        out
    }

    // ---------------- pagamenti / prima nota ----------------

    /// Registra il pagamento di una scadenza e il relativo movimento di prima nota.
    pub fn segna_pagata(&mut self, id_doc: Id, idx: usize, data: NaiveDate, risorsa: &str) {
        let pn_id = self.alloc_id();
        let Some(d) = self.documenti.iter_mut().find(|d| d.id == id_doc) else {
            return;
        };
        let Some(s) = d.scadenze.get_mut(idx) else { return };
        if s.pagata {
            return;
        }
        s.pagata = true;
        s.data_pagamento = Some(data);
        let entrata_vendita = d.tipo.info().area == Area::Vendite;
        let storno = d.tipo.info().segno < 0.0;
        let importo = s.importo;
        let (entrata, uscita) = if entrata_vendita != storno {
            (importo, 0.0)
        } else {
            (0.0, importo)
        };
        let descr = format!("Pagamento {} - {}", d.titolo(), d.cliente.denominazione);
        self.modifiche.documenti.insert(id_doc);
        self.modifiche.prima_nota.insert(pn_id);
        self.prima_nota.push(MovimentoPrimaNota {
            id: pn_id,
            data,
            descrizione: descr,
            risorsa: risorsa.into(),
            entrata,
            uscita,
            id_doc: Some(id_doc),
        });
    }

    pub fn annulla_pagamento(&mut self, id_doc: Id, idx: usize) {
        let Some(d) = self.documenti.iter_mut().find(|d| d.id == id_doc) else {
            return;
        };
        let Some(s) = d.scadenze.get_mut(idx) else { return };
        if !s.pagata {
            return;
        }
        s.pagata = false;
        let data = s.data_pagamento.take();
        let importo = s.importo;
        self.modifiche.documenti.insert(id_doc);
        if let Some(pos) = self.prima_nota.iter().position(|p| {
            p.id_doc == Some(id_doc) && Some(p.data) == data && (p.entrata == importo || p.uscita == importo)
        }) {
            let r = self.prima_nota.remove(pos);
            self.modifiche.prima_nota.insert(r.id);
        }
    }

    pub fn saldo_risorsa(&self, risorsa: &str) -> f64 {
        self.prima_nota
            .iter()
            .filter(|p| p.risorsa == risorsa)
            .map(|p| p.entrata - p.uscita)
            .sum()
    }

    // ---------------- analisi ----------------

    /// Fatturato per mese dell'anno (solo documenti fiscali di vendita, al netto delle note d'accredito)
    pub fn fatturato_mensile(&self, anno: i32) -> [f64; 12] {
        let mut out = [0.0; 12];
        for d in self
            .documenti
            .iter()
            .filter(|d| d.data.year() == anno && d.tipo.is_fattura_elettronica() && d.tipo.info().area == Area::Vendite)
        {
            let t = self.totali(d);
            out[d.data.month0() as usize] += t.tot_netto * d.tipo.info().segno;
        }
        out
    }

    /// Fatturato per cliente (imponibile), ordinato decrescente
    pub fn fatturato_clienti(&self, anno: i32) -> Vec<(String, f64)> {
        let mut m: BTreeMap<String, f64> = BTreeMap::new();
        for d in self
            .documenti
            .iter()
            .filter(|d| d.data.year() == anno && d.tipo.is_fattura_elettronica() && d.tipo.info().area == Area::Vendite)
        {
            *m.entry(d.cliente.denominazione.clone()).or_default() += self.totali(d).tot_netto * d.tipo.info().segno;
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        v
    }

    /// Prodotti più venduti: (descrizione, quantità, importo)
    pub fn venduto_articoli(&self, anno: i32) -> Vec<(String, f64, f64)> {
        let mut m: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        for d in self
            .documenti
            .iter()
            .filter(|d| d.data.year() == anno && d.tipo.info().area == Area::Vendite && d.tipo.is_fattura_elettronica())
        {
            let s = d.tipo.info().segno;
            for r in d.righe.iter().filter(|r| !r.cod_iva.is_empty()) {
                let e = m
                    .entry(if r.codice.is_empty() {
                        r.descrizione.clone()
                    } else {
                        format!("{} {}", r.codice, r.descrizione)
                    })
                    .or_default();
                e.0 += r.qta * s;
                e.1 += importo_riga(r) * s;
            }
        }
        let mut v: Vec<_> = m.into_iter().map(|(k, (q, i))| (k, q, i)).collect();
        v.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
        v
    }

    /// Scadenze non pagate: (id doc, indice, data, importo, cliente, titolo, è incasso)
    pub fn scadenze_aperte(&self) -> Vec<(Id, usize, Scadenza, String, String, bool)> {
        let mut v = Vec::new();
        for d in &self.documenti {
            if d.incluso_in.is_some() && !d.tipo.is_fattura_elettronica() {
                continue;
            }
            for (i, s) in d.scadenze.iter().enumerate() {
                v.push((
                    d.id,
                    i,
                    s.clone(),
                    d.cliente.denominazione.clone(),
                    d.titolo(),
                    (d.tipo.info().area == Area::Vendite) != (d.tipo.info().segno < 0.0),
                ));
            }
        }
        v.sort_by_key(|x| x.2.data);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esempio_xml_html_e_ddt() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = crate::esempio::archivio_esempio(oggi);
        let ddt = a.documenti.iter().find(|d| d.tipo == TipoDoc::D).unwrap().id;
        let art = a.documento(ddt).unwrap().righe[0].id_articolo.unwrap();
        let prima = a.giacenze().get(&art).unwrap().giacenza();
        let f = a.includi_in(&[ddt], TipoDoc::I, oggi).unwrap();
        // il DDT ha già scaricato: la fattura differita non scarica di nuovo
        assert_eq!(a.giacenze().get(&art).unwrap().giacenza(), prima);
        let d = a.documento(f).unwrap().clone();
        assert_eq!(d.numero, 3);
        assert!(crate::fatturapa::verifica(&a, &d).is_empty());
        let xml = crate::fatturapa::genera_xml(&a, &d, 1);
        assert!(xml.contains("<TipoDocumento>TD01</TipoDocumento>"));
        assert!(xml.contains("<DatiRiepilogo>"));
        let html = crate::stampa::documento_html(&a, &d);
        assert!(html.contains("Totale documento"));
        assert!(a.includi_in(&[ddt], TipoDoc::I, oggi).is_err());
    }

    #[test]
    fn ordine_stato_e_riferimenti_fe() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = crate::esempio::archivio_esempio(oggi);
        let mut ord = a.documenti.iter().find(|d| d.tipo == TipoDoc::C).unwrap().clone();
        let art = ord.righe[0].id_articolo.unwrap();
        let qta = ord.righe[0].qta;
        let impegnata = |a: &Archivio| a.giacenze().get(&art).unwrap().impegnata;
        assert_eq!(impegnata(&a), qta);

        // annullato: non impegna più; confermato: torna a impegnare
        ord.stato_ordine = StatoOrdine::Annullato;
        a.salva_documento(ord.clone());
        assert_eq!(impegnata(&a), 0.0);
        ord.stato_ordine = StatoOrdine::Confermato;
        ord.riferimenti_fe.push(RiferimentoFe {
            tipo: TipoRiferimentoFe::OrdineAcquisto,
            numero: "ODA-77".into(),
            data: Some(NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()),
            cig: "Z1234567AB".into(),
            cup: "J11B22000000001".into(),
            commessa: String::new(),
        });
        a.salva_documento(ord.clone());
        assert_eq!(impegnata(&a), qta);

        // trasformato in fattura: evaso, riferimenti copiati
        let f = a.includi_in(&[ord.id], TipoDoc::I, oggi).unwrap();
        assert_eq!(a.documento(ord.id).unwrap().stato_ordine, StatoOrdine::Evaso);
        assert_eq!(impegnata(&a), 0.0);
        let fatt = a.documento(f).unwrap().clone();
        assert_eq!(fatt.riferimenti_fe, ord.riferimenti_fe);
        let xml = crate::fatturapa::genera_xml(&a, &fatt, 1);
        let i_doc = xml.find("</DatiGeneraliDocumento>").unwrap();
        let i_oda = xml.find("<DatiOrdineAcquisto>").unwrap();
        assert!(i_oda > i_doc);
        assert!(xml.contains("<IdDocumento>ODA-77</IdDocumento>"));
        assert!(xml.contains("<Data>2026-11-02</Data>"));
        // ordine dello schema: Data, CUP, CIG
        let blocco = &xml[i_oda..xml.find("</DatiOrdineAcquisto>").unwrap()];
        assert!(blocco.find("CodiceCUP").unwrap() < blocco.find("CodiceCIG").unwrap());
        assert!(!xml.contains("CodiceCommessaConvenzione"));

        // eliminata la fattura, l'ordine torna da evadere
        a.elimina_documento(f);
        assert_eq!(a.documento(ord.id).unwrap().stato_ordine, StatoOrdine::Confermato);
        assert_eq!(impegnata(&a), qta);
    }

    #[test]
    fn riepilogo_fissato_decade_se_cambiano_le_righe() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = crate::esempio::archivio_esempio(oggi);
        let mut f = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        let t = a.totali(&f);
        f.riepilogo_fissato = vec![IvaFissata {
            cod_iva: t.riepilogo[0].cod_iva.clone(),
            imponibile: t.riepilogo[0].imponibile,
            imposta: t.riepilogo[0].imposta + 0.01,
        }];
        a.salva_documento(f.clone());
        // salvato senza cambiare righe: resta
        f.note = "nota".into();
        f.righe[0].prezzo_ivato += 1.0; // prezzo non in uso: non conta
        a.salva_documento(f.clone());
        assert_eq!(a.documento(f.id).unwrap().riepilogo_fissato.len(), 1);
        // cambia una quantità: decade
        f.righe[0].qta += 1.0;
        a.salva_documento(f.clone());
        assert!(a.documento(f.id).unwrap().riepilogo_fissato.is_empty());
    }

    #[test]
    fn prezzi_ivati_seguono_il_documento_incluso() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = crate::esempio::archivio_esempio(oggi);
        let mut ddt = a.documenti.iter().find(|d| d.tipo == TipoDoc::D).unwrap().clone();
        let prima = a.totali(&ddt).tot_doc;
        a.imposta_prezzi_ivati(&mut ddt, true);
        assert!(ddt.prezzi_ivati);
        // il prezzo ivato è ricavato dal netto (4 decimali): stesso totale salvo arrotondamenti
        assert!((a.totali(&ddt).tot_doc - prima).abs() < 0.05);
        a.salva_documento(ddt.clone());
        let f = a.includi_in(&[ddt.id], TipoDoc::I, oggi).unwrap();
        let f = a.documento(f).unwrap();
        assert!(f.prezzi_ivati);
        assert!((a.totali(f).tot_doc - a.totali(&ddt).tot_doc).abs() < 1e-9);
    }

    #[test]
    fn riferimento_fe_senza_numero_bloccato() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let a = crate::esempio::archivio_esempio(oggi);
        let mut f = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        assert!(crate::fatturapa::verifica(&a, &f).is_empty());
        f.riferimenti_fe.push(RiferimentoFe::default());
        assert_eq!(crate::fatturapa::verifica(&a, &f).len(), 1);
    }

    #[test]
    fn esigibilita_split_payment() {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let a = crate::esempio::archivio_esempio(oggi);
        let mut f = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        let xml = crate::fatturapa::genera_xml(&a, &f, 1);
        assert!(xml.contains("<EsigibilitaIVA>I</EsigibilitaIVA>"));
        for r in &mut f.righe {
            r.cod_iva = "22sp".into();
        }
        let xml = crate::fatturapa::genera_xml(&a, &f, 1);
        assert!(xml.contains("<EsigibilitaIVA>S</EsigibilitaIVA>"));
        assert!(!xml.contains("<EsigibilitaIVA>I</EsigibilitaIVA>"));
    }
}
