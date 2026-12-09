//! Esportazione dei documenti in PDF (A4), senza browser.
//!
//! Cosa stampare e come formattarlo lo decide `fattura_core::stampa::documento_stampa`;
//! qui c'è solo l'impaginazione, in due fasi: prima il contenuto viene disposto in
//! operazioni di disegno pagina per pagina (testo a capo, salti pagina, intestazione della
//! tabella ripetuta), poi le operazioni vengono scritte nel PDF con `krilla`.

use fattura_core::stampa::{RigaStampa, Stampa};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, TextDirection};
use krilla::Document;

pub const CANTARELL: &[u8] = include_bytes!("../assets/fonts/Cantarell-Regular.otf");
pub const CANTARELL_GRASSETTO: &[u8] = include_bytes!("../assets/fonts/Cantarell-Bold.otf");

// A4 in punti tipografici
const LARGHEZZA: f32 = 595.28;
const ALTEZZA: f32 = 841.89;
const MARGINE: f32 = 40.0;
const UTILE: f32 = LARGHEZZA - 2.0 * MARGINE;
/// Spazio in fondo alla pagina riservato al piè di pagina.
const FONDO: f32 = ALTEZZA - MARGINE - 18.0;
const PAGINA_UTILE: f32 = FONDO - MARGINE;

const DIM: f32 = 9.0;
const DIM_PICCOLA: f32 = 7.5;
const PAD: f32 = 3.0;

type Colore = (u8, u8, u8);
const TESTO: Colore = (0x22, 0x22, 0x22);
const BLU: Colore = (0x1d, 0x4f, 0x91);
const GRIGIO: Colore = (0x55, 0x55, 0x55);
const SFONDO_INTESTAZIONE: Colore = (0xe4, 0xec, 0xf6);
const BORDO: Colore = (0x99, 0xbb, 0xbb);
const RIGA: Colore = (0xe3, 0xe3, 0xe3);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Allinea {
    Sinistra,
    Centro,
    Destra,
}

#[derive(Clone, Copy)]
struct Stile {
    dim: f32,
    grassetto: bool,
    colore: Colore,
}

const NORMALE: Stile = Stile {
    dim: DIM,
    grassetto: false,
    colore: TESTO,
};
const GRASSETTO: Stile = Stile {
    grassetto: true,
    ..NORMALE
};
const PICCOLO: Stile = Stile {
    dim: DIM_PICCOLA,
    grassetto: false,
    colore: GRIGIO,
};

fn interlinea(dim: f32) -> f32 {
    dim * 1.3
}

#[derive(Clone, Debug, PartialEq)]
enum Op {
    /// `y` è la linea di base del testo.
    Testo {
        x: f32,
        y: f32,
        dim: f32,
        grassetto: bool,
        colore: Colore,
        testo: String,
    },
    Riempi {
        x: f32,
        y: f32,
        l: f32,
        a: f32,
        colore: Colore,
    },
    Linea {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        spessore: f32,
        colore: Colore,
    },
    Cornice {
        x: f32,
        y: f32,
        l: f32,
        a: f32,
        colore: Colore,
    },
}

impl Op {
    /// Bordo inferiore dell'elemento (per il testo, la linea di base).
    fn fondo(&self) -> f32 {
        match self {
            Op::Testo { y, .. } => *y,
            Op::Riempi { y, a, .. } | Op::Cornice { y, a, .. } => y + a,
            Op::Linea { y1, y2, .. } => y1.max(*y2),
        }
    }

    fn sposta(&mut self, dx: f32, dy: f32) {
        match self {
            Op::Testo { x, y, .. } | Op::Riempi { x, y, .. } | Op::Cornice { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Op::Linea { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *x2 += dx;
                *y1 += dy;
                *y2 += dy;
            }
        }
    }
}

/// Porzione di contenuto con coordinate relative al suo angolo in alto a sinistra.
#[derive(Default)]
struct Blocco {
    ops: Vec<Op>,
    altezza: f32,
}

impl Blocco {
    fn incolla(&mut self, altro: Blocco, dx: f32, dy: f32) {
        for mut op in altro.ops {
            op.sposta(dx, dy);
            self.ops.push(op);
        }
    }
}

/// Misura la larghezza del testo con lo stesso motore di composizione usato da krilla.
struct Misura {
    normale: rustybuzz::Face<'static>,
    grassetto: rustybuzz::Face<'static>,
}

impl Misura {
    fn new() -> Self {
        Misura {
            normale: rustybuzz::Face::from_slice(CANTARELL, 0).expect("font Cantarell non valido"),
            grassetto: rustybuzz::Face::from_slice(CANTARELL_GRASSETTO, 0)
                .expect("font Cantarell grassetto non valido"),
        }
    }

    fn larghezza(&self, testo: &str, stile: Stile) -> f32 {
        let face = if stile.grassetto {
            &self.grassetto
        } else {
            &self.normale
        };
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(testo);
        let out = rustybuzz::shape(face, &[], buffer);
        let unita: i32 = out.glyph_positions().iter().map(|p| p.x_advance).sum();
        unita as f32 / face.units_per_em() as f32 * stile.dim
    }

    /// Divide il testo in righe larghe al massimo `max`; rispetta gli a capo e spezza
    /// le parole troppo lunghe.
    fn a_capo(&self, testo: &str, stile: Stile, max: f32) -> Vec<String> {
        let mut righe = Vec::new();
        for paragrafo in testo.split('\n') {
            let paragrafo = paragrafo.trim_end_matches('\r');
            let mut riga = String::new();
            for parola in paragrafo.split(' ') {
                let prova = if riga.is_empty() {
                    parola.to_string()
                } else {
                    format!("{riga} {parola}")
                };
                if self.larghezza(&prova, stile) <= max {
                    riga = prova;
                    continue;
                }
                if !riga.is_empty() {
                    righe.push(std::mem::take(&mut riga));
                }
                // la parola da sola non entra: si spezza carattere per carattere
                for c in parola.chars() {
                    let prova = format!("{riga}{c}");
                    if !riga.is_empty() && self.larghezza(&prova, stile) > max {
                        righe.push(std::mem::take(&mut riga));
                        riga.push(c);
                    } else {
                        riga = prova;
                    }
                }
            }
            righe.push(riga);
        }
        righe
    }

    /// Il testo su una riga sola larga al massimo `max`, con «…» se va accorciato.
    fn accorcia(&self, testo: &str, stile: Stile, max: f32) -> String {
        let testo = testo.replace(['\n', '\r'], " ");
        if self.larghezza(&testo, stile) <= max {
            return testo;
        }
        let mut corto: String = testo;
        while !corto.is_empty() {
            corto.pop();
            let prova = format!("{}…", corto.trim_end());
            if self.larghezza(&prova, stile) <= max {
                return prova;
            }
        }
        String::new()
    }

    /// Testo a capo in una colonna larga `l`.
    fn paragrafo(&self, testo: &str, stile: Stile, l: f32, allinea: Allinea) -> Blocco {
        let mut b = Blocco::default();
        for riga in self.a_capo(testo, stile, l) {
            let w = self.larghezza(&riga, stile);
            let x = match allinea {
                Allinea::Sinistra => 0.0,
                Allinea::Centro => (l - w) / 2.0,
                Allinea::Destra => l - w,
            };
            if !riga.is_empty() {
                b.ops.push(Op::Testo {
                    x,
                    y: b.altezza + stile.dim,
                    dim: stile.dim,
                    grassetto: stile.grassetto,
                    colore: stile.colore,
                    testo: riga,
                });
            }
            b.altezza += interlinea(stile.dim);
        }
        b
    }

    /// Righe di testo una sotto l'altra, saltando quelle vuote.
    fn elenco(&self, righe: &[String], stile: Stile, l: f32) -> Blocco {
        let mut b = Blocco::default();
        for r in righe.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
            let p = self.paragrafo(r, stile, l, Allinea::Sinistra);
            let a = p.altezza;
            b.incolla(p, 0.0, b.altezza);
            b.altezza += a;
        }
        b
    }
}

#[derive(Clone, Copy)]
struct Colonna {
    larghezza: f32,
    allinea: Allinea,
}

const fn col(larghezza: f32, allinea: Allinea) -> Colonna {
    Colonna { larghezza, allinea }
}

/// Una riga di tabella: celle con testo a capo, filetto in basso.
fn riga_tabella(m: &Misura, colonne: &[Colonna], valori: &[&str], stile: Stile, intestazione: bool) -> Blocco {
    let larghezza: f32 = colonne.iter().map(|c| c.larghezza).sum();
    let mut celle = Blocco::default();
    let mut x = 0.0;
    let mut alta = 0.0f32;
    for (c, v) in colonne.iter().zip(valori) {
        let p = m.paragrafo(v, stile, c.larghezza - 2.0 * PAD, c.allinea);
        alta = alta.max(p.altezza);
        celle.incolla(p, x + PAD, PAD);
        x += c.larghezza;
    }
    let mut b = Blocco {
        altezza: alta + 2.0 * PAD,
        ..Default::default()
    };
    if intestazione {
        b.ops.push(Op::Riempi {
            x: 0.0,
            y: 0.0,
            l: larghezza,
            a: b.altezza,
            colore: SFONDO_INTESTAZIONE,
        });
    }
    b.ops.push(Op::Linea {
        x1: 0.0,
        y1: b.altezza,
        x2: larghezza,
        y2: b.altezza,
        spessore: if intestazione { 0.8 } else { 0.5 },
        colore: if intestazione { BORDO } else { RIGA },
    });
    b.ops.extend(celle.ops);
    b
}

/// Tabella intera (per i blocchi piccoli che non si dividono tra pagine).
fn tabella(m: &Misura, colonne: &[Colonna], intestazione: &[&str], righe: &[Vec<&str>]) -> Blocco {
    let mut b = Blocco::default();
    for (i, r) in std::iter::once(intestazione)
        .chain(righe.iter().map(|r| r.as_slice()))
        .enumerate()
    {
        let stile = if i == 0 { GRASSETTO } else { NORMALE };
        let riga = riga_tabella(m, colonne, r, stile, i == 0);
        let a = riga.altezza;
        b.incolla(riga, 0.0, b.altezza);
        b.altezza += a;
    }
    b
}

struct Impaginatore {
    pagine: Vec<Vec<Op>>,
    y: f32,
}

impl Impaginatore {
    fn new() -> Self {
        Impaginatore {
            pagine: vec![Vec::new()],
            y: MARGINE,
        }
    }

    fn nuova_pagina(&mut self) {
        self.pagine.push(Vec::new());
        self.y = MARGINE;
    }

    /// Il blocco entra nello spazio rimasto in questa pagina?
    fn entra(&self, altezza: f32) -> bool {
        self.y + altezza <= FONDO
    }

    /// Aggiunge il blocco sotto il contenuto attuale. Se non c'è spazio va a pagina nuova;
    /// se non entrerebbe nemmeno in una pagina vuota, parte da qui e prosegue nelle pagine
    /// successive (ogni elemento va nella pagina in cui cade il suo bordo inferiore).
    fn aggiungi(&mut self, b: Blocco) {
        if !self.entra(b.altezza) && b.altezza <= PAGINA_UTILE {
            self.nuova_pagina();
        }
        self.prosegui(b);
    }

    /// Aggiunge il blocco a partire da qui, senza saltare a pagina nuova: quello che non
    /// entra prosegue nelle pagine successive.
    fn prosegui(&mut self, b: Blocco) {
        let inizio = self.pagine.len() - 1;
        // tagli[k]: dove finisce, nelle coordinate del blocco, la k-esima pagina occupata
        let mut tagli = vec![FONDO - self.y];
        while *tagli.last().unwrap() < b.altezza {
            tagli.push(tagli.last().unwrap() + PAGINA_UTILE);
        }
        let y0 = self.y;
        for mut op in b.ops {
            let k = tagli
                .iter()
                .position(|t| op.fondo() <= *t + 0.01)
                .unwrap_or(tagli.len() - 1);
            let dy = if k == 0 { y0 } else { MARGINE - tagli[k - 1] };
            op.sposta(MARGINE, dy);
            while self.pagine.len() <= inizio + k {
                self.pagine.push(Vec::new());
            }
            self.pagine[inizio + k].push(op);
        }
        while self.pagine.len() < inizio + tagli.len() {
            self.pagine.push(Vec::new());
        }
        let k = tagli.len() - 1;
        self.y = if k == 0 {
            y0 + b.altezza
        } else {
            MARGINE + b.altezza - tagli[k - 1]
        };
    }

    fn spazio(&mut self, a: f32) {
        self.y += a;
    }
}

fn testo(x: f32, y: f32, stile: Stile, t: impl Into<String>) -> Op {
    Op::Testo {
        x,
        y,
        dim: stile.dim,
        grassetto: stile.grassetto,
        colore: stile.colore,
        testo: t.into(),
    }
}

/// Dispone il documento nelle pagine: restituisce le operazioni di disegno di ciascuna.
fn impagina(s: &Stampa, m: &Misura) -> Vec<Vec<Op>> {
    let mut imp = Impaginatore::new();

    // intestazione: azienda a sinistra, cliente nel riquadro a destra
    let larghezza_cliente = 230.0;
    let larghezza_azienda = UTILE - larghezza_cliente - 20.0;
    let mut az = m.paragrafo(
        &s.azienda_nome,
        Stile {
            dim: 13.0,
            grassetto: true,
            colore: BLU,
        },
        larghezza_azienda,
        Allinea::Sinistra,
    );
    let dati_az = m.elenco(&s.azienda, NORMALE, larghezza_azienda);
    let a = az.altezza;
    az.altezza += dati_az.altezza;
    az.incolla(dati_az, 0.0, a);

    let interno = larghezza_cliente - 20.0;
    let mut cl = m.paragrafo("Spett.le", PICCOLO, interno, Allinea::Sinistra);
    for (testi, stile) in [
        (std::slice::from_ref(&s.cliente_nome), Stile { dim: 10.0, ..GRASSETTO }),
        (s.cliente.as_slice(), NORMALE),
    ] {
        let b = m.elenco(testi, stile, interno);
        let a = cl.altezza;
        cl.altezza += b.altezza;
        cl.incolla(b, 0.0, a);
    }
    let mut testata = Blocco::default();
    let alt_riquadro = cl.altezza + 16.0;
    let alt_azienda = az.altezza;
    testata.incolla(az, 0.0, 0.0);
    let x_cl = UTILE - larghezza_cliente;
    testata.ops.push(Op::Cornice {
        x: x_cl,
        y: 0.0,
        l: larghezza_cliente,
        a: alt_riquadro,
        colore: BORDO,
    });
    testata.incolla(cl, x_cl + 10.0, 8.0);
    testata.altezza = alt_riquadro.max(alt_azienda);
    imp.aggiungi(testata);

    if !s.destinazione.is_empty() {
        imp.spazio(8.0);
        let mut dest = m.paragrafo("Destinazione merce", GRASSETTO, UTILE, Allinea::Sinistra);
        let righe = m.elenco(&s.destinazione, NORMALE, UTILE);
        let a = dest.altezza;
        dest.altezza += righe.altezza;
        dest.incolla(righe, 0.0, a);
        imp.aggiungi(dest);
    }

    imp.spazio(14.0);
    imp.aggiungi(m.paragrafo(
        &s.titolo,
        Stile {
            dim: 14.0,
            grassetto: true,
            colore: BLU,
        },
        UTILE,
        Allinea::Sinistra,
    ));
    imp.spazio(4.0);

    // consegna e riferimenti: etichetta in grassetto seguita dal testo
    let mut riferimenti: Vec<(String, &str)> = Vec::new();
    if let Some(c) = &s.consegna {
        riferimenti.push(("Consegna prevista:".into(), c));
    }
    for r in &s.riferimenti {
        riferimenti.push((r.etichetta.clone(), &r.testo));
    }
    for (etichetta, t) in riferimenti {
        let w = m.larghezza(&etichetta, GRASSETTO) + 4.0;
        let mut b = m.paragrafo(t, NORMALE, UTILE - w, Allinea::Sinistra);
        for op in &mut b.ops {
            op.sposta(w, 0.0);
        }
        b.ops.push(testo(0.0, DIM, GRASSETTO, etichetta));
        b.altezza = b.altezza.max(interlinea(DIM));
        imp.aggiungi(b);
    }

    if !s.trasporto.is_empty() {
        imp.spazio(6.0);
        let colonne = [col(UTILE / 6.0, Allinea::Sinistra); 6];
        let intestazione: Vec<&str> = s.trasporto.iter().map(|(k, _)| k.as_str()).collect();
        let valori: Vec<&str> = s.trasporto.iter().map(|(_, v)| v.as_str()).collect();
        imp.aggiungi(tabella(m, &colonne, &intestazione, &[valori]));
    }

    // righe del documento: possono continuare su più pagine, con l'intestazione ripetuta
    imp.spazio(8.0);
    let colonne = [
        col(58.0, Allinea::Sinistra),
        col(0.0, Allinea::Sinistra), // descrizione: lo spazio che resta
        col(42.0, Allinea::Destra),
        col(30.0, Allinea::Sinistra),
        col(62.0, Allinea::Destra),
        col(44.0, Allinea::Destra),
        col(64.0, Allinea::Destra),
        col(30.0, Allinea::Centro),
    ];
    let mut colonne = colonne;
    colonne[1].larghezza = UTILE - colonne.iter().map(|c| c.larghezza).sum::<f32>();
    let unite = [
        colonne[0],
        col(colonne[1..].iter().map(|c| c.larghezza).sum(), Allinea::Sinistra),
    ];
    let intestazione = [
        "Codice",
        "Descrizione",
        "Q.tà",
        "U.m.",
        s.intestazione_prezzo.as_str(),
        "Sconti",
        "Importo",
        "Iva",
    ];
    let testata_righe = || riga_tabella(m, &colonne, &intestazione, GRASSETTO, true);
    let prima = testata_righe();
    // spazio per le righe in una pagina nuova, che comincia con l'intestazione
    let utile_righe = PAGINA_UTILE - prima.altezza;
    let righe: Vec<Blocco> = s
        .righe
        .iter()
        .map(|r| match r {
            RigaStampa::Descrittiva { codice, descrizione } => {
                riga_tabella(m, &unite, &[codice, descrizione], NORMALE, false)
            }
            RigaStampa::Articolo {
                codice,
                descrizione,
                qta,
                udm,
                prezzo,
                sconti,
                importo,
                iva,
            } => riga_tabella(
                m,
                &colonne,
                &[codice, descrizione, qta, udm, prezzo, sconti, importo, iva],
                NORMALE,
                false,
            ),
        })
        .collect();
    // l'intestazione non si divide tra due pagine e non resta da sola in fondo alla pagina
    let prima_riga = righe.first().map(|r| r.altezza).unwrap_or(0.0);
    if !imp.entra(prima.altezza) || (!imp.entra(prima.altezza + prima_riga) && prima_riga <= utile_righe) {
        imp.nuova_pagina();
    }
    imp.prosegui(prima);
    for r in righe {
        // una riga che non entra nemmeno in una pagina nuova sotto l'intestazione prosegue
        // da qui, così l'intestazione non resta mai da sola
        if !imp.entra(r.altezza) && r.altezza <= utile_righe {
            imp.nuova_pagina();
            imp.prosegui(testata_righe());
        }
        imp.prosegui(r);
    }

    // piede: riepilogo Iva e pagamento a sinistra, totali a destra
    imp.spazio(12.0);
    let l_col = (UTILE - 24.0) / 2.0;
    let mut sinistra = Blocco::default();
    let accoda = |dest: &mut Blocco, b: Blocco, spazio: f32| {
        let a = dest.altezza + spazio;
        dest.altezza = a + b.altezza;
        dest.incolla(b, 0.0, a);
    };
    if !s.riepilogo_iva.is_empty() {
        let righe: Vec<Vec<&str>> = s
            .riepilogo_iva
            .iter()
            .map(|r| {
                vec![
                    r.cod_iva.as_str(),
                    r.descrizione.as_str(),
                    r.imponibile.as_str(),
                    r.imposta.as_str(),
                ]
            })
            .collect();
        let colonne = [
            col(34.0, Allinea::Sinistra),
            col(l_col - 34.0 - 66.0 - 58.0, Allinea::Sinistra),
            col(66.0, Allinea::Destra),
            col(58.0, Allinea::Destra),
        ];
        accoda(
            &mut sinistra,
            tabella(m, &colonne, &["Iva", "Descrizione", "Imponibile", "Imposta"], &righe),
            0.0,
        );
    }
    if !s.pagamento.trim().is_empty() {
        let w = m.larghezza("Pagamento:", GRASSETTO) + 4.0;
        let mut b = m.paragrafo(&s.pagamento, NORMALE, l_col - w, Allinea::Sinistra);
        for op in &mut b.ops {
            op.sposta(w, 0.0);
        }
        b.ops.push(testo(0.0, DIM, GRASSETTO, "Pagamento:"));
        accoda(&mut sinistra, b, 8.0);
    }
    if !s.scadenze.is_empty() {
        let righe: Vec<Vec<&str>> = s.scadenze.iter().map(|(d, i)| vec![d.as_str(), i.as_str()]).collect();
        let colonne = [col(l_col - 90.0, Allinea::Sinistra), col(90.0, Allinea::Destra)];
        accoda(
            &mut sinistra,
            tabella(m, &colonne, &["Scadenza", "Importo"], &righe),
            6.0,
        );
    }
    if !s.iban.trim().is_empty() {
        accoda(
            &mut sinistra,
            m.paragrafo(&format!("IBAN: {}", s.iban), NORMALE, l_col, Allinea::Sinistra),
            8.0,
        );
    }

    let mut destra = Blocco::default();
    let colonne_tot = [col(l_col - 100.0, Allinea::Sinistra), col(100.0, Allinea::Destra)];
    for v in &s.totali {
        let stile = if v.evidenziato {
            Stile { dim: 10.5, ..GRASSETTO }
        } else {
            NORMALE
        };
        let mut r = riga_tabella(m, &colonne_tot, &[&v.etichetta, &v.importo], stile, false);
        if v.evidenziato {
            r.ops.push(Op::Linea {
                x1: 0.0,
                y1: 0.0,
                x2: l_col,
                y2: 0.0,
                spessore: 1.5,
                colore: BLU,
            });
        }
        accoda(&mut destra, r, 0.0);
    }
    if let Some(n) = &s.nota_bollo {
        accoda(&mut destra, m.paragrafo(n, PICCOLO, l_col, Allinea::Sinistra), 6.0);
    }

    let mut piede = Blocco {
        altezza: sinistra.altezza.max(destra.altezza),
        ..Default::default()
    };
    piede.incolla(sinistra, 0.0, 0.0);
    piede.incolla(destra, l_col + 24.0, 0.0);
    imp.aggiungi(piede);

    // note: riga per riga, così possono proseguire nella pagina dopo
    if !s.note.trim().is_empty() {
        imp.spazio(10.0);
        for riga in m.a_capo(s.note.trim_end(), NORMALE, UTILE) {
            imp.aggiungi(m.paragrafo(&riga, NORMALE, UTILE, Allinea::Sinistra));
        }
    }

    // piè di pagina con titolo e numero di pagina
    let totale = imp.pagine.len();
    for (i, pagina) in imp.pagine.iter_mut().enumerate() {
        let y = ALTEZZA - MARGINE + 4.0;
        pagina.push(Op::Linea {
            x1: MARGINE,
            y1: y - DIM_PICCOLA - 4.0,
            x2: LARGHEZZA - MARGINE,
            y2: y - DIM_PICCOLA - 4.0,
            spessore: 0.5,
            colore: RIGA,
        });
        let n = format!("Pagina {} di {}", i + 1, totale);
        let w = m.larghezza(&n, PICCOLO);
        // il titolo (intero nel corpo) qui si accorcia per non coprire il numero di pagina
        let titolo = m.accorcia(&s.titolo, PICCOLO, UTILE - w - 12.0);
        pagina.push(testo(MARGINE, y, PICCOLO, titolo));
        pagina.push(testo(LARGHEZZA - MARGINE - w, y, PICCOLO, n));
    }
    imp.pagine
}

fn colore(c: Colore) -> krilla::paint::Paint {
    rgb::Color::new(c.0, c.1, c.2).into()
}

/// Crea il PDF del documento.
pub fn documento_pdf(s: &Stampa) -> Result<Vec<u8>, String> {
    let m = Misura::new();
    let pagine = impagina(s, &m);
    let normale = Font::new(CANTARELL.into(), 0).ok_or("font Cantarell non valido")?;
    let grassetto = Font::new(CANTARELL_GRASSETTO.into(), 0).ok_or("font Cantarell grassetto non valido")?;
    let mut doc = Document::new();
    doc.set_metadata(
        Metadata::new()
            .title(s.titolo.clone())
            .language("it".into())
            .creator("Fattura RS".into()),
    );
    for ops in pagine {
        let mut pagina = doc.start_page_with(PageSettings::from_wh(LARGHEZZA, ALTEZZA).unwrap());
        let mut sup = pagina.surface();
        for op in ops {
            match op {
                Op::Testo {
                    x,
                    y,
                    dim,
                    grassetto: g,
                    colore: c,
                    testo,
                } => {
                    sup.set_stroke(None);
                    sup.set_fill(Some(Fill {
                        paint: colore(c),
                        ..Default::default()
                    }));
                    let font = if g { grassetto.clone() } else { normale.clone() };
                    sup.draw_text(Point::from_xy(x, y), font, dim, &testo, false, TextDirection::Auto);
                }
                Op::Riempi { x, y, l, a, colore: c } => {
                    let Some(r) = Rect::from_xywh(x, y, l, a) else { continue };
                    let mut pb = PathBuilder::new();
                    pb.push_rect(r);
                    let Some(path) = pb.finish() else { continue };
                    sup.set_stroke(None);
                    sup.set_fill(Some(Fill {
                        paint: colore(c),
                        ..Default::default()
                    }));
                    sup.draw_path(&path);
                }
                Op::Cornice { x, y, l, a, colore: c } => {
                    let Some(r) = Rect::from_xywh(x, y, l, a) else { continue };
                    let mut pb = PathBuilder::new();
                    pb.push_rect(r);
                    let Some(path) = pb.finish() else { continue };
                    sup.set_fill(None);
                    sup.set_stroke(Some(Stroke {
                        paint: colore(c),
                        width: 0.8,
                        ..Default::default()
                    }));
                    sup.draw_path(&path);
                }
                Op::Linea {
                    x1,
                    y1,
                    x2,
                    y2,
                    spessore,
                    colore: c,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x1, y1);
                    pb.line_to(x2, y2);
                    let Some(path) = pb.finish() else { continue };
                    sup.set_fill(None);
                    sup.set_stroke(Some(Stroke {
                        paint: colore(c),
                        width: spessore,
                        ..Default::default()
                    }));
                    sup.draw_path(&path);
                }
            }
        }
        sup.finish();
        pagina.finish();
    }
    doc.finish()
        .map_err(|e| format!("errore nella creazione del PDF: {e:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use fattura_core::stampa::documento_stampa;
    use fattura_core::TipoDoc;

    fn esempio() -> (fattura_core::Archivio, fattura_core::Documento) {
        let oggi = NaiveDate::from_ymd_opt(2026, 11, 21).unwrap();
        let a = fattura_core::esempio::archivio_esempio(oggi);
        let d = a.documenti.iter().find(|d| d.tipo == TipoDoc::I).unwrap().clone();
        (a, d)
    }

    fn testi(pagine: &[Vec<Op>]) -> Vec<&str> {
        pagine
            .iter()
            .flatten()
            .filter_map(|op| match op {
                Op::Testo { testo, .. } => Some(testo.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn tutti_i_documenti_d_esempio_diventano_pdf() {
        let (a, _) = esempio();
        for d in &a.documenti {
            let pdf = documento_pdf(&documento_stampa(&a, d)).unwrap();
            assert!(pdf.starts_with(b"%PDF-"), "{}", d.titolo());
        }
    }

    #[test]
    fn una_pagina_con_totale_e_numero_pagina() {
        let (a, d) = esempio();
        let s = documento_stampa(&a, &d);
        let pagine = impagina(&s, &Misura::new());
        assert_eq!(pagine.len(), 1);
        let t = testi(&pagine);
        assert!(t.contains(&"Totale documento"));
        assert!(t.contains(&s.totali[2].importo.as_str()));
        assert!(t.contains(&"Pagina 1 di 1"));
    }

    #[test]
    fn molte_righe_vanno_su_piu_pagine_con_intestazione_ripetuta() {
        let (a, mut d) = esempio();
        let riga = d.righe[0].clone();
        d.righe = vec![riga; 120];
        let pagine = impagina(&documento_stampa(&a, &d), &Misura::new());
        assert!(pagine.len() >= 3, "pagine: {}", pagine.len());
        for p in &pagine {
            // nulla esce dal fondo della pagina
            for op in p {
                if let Op::Testo { y, .. } = op {
                    assert!(*y <= ALTEZZA - MARGINE + 4.0);
                }
            }
        }
        let intestazioni = testi(&pagine).iter().filter(|t| **t == "Descrizione").count();
        // una per pagina di righe, più quella del riepilogo Iva
        assert!(intestazioni >= pagine.len());
        assert!(testi(&pagine).contains(&format!("Pagina {0} di {0}", pagine.len()).as_str()));
    }

    #[test]
    fn riga_piu_alta_di_una_pagina_prosegue_senza_uscire_dal_foglio() {
        let (a, mut d) = esempio();
        d.righe[0].descrizione = "parola ".repeat(3000);
        let mut molte_scadenze = d.scadenze[0].clone();
        molte_scadenze.importo = 1.0;
        d.scadenze = vec![molte_scadenze; 90];
        let pagine = impagina(&documento_stampa(&a, &d), &Misura::new());
        assert!(pagine.len() >= 4, "pagine: {}", pagine.len());
        for (i, p) in pagine.iter().enumerate() {
            assert!(!p.is_empty());
            for op in p {
                let fondo = op.fondo();
                // tutto dentro l'area utile, tranne il piè di pagina
                assert!(fondo <= ALTEZZA - MARGINE + 4.0, "pagina {i}: {op:?}");
                if let Op::Testo { y, testo, .. } = op {
                    assert!(*y >= MARGINE, "pagina {i}: {testo}");
                    if *y > FONDO + 0.01 {
                        assert!(testo.starts_with("Pagina") || testo == &d.titolo(), "{testo}");
                    }
                }
            }
        }
        let t = testi(&pagine);
        assert!(t.contains(&"Totale documento"));
        assert!(t.contains(&"IBAN: IT60 X054 2811 1010 0000 0123 456"));
    }

    #[test]
    fn titolo_lungo_nel_pie_di_pagina_non_copre_il_numero() {
        let (a, mut d) = esempio();
        d.sezionale = "/".to_string() + &"SEZIONALE".repeat(20);
        let s = documento_stampa(&a, &d);
        let m = Misura::new();
        let pagine = impagina(&s, &m);
        let pie: Vec<_> = pagine[0]
            .iter()
            .filter_map(|op| match op {
                Op::Testo { x, y, testo, .. } if *y > FONDO => Some((*x, testo.as_str())),
                _ => None,
            })
            .collect();
        let (x_tit, tit) = pie.iter().find(|(_, t)| !t.starts_with("Pagina")).unwrap();
        let (x_num, _) = pie.iter().find(|(_, t)| t.starts_with("Pagina")).unwrap();
        assert!(tit.ends_with('…'), "{tit}");
        assert!(x_tit + m.larghezza(tit, PICCOLO) < *x_num);
        // nel corpo il titolo resta intero (a capo)
        assert!(testi(&pagine).concat().contains(&"SEZIONALE".repeat(3)));
    }

    #[test]
    fn riga_alta_quasi_una_pagina_non_lascia_l_intestazione_da_sola() {
        let (a, mut d) = esempio();
        let m = Misura::new();
        // descrizioni sempre più lunghe, fino a passare per le righe che entrano in una
        // pagina solo senza intestazione
        let mut n = 1;
        let alta = loop {
            d.righe[0].descrizione = "parola ".repeat(n * 3);
            let pagine = impagina(&documento_stampa(&a, &d), &m);
            // sotto ogni intestazione delle righe, nella stessa pagina, c'è contenuto
            for (i, p) in pagine.iter().enumerate() {
                for op in p {
                    let Op::Testo { y: y_int, testo, .. } = op else {
                        continue;
                    };
                    if testo != "Q.tà" {
                        continue;
                    }
                    assert!(
                        p.iter()
                            .any(|op| matches!(op, Op::Testo { y, .. } if *y > y_int + 1.0 && *y <= FONDO)),
                        "n={n}: intestazione da sola a pagina {i}"
                    );
                }
            }
            // si prosegue finché la riga non supera una pagina intera
            if pagine.len() >= 4 {
                break n;
            }
            n += 1;
        };
        assert!(alta > 1);
    }

    #[test]
    fn intestazione_delle_righe_non_si_divide_tra_due_pagine() {
        let (a, mut d) = esempio();
        // prima riga più alta di una pagina: l'intestazione parte da dove capita
        d.righe[0].descrizione = "parola ".repeat(600);
        let base = documento_stampa(&a, &d);
        let m = Misura::new();
        // righe in più nell'intestazione (13 pt) e nella destinazione (9 pt) spostano
        // l'intestazione delle righe verso il fondo della pagina, a passi diversi
        for n in 0..3 * 64 {
            let mut s = base.clone();
            s.azienda_nome += &"\nazienda".repeat(n / 64);
            s.destinazione.extend((0..n % 64).map(|i| format!("riga {i}")));
            let pagine = impagina(&s, &m);
            let mut trovate = 0;
            for (i, p) in pagine.iter().enumerate() {
                for op in p {
                    let Op::Testo { y: y_t, testo, .. } = op else {
                        continue;
                    };
                    if testo != "Q.tà" {
                        continue;
                    }
                    trovate += 1;
                    // lo sfondo dell'intestazione è nella stessa pagina, attorno al testo
                    assert!(
                        p.iter().any(|op| matches!(op,
                            Op::Riempi { y, a, colore, .. }
                                if *colore == SFONDO_INTESTAZIONE && *y < *y_t && *y_t <= y + a)),
                        "n={n}: intestazione divisa a pagina {i}"
                    );
                }
            }
            assert!(trovate >= 1, "n={n}");
        }
    }

    #[test]
    fn a_capo_rispetta_la_larghezza() {
        let m = Misura::new();
        let lungo = "Descrizione molto lunga di un articolo con tante parole e un codiceattaccatolunghissimosenzaspazi";
        let righe = m.a_capo(lungo, NORMALE, 120.0);
        assert!(righe.len() > 2);
        for r in &righe {
            assert!(m.larghezza(r, NORMALE) <= 120.0, "{r}");
        }
        assert_eq!(righe.join(" ").replace(' ', ""), lungo.replace(' ', ""));
        assert_eq!(m.a_capo("a\nb", NORMALE, 100.0), ["a", "b"]);
    }

    #[test]
    fn caratteri_italiani_ed_euro_hanno_un_glifo() {
        let m = Misura::new();
        for f in [&m.normale, &m.grassetto] {
            for c in "€àèéìòùÀÈÉÌÒÙ'°".chars() {
                assert!(f.glyph_index(c).is_some(), "manca {c}");
            }
        }
    }
}
