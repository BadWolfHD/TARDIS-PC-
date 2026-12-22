# Cobalto «ti parla» — piano di lavoro

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** menu a 5 voci, Home con frase + anelli + «Sistema tutto», tutorial che fa il primo controllo dal vivo, testi più corti.

**Architecture:** solo interfaccia (React 18 + TypeScript + CSS a mano). Le decisioni (stato della frase, anelli, «prossima cosa», contatori) stanno in funzioni pure in `src/lib/` con test vitest; i componenti le disegnano. Nessun comando del nucleo nuovo o cambiato.

**Tech Stack:** React 18, TypeScript, Vite, vitest, CSS (`src/styles/*.css`).

**Spec:** `docs/superpowers/specs/2026-12-21-cobalto-assistente-design.md`

## Global Constraints

- Nessuna modifica a `crates/`, `src-tauri/`, ai nomi dei comandi o alla forma dei dati.
- Nessuna dipendenza nuova in `package.json`.
- Nessun numero inventato: dato mancante → «—» / anello vuoto / scheda non mostrata.
- Ogni pagina di oggi resta raggiungibile dal menu o da Ctrl+K; «Sistema tutto» passa sempre da `FixAllModal` (conferma, punto di ripristino, annullabile).
- Animazioni solo `transform`/`opacity`; ferme con `[data-anim="calm"]` e `prefers-reduced-motion`.
- Testi: titolo + al massimo una riga; sottotitoli di pagina ≤ 8 parole.
- Dopo ogni fase: `npx tsc --noEmit`, `npx vitest run`, `npm run build`, schermate scuro/chiaro (1440, 1000, 600 px), commit + push, attesa della CI «Installer per Windows», link di download all'utente.

## Review Focus

1. PC importato (sola lettura, `isLocal=false`): niente frase «Sistema tutto», niente «Prossima cosa»/«Questo mese»; la Home mostra il voto salvato. → test in Task 3 (`assistantState` con `local:false`).
2. Categoria senza voto (`score: null`): anello vuoto, nessun numero. → test in Task 3 (`ringsFrom`).
3. Vecchi indirizzi `#/more` e gruppi salvati nella vecchia chiave del menu: devono portare alla pagina giusta e non lasciare il menu vuoto. → test in Task 1.
4. Pulizia che libera 0 byte o risultato senza `freed_bytes`: il contatore non cambia e non si rompe. → test in Task 2.
5. «Animazioni: calme»: la frase compare intera subito, niente scrittura a macchina. → test in Task 4 (`typeSteps` con `calm`).

---

### Task 1: Menu a 5 voci e pagina «Strumenti» (Fase 1)

**Files:**
- Modify: `src/nav.tsx` (TabId `"tools"` al posto di `"more"`; `NavItem.back?: string`; `tab` di optimizer/tidy/maintenance/integrity/report → `"tools"`; learn → `tab:"tools"`, `back:"settings"`, `sideHidden:true`; gaming → `back:"games"`; diagnosis → `sideHidden:true`; voce hub `{id:"tools", label:"Strumenti"}`)
- Modify: `src/components/Sidebar.tsx` (GROUPS games/pc/tools; gruppi chiusi di base; chiave `cobalto.side.open`; niente Diagnosi; Impostazioni in fondo)
- Modify: `src/pages/Hub.tsx` (`ToolsHub`), `src/App.tsx` (rotta `tools`, alias `more` → ToolsHub, crumb da `backOf`), `src/lib/tvnav.ts` (`backTarget` usa `backOf`), `src/components/Palette.tsx` (h:tools), `src/lib/help.ts` (pagina `tools`), `src/pages/Settings.tsx` (link «Spiegazioni»)
- Test: `src/lib/bulk.test.ts`, `src/lib/help.test.ts`

**Interfaces:**
- Produces: `TABS` = Home, Giochi, Il mio PC, Strumenti; `backOf(pageId: string): string | null` in `src/nav.tsx` (route id del genitore, `null` per pagine principali).

- [ ] Step 1: test — `TABS.map(t=>t.label)` = `["Home","Giochi","Il mio PC","Strumenti"]`; `backTarget("learn","")` = `"#/settings"`; `backTarget("optimizer","")` = `"#/tools"`; `backTarget("gaming","")` = `"#/games"`; `backTarget("diagnosis","")` = `"#/dashboard"`; ogni voce NAV non `hidden` ha `tab` fra i TABS.
- [ ] Step 2: eseguire `npx vitest run src/lib` → FAIL.
- [ ] Step 3: implementare come da «Files».
- [ ] Step 4: `npx vitest run` → PASS; `npx tsc --noEmit` pulito.
- [ ] Step 5: schermate + prova automatica (link, gruppi, `#/more` apre Strumenti), commit, push, link Windows.

### Task 2: Contatore «Questo mese» (dati veri)

**Files:**
- Create: `src/lib/savings.ts`, `src/lib/savings.test.ts`
- Modify: `src/lib/api.ts` (dopo una chiamata riuscita: `recordFreed(cmd, result)`)

**Interfaces:**
- Produces: `FREED_CMDS = ["clean_run","clean_game_run","optimizer_apply","lol_clean_logs"]`; `recordFreed(cmd: string, result: unknown, now?: number): void` (aggiunge `{ts, bytes}` in localStorage `cobalto.freed` se `bytes>0`); `freedSince(sinceMs: number): number`; `monthStats(history: OptHistoryRow[], now: number): { applied: number; freed: number; since: number | null }` (`applied` = righe `status==="applicata"` nel mese di `now`; `since` = primo `ts` registrato se più recente dell'inizio mese, altrimenti `null`).

- [ ] Step 1: test — `recordFreed("clean_run",{freed_bytes:0})` non scrive; `recordFreed("x",{freed_bytes:5})` non scrive; due pulizie 1e9+2e9 → `freedSince(0)`=3e9; voce del mese scorso esclusa da `monthStats`.
- [ ] Step 2–4: FAIL → implementare → PASS.
- [ ] Step 5: commit.

### Task 3: Logica della Home «ti parla»

**Files:**
- Create: `src/lib/assistant.ts`, `src/lib/assistant.test.ts`

**Interfaces:**
- Consumes: `HealthReport`, `MaintItem` da `src/lib/types.ts`.
- Produces:
  - `type AssistantState = { kind: "first" | "scanning" | "todo" | "ok" | "partial" | "remote"; say: string; chips: string[]; primary: "scan" | "fixall" | "showFirst" | "rescan" | null }`
  - `assistantState(i: { local: boolean; checked: boolean; scanning: boolean; report: HealthReport | null; todoTitles: string[]; bulkCount: number }): AssistantState` — frasi esatte: first «Ciao! Controllo il tuo PC?»; scanning «Sto guardando…»; todo «Ho trovato N cose da sistemare.» (N=1 → «Ho trovato 1 cosa da sistemare.»); ok «Il tuo PC sta bene.»; partial (`report.total==null`) «Mi servono più misure per darti un voto.»; remote «Ultima analisi salvata di questo PC.»; `chips` = primi 3 `todoTitles`; `primary` todo = `bulkCount>=1 ? "fixall" : "showFirst"`.
  - `type Ring = { id: "speed" | "space" | "protect" | "parts"; label: string; score: number | null; href: string }`
  - `ringsFrom(report: HealthReport | null): Ring[]` — speed←performance «Velocità» `#/diagnosis`; space←storage «Spazio» `#/storage`; protect←security «Protezione» `#/integrity`; parts←hardware «Componenti» `#/hardware`.
  - `nextThing(i: { maint: MaintItem[]; report: HealthReport | null; now: number }): { icon: string; title: string; href: string } | null` — ordine: manutenzione `due` → «È ora di: {title}»; manutenzione con `due_ms` entro 7 giorni → «Fra N giorni: {title}»; check `stor_free*` warning/critical → «Disco quasi pieno»; check `sw_reboot` info → «Riavvia per finire gli aggiornamenti»; altrimenti `null`.

- [ ] Step 1: test per ciascuno stato, `score:null` → `score:null`, `local:false` → kind `remote` e `primary:null`, `nextThing` con lista vuota → `null`.
- [ ] Step 2–4: FAIL → implementare → PASS.
- [ ] Step 5: commit.

### Task 4: Nuova Home (Fase 2)

**Files:**
- Create: `src/components/Assistant.tsx` (scheda grande: mascotte, frase scritta a macchina, pastiglie, pulsanti, 4 anelli), `src/components/HomeDetails.tsx` (pannello «Fammi vedere» che sale dal basso: contiene gli attuali «Cosa non va», «Cosa va bene», misure non disponibili, voto per categoria, link Diagnosi), `src/lib/typewriter.ts` + test
- Modify: `src/pages/Dashboard.tsx` (usa Task 2–3; toglie dalla Home HomeIntro, processi, dischi, griglia; riga «Adesso»; schede «Prossima cosa» e «Questo mese»), `src/styles/pages.css`
- Test: `src/lib/typewriter.test.ts`

**Interfaces:**
- Consumes: `assistantState`, `ringsFrom`, `nextThing` (Task 3), `monthStats`, `freedSince` (Task 2), `FixAllModal`, `bulkEligible`.
- Produces: `typeSteps(text: string, calm: boolean): string[]` (calm → `[text]`; altrimenti prefissi crescenti di una parola alla volta).

- [ ] Step 1: test `typeSteps("Ciao a te", true)` = `["Ciao a te"]`; `typeSteps("Ciao a te", false)` = `["Ciao","Ciao a","Ciao a te"]`.
- [ ] Step 2–4: FAIL → implementare → PASS.
- [ ] Step 5: Dashboard ricomposta; durante `FixAllModal` le pastiglie si spuntano dall'esito reale (`onDone` → `afterFix`).
- [ ] Step 6: schermate (primo avvio, dopo controllo, «Fammi vedere» aperto, PC importato) scuro/chiaro/stretto; prova automatica; commit, push, link Windows.

### Task 5: Tutorial dal vivo (Fase 3)

**Files:**
- Modify: `src/components/Help.tsx` (`Tutorial` sostituito: scene hello → domanda → controllo vero → anello col voto → giro del menu con luce sulle voci `.side-item`/`.side-head-link` reali → «Andiamo»), `src/pages/Dashboard.tsx` (estrae `runScan` in un hook `useHomeScan()` in `src/lib/homeScan.ts` usato da Home e tutorial), `src/styles/pages.css` (`tut*`)

**Interfaces:**
- Produces: `useHomeScan(): { steps: ScanStep[]; scanning: boolean; done: boolean; run: () => Promise<void>; score: number | null }`.

- [ ] Step 1: nessuna logica pura nuova oltre a `useHomeScan` (spostamento): i test esistenti devono restare verdi.
- [ ] Step 2: «Più tardi» chiude il tutorial senza controllo e la Home resta in stato `first`; rivisto da Impostazioni dopo un controllo salta la scena del controllo.
- [ ] Step 3: prova automatica del percorso intero (anche con «Animazioni: calme»), schermate, commit, push, link Windows.

### Task 6: Dieta dei testi (Fase 4)

**Files:** `src/pages/*.tsx` una alla volta; `src/lib/help.ts` riceve le frasi tolte dalle pagine (restano nel pannello «?»).

- [ ] Step 1: per ogni pagina: sottotitolo ≤ 8 parole, schede con al massimo una riga; frasi lunghe → `help.ts`.
- [ ] Step 2: `npx vitest run` (help.test controlla che ogni pagina abbia il suo aiuto), schermate prima/dopo, commit per gruppo di pagine, push, link Windows.
