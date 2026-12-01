//! Database SQLite dell'archivio (file .sqlite).
//!
//! Ogni tipo di dato ha la sua tabella con colonne vere e indici sulle colonne
//! usate per cercare (cliente, data, tipo/anno/numero, codice prodotto...).
//! A ogni modifica si scrivono solo i record cambiati (`Archivio::modifiche`),
//! dentro una transazione: con decine di migliaia di documenti il salvataggio
//! resta immediato e un'interruzione non lascia l'archivio a metà.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use fattura_core::model::*;
use fattura_core::store::Store;
use fattura_core::{Archivio, TipoDoc};
use rusqlite::{params, Connection, OptionalExtension};

const VERSIONE_SCHEMA: i64 = 2;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS config (
    chiave TEXT PRIMARY KEY,
    valore TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS anagrafiche (
    id INTEGER PRIMARY KEY,
    codice TEXT NOT NULL DEFAULT '',
    tipo TEXT NOT NULL,
    denominazione TEXT NOT NULL,
    referente TEXT, indirizzo TEXT, cap TEXT, citta TEXT, prov TEXT, nazione TEXT,
    partita_iva TEXT, codice_fiscale TEXT, tel TEXT, cell TEXT, email TEXT, pec TEXT,
    codice_sdi TEXT, pubblica_amministrazione INTEGER NOT NULL DEFAULT 0,
    pagamento TEXT, sconti_default TEXT, cod_iva_default TEXT, banca TEXT, iban TEXT, note TEXT
);
CREATE INDEX IF NOT EXISTS ix_anag_denominazione ON anagrafiche(denominazione);
CREATE INDEX IF NOT EXISTS ix_anag_codice ON anagrafiche(codice);
CREATE INDEX IF NOT EXISTS ix_anag_piva ON anagrafiche(partita_iva);

CREATE TABLE IF NOT EXISTS articoli (
    id INTEGER PRIMARY KEY,
    codice TEXT NOT NULL,
    descrizione TEXT NOT NULL,
    categoria TEXT, sottocategoria TEXT, udm TEXT, cod_iva TEXT,
    prezzo1 REAL NOT NULL DEFAULT 0, prezzo2 REAL NOT NULL DEFAULT 0, prezzo3 REAL NOT NULL DEFAULT 0,
    costo REAL NOT NULL DEFAULT 0,
    cod_barre TEXT, produttore TEXT, id_fornitore INTEGER, cod_articolo_forn TEXT,
    gestione_magazzino INTEGER NOT NULL DEFAULT 1, scorta_min REAL NOT NULL DEFAULT 0,
    ubicazione TEXT, note TEXT
);
CREATE INDEX IF NOT EXISTS ix_art_codice ON articoli(codice);
CREATE INDEX IF NOT EXISTS ix_art_barre ON articoli(cod_barre);

CREATE TABLE IF NOT EXISTS documenti (
    id INTEGER PRIMARY KEY,
    tipo TEXT NOT NULL,
    anno INTEGER NOT NULL,
    numero INTEGER NOT NULL,
    sezionale TEXT NOT NULL DEFAULT '',
    data TEXT NOT NULL,
    id_anagrafica INTEGER,
    cliente TEXT NOT NULL DEFAULT '',
    pagamento TEXT,
    incluso_in INTEGER,
    tot_imponibile REAL NOT NULL DEFAULT 0,
    tot_iva REAL NOT NULL DEFAULT 0,
    tot_documento REAL NOT NULL DEFAULT 0,
    testata TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_doc_numero ON documenti(tipo, anno, sezionale, numero);
CREATE INDEX IF NOT EXISTS ix_doc_data ON documenti(data);
CREATE INDEX IF NOT EXISTS ix_doc_anagrafica ON documenti(id_anagrafica);

CREATE TABLE IF NOT EXISTS documenti_righe (
    id_doc INTEGER NOT NULL REFERENCES documenti(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    id_articolo INTEGER,
    codice TEXT, descrizione TEXT,
    qta REAL NOT NULL DEFAULT 0, udm TEXT,
    prezzo_netto REAL NOT NULL DEFAULT 0, prezzo_ivato REAL NOT NULL DEFAULT 0, sconti TEXT, cod_iva TEXT,
    ritenuta INTEGER NOT NULL DEFAULT 0, gia_movimentata INTEGER NOT NULL DEFAULT 0,
    iva_forzata REAL,
    importo REAL NOT NULL DEFAULT 0,
    PRIMARY KEY (id_doc, pos)
);
CREATE INDEX IF NOT EXISTS ix_righe_articolo ON documenti_righe(id_articolo);

CREATE TABLE IF NOT EXISTS documenti_scadenze (
    id_doc INTEGER NOT NULL REFERENCES documenti(id) ON DELETE CASCADE,
    pos INTEGER NOT NULL,
    data TEXT NOT NULL,
    importo REAL NOT NULL,
    pagata INTEGER NOT NULL DEFAULT 0,
    data_pagamento TEXT,
    PRIMARY KEY (id_doc, pos)
);
CREATE INDEX IF NOT EXISTS ix_scad_data ON documenti_scadenze(data, pagata);

CREATE TABLE IF NOT EXISTS movimenti_magazzino (
    id INTEGER PRIMARY KEY,
    data TEXT NOT NULL,
    id_articolo INTEGER NOT NULL,
    qta_caricata REAL NOT NULL DEFAULT 0,
    qta_scaricata REAL NOT NULL DEFAULT 0,
    causale TEXT
);
CREATE INDEX IF NOT EXISTS ix_mov_articolo ON movimenti_magazzino(id_articolo);

CREATE TABLE IF NOT EXISTS prima_nota (
    id INTEGER PRIMARY KEY,
    data TEXT NOT NULL,
    descrizione TEXT NOT NULL,
    risorsa TEXT NOT NULL,
    entrata REAL NOT NULL DEFAULT 0,
    uscita REAL NOT NULL DEFAULT 0,
    id_doc INTEGER
);
CREATE INDEX IF NOT EXISTS ix_pn_data ON prima_nota(data);
"#;

pub struct SqliteStore {
    conn: Connection,
    pub path: PathBuf,
}

fn e(x: impl std::fmt::Display) -> String {
    format!("Database: {x}")
}

fn data_db(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn data_da_db(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|_| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap())
}

fn tipo_anag(t: TipoAnagrafica) -> &'static str {
    match t {
        TipoAnagrafica::Cliente => "C",
        TipoAnagrafica::Fornitore => "F",
        TipoAnagrafica::ClienteFornitore => "CF",
    }
}

fn tipo_anag_da(s: &str) -> TipoAnagrafica {
    match s {
        "F" => TipoAnagrafica::Fornitore,
        "CF" => TipoAnagrafica::ClienteFornitore,
        _ => TipoAnagrafica::Cliente,
    }
}

/// Il file è un database SQLite? (intestazione "SQLite format 3")
pub fn is_sqlite(p: &Path) -> bool {
    use std::io::Read;
    let mut buf = [0u8; 16];
    std::fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut buf))
        .map(|_| &buf == b"SQLite format 3\0")
        .unwrap_or(false)
}

/// Aggiorna gli archivi creati con versioni precedenti dello schema
fn migra(conn: &Connection) -> Result<(), String> {
    // versione 2: prezzo Iva inclusa nelle righe
    let ha_colonna = conn
        .prepare("SELECT 1 FROM pragma_table_info('documenti_righe') WHERE name = 'prezzo_ivato'")
        .and_then(|mut st| st.exists([]))
        .map_err(e)?;
    if !ha_colonna {
        conn.execute_batch("ALTER TABLE documenti_righe ADD COLUMN prezzo_ivato REAL NOT NULL DEFAULT 0;")
            .map_err(e)?;
    }
    Ok(())
}

impl SqliteStore {
    pub fn apri(path: &Path) -> Result<Self, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(e)?;
        }
        let conn = Connection::open(path).map_err(e)?;
        conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")
            .map_err(e)?;
        conn.execute_batch(SCHEMA).map_err(e)?;
        migra(&conn)?;
        let v: Option<String> = conn
            .query_row("SELECT valore FROM config WHERE chiave = 'versione_schema'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(e)?;
        if v.as_deref() != Some(VERSIONE_SCHEMA.to_string().as_str()) {
            conn.execute(
                "INSERT OR REPLACE INTO config(chiave, valore) VALUES ('versione_schema', ?1)",
                [VERSIONE_SCHEMA.to_string()],
            )
            .map_err(e)?;
        }
        Ok(Self {
            conn,
            path: path.to_path_buf(),
        })
    }

    /// Il database contiene già un archivio?
    pub fn inizializzato(&self) -> bool {
        self.conn
            .query_row("SELECT COUNT(*) FROM config WHERE chiave = 'azienda'", [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n > 0)
            .unwrap_or(false)
    }

    /// Copia di sicurezza coerente del database (anche mentre è aperto)
    pub fn copia_in(&self, dest: &Path) -> Result<(), String> {
        if dest.exists() {
            std::fs::remove_file(dest).map_err(e)?;
        }
        self.conn
            .execute("VACUUM INTO ?1", [dest.display().to_string()])
            .map_err(e)?;
        Ok(())
    }

    pub fn conteggi(&self) -> Vec<(&'static str, i64)> {
        let t = [
            ("anagrafiche", "anagrafiche"),
            ("prodotti", "articoli"),
            ("documenti", "documenti"),
            ("righe documento", "documenti_righe"),
            ("movimenti prima nota", "prima_nota"),
        ];
        t.iter()
            .map(|(n, tab)| {
                (
                    *n,
                    self.conn
                        .query_row(&format!("SELECT COUNT(*) FROM {tab}"), [], |r| r.get(0))
                        .unwrap_or(0),
                )
            })
            .collect()
    }

    fn scrivi_config(&self, arc: &Archivio) -> Result<(), String> {
        let mut st = self.conn.prepare_cached("INSERT INTO config(chiave, valore) VALUES (?1, ?2) ON CONFLICT(chiave) DO UPDATE SET valore = excluded.valore").map_err(e)?;
        let j = |r: serde_json::Result<String>| r.unwrap_or_default();
        for (k, v) in [
            ("azienda", j(serde_json::to_string(&arc.azienda))),
            ("codici_iva", j(serde_json::to_string(&arc.codici_iva))),
            ("pagamenti", j(serde_json::to_string(&arc.pagamenti))),
            ("risorse", j(serde_json::to_string(&arc.risorse))),
            ("next_id", arc.next_id.to_string()),
            ("cod_iva_default", arc.cod_iva_default.clone()),
            ("progressivo_sdi", arc.progressivo_sdi.to_string()),
        ] {
            st.execute(params![k, v]).map_err(e)?;
        }
        Ok(())
    }

    fn scrivi_anagrafica(&self, a: &Anagrafica) -> Result<(), String> {
        self.conn
            .prepare_cached(
                "INSERT OR REPLACE INTO anagrafiche(id, codice, tipo, denominazione, referente, indirizzo, cap, citta, prov, nazione, partita_iva, codice_fiscale, tel, cell, email, pec, codice_sdi, pubblica_amministrazione, pagamento, sconti_default, cod_iva_default, banca, iban, note)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24)",
            )
            .map_err(e)?
            .execute(params![
                a.id as i64, a.codice, tipo_anag(a.tipo), a.denominazione, a.referente, a.indirizzo, a.cap, a.citta, a.prov, a.nazione,
                a.partita_iva, a.codice_fiscale, a.tel, a.cell, a.email, a.pec, a.codice_sdi, a.pubblica_amministrazione, a.pagamento,
                a.sconti_default, a.cod_iva_default, a.banca, a.iban, a.note
            ])
            .map_err(e)?;
        Ok(())
    }

    fn scrivi_articolo(&self, a: &Articolo) -> Result<(), String> {
        self.conn
            .prepare_cached(
                "INSERT OR REPLACE INTO articoli(id, codice, descrizione, categoria, sottocategoria, udm, cod_iva, prezzo1, prezzo2, prezzo3, costo, cod_barre, produttore, id_fornitore, cod_articolo_forn, gestione_magazzino, scorta_min, ubicazione, note)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)",
            )
            .map_err(e)?
            .execute(params![
                a.id as i64, a.codice, a.descrizione, a.categoria, a.sottocategoria, a.udm, a.cod_iva, a.prezzo_netto[0], a.prezzo_netto[1],
                a.prezzo_netto[2], a.costo, a.cod_barre, a.produttore, a.id_fornitore.map(|x| x as i64), a.cod_articolo_forn,
                a.gestione_magazzino, a.scorta_min, a.ubicazione, a.note
            ])
            .map_err(e)?;
        Ok(())
    }

    fn scrivi_documento(&self, arc: &Archivio, d: &Documento) -> Result<(), String> {
        let tot = arc.totali(d);
        // testata: i campi secondari (dati cliente copiati, trasporto, opzioni) come JSON
        let mut testata = d.clone();
        testata.righe.clear();
        testata.scadenze.clear();
        let testata = serde_json::to_string(&testata).map_err(e)?;
        let id = d.id as i64;
        // le righe e le scadenze del documento vengono riscritte
        self.conn
            .prepare_cached("DELETE FROM documenti_righe WHERE id_doc = ?1")
            .map_err(e)?
            .execute([id])
            .map_err(e)?;
        self.conn
            .prepare_cached("DELETE FROM documenti_scadenze WHERE id_doc = ?1")
            .map_err(e)?
            .execute([id])
            .map_err(e)?;
        self.conn
            .prepare_cached(
                "INSERT OR REPLACE INTO documenti(id, tipo, anno, numero, sezionale, data, id_anagrafica, cliente, pagamento, incluso_in, tot_imponibile, tot_iva, tot_documento, testata)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            )
            .map_err(e)?
            .execute(params![
                id,
                d.tipo.info().codice.to_string(),
                chrono::Datelike::year(&d.data),
                d.numero,
                d.sezionale,
                data_db(d.data),
                d.id_anagrafica.map(|x| x as i64),
                d.cliente.denominazione,
                d.pagamento,
                d.incluso_in.map(|x| x as i64),
                tot.tot_netto,
                tot.tot_iva,
                tot.tot_doc,
                testata
            ])
            .map_err(e)?;
        let mut st = self
            .conn
            .prepare_cached(
                "INSERT INTO documenti_righe(id_doc, pos, id_articolo, codice, descrizione, qta, udm, prezzo_netto, sconti, cod_iva, ritenuta, gia_movimentata, iva_forzata, importo, prezzo_ivato)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            )
            .map_err(e)?;
        for (i, r) in d.righe.iter().enumerate() {
            st.execute(params![
                id,
                i as i64,
                r.id_articolo.map(|x| x as i64),
                r.codice,
                r.descrizione,
                r.qta,
                r.udm,
                r.prezzo_netto,
                r.sconti,
                r.cod_iva,
                r.ritenuta,
                r.gia_movimentata,
                r.iva_forzata,
                if r.cod_iva.is_empty() {
                    0.0
                } else {
                    fattura_core::calc::importo_netto_riga(r, d, &arc.codici_iva)
                },
                r.prezzo_ivato
            ])
            .map_err(e)?;
        }
        let mut st = self.conn.prepare_cached("INSERT INTO documenti_scadenze(id_doc, pos, data, importo, pagata, data_pagamento) VALUES (?1,?2,?3,?4,?5,?6)").map_err(e)?;
        for (i, s) in d.scadenze.iter().enumerate() {
            st.execute(params![
                id,
                i as i64,
                data_db(s.data),
                s.importo,
                s.pagata,
                s.data_pagamento.map(data_db)
            ])
            .map_err(e)?;
        }
        Ok(())
    }

    fn scrivi_movimento(&self, m: &MovimentoManuale) -> Result<(), String> {
        self.conn
            .prepare_cached("INSERT OR REPLACE INTO movimenti_magazzino(id, data, id_articolo, qta_caricata, qta_scaricata, causale) VALUES (?1,?2,?3,?4,?5,?6)")
            .map_err(e)?
            .execute(params![m.id as i64, data_db(m.data), m.id_articolo as i64, m.qta_caricata, m.qta_scaricata, m.causale])
            .map_err(e)?;
        Ok(())
    }

    fn scrivi_prima_nota(&self, m: &MovimentoPrimaNota) -> Result<(), String> {
        self.conn
            .prepare_cached("INSERT OR REPLACE INTO prima_nota(id, data, descrizione, risorsa, entrata, uscita, id_doc) VALUES (?1,?2,?3,?4,?5,?6,?7)")
            .map_err(e)?
            .execute(params![m.id as i64, data_db(m.data), m.descrizione, m.risorsa, m.entrata, m.uscita, m.id_doc.map(|x| x as i64)])
            .map_err(e)?;
        Ok(())
    }

    fn cancella(&self, tabella: &str, id: u64) -> Result<(), String> {
        self.conn
            .prepare_cached(&format!("DELETE FROM {tabella} WHERE id = ?1"))
            .map_err(e)?
            .execute([id as i64])
            .map_err(e)?;
        Ok(())
    }

    fn scrivi_modifiche(&self, arc: &Archivio) -> Result<(), String> {
        let m = &arc.modifiche;
        self.scrivi_config(arc)?;
        if m.tutto {
            self.conn
                .execute_batch("DELETE FROM documenti_scadenze; DELETE FROM documenti_righe; DELETE FROM documenti; DELETE FROM anagrafiche; DELETE FROM articoli; DELETE FROM movimenti_magazzino; DELETE FROM prima_nota;")
                .map_err(e)?;
            for a in &arc.anagrafiche {
                self.scrivi_anagrafica(a)?;
            }
            for a in &arc.articoli {
                self.scrivi_articolo(a)?;
            }
            for d in &arc.documenti {
                self.scrivi_documento(arc, d)?;
            }
            for x in &arc.movimenti {
                self.scrivi_movimento(x)?;
            }
            for x in &arc.prima_nota {
                self.scrivi_prima_nota(x)?;
            }
            return Ok(());
        }
        for id in &m.anagrafiche {
            match arc.anagrafica(*id) {
                Some(a) => self.scrivi_anagrafica(a)?,
                None => self.cancella("anagrafiche", *id)?,
            }
        }
        for id in &m.articoli {
            match arc.articolo(*id) {
                Some(a) => self.scrivi_articolo(a)?,
                None => self.cancella("articoli", *id)?,
            }
        }
        for id in &m.documenti {
            match arc.documento(*id) {
                Some(d) => self.scrivi_documento(arc, d)?,
                None => self.cancella("documenti", *id)?,
            }
        }
        for id in &m.movimenti {
            match arc.movimenti.iter().find(|x| x.id == *id) {
                Some(x) => self.scrivi_movimento(x)?,
                None => self.cancella("movimenti_magazzino", *id)?,
            }
        }
        for id in &m.prima_nota {
            match arc.prima_nota.iter().find(|x| x.id == *id) {
                Some(x) => self.scrivi_prima_nota(x)?,
                None => self.cancella("prima_nota", *id)?,
            }
        }
        Ok(())
    }

    fn config<T: serde::de::DeserializeOwned>(&self, chiave: &str) -> Result<Option<T>, String> {
        let v: Option<String> = self
            .conn
            .query_row("SELECT valore FROM config WHERE chiave = ?1", [chiave], |r| r.get(0))
            .optional()
            .map_err(e)?;
        match v {
            Some(s) => serde_json::from_str(&s).map(Some).map_err(e),
            None => Ok(None),
        }
    }
}

impl Store for SqliteStore {
    fn carica(&self) -> Result<Archivio, String> {
        let mut arc = Archivio::default();
        if let Some(a) = self.config("azienda")? {
            arc.azienda = a;
        }
        if let Some(v) = self.config("codici_iva")? {
            arc.codici_iva = v;
        }
        if let Some(v) = self.config("pagamenti")? {
            arc.pagamenti = v;
        }
        if let Some(v) = self.config("risorse")? {
            arc.risorse = v;
        }
        if let Some(v) = self.config::<u64>("next_id")? {
            arc.next_id = v;
        }
        if let Some(v) = self.config::<u32>("progressivo_sdi")? {
            arc.progressivo_sdi = v;
        }
        if let Some(v) = self
            .conn
            .query_row("SELECT valore FROM config WHERE chiave = 'cod_iva_default'", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .map_err(e)?
        {
            arc.cod_iva_default = v;
        }

        let s = |r: &rusqlite::Row, i: usize| -> rusqlite::Result<String> {
            Ok(r.get::<_, Option<String>>(i)?.unwrap_or_default())
        };

        let mut st = self.conn.prepare("SELECT id, codice, tipo, denominazione, referente, indirizzo, cap, citta, prov, nazione, partita_iva, codice_fiscale, tel, cell, email, pec, codice_sdi, pubblica_amministrazione, pagamento, sconti_default, cod_iva_default, banca, iban, note FROM anagrafiche ORDER BY denominazione").map_err(e)?;
        arc.anagrafiche = st
            .query_map([], |r| {
                Ok(Anagrafica {
                    id: r.get::<_, i64>(0)? as u64,
                    codice: s(r, 1)?,
                    tipo: tipo_anag_da(&s(r, 2)?),
                    denominazione: s(r, 3)?,
                    referente: s(r, 4)?,
                    indirizzo: s(r, 5)?,
                    cap: s(r, 6)?,
                    citta: s(r, 7)?,
                    prov: s(r, 8)?,
                    nazione: s(r, 9)?,
                    partita_iva: s(r, 10)?,
                    codice_fiscale: s(r, 11)?,
                    tel: s(r, 12)?,
                    cell: s(r, 13)?,
                    email: s(r, 14)?,
                    pec: s(r, 15)?,
                    codice_sdi: s(r, 16)?,
                    pubblica_amministrazione: r.get(17)?,
                    pagamento: s(r, 18)?,
                    sconti_default: s(r, 19)?,
                    cod_iva_default: s(r, 20)?,
                    banca: s(r, 21)?,
                    iban: s(r, 22)?,
                    note: s(r, 23)?,
                })
            })
            .map_err(e)?
            .collect::<rusqlite::Result<_>>()
            .map_err(e)?;

        let mut st = self.conn.prepare("SELECT id, codice, descrizione, categoria, sottocategoria, udm, cod_iva, prezzo1, prezzo2, prezzo3, costo, cod_barre, produttore, id_fornitore, cod_articolo_forn, gestione_magazzino, scorta_min, ubicazione, note FROM articoli ORDER BY codice").map_err(e)?;
        arc.articoli = st
            .query_map([], |r| {
                Ok(Articolo {
                    id: r.get::<_, i64>(0)? as u64,
                    codice: s(r, 1)?,
                    descrizione: s(r, 2)?,
                    categoria: s(r, 3)?,
                    sottocategoria: s(r, 4)?,
                    udm: s(r, 5)?,
                    cod_iva: s(r, 6)?,
                    prezzo_netto: [r.get(7)?, r.get(8)?, r.get(9)?],
                    costo: r.get(10)?,
                    cod_barre: s(r, 11)?,
                    produttore: s(r, 12)?,
                    id_fornitore: r.get::<_, Option<i64>>(13)?.map(|x| x as u64),
                    cod_articolo_forn: s(r, 14)?,
                    gestione_magazzino: r.get(15)?,
                    scorta_min: r.get(16)?,
                    ubicazione: s(r, 17)?,
                    note: s(r, 18)?,
                })
            })
            .map_err(e)?
            .collect::<rusqlite::Result<_>>()
            .map_err(e)?;

        // documenti: testate, poi righe e scadenze in un solo passaggio ciascuna
        let mut st = self.conn.prepare("SELECT id, tipo, numero, sezionale, data, id_anagrafica, incluso_in, testata FROM documenti ORDER BY id").map_err(e)?;
        let mut docs: Vec<Documento> = Vec::new();
        let mut rows = st.query([]).map_err(e)?;
        while let Some(r) = rows.next().map_err(e)? {
            let testata: String = r.get(7).map_err(e)?;
            let mut d: Documento = serde_json::from_str(&testata).map_err(e)?;
            d.id = r.get::<_, i64>(0).map_err(e)? as u64;
            let tipo: String = r.get(1).map_err(e)?;
            d.tipo = tipo.chars().next().and_then(TipoDoc::from_char).unwrap_or(TipoDoc::I);
            d.numero = r.get(2).map_err(e)?;
            d.sezionale = r.get(3).map_err(e)?;
            d.data = data_da_db(&r.get::<_, String>(4).map_err(e)?);
            d.id_anagrafica = r.get::<_, Option<i64>>(5).map_err(e)?.map(|x| x as u64);
            d.incluso_in = r.get::<_, Option<i64>>(6).map_err(e)?.map(|x| x as u64);
            d.righe.clear();
            d.scadenze.clear();
            docs.push(d);
        }
        let indice: std::collections::HashMap<u64, usize> = docs.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
        let mut st = self.conn.prepare("SELECT id_doc, id_articolo, codice, descrizione, qta, udm, prezzo_netto, sconti, cod_iva, ritenuta, gia_movimentata, iva_forzata, prezzo_ivato FROM documenti_righe ORDER BY id_doc, pos").map_err(e)?;
        let mut rows = st.query([]).map_err(e)?;
        while let Some(r) = rows.next().map_err(e)? {
            let id_doc = r.get::<_, i64>(0).map_err(e)? as u64;
            let riga = RigaDoc {
                id_articolo: r.get::<_, Option<i64>>(1).map_err(e)?.map(|x| x as u64),
                codice: s(r, 2).map_err(e)?,
                descrizione: s(r, 3).map_err(e)?,
                qta: r.get(4).map_err(e)?,
                udm: s(r, 5).map_err(e)?,
                prezzo_netto: r.get(6).map_err(e)?,
                sconti: s(r, 7).map_err(e)?,
                cod_iva: s(r, 8).map_err(e)?,
                ritenuta: r.get(9).map_err(e)?,
                gia_movimentata: r.get(10).map_err(e)?,
                iva_forzata: r.get(11).map_err(e)?,
                prezzo_ivato: r.get(12).map_err(e)?,
            };
            if let Some(&i) = indice.get(&id_doc) {
                docs[i].righe.push(riga);
            }
        }
        let mut st = self
            .conn
            .prepare(
                "SELECT id_doc, data, importo, pagata, data_pagamento FROM documenti_scadenze ORDER BY id_doc, pos",
            )
            .map_err(e)?;
        let mut rows = st.query([]).map_err(e)?;
        while let Some(r) = rows.next().map_err(e)? {
            let id_doc = r.get::<_, i64>(0).map_err(e)? as u64;
            let sc = Scadenza {
                data: data_da_db(&r.get::<_, String>(1).map_err(e)?),
                importo: r.get(2).map_err(e)?,
                pagata: r.get(3).map_err(e)?,
                data_pagamento: r.get::<_, Option<String>>(4).map_err(e)?.map(|x| data_da_db(&x)),
            };
            if let Some(&i) = indice.get(&id_doc) {
                docs[i].scadenze.push(sc);
            }
        }
        arc.documenti = docs;

        let mut st = self.conn.prepare("SELECT id, data, id_articolo, qta_caricata, qta_scaricata, causale FROM movimenti_magazzino ORDER BY id").map_err(e)?;
        arc.movimenti = st
            .query_map([], |r| {
                Ok(MovimentoManuale {
                    id: r.get::<_, i64>(0)? as u64,
                    data: data_da_db(&r.get::<_, String>(1)?),
                    id_articolo: r.get::<_, i64>(2)? as u64,
                    qta_caricata: r.get(3)?,
                    qta_scaricata: r.get(4)?,
                    causale: s(r, 5)?,
                })
            })
            .map_err(e)?
            .collect::<rusqlite::Result<_>>()
            .map_err(e)?;

        let mut st = self
            .conn
            .prepare("SELECT id, data, descrizione, risorsa, entrata, uscita, id_doc FROM prima_nota ORDER BY id")
            .map_err(e)?;
        arc.prima_nota = st
            .query_map([], |r| {
                Ok(MovimentoPrimaNota {
                    id: r.get::<_, i64>(0)? as u64,
                    data: data_da_db(&r.get::<_, String>(1)?),
                    descrizione: s(r, 2)?,
                    risorsa: s(r, 3)?,
                    entrata: r.get(4)?,
                    uscita: r.get(5)?,
                    id_doc: r.get::<_, Option<i64>>(6)?.map(|x| x as u64),
                })
            })
            .map_err(e)?
            .collect::<rusqlite::Result<_>>()
            .map_err(e)?;

        // l'id successivo non deve mai riusare un id esistente
        let max = arc
            .anagrafiche
            .iter()
            .map(|x| x.id)
            .chain(arc.articoli.iter().map(|x| x.id))
            .chain(arc.documenti.iter().map(|x| x.id))
            .chain(arc.movimenti.iter().map(|x| x.id))
            .chain(arc.prima_nota.iter().map(|x| x.id))
            .max()
            .unwrap_or(0);
        arc.next_id = arc.next_id.max(max + 1);
        arc.modifiche = Default::default();
        Ok(arc)
    }

    fn salva(&self, arc: &mut Archivio) -> Result<(), String> {
        let tx = self.conn.unchecked_transaction().map_err(e)?;
        self.scrivi_modifiche(arc)?;
        tx.commit().map_err(e)?;
        arc.modifiche = Default::default();
        Ok(())
    }

    fn descrizione(&self) -> String {
        format!("SQLite {}", self.path.display())
    }
}

/// Apre un archivio esistente. Un file che non è un database SQLite viene rifiutato.
pub fn apri_archivio(path: &Path) -> Result<(Archivio, SqliteStore), String> {
    if path.exists() && !is_sqlite(path) {
        return Err(format!(
            "{} non è un archivio (database SQLite .sqlite)",
            path.display()
        ));
    }
    let st = SqliteStore::apri(path)?;
    let arc = st.carica()?;
    Ok((arc, st))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn andata_e_ritorno_e_salvataggio_incrementale() {
        let dir = std::env::temp_dir().join(format!("fattura-rs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("prova.sqlite");
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = fattura_core::esempio::archivio_esempio(oggi);
        let st = SqliteStore::apri(&p).unwrap();
        st.salva(&mut a).unwrap();
        assert!(a.modifiche.vuote());

        let b = st.carica().unwrap();
        assert_eq!(b.documenti.len(), a.documenti.len());
        assert_eq!(b.anagrafiche.len(), a.anagrafiche.len());
        for d in &a.documenti {
            let x = b.documento(d.id).unwrap();
            assert_eq!(x.righe.len(), d.righe.len());
            assert_eq!(x.scadenze.len(), d.scadenze.len());
            assert!((b.totali(x).tot_doc - a.totali(d).tot_doc).abs() < 1e-9);
        }

        // modifica di un solo documento, poi eliminazione
        let id = a.documenti[1].id;
        let mut d = a.documento(id).unwrap().clone();
        d.note = "modificato".into();
        a.salva_documento(d);
        assert_eq!(a.modifiche.documenti.len(), 1);
        st.salva(&mut a).unwrap();
        assert_eq!(st.carica().unwrap().documento(id).unwrap().note, "modificato");
        a.elimina_documento(id);
        st.salva(&mut a).unwrap();
        let c = st.carica().unwrap();
        assert!(c.documento(id).is_none());
        let righe: i64 = st
            .conn
            .query_row(
                "SELECT COUNT(*) FROM documenti_righe WHERE id_doc = ?1",
                [id as i64],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(righe, 0);

        // un file che non è SQLite viene rifiutato
        let altro = dir.join("non_db.sqlite");
        std::fs::write(&altro, "testo").unwrap();
        assert!(apri_archivio(&altro).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prezzi_ivati_riepilogo_fissato_e_migrazione() {
        let dir = std::env::temp_dir().join(format!("fattura-rs-test-ivati-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();

        // archivio creato con lo schema 1 (righe senza prezzo_ivato): si apre e si aggiorna
        let vecchio = dir.join("vecchio.sqlite");
        {
            let c = Connection::open(&vecchio).unwrap();
            c.execute_batch(&SCHEMA.replace(" prezzo_ivato REAL NOT NULL DEFAULT 0,", ""))
                .unwrap();
            c.execute("INSERT INTO config(chiave, valore) VALUES ('versione_schema', '1')", [])
                .unwrap();
        }
        let st = SqliteStore::apri(&vecchio).unwrap();
        let v: String = st
            .conn
            .query_row("SELECT valore FROM config WHERE chiave = 'versione_schema'", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(v, VERSIONE_SCHEMA.to_string());
        let mut a = fattura_core::esempio::archivio_esempio(oggi);
        let id = a.documenti[0].id;
        let mut d = a.documento(id).unwrap().clone();
        a.imposta_prezzi_ivati(&mut d, true);
        a.salva_documento(d.clone());
        // il riepilogo fissato resta solo se la base di calcolo non cambia nello stesso salvataggio
        d.riepilogo_fissato = vec![IvaFissata {
            cod_iva: "22".into(),
            imponibile: 100.0,
            imposta: 22.01,
        }];
        a.salva_documento(d.clone());
        st.salva(&mut a).unwrap();

        let b = st.carica().unwrap();
        let x = b.documento(id).unwrap();
        assert!(x.prezzi_ivati);
        assert_eq!(x.riepilogo_fissato, d.riepilogo_fissato);
        assert_eq!(x.righe, d.righe);
        assert_eq!(b.totali(x).tot_iva, 22.01);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn volume_molti_documenti() {
        // cargo test --release -- --ignored volume  (5.000 clienti, 30.000 documenti)
        let dir = std::env::temp_dir().join(format!("fattura-rs-vol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("volume.sqlite");
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let mut a = fattura_core::esempio::archivio_esempio(oggi);
        let base = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        for i in 0..5000 {
            let mut c = a.anagrafiche[0].clone();
            c.id = 0;
            c.codice = String::new();
            c.denominazione = format!("Cliente {i}");
            a.salva_anagrafica(c);
        }
        for i in 0..30000u32 {
            let mut d = base.clone();
            d.id = 0;
            d.numero = 1000 + i;
            a.salva_documento(d);
        }
        let st = SqliteStore::apri(&p).unwrap();
        let t = std::time::Instant::now();
        st.salva(&mut a).unwrap();
        println!("scrittura completa: {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let mut b = st.carica().unwrap();
        println!("caricamento: {:?} ({} documenti)", t.elapsed(), b.documenti.len());
        let mut d = b.documenti[100].clone();
        d.note = "x".into();
        b.salva_documento(d);
        let t = std::time::Instant::now();
        st.salva(&mut b).unwrap();
        println!("salvataggio di una modifica: {:?}", t.elapsed());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
