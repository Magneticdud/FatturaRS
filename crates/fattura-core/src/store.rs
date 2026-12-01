//! Dove viene salvato l'archivio. Il resto del programma parla solo con il trait
//! `Store`: oggi il database SQLite dell'app desktop (`src/db.rs`), domani un server web.

use crate::archivio::Archivio;

pub trait Store {
    fn carica(&self) -> Result<Archivio, String>;
    /// Salva le modifiche (`arc.modifiche`) e le azzera.
    fn salva(&self, arc: &mut Archivio) -> Result<(), String>;
    fn descrizione(&self) -> String;
}

/// Esportazione CSV (separatore ";" come in Excel italiano)
pub fn csv(header: &[&str], rows: &[Vec<String>]) -> String {
    let q = |s: &str| {
        if s.contains(';') || s.contains('"') || s.contains('\n') {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out = header.iter().map(|h| q(h)).collect::<Vec<_>>().join(";");
    out.push_str("\r\n");
    for r in rows {
        out.push_str(&r.iter().map(|c| q(c)).collect::<Vec<_>>().join(";"));
        out.push_str("\r\n");
    }
    out
}
