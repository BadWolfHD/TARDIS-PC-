/** I passi del controllo («Controlla il PC» e tutorial): stessi passi, stesso ordine, stato reale per ognuno. */

export type StepState = "wait" | "run" | "ok" | "fail";
/** Un passo del controllo: lo stato cambia solo quando la chiamata vera è finita. */
export interface ScanStep { id: string; label: string; state: StepState; note?: string }
export interface PlanStep { id: string; label: string; fn: () => Promise<unknown> }
export type StepId = "inv" | "health" | "verdict" | "opt" | "clean" | "tune" | "maint";

/** La memoria dell'interfaccia che ricorda che il primo controllo è stato fatto. */
export const FIRST_CHECK_KEY = "cobalto.home.checked";
/** Evento di finestra: un controllo fatto fuori dalla Home (dal tutorial) è finito. */
export const SCANNED_EVENT = "cobalto:scanned";

const LABEL: Record<StepId, string> = {
  inv: "Leggo hardware, dischi e programmi",
  health: "Calcolo la salute del PC",
  verdict: "Cerco cosa rallenta il PC",
  opt: "Cerco impostazioni da sistemare",
  clean: "Misuro lo spazio che puoi liberare",
  tune: "Controllo RAM e monitor",
  maint: "Controllo i promemoria di manutenzione",
};

/** Quali passi fare: ottimizzazione solo con i consigli accesi; pulizia, RAM e monitor solo su Windows. */
export function scanPlanSteps({ win, improve }: { win: boolean; improve: boolean }): { id: StepId; label: string }[] {
  const ids: StepId[] = ["inv", "health", "verdict"];
  if (improve) {
    ids.push("opt");
    if (win) ids.push("clean", "tune");
  }
  ids.push("maint");
  return ids.map((id) => ({ id, label: LABEL[id] }));
}

/** Esegue i passi uno alla volta; un passo fallito non ferma i successivi. `onUpdate` riceve ogni cambio di stato. */
export async function runPlan(plan: PlanStep[], onUpdate: (steps: ScanStep[]) => void): Promise<ScanStep[]> {
  let st: ScanStep[] = plan.map((p) => ({ id: p.id, label: p.label, state: "wait" }));
  const set = (i: number, patch: Partial<ScanStep>) => {
    st = st.map((x, j) => (j === i ? { ...x, ...patch } : x));
    onUpdate(st);
  };
  onUpdate(st);
  for (let i = 0; i < plan.length; i++) {
    set(i, { state: "run" });
    try {
      await plan[i].fn();
      set(i, { state: "ok" });
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      set(i, { state: "fail", note: msg.slice(0, 90) });
    }
  }
  return st;
}

export type Scene = "hello" | "ask" | "scan" | "result" | "tour";

/** Le scene del tutorial: chi ha già fatto un controllo non rivede domanda e controllo. */
export function tutorialScenes(checked: boolean): Scene[] {
  return checked ? ["hello", "result", "tour"] : ["hello", "ask", "scan", "result", "tour"];
}

/** Quanto del controllo è finito (0–1): i passi riusciti e quelli falliti contano allo stesso modo. */
export function scanProgress(steps: ScanStep[]): number {
  if (steps.length === 0) return 0;
  return steps.filter((s) => s.state === "ok" || s.state === "fail").length / steps.length;
}
