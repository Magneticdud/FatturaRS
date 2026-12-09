//! Importazione da Danea Easyfatt da riga di comando:
//!
//!     fattura-desktop --importa-easyfatt archivio.eft nuovo.sqlite --firebird <cartella Firebird 2.5>
//!
//! La destinazione è un file nuovo oppure un archivio vuoto (creato con "Nuovo archivio vuoto").
//! Il file `.eft` è un database Firebird 2.5: si legge con la libreria embedded di Firebird 2.5
//! (`libfbembed.so` / `fbembed.dll`, caricata solo qui), da una copia temporanea del file.
//! La conversione vera e propria è in `fattura_core::easyfatt`.
//! Con `--json dump.json` si salvano anche le tabelle lette; un `.json` del genere si può
//! usare al posto del `.eft` per rifare la conversione senza Firebird.

use std::path::{Path, PathBuf};

use fattura_core::easyfatt::{self, DatiEasyfatt, Riga, Valore};
use fattura_core::store::Store;

/// Variabile che segnala che l'ambiente per Firebird è già pronto (dopo il riavvio del processo)
const PRONTO: &str = "FATTURA_RS_FIREBIRD_PRONTO";

pub struct Opzioni {
    pub sorgente: PathBuf,
    pub destinazione: PathBuf,
    pub firebird: Option<PathBuf>,
    pub json: Option<PathBuf>,
}

/// Legge gli argomenti dopo `--importa-easyfatt`
pub fn opzioni(args: &[String]) -> Result<Opzioni, String> {
    let mut pos = Vec::new();
    let mut firebird = None;
    let mut json = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--firebird" if i + 1 < args.len() => {
                firebird = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            "--json" if i + 1 < args.len() => {
                json = Some(PathBuf::from(&args[i + 1]));
                i += 1;
            }
            s if !s.starts_with("--") => pos.push(PathBuf::from(s)),
            s => return Err(format!("Opzione sconosciuta: {s}")),
        }
        i += 1;
    }
    let [sorgente, destinazione] = <[PathBuf; 2]>::try_from(pos)
        .map_err(|_| "Uso: fattura-desktop --importa-easyfatt archivio.eft nuovo.sqlite --firebird <cartella Firebird 2.5> [--json tabelle.json]".to_string())?;
    Ok(Opzioni {
        sorgente,
        destinazione,
        firebird,
        json,
    })
}

pub fn esegui(o: &Opzioni) -> Result<(), String> {
    // destinazione: un file nuovo oppure un archivio senza dati (es. "Nuovo archivio vuoto" dell'app)
    if o.destinazione.exists() {
        controlla_vuoto(&o.destinazione)?;
    }
    let da_json = o.sorgente.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let dati = if da_json {
        let s = std::fs::read_to_string(&o.sorgente).map_err(|e| e.to_string())?;
        serde_json::from_str(&s).map_err(|e| format!("{}: {e}", o.sorgente.display()))?
    } else {
        let fb = o
            .firebird
            .as_deref()
            .ok_or("Serve --firebird <cartella di Firebird 2.5> (vedi scripts/prepara-firebird25.sh)")?;
        eprintln!("Lettura di {}...", o.sorgente.display());
        leggi_eft(&o.sorgente, fb)?
    };
    if let Some(j) = &o.json {
        let s = serde_json::to_string(&dati).map_err(|e| e.to_string())?;
        std::fs::write(j, s).map_err(|e| format!("{}: {e}", j.display()))?;
        eprintln!("Tabelle salvate in {}", j.display());
    }

    eprintln!("Conversione...");
    let (mut arc, rapporto) = easyfatt::importa(&dati);
    let st = crate::db::SqliteStore::apri(&o.destinazione)?;
    st.salva(&mut arc)?;
    let mut testo = rapporto.testo();
    testo.push_str(&verifica_riletto(&arc, &st.carica()?)?);
    let p = o.destinazione.with_extension("importazione.txt");
    std::fs::write(&p, &testo).map_err(|e| format!("{}: {e}", p.display()))?;
    println!("{testo}");
    println!("Archivio importato: {}", o.destinazione.display());
    println!("Rapporto salvato in: {}", p.display());
    Ok(())
}

/// Un archivio esistente si può usare come destinazione solo se non contiene dati:
/// l'importazione lo riscrive tutto (impostazioni comprese).
fn controlla_vuoto(p: &Path) -> Result<(), String> {
    let (a, _) = crate::db::apri_archivio(p)?;
    let n = a.anagrafiche.len() + a.articoli.len() + a.documenti.len() + a.prima_nota.len() + a.movimenti.len();
    if n > 0 {
        return Err(format!(
            "{} contiene già dei dati ({} anagrafiche, {} prodotti, {} documenti): l'importazione va fatta in un archivio nuovo o vuoto",
            p.display(),
            a.anagrafiche.len(),
            a.articoli.len(),
            a.documenti.len()
        ));
    }
    Ok(())
}

/// Prepara l'ambiente per la libreria di Firebird 2.5 e riavvia il programma.
/// Su Linux le librerie da cui dipende `libfbembed` (ICU, ncurses 5) si trovano solo
/// con `LD_LIBRARY_PATH` impostato prima dell'avvio. Restituisce `Some(codice)` se ha
/// riavviato il processo (e il chiamante deve uscire con quel codice).
pub fn prepara_ambiente(o: &Opzioni) -> Result<Option<i32>, String> {
    if std::env::var_os(PRONTO).is_some() {
        return Ok(None);
    }
    let Some(fb) = &o.firebird else { return Ok(None) };
    let fb = fb.canonicalize().map_err(|e| format!("{}: {e}", fb.display()))?;
    let tmp = std::env::temp_dir().join(format!("fattura-rs-firebird-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
    cmd.args(std::env::args_os().skip(1))
        .env(PRONTO, "1")
        .env("FIREBIRD", &fb)
        .env("FIREBIRD_LOCK", &tmp)
        .env("FIREBIRD_TMP", &tmp)
        // il motore embedded 2.5 controlla comunque utente e password in security2.fdb
        // (quelli predefiniti dell'installazione di Firebird, non dati dell'utente)
        .env("ISC_USER", "SYSDBA")
        .env("ISC_PASSWORD", "masterkey");
    if cfg!(unix) {
        let mut lp = format!("{}:{}", fb.join("lib").display(), fb.join("compat").display());
        if let Ok(v) = std::env::var("LD_LIBRARY_PATH") {
            lp = format!("{lp}:{v}");
        }
        cmd.env("LD_LIBRARY_PATH", lp);
    } else {
        let mut p = std::ffi::OsString::from(fb.as_os_str());
        if let Some(v) = std::env::var_os("PATH") {
            p.push(";");
            p.push(v);
        }
        cmd.env("PATH", p);
    }
    let stato = cmd.status().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(Some(stato.code().unwrap_or(1)))
}

fn libreria(fb: &Path) -> Result<PathBuf, String> {
    let candidati = [
        fb.join("lib/libfbembed.so.2.5"),
        fb.join("lib/libfbembed.so"),
        fb.join("fbembed.dll"),
    ];
    candidati.into_iter().find(|p| p.exists()).ok_or_else(|| {
        format!(
            "Nella cartella {} non c'è la libreria embedded di Firebird 2.5 (lib/libfbembed.so o fbembed.dll)",
            fb.display()
        )
    })
}

/// Copia il `.eft` in una cartella temporanea (Firebird scrive sul file che apre) e legge le tabelle.
fn leggi_eft(eft: &Path, fb: &Path) -> Result<DatiEasyfatt, String> {
    let lib = libreria(fb)?;
    let dir = std::env::temp_dir().join(format!("fattura-rs-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copia = dir.join("archivio.fdb");
    std::fs::copy(eft, &copia).map_err(|e| format!("Copia di {}: {e}", eft.display()))?;
    let r = leggi_tabelle(&lib, &copia);
    let _ = std::fs::remove_dir_all(&dir);
    r
}

fn leggi_tabelle(lib: &Path, db: &Path) -> Result<DatiEasyfatt, String> {
    use rsfbclient::prelude::*;
    let mut conn = rsfbclient::builder_native()
        .with_dyn_load(lib.to_string_lossy().into_owned())
        .with_embedded()
        .db_name(db.to_string_lossy().into_owned())
        .user("SYSDBA")
        .charset(rsfbclient::charset::WIN_1252)
        .connect()
        .map_err(|e| format!("Apertura del database Easyfatt: {e}"))?;
    let mut dati = DatiEasyfatt::default();
    for t in easyfatt::TABELLE {
        let righe: Vec<rsfbclient::Row> = conn
            .query(&format!("SELECT * FROM \"{t}\""), ())
            .map_err(|e| format!("Lettura di {t}: {e}"))?;
        eprintln!("  {t}: {} righe", righe.len());
        dati.tabelle
            .insert(t.to_string(), righe.into_iter().map(riga).collect());
    }
    let _ = conn.close();
    Ok(dati)
}

fn riga(r: rsfbclient::Row) -> Riga {
    use rsfbclient::SqlType;
    r.cols
        .into_iter()
        .map(|c| {
            let v = match c.value {
                SqlType::Null => Valore::Nullo,
                SqlType::Text(s) => Valore::Testo(s),
                SqlType::Integer(i) => Valore::Intero(i),
                SqlType::Int128(i) => Valore::Numero(i as f64),
                SqlType::Floating(f) => Valore::Numero(f),
                // NUMERIC/DECIMAL con scala (gli importi di Easyfatt): da rsfbclient 0.30 arrivano
                // come decimale esatto; passare dal testo dà il f64 più vicino al valore decimale.
                SqlType::Decimal(d) => d.to_string().parse().map(Valore::Numero).unwrap_or(Valore::Nullo),
                SqlType::TextBlob(s) => Valore::Testo(s),
                // Easyfatt non usa array; i campi OCTETS sono trattati come i blob binari qui sotto.
                SqlType::Array(_) => Valore::Nullo,
                SqlType::Boolean(b) => Valore::Intero(b as i64),
                SqlType::Timestamp(t) => {
                    if t.time() == chrono::NaiveTime::MIN {
                        Valore::Data(t.date())
                    } else {
                        Valore::DataOra(t)
                    }
                }
                // blob di testo (es. le rate dei pagamenti); quelli binari (logo) non servono
                SqlType::Binary(b) | SqlType::Octets(b) => {
                    match b.iter().all(|x| *x >= 0x20 || matches!(x, b'\n' | b'\r' | b'\t')) {
                        true => Valore::Testo(b.iter().map(|&x| win1252(x)).collect()),
                        false => Valore::Nullo,
                    }
                }
            };
            (c.name.to_string(), v)
        })
        .collect()
}

/// Un byte Windows-1252 → carattere (0x80–0x9F hanno simboli propri, il resto coincide con Latin-1)
fn win1252(b: u8) -> char {
    const ALTI: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match b {
        0x80..=0x9f => ALTI[(b - 0x80) as usize],
        _ => b as char,
    }
}

/// Rilegge l'archivio appena salvato e controlla che documenti e totali siano gli stessi
fn verifica_riletto(arc: &fattura_core::Archivio, riletto: &fattura_core::Archivio) -> Result<String, String> {
    if riletto.documenti.len() != arc.documenti.len()
        || riletto.anagrafiche.len() != arc.anagrafiche.len()
        || riletto.articoli.len() != arc.articoli.len()
        || riletto.prima_nota.len() != arc.prima_nota.len()
    {
        return Err("Verifica fallita: l'archivio riletto non ha gli stessi record di quello importato".into());
    }
    for d in &arc.documenti {
        let x = riletto
            .documento(d.id)
            .ok_or_else(|| format!("Verifica fallita: manca {}", d.titolo()))?;
        let (a, b) = (arc.totali(d), riletto.totali(x));
        if (a.tot_doc - b.tot_doc).abs() > 0.004 || (a.tot_iva - b.tot_iva).abs() > 0.004 {
            return Err(format!(
                "Verifica fallita: totali diversi dopo la rilettura in {}",
                d.titolo()
            ));
        }
    }
    Ok(format!(
        "\nVerifica: archivio riletto dal disco, {} documenti con gli stessi totali\n",
        riletto.documenti.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fattura_core::store::Store;

    /// Importazione (da dump JSON) in un archivio vuoto creato come fa l'app;
    /// un archivio con dati viene rifiutato e resta com'era.
    #[test]
    fn importa_in_archivio_vuoto_ma_non_in_uno_pieno() {
        let dir = std::env::temp_dir().join(format!("fattura-rs-imp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        // tabelle Easyfatt minime: un cliente
        let mut dati = DatiEasyfatt::default();
        let mut cl = Riga::new();
        cl.insert("IDAnagr".into(), Valore::Intero(1));
        cl.insert("Nome".into(), Valore::Testo("Cliente Prova".into()));
        cl.insert("Cliente".into(), Valore::Intero(1));
        dati.tabelle.insert("TAnagrafica".into(), vec![cl]);
        let json = dir.join("tabelle.json");
        std::fs::write(&json, serde_json::to_string(&dati).unwrap()).unwrap();

        // archivio vuoto, come "Nuovo archivio vuoto"
        let vuoto = dir.join("vuoto.sqlite");
        let st = crate::db::SqliteStore::apri(&vuoto).unwrap();
        let mut a = fattura_core::Archivio::default();
        st.salva(&mut a).unwrap();
        drop(st);
        let o = |dest: &Path| Opzioni {
            sorgente: json.clone(),
            destinazione: dest.to_path_buf(),
            firebird: None,
            json: None,
        };
        esegui(&o(&vuoto)).unwrap();
        let (b, _) = crate::db::apri_archivio(&vuoto).unwrap();
        assert_eq!(b.anagrafiche.len(), 1);
        assert_eq!(b.anagrafiche[0].denominazione, "Cliente Prova");

        // ora ha dati: una seconda importazione viene rifiutata
        let e = esegui(&o(&vuoto)).unwrap_err();
        assert!(e.contains("contiene già dei dati"), "{e}");
        assert_eq!(crate::db::apri_archivio(&vuoto).unwrap().0.anagrafiche.len(), 1);

        // un file che non è un archivio viene rifiutato
        let altro = dir.join("altro.sqlite");
        std::fs::write(&altro, "testo").unwrap();
        assert!(esegui(&o(&altro)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
