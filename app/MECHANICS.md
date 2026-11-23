# Regole di calcolo

Specifica delle regole di dominio implementate in `fattura-core`. I punti segnati **stimato**
non sono ancora verificati con casi reali.

## Dati principali

Anagrafiche (clienti/fornitori), articoli, documenti (testata, righe, riepilogo Iva, scadenze),
codici Iva, pagamenti, prima nota, movimenti di magazzino, tipi documento, dati azienda.
Ogni riga ha quantità, prezzo netto, sconti (testo), codice Iva, flag ritenuta ed eventuale Iva forzata.
Gli articoli hanno 3 listini. I pagamenti hanno fino a 8 rate (giorni, percentuale, fine mese).

## Tipi di documento

| Cod | Nome | Gruppo numerazione | Magazzino | Includibile in | Tipo SDI |
|---|---|---|---|---|---|
| Q | Preventivo | Q | – | C,G,A,L,D,B,R,F,I,P | – |
| C | Ordine cliente | C | Impegno | G,A,L,D,B,R,F,I,P | – |
| G | Rapporto di intervento | G | Scarico | L,D,B,R,F,I,P | – |
| D | Documento di trasporto | D | Scarico | R,I,P | – |
| L | Fattura pro-forma | L | Impegno | D,F,I,P | – |
| A | Avviso di parcella | A | Impegno | F,I,P | – |
| I | Fattura | I | Scarico | N | TD01 |
| F | Fattura accompagnatoria | I | Scarico | N | TD01 |
| P | Parcella | I | Scarico | N | TD06 (*) |
| N | Nota d'accredito | I | Scarico (segno −) | – | TD04 |
| O | Nota d'addebito | I | Scarico | – | TD05 |
| M | Autofattura | I | – | – | scelto dall'utente |
| B | Vendita al banco | B | Scarico | I,P | – |
| R | Ricevuta fiscale | R | Scarico | I,P | – |
| E | Ordine fornitore | E | In arrivo | H | – |
| H | Arrivo merce fornitore | H | Carico | – | – |
| U | Reg. fattura fornitore | U | – | – | – |
| V | Reg. nota d'accredito fornitore | U | – | – | – |

- Fatture, accompagnatorie e parcelle sono includibili solo in una nota d'accredito.
- Note d'accredito, note d'addebito e note d'accredito fornitore sono note di variazione.
- Il gruppo di numerazione coincide con il gruppo del tipo documento.

(*) TD06 per la parcella: **stimato**.
Le spese fuori campo Iva come tipo documento a parte non sono gestite.

## Sconti di riga

- Testo come `10+5+7%`: si tolgono spazi e `%`, la virgola diventa punto, `+-` diventa `-`.
- Fattore = 1; per ogni termine separato da `+`: fattore × (1 − termine / 100).
- Fattore = 1 → campo vuoto; altrimenti il testo viene riscritto con `%` finale.
- Errore: "Sconto non valido; esempi di sconti validi: "10%", "10+5+7%"". Gli sconti negativi non sono supportati.

## Importo di riga

Importo netto di riga = quantità × prezzo netto × fattore sconti, arrotondato a 2 decimali.
L'arrotondamento a 2 decimali per riga è **stimato** (gli importi interni sono a 4 decimali).
Anche l'importo d'acquisto di riga (prezzo d'acquisto × quantità) è arrotondato riga per riga a 2 decimali.

## Riepilogo Iva e totali

- Il riepilogo si ricalcola da zero: somma degli importi netti di riga (+ eventuale contributo ambientale)
  raggruppata per codice Iva, ordinata per aliquota decrescente e poi per codice.
- L'imposta si calcola sul totale di ciascun codice Iva (non riga per riga): imposta = round2(imponibile × aliquota / 100).
- Le righe con Iva forzata usano l'Iva indicata a mano (somma delle Iva forzate).
- Le spese di testata (importo e codice Iva) entrano nel riepilogo come una riga.
- Cassa previdenziale: importo = imponibile × percentuale cassa; prende il codice Iva
  del primo gruppo ordinato per aliquota decrescente, poi |imponibile| decrescente, poi codice.
- Ritenuta: base = somma delle righe soggette a ritenuta.
  Ritenuta = base × % ritenuta.
- Iva non dovuta = somma delle imposte dei codici split payment e acquisti in reverse charge:
  resta nel totale documento ma non si paga alla controparte (verificato su archivio Easyfatt reale:
  `TotIvaNonDovuta`, scadenze sul solo imponibile).
- Netto a pagare = totale documento − ritenuta − Iva non dovuta. Le scadenze si calcolano sul netto a pagare.
- Iva detraibile per codice = round2(imposta × (100 − % indetraibile) / 100); totale = somma per codice.
  Non cambia totale né netto a pagare. Arrotondamento per codice Iva: **stimato**.
- Percentuale ritenuta predefinita 20% e base al 100%: **stimate**.

## Prezzi Iva inclusa

Un documento può avere i prezzi Iva inclusa (`prezzi_ivati`): nelle righe si scrive il prezzo ivato.
Regole verificate su un archivio Easyfatt reale (13.966 documenti, 25.093 righe):

- Importo ivato di riga = round2(quantità × prezzo ivato × fattore sconti): coincide su tutte le righe.
- Si sommano gli importi ivati per codice Iva (le spese di testata sono anch'esse Iva inclusa).
  Totale documento = somma degli importi ivati: coincide su tutti i documenti.
- Scorporo per codice Iva: imponibile = round2(totale ivato × 100 / (100 + aliquota)), Iva = totale ivato − imponibile.
  Easyfatt divide alcuni totali diversamente di 1 centesimo (circa il 10% dei documenti): la sua
  regola non è stata ricostruita con certezza (la più vicina è round2(x − 0,001), che sbaglia sul 4%), quindi
  per i documenti nuovi si usa lo scorporo standard; per quelli importati vale il riepilogo fissato (sotto).
- Il netto di una riga (per la fattura elettronica e i rapporti) è lo scorporo del suo importo ivato;
  la somma dei netti di riga può differire di qualche centesimo dall'imponibile del riepilogo
  (lo SDI tollera fino a 1 euro).
- Il prezzo non in uso resta allineato: netto = ivato / (1 + aliquota) a 4 decimali, e viceversa.
- Un documento creato includendone altri prende la modalità del primo documento incluso.

## Riepilogo Iva fissato

I documenti importati il cui riepilogo ricalcolato non coincide con quello salvato dal programma
d'origine tengono imponibile e imposta per codice Iva del programma d'origine (sono documenti già emessi).
Il riepilogo fissato decade appena cambia qualcosa che entra nel calcolo: righe (quantità, prezzo in uso,
sconti, codice Iva, Iva forzata), spese, cassa previdenziale, modalità prezzi ivati.

## Bollo virtuale

- Messaggi: "Nelle fatture da più di € 77,47 verrà automaticamente proposta l'applicazione del bollo virtuale" e
  "Bollo assolto virtualmente ai sensi dell'art. 6 D.M. 17 giugno 2014". Soglia 77,47 €.
- Importo 2,00 €: **stimato** (valore di legge). Proposto quando gli importi non
  soggetti a Iva (N1 esclusi, N2 fuori campo, N3 non imponibili, N4 esenti, o regime forfettario RF19)
  superano la soglia. Regime del margine (N5) e reverse charge in vendita (N6) non contano.

## Pagamenti e scadenze

- Fino a 8 rate, ciascuna con giorni, percentuale e fine mese. Pagamenti predefiniti:
  Contanti, Bonifico vista fattura, Bonifico 30/60 gg F.M., RIBA 30/60/90 gg F.M., RIBA 30-60 e 30-60-90 gg F.M.
- Categorie: Contanti | Assegno | Riba | Bonifico | Rid | Carta di credito | Altro.
- Data rata = data documento + giorni, a fine mese se richiesto. Per "30/60/90 gg F.M." i multipli di 30
  sono contati come mesi interi: **stimato** (convenzione commerciale).
- Importo rata = netto a pagare × percentuale rata; l'ultima rata assorbe l'arrotondamento: **stimato**.

## Codici Iva

Elenco predefinito uguale a quello di Easyfatt (stessi codici, per l'importazione): imponibili 22/10/5/4
(anche 22d detraibile al 50%, 22d40 al 40%, 22i indetraibile), acquisti in reverse charge (22r, 22r74,
22u/22x, 10u/10x, 4u/4x), split payment (22sp, 10sp, 5sp, 4sp), N1 (X15), N2.1/N2.2 (NS7u, NS7x, FC, FC13,
NS26, NS74, RF), N3.1–N3.5 (N8a, N8b, N41, N71, N9, N8c), N4 (E10, E124, OMG), N5 (N5, RM),
N6.1–N6.7 (R74, R17a, R17s, R17b, R17c, R17t).

Ogni codice ha classe, natura FE, % indetraibile, riferimento normativo e note.
Fattura elettronica: `EsigibilitaIVA` = S per i codici split payment, I per gli altri imponibili.

## Riferimenti fattura elettronica

Ogni documento di vendita può avere riferimenti (ordine d'acquisto, contratto, convenzione, ricezione,
fattura collegata) con numero (obbligatorio, max 20 caratteri), data, CIG, CUP, commessa/convenzione.
Nell'XML vanno dopo `DatiGeneraliDocumento`, nell'ordine dello schema (2.1.2–2.1.6).
Quando un documento viene incluso in un altro, i riferimenti passano al nuovo documento (senza doppioni).

## Ordini

Ordini clienti (C) e fornitori (E) hanno stato (da confermare, confermato, evaso in parte, evaso,
chiuso a mano, annullato) e data di consegna prevista. Inclusi in un altro documento diventano "evaso";
se quel documento viene eliminato tornano "confermato".

## Numerazione

Numero successivo = massimo del gruppo di numerazione nello stesso anno e sezionale + 1.
Fatture, accompagnatorie, parcelle, note d'accredito/addebito e autofatture condividono il gruppo I.

## Importazione da Easyfatt

- Note di credito (N, V): Easyfatt salva quantità e importi negativi, qui diventano positivi
  (il segno è nel tipo documento). Le scadenze vengono dalla prima nota di Easyfatt
  (+ incasso, − pagamento) portate nel verso del documento.
- Righe che in Easyfatt non movimentavano il magazzino (`MovMagazz = 0`) vengono segnate come già movimentate.
  I movimenti di magazzino legati a documenti si ricalcolano; quelli manuali si importano.
  La riga "Tutti" di `TArticoliMagazz` è un totale e viene ignorata.
- Codici Iva: la classe di Easyfatt dà classe e natura (es. `NonImponibile.5` → N3.5, `VendRevCharge.3` → N6.3).
- Non importati (segnalati nel rapporto): listini dal 4° al 9°, ritenute varie (Enasarco), contributo ambientale,
  impegni manuali di magazzino. Gli sconti negativi (maggiorazioni) restano com'erano ma non sono calcolati.

## Magazzino

Giacenza = caricato − scaricato; disponibile = giacenza − impegnato + in arrivo. Un documento incluso
in un altro (es. DDT → fattura differita) mantiene il proprio movimento: le righe ricevute non movimentano
di nuovo. Ordini/pro-forma evasi non impegnano più; nemmeno gli ordini evasi,
chiusi a mano o annullati. Un ordine evaso in parte impegna ancora tutte le quantità: **stimato**
(le quantità evase riga per riga non sono gestite).
