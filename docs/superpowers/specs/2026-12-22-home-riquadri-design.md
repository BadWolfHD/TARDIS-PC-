# Home: riquadri con dati veri sotto il riquadro principale

**Perché.** Sotto il riquadro blu la Home resta quasi vuota: «Prossima cosa» e «Cosa ho fatto per te» compaiono solo dopo un po'
d'uso, dischi e processi sono stati spostati in «Fammi vedere», e la pagina è larga al massimo 1180 px anche su schermi da 1920.

**Scelto dall'utente: strada A.** Una griglia di riquadri, ognuno con un dato grande e una riga di testo, cliccabile verso la pagina
giusta. Scartate: B (scorciatoie grandi, ripetono il menu) e C (solo pagina più larga, il vuoto resta).

## Riquadri

1. **Il tuo PC** → `#/hardware`: scheda video (la dedicata con più memoria), processore e RAM totale, accorciati; in basso
   sistema e da quanto è acceso.
2. **Dischi** → `#/storage`: fino a 3 volumi fissi con barra di riempimento (arancione sotto il 15 % libero, rosso sotto il 10 %,
   come la scheda già esistente); in basso lo spazio libero totale. Si nasconde se in «Personalizza» i dischi sono spenti.
3. **Giochi** → `#/gaming`: ultima partita registrata con FPS medi e quando; senza FPS lo dice; senza partite, quanti giochi ho
   trovato e come misurare gli FPS; senza niente, l'invito a registrare una partita.
4. **Controllo settimanale** → `#/settings/background`: se attivo, giorno e ora del prossimo e il riepilogo dell'ultimo; se spento,
   lo dice e invita ad attivarlo (funziona solo con Cobalto aperto).

Solo sul PC locale i riquadri 3 e 4; un PC importato mostra 1 e 2. Nessun dato inventato: un valore mancante diventa una frase
che dice cosa fare, mai uno zero.

**Larghezza.** Sopra i 1600 px di finestra pagina, barra in alto e piè di pagina passano da 1180 a 1360 px.

**Vincoli.** Solo interfaccia: nessun comando nuovo del nucleo, si usano `inventory_get`, `games_list`, `session_list`,
`auto_check_get`. Animazioni solo transform/opacity. Logica in `src/lib/homeTiles.ts` con test.
