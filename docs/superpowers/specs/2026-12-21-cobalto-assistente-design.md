# Cobalto «ti parla»: nuova Home, menu più corto, tutorial dal vivo

Data: 21-12-2026 · Stato: da approvare

## Perché

Oggi Cobalto mostra e spiega troppo: 17 voci nel menu, 9 blocchi nella Home, una frase di spiegazione su quasi ogni scheda, un tutorial fatto di schermate da leggere. Chi apre l'app non sa cosa ha davanti e non legge. Cobalto deve stare «3 passi avanti»: fare il lavoro, dire in una frase cosa ha trovato e chiedere solo il sì. Deve essere più animato e piacevole da usare, invogliare a tenerlo e distinguersi dagli altri programmi.

Strada scelta dal titolare: **A «Cobalto ti parla», con gli anelli della B dentro la scheda grande** (bozze del 21-12-2026).

## Obiettivi

- Capire lo stato del PC in un colpo d'occhio, senza leggere paragrafi.
- Una frase e un pulsante principale nella Home: Cobalto propone, la persona dice sì.
- Menu laterale con 5 voci invece di 17, senza perdere nessuna pagina.
- Tutorial che è il primo controllo fatto dal vivo, animato, saltabile.
- Animazioni che accompagnano ciò che succede (controllo, sistemazione, risultato), non decorazioni.

## Non obiettivi

- Nessuna modifica al nucleo (Rust), ai comandi, al database, alle funzioni di sistema.
- Nessuna nuova libreria: React + CSS scritto a mano come oggi.
- Le altre pagine (Monitoraggio, Archiviazione, Ottimizzazione…) in questa fase cambiano solo menu e testi, non struttura (vedi «Fasi»).

## Anti-obiettivi (sarebbe un fallimento anche se funziona)

- Numeri o frasi inventati: ogni anello, contatore e frase viene da una misura vera; se il dato manca si dice «non misurato», mai un valore finto.
- Funzioni sparite: ogni pagina di oggi resta raggiungibile dal menu e dalla ricerca Ctrl+K.
- «Sistema tutto» che cambia cose senza che la persona veda cosa: resta la conferma con l'elenco, il punto di ripristino e la possibilità di annullare, come oggi.
- Animazioni pesanti: solo `transform`/`opacity`; ferme con «Animazioni: calme» e con «Riduci animazioni» di Windows.

## Strade considerate

| Strada | Pro | Contro | Esito |
|---|---|---|---|
| A · Cobalto ti parla | zero da leggere, proattiva | dettagli a un clic | **scelta**, base |
| B · Quattro anelli | colpo d'occhio | sei tu a scegliere dove andare | presa: gli anelli entrano nella A |
| C · Percorso a obiettivi | crea abitudine | rischia di sembrare un gioco | scartata; tiene solo il contatore «questo mese» |

## Come sarà

### Menu laterale (5 voci, a tendina come oggi)

```
Cobalto
[Cerca  Ctrl K]
⌂ Home          ← Diagnosi, Prestazioni di gioco dentro «Fammi vedere» e da Ctrl+K
🎮 Giochi   ▸   Giochi · NVIDIA · Prestazioni di gioco · League of Legends
▣ Il mio PC ▸   Hardware · Monitoraggio · Archiviazione · Aggiornamenti · Nel tempo
✦ Strumenti ▸   Ottimizzazione · Fai spazio · Manutenzione · Controlli di Windows · Report
───────────
⚙ Impostazioni  (dentro: Spiegazioni)
```

- I gruppi partono **chiusi**; si apre da solo solo quello della pagina in cui sei. La scelta resta salvata come oggi.
- «Diagnosi» non sta più nel menu: ci si arriva dalla Home (anello Velocità e «Fammi vedere»), da Ctrl+K e dal link indietro.
- «Spiegazioni» passa dentro Impostazioni e nel pannello «?»; resta in Ctrl+K.
- Nasce il gruppo «Strumenti»: è un raggruppamento dell'interfaccia (la pagina a riquadri «Strumenti» come le altre), nessuna pagina nuova nel nucleo.

### Home

```
┌───────────────────────────────────────────────┬─────────────┐
│ ◆ Cobalto                                     │  ◯ Velocità │
│ Ho trovato 3 cose che rallentano il PC.       │  ◯ Spazio   │
│ (1) 12 programmi all'avvio (2) 18 GB  (3) …   │  ◯ Protez.  │
│ [ Sistema tutto ]  [ Fammi vedere ]           │  ◯ Componenti│
└───────────────────────────────────────────────┴─────────────┘
┌ 🧹 Prossima cosa: pulizia polvere fra 3 giorni ┐ ┌ Questo mese: 2 interventi, 6 GB ┐
Adesso:  CPU 12% · RAM 41% · Scheda video 3% · 48 °C      (una riga, dal vivo)
```

**La frase di Cobalto** (una sola, con effetto «scritta a macchina», poi le pastiglie che entrano una alla volta). Stati, tutti da dati veri della Home di oggi:

1. *Mai controllato* → «Ciao! Controllo il tuo PC?» · pulsante **Controlla il PC** (comportamento di primo avvio già fatto il 21-12).
2. *Controllo in corso* → «Sto guardando…» + i passi reali del controllo che si spuntano.
3. *Ci sono cose da fare* → «Ho trovato N cose che rallentano il PC.» · pastiglie = i primi 3 elementi della lista «Cosa non va» di oggi (problemi misurati, pulizia, interventi sicuri) · pulsante **Sistema tutto** se ci sono interventi sistemabili in blocco (stessa regola di oggi: `bulkEligible`), altrimenti **Mostrami il primo**.
4. *Tutto a posto* → «Il tuo PC sta bene.» · pulsante **Controlla di nuovo**.
5. *Dati insufficienti* → «Mi servono i permessi di amministratore per vedere tutto.» · pulsante che spiega come.

**Sistema tutto** apre la conferma esistente (`FixAll`: elenco, punto di ripristino, annullabile). Durante l'applicazione le pastiglie si spuntano una alla volta con l'esito reale; alla fine la frase diventa «Fatto. N cose sistemate.» e l'anello interessato si aggiorna (il voto si rilegge davvero, come oggi con `afterFix`).

**Fammi vedere** apre un pannello che sale dal basso con tutto quello che oggi è nella Home: lista completa «Cosa non va», «Cosa va bene», misure non disponibili, voto per categoria, link a Diagnosi. Niente viene tolto, solo spostato dietro un clic.

**Anelli** = voti reali delle categorie del controllo salute (`report.categories[].score`):

| Anello | Categoria | Tocco apre |
|---|---|---|
| Velocità | `performance` | Diagnosi |
| Spazio | `storage` | Archiviazione |
| Protezione | `security` (+ «Software e driver» nel pannello) | Controlli di Windows / Aggiornamenti |
| Componenti | `hardware` (+ «Temperature» nel pannello) | Hardware |

Categoria senza voto (misure mancanti) → anello grigio vuoto con «—», mai un numero. Il voto complessivo resta visibile nel pannello «Fammi vedere» e nel Report.

**Prossima cosa** (Cobalto 3 passi avanti): una sola scheda, scelta in quest'ordine fra dati che l'app ha già: promemoria di manutenzione scaduto o in scadenza (`maintenance_get`), disco quasi pieno (dal controllo), aggiornamenti disponibili (pagina Aggiornamenti), riavvio in sospeso. Se non c'è niente, la scheda non compare.

**Questo mese**: interventi applicati nel mese da `optimizer_history` (dato reale); spazio liberato = somma dei `freed_bytes` restituiti dalle pulizie fatte dall'app, salvata dall'interfaccia **da questa versione in poi** (prima non esiste in forma leggibile; si scrive «da quando usi questa versione» finché non è passato un mese). Se entrambi sono zero la scheda non compare.

**Adesso**: una riga con i valori dal vivo; il dettaglio resta in Monitoraggio. I blocchi «Processi più attivi», «Spazio sui dischi», «Cosa fa Cobalto, in tre punti» e la griglia «Il mio PC» escono dalla Home (sono già nelle loro pagine e nel menu). Le preferenze «Sezioni della Home» in Impostazioni restano e decidono cosa compare in «Fammi vedere» e nella riga «Adesso».

### Tutorial

Sostituisce le schermate attuali. Parte al primo avvio; si rivede da Impostazioni.

1. Il cubo si monta, «Ciao, sono Cobalto.» (2–3 s, saltabile).
2. «Do un'occhiata al tuo PC?» → **Controlla** (o «Più tardi»).
3. Controllo **vero**: gli stessi passi di «Controlla il PC», con le righe che si spuntano quando la chiamata finisce davvero.
4. Risultato: l'anello si riempie fino al voto reale, la frase di Cobalto (stessi stati della Home).
5. Giro del menu: luce sulle 4 voci reali della barra laterale, una alla volta, una parola ciascuna.
6. «Andiamo» → Home.

Rivisto da Impostazioni dopo il primo controllo: salta il punto 3 e mostra il voto attuale.

### Testi

Regola per tutta l'app: titolo + al massimo una riga. Le spiegazioni lunghe vanno dietro «?» (già esistente) o in «Fammi vedere». Sottotitoli di pagina ≤ 8 parole.

### Animazioni

- Frase di Cobalto scritta a macchina (≈ 30 ms a carattere), pastiglie in entrata scaglionata, anelli che si riempiono, numeri che contano, spunte che appaiono quando un passo finisce davvero, pannello «Fammi vedere» che sale.
- Cubo di Cobalto che respira piano nella scheda grande (solo con «Animazioni: vivaci»).
- Tutto spento con «calme» e con «Riduci animazioni»: si vede direttamente lo stato finale.

## Fasi

1. **Menu a 5 voci + pagina «Strumenti»** (piccolo, subito visibile).
2. **Nuova Home** (frase, anelli, Sistema tutto, Fammi vedere, Prossima cosa, Questo mese, Adesso).
3. **Nuovo tutorial dal vivo.**
4. **Dieta dei testi** sulle altre pagine, una pagina alla volta.

Dopo ogni fase: typecheck, test, build, schermate scuro/chiaro e larghezze ridotte, prova dei comandi, commit, attesa della versione Windows e invio dei link per scaricarla.

## Lasciato a chi costruisce

- Valori esatti di tempi e curve delle animazioni, entro i limiti sopra.
- Testi delle frasi nei casi rari (es. errore del controllo), stessa voce e lunghezza.
- Disposizione su finestre strette (sotto 1100 px gli anelli vanno sotto la frase, 2×2).

## Scelte fatte da me (da controllare)

- Nomi degli anelli «Protezione» e «Componenti» al posto di «Sicurezza» e «Giochi» della bozza: «Giochi» non ha un voto reale nel controllo, e «Protezione» comprende anche la manutenzione.
- «Diagnosi» e «Spiegazioni» fuori dal menu (raggiungibili come detto sopra).
- Spazio liberato contato solo da questa versione in poi.
