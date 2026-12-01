//! Tipi di documento. Codici a una lettera, nomi, gruppi di numerazione,
//! effetto sul magazzino e documenti in cui possono essere inclusi
//! (vedi la tabella in MECHANICS.md).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum TipoDoc {
    Q, // Preventivo
    C, // Ordine cliente
    G, // Rapporto di intervento
    D, // Documento di trasporto
    L, // Fattura pro-forma
    A, // Avviso di parcella
    I, // Fattura
    F, // Fattura accompagnatoria
    P, // Parcella
    N, // Nota d'accredito
    O, // Nota d'addebito
    M, // Autofattura
    B, // Vendita al banco
    R, // Ricevuta fiscale
    E, // Ordine fornitore
    H, // Arrivo merce fornitore
    U, // Reg. fattura fornitore
    V, // Reg. nota d'accredito fornitore
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Magazzino {
    Nessuno,
    Scarico,
    Carico,
    Impegno,
    InArrivo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Vendite,
    Acquisti,
}

pub struct TipoInfo {
    pub codice: char,
    pub nome: &'static str,
    pub plurale: &'static str,
    pub breve: &'static str,
    pub area: Area,
    /// Codice gruppo numerazione
    pub gruppo_numeraz: char,
    pub magazzino: Magazzino,
    /// Segno sulle quantità: note d'accredito stornano
    pub segno: f64,
    /// Tipi in cui il documento può essere incluso/convertito
    pub includibile_in: &'static [TipoDoc],
    /// TipoDocumento fattura elettronica, None = non è fattura
    pub tipo_sdi: Option<&'static str>,
    /// Usa le scadenze di pagamento
    pub scadenze: bool,
    /// Mostra i dati di trasporto
    pub trasporto: bool,
}

use TipoDoc::*;

impl TipoDoc {
    pub const VENDITE: [TipoDoc; 14] = [Q, C, G, D, L, A, I, F, P, N, O, M, B, R];
    pub const ACQUISTI: [TipoDoc; 4] = [E, H, U, V];
    pub const ALL: [TipoDoc; 18] = [Q, C, G, D, L, A, I, F, P, N, O, M, B, R, E, H, U, V];

    pub fn from_char(c: char) -> Option<TipoDoc> {
        Self::ALL.into_iter().find(|t| t.info().codice == c)
    }

    pub fn info(self) -> TipoInfo {
        let t = |codice,
                 nome,
                 plurale,
                 breve,
                 area,
                 gruppo,
                 magazzino,
                 segno,
                 incl: &'static [TipoDoc],
                 sdi,
                 scad,
                 trasp| TipoInfo {
            codice,
            nome,
            plurale,
            breve,
            area,
            gruppo_numeraz: gruppo,
            magazzino,
            segno,
            includibile_in: incl,
            tipo_sdi: sdi,
            scadenze: scad,
            trasporto: trasp,
        };
        use Area::*;
        use Magazzino::*;
        match self {
            Q => t(
                'Q',
                "Preventivo",
                "Preventivi",
                "Prev.",
                Vendite,
                'Q',
                Nessuno,
                1.0,
                &[C, G, A, L, D, B, R, F, I, P],
                None,
                false,
                false,
            ),
            C => t(
                'C',
                "Ordine cliente",
                "Ordini clienti",
                "Ordine cl.",
                Vendite,
                'C',
                Impegno,
                1.0,
                &[G, A, L, D, B, R, F, I, P],
                None,
                false,
                false,
            ),
            G => t(
                'G',
                "Rapporto di intervento",
                "Rapporti di intervento",
                "Rapp. interv.",
                Vendite,
                'G',
                Scarico,
                1.0,
                &[L, D, B, R, F, I, P],
                None,
                false,
                false,
            ),
            D => t(
                'D',
                "Documento di trasporto",
                "Documenti di trasporto",
                "DDT",
                Vendite,
                'D',
                Scarico,
                1.0,
                &[R, I, P],
                None,
                false,
                true,
            ),
            L => t(
                'L',
                "Fattura pro-forma",
                "Fatture pro-forma",
                "Pro-forma",
                Vendite,
                'L',
                Impegno,
                1.0,
                &[D, F, I, P],
                None,
                true,
                false,
            ),
            A => t(
                'A',
                "Avviso di parcella",
                "Avvisi di parcella",
                "Avv. parc.",
                Vendite,
                'A',
                Impegno,
                1.0,
                &[F, I, P],
                None,
                true,
                false,
            ),
            I => t(
                'I',
                "Fattura",
                "Fatture",
                "Fatt.",
                Vendite,
                'I',
                Scarico,
                1.0,
                &[N],
                Some("TD01"),
                true,
                false,
            ),
            F => t(
                'F',
                "Fattura accompagnatoria",
                "Fatture accompagnatorie",
                "Fatt. acc.",
                Vendite,
                'I',
                Scarico,
                1.0,
                &[N],
                Some("TD01"),
                true,
                true,
            ),
            P => t(
                'P',
                "Parcella",
                "Parcelle",
                "Parc.",
                Vendite,
                'I',
                Scarico,
                1.0,
                &[N],
                Some("TD06"),
                true,
                false,
            ),
            N => t(
                'N',
                "Nota d'accredito",
                "Note d'accredito",
                "Nota accr.",
                Vendite,
                'I',
                Scarico,
                -1.0,
                &[],
                Some("TD04"),
                true,
                false,
            ),
            O => t(
                'O',
                "Nota d'addebito",
                "Note d'addebito",
                "Nota add.",
                Vendite,
                'I',
                Scarico,
                1.0,
                &[],
                Some("TD05"),
                true,
                false,
            ),
            M => t(
                'M',
                "Autofattura",
                "Autofatture",
                "Autofatt.",
                Vendite,
                'I',
                Nessuno,
                1.0,
                &[],
                Some("TD01"),
                true,
                false,
            ),
            B => t(
                'B',
                "Vendita al banco",
                "Vendite al banco",
                "Vend. banco",
                Vendite,
                'B',
                Scarico,
                1.0,
                &[I, P],
                None,
                false,
                false,
            ),
            R => t(
                'R',
                "Ricevuta fiscale",
                "Ricevute fiscali",
                "Ric. fisc.",
                Vendite,
                'R',
                Scarico,
                1.0,
                &[I, P],
                None,
                true,
                false,
            ),
            E => t(
                'E',
                "Ordine fornitore",
                "Ordini fornitori",
                "Ordine forn.",
                Acquisti,
                'E',
                InArrivo,
                1.0,
                &[H],
                None,
                false,
                false,
            ),
            H => t(
                'H',
                "Arrivo merce fornitore",
                "Arrivi merce da fornitore",
                "Arrivo merce",
                Acquisti,
                'H',
                Carico,
                1.0,
                &[],
                None,
                false,
                true,
            ),
            U => t(
                'U',
                "Fattura fornitore",
                "Fatture fornitore",
                "Fattura forn.",
                Acquisti,
                'U',
                Nessuno,
                1.0,
                &[],
                None,
                true,
                false,
            ),
            V => t(
                'V',
                "Nota d'accredito fornitore",
                "Note d'accredito fornitore",
                "Nota accr. forn.",
                Acquisti,
                'U',
                Nessuno,
                -1.0,
                &[],
                None,
                true,
                false,
            ),
        }
    }

    pub fn is_fattura_elettronica(self) -> bool {
        self.info().tipo_sdi.is_some()
    }

    /// Ordini cliente e fornitore: hanno stato e data di consegna prevista
    pub fn is_ordine(self) -> bool {
        matches!(self, C | E)
    }
}
