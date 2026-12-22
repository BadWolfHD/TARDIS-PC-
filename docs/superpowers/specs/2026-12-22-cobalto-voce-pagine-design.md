# Cobalto parla anche nelle pagine — e il tutorial si anima

**Perché.** La Home dice «una cosa, un pulsante». Le pagine interne invece aprono ancora con titolo,
sottotitolo e schede impilate: lì Cobalto smette di essere «tre passi avanti». L'utente ha chiesto di
applicare la proposta (pagine più usate + momento del risultato) e di rendere il tutorial più animato.

**Vincoli (dal redesign, ancora validi).** Solo interfaccia: niente modifiche a logica, backend, API,
dati. Nessuna funzione tolta, nessun dato finto, nessun pulsante decorativo. Animazioni solo con
transform/opacity, spente con «Sobrie» e con «riduci movimento».

## Approcci
1. **Una voce per pagina, in testa (scelto).** Un componente `PageVoice` prende il posto
   dell'intestazione: nome della pagina in piccolo, una frase di Cobalto scritta dai dati veri, al più
   un pulsante che fa una cosa vera. Le frasi stanno in funzioni pure testate.
2. Rifare le pagine da zero come la Home: più impatto ma tocca molto codice di pagina e rischia di
   perdere funzioni.
3. Solo un banner informativo sopra le pagine attuali: poco lavoro, ma aggiunge testo invece di toglierlo.

## Cosa cambia
- **Prestazioni di gioco**: registrando → «Sto misurando X.» + Termina; con partite → «Ultima partita: X,
  N FPS medi.» + Apri l'ultima; senza → «Misura una partita: ti dico cosa la rallenta.» + porta al modulo.
- **Ottimizzazione**: «Ho N cose da migliorare.» + «Mostrami il primo» (scorre e illumina la prima
  scheda applicabile); niente → «Non c'è niente da ottimizzare.»
- **Monitoraggio**: «Tutto tranquillo.» con CPU/RAM/temperatura nella riga sotto; CPU o scheda video
  oltre la soglia alta del modello → «La CPU scalda: 88 °C.»; CPU ≥ 85% o RAM ≥ 90% → frase + «Chi la
  usa?» (scorre ai programmi). Rete, dischi, minimi/massimi e sensori piegati sotto «Altri grafici e sensori».
- **Pulizia** (Archiviazione → Pulizia profonda e pulizia del singolo gioco): «Posso liberare circa X.»
  + «Pulisci» (apre la stessa conferma di sempre).
- **Momento del risultato**: dopo una pulizia o un intervento riuscito, un segno di spunta che si
  disegna con scintille e il numero che sale («Ho liberato 2,3 GB»).
- **Tutorial**: scintille attorno al cristallo nel saluto; sfondo con luci che si muovono piano; le scene
  escono scivolando prima che entri la successiva; durante il controllo un anello attorno al cristallo
  si riempie passo dopo passo; nel voto gli anelli si riempiono uno dopo l'altro coi numeri che salgono
  e un'onda dietro; nel giro del menu un impulso sulla voce illuminata; «Andiamo» chiude con uno zoom
  verso l'app.

## Lasciato a chi costruisce
Testi esatti entro le regole sopra; soglie oltre a quelle dette; ordine e durata delle animazioni.
