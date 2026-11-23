//! Funzioni legate al sistema operativo (percorsi, apertura file). Linux e Windows.

use std::path::{Path, PathBuf};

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

pub fn archivio_predefinito() -> PathBuf {
    cartella_dati().join("archivio.efdb")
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

pub fn file_temporaneo(nome: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("fattura-rs");
    let _ = std::fs::create_dir_all(&dir);
    let safe: String = nome
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    dir.join(safe)
}
