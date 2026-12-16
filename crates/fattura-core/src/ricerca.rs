//! Ricerca testuale senza distinzione tra maiuscole e minuscole.

/// Cerca frammenti consecutivi separati da `*`, che rappresenta zero o più caratteri.
/// Anche senza asterischi la ricerca trova il testo in qualsiasi posizione.
pub fn contiene(testo: &str, ricerca: &str) -> bool {
    if ricerca.is_empty() {
        return true;
    }
    let testo = testo.to_lowercase();
    let ricerca = ricerca.to_lowercase();
    let mut resto = testo.as_str();
    for frammento in ricerca.split('*').filter(|s| !s.is_empty()) {
        let Some(posizione) = resto.find(frammento) else {
            return false;
        };
        resto = &resto[posizione + frammento.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::contiene;

    #[test]
    fn ricerca_con_wildcard() {
        let prodotto = "Biglietti da visita stampa fronte/retro a colori, plastificato opaco, con verniciatura lucida UV solo fronte, 500 pezzi";
        assert!(contiene(prodotto, "bigl*500"));
        assert!(!contiene(prodotto, "500*bigl"));
        assert!(contiene("biglietti500", "biglietti*500"));
        assert!(contiene("È già pronto", "*È**PRONTO*"));
        assert!(!contiene("aaa", "aa*aa"));
    }

    #[test]
    fn ricerca_semplice_invariata() {
        assert!(contiene("Biglietti da visita", "DA VISITA"));
        assert!(!contiene("Biglietti da visita", "bigl visita"));
        assert!(contiene("", ""));
        assert!(contiene("", "***"));
        assert!(!contiene("", "a"));
    }
}
