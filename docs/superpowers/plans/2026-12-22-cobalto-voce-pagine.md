# Voce di Cobalto nelle pagine + tutorial animato — piano

> Esecuzione: superpowers:executing-plans (in linea). Spec: `docs/superpowers/specs/2026-12-22-cobalto-voce-pagine-design.md`.

**Global constraints:** solo UI; nessun comando backend nuovo; nessun pulsante senza effetto; animazioni
solo transform/opacity sotto `[data-anim="vivid"]`, con `motionOn()` per quelle in JS.
Verifica di ogni task: `npx tsc --noEmit && npx vitest run && npm run build`.

## Review focus
- Dati che mancano (live null, sessioni senza FPS, scansione non arrivata): la frase non deve inventare.
- Valori che oscillano attorno a una soglia nel Monitoraggio: la frase non deve rimbalzare a ogni secondo.
- Pulizia bloccata (gioco aperto) o niente selezionato: il pulsante non deve aprire la conferma.
- Animazioni con «Sobrie»: tutto subito, nessun ritardo prima di chiudere il tutorial.
- PC importato (non locale): le pagine locali non sono raggiungibili, nessun cambiamento lì.

### Task 1: frasi delle pagine (`src/lib/pageVoice.ts`, test `pageVoice.test.ts`)
`gamingVoice`, `optimizerVoice`, `monitorVoice`, `cleanVoice` → `{ say, note?, tone, primary? }`.
Test: un caso per ramo delle frasi nella spec; monitor con isteresi (una volta sopra resta «alta» finché
non scende di 5 punti); clean bloccato/niente scelto → nessun primary.

### Task 2: `PageVoice` + applicazione alle 4 pagine
Componente in `src/components/PageVoice.tsx` (riusa `Say` dell'assistente), CSS in pages.css.
Gaming/Optimizer/Monitor: al posto di `PageHeader`, azioni dell'intestazione conservate.
Monitor: `Fold` «Altri grafici e sensori». Cleaner `Checklist`: voce compatta in testa.
Optimizer «Mostrami il primo»: scroll + classe `.flash` sulla prima scheda applicabile.

### Task 3: momento del risultato
`DoneBurst` (spunta che si disegna + scintille) e `CountUp` (via `useTween`, parte da 0).
Usati nell'esito della pulizia e nell'esito di un intervento riuscito.

### Task 4: tutorial animato
Scintille nel saluto, luci di sfondo, uscita delle scene (`leaving`), anello di avanzamento attorno al
cristallo durante il controllo, anelli in sequenza con numeri che salgono + onda nel voto, impulso sulla
voce del giro, chiusura con zoom. Funzione pura `scanProgress(steps)` testata.

### Chiusura
Schermate Playwright (scuro/chiaro, vivaci/sobrie), STATO_PROGETTO, push, CI, link di download.
