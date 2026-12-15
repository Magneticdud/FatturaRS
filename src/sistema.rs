//! Funzioni legate al sistema operativo (percorsi, apertura file). Linux e Windows.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use fattura_core::TipoDoc;

pub fn cartella_dati() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            return PathBuf::from(a).join("FatturaRS");
        }
    }
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("fattura-rs");
        }
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".local/share/fattura-rs");
    }
    PathBuf::from(".")
}

/// Dove `scripts/prepara-firebird25.sh` mette Firebird 2.5 (per l'importazione da Easyfatt)
pub fn cartella_firebird() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(cartella) = std::env::current_exe()
            .ok()
            .and_then(|e| e.parent().map(|dir| dir.join("firebird25")))
            .filter(|dir| dir.join("fbembed.dll").exists())
        {
            return cartella;
        }
        return cartella_dati().join("firebird25");
    }
    #[allow(unreachable_code)]
    match std::env::var("XDG_CACHE_HOME") {
        Ok(x) if !x.is_empty() => PathBuf::from(x).join("fattura-rs/firebird25"),
        _ => std::env::var("HOME")
            .map(|h| PathBuf::from(h).join(".cache/fattura-rs/firebird25"))
            .unwrap_or_else(|_| PathBuf::from("firebird25")),
    }
}

pub fn archivio_predefinito() -> PathBuf {
    cartella_dati().join("archivio.sqlite")
}
pub fn ultimo_archivio() -> Option<PathBuf> {
    let p = cartella_dati().join("ultimo.txt");
    std::fs::read_to_string(p)
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.exists())
}

pub fn ricorda_archivio(p: &Path) {
    let _ = std::fs::create_dir_all(cartella_dati());
    let _ = std::fs::write(cartella_dati().join("ultimo.txt"), p.display().to_string());
}

pub fn leggi_riepilogo_all_avvio(cartella: &Path) -> io::Result<bool> {
    match std::fs::read_to_string(cartella.join("vista-iniziale.txt")) {
        Ok(vista) => Ok(vista.trim() == "riepilogo"),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn salva_riepilogo_all_avvio(cartella: &Path, riepilogo: bool) -> io::Result<()> {
    std::fs::create_dir_all(cartella)?;
    let mut file = tempfile::NamedTempFile::new_in(cartella)?;
    writeln!(file, "{}", if riepilogo { "riepilogo" } else { "home" })?;
    file.persist(cartella.join("vista-iniziale.txt"))?;
    Ok(())
}

/// Legge i tipi di documento nascosti. Un file mancante vale come «nessun tipo nascosto»;
/// gli altri errori vengono restituiti, così il chiamante non scambia un file illeggibile
/// per una preferenza vuota (e non lo sovrascrive al primo salvataggio).
pub fn leggi_tipi_nascosti(cartella: &Path) -> io::Result<BTreeSet<TipoDoc>> {
    // Letto come byte: i codici sono lettere ASCII, il resto (anche UTF-8 non valido) si ignora.
    match std::fs::read(cartella.join("tipi-documento-nascosti.txt")) {
        Ok(byte) => Ok(byte
            .iter()
            .filter(|b| b.is_ascii())
            .filter_map(|&b| TipoDoc::from_char(b as char))
            .collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(e),
    }
}

pub fn salva_tipi_nascosti(cartella: &Path, tipi: &BTreeSet<TipoDoc>) -> io::Result<()> {
    std::fs::create_dir_all(cartella)?;
    let mut file = tempfile::NamedTempFile::new_in(cartella)?;
    let codici: String = tipi.iter().map(|t| t.info().codice).collect();
    writeln!(file, "{codici}")?;
    file.persist(cartella.join("tipi-documento-nascosti.txt"))?;
    Ok(())
}

/// Apre un file con il programma predefinito (browser per l'HTML).
pub fn apri_file(p: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(p)
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(p).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Nome di file valido su Linux e Windows: i caratteri non ammessi diventano `_`.
pub fn nome_file_sicuro(nome: &str) -> String {
    nome.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn file_temporaneo(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("fattura-rs");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(nome_file_sicuro(nome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vista_iniziale_predefinita_e_salvata() {
        let cartella = tempfile::tempdir().unwrap();
        let percorso = cartella.path();
        assert!(!leggi_riepilogo_all_avvio(percorso).unwrap());

        salva_riepilogo_all_avvio(percorso, true).unwrap();
        assert!(leggi_riepilogo_all_avvio(percorso).unwrap());

        salva_riepilogo_all_avvio(percorso, false).unwrap();
        assert!(!leggi_riepilogo_all_avvio(percorso).unwrap());
    }

    #[test]
    fn tipi_nascosti_si_salvano_e_si_possono_azzerare() {
        let cartella = tempfile::tempdir().unwrap();
        let percorso = cartella.path();
        assert!(leggi_tipi_nascosti(percorso).unwrap().is_empty());

        let scelti = BTreeSet::from([TipoDoc::G, TipoDoc::H]);
        salva_tipi_nascosti(percorso, &scelti).unwrap();
        assert_eq!(leggi_tipi_nascosti(percorso).unwrap(), scelti);

        salva_tipi_nascosti(percorso, &BTreeSet::new()).unwrap();
        assert!(leggi_tipi_nascosti(percorso).unwrap().is_empty());
    }

    #[test]
    fn tipi_nascosti_ignorano_byte_non_validi() {
        let cartella = tempfile::tempdir().unwrap();
        std::fs::write(cartella.path().join("tipi-documento-nascosti.txt"), b"G\xff\xfeH\n").unwrap();
        assert_eq!(
            leggi_tipi_nascosti(cartella.path()).unwrap(),
            BTreeSet::from([TipoDoc::G, TipoDoc::H])
        );
    }

    #[test]
    fn tipi_nascosti_illeggibili_danno_errore() {
        // Una cartella al posto del file: errore diverso da «file mancante».
        let cartella = tempfile::tempdir().unwrap();
        std::fs::create_dir(cartella.path().join("tipi-documento-nascosti.txt")).unwrap();
        assert!(leggi_tipi_nascosti(cartella.path()).is_err());
    }
}
