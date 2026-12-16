//! fattura-core: tutta la logica del gestionale, senza interfaccia grafica.
//!
//! Pensato per essere usato da:
//! - l'app desktop (eframe/egui, Linux e Windows) in questo stesso progetto;
//! - una futura webapp: compilando questo crate per `wasm32-unknown-unknown`
//!   insieme alla stessa interfaccia egui (eframe gira anche nel browser), oppure
//!   esponendo `Archivio` tramite un piccolo server HTTP/JSON (i modelli sono già `serde`).

pub mod archivio;
pub mod calc;
pub mod defaults;
pub mod easyfatt;
pub mod esempio;
pub mod fatturapa;
pub mod model;
pub mod ricerca;
pub mod scadenze;
pub mod stampa;
pub mod store;
pub mod tipi;

pub use archivio::Archivio;
pub use model::*;
pub use tipi::TipoDoc;
