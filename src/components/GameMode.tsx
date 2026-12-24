// Modalità gioco: si vede prima cosa verrà chiuso, si sceglie, si conferma. Alla fine il piano energetico torna com'era.
import { useState } from "react";
import { Btn, Card, Loading, Modal, Notice, PROC_CLASS } from "./ui";
import { call } from "../lib/api";
import { gameModeActive, gameModeStarted, initialPick } from "../lib/gamemode";
import { useAction, useApp, useCall } from "../lib/store";
import type { GameModePreview, GameModeStart, GameModeStatus, GameModeStop } from "../lib/types";

const hhmm = (ms: number) => new Date(ms).toLocaleTimeString("it-IT", { hour: "2-digit", minute: "2-digit" });

export function GameModeCard() {
  const { toast, info } = useApp();
  const st = useCall<GameModeStatus>("gamemode_status", {}, { every: 5000 });
  const { busy, run } = useAction();
  const [open, setOpen] = useState(false);
  const active = !!st.data?.active;

  const stop = () =>
    void run("gm-stop", async () => {
      const r = await call<GameModeStop>("gamemode_stop", {});
      await st.reload();
      return r;
    }, (r) => r.message || "Modalità gioco terminata.");

  return (
    <Card title="Modalità gioco" className={`gm-card ${active ? "on" : ""}`}>
      {active && st.data ? (
        <div className="gm-row">
          <span className="gm-live" aria-hidden />
          <div className="gm-text">
            {gameModeActive(st.data, hhmm).map((t) => <p key={t}>{t}</p>)}
          </div>
          <Btn variant="primary" onClick={stop} busy={busy === "gm-stop"}>Termina</Btn>
        </div>
      ) : (
        <div className="gm-row">
          <div className="gm-text">
            <p>Chiudo i programmi che lavorano in sottofondo e metto il PC al massimo finché giochi. Prima ti faccio vedere cosa tocco.</p>
          </div>
          <Btn variant="primary" onClick={() => setOpen(true)} disabled={!info?.is_windows || !!st.error}>Attiva…</Btn>
        </div>
      )}
      {!info?.is_windows && <p className="faint sm" style={{ margin: "8px 0 0" }}>Disponibile nell'app per Windows.</p>}
      {open && (
        <GameModeSheet
          onClose={() => setOpen(false)}
          onStarted={(r) => {
            setOpen(false);
            const t = gameModeStarted(r);
            toast(t.say, "ok");
            if (t.warn) toast(t.warn, "err");
            void st.reload();
          }}
        />
      )}
    </Card>
  );
}

function GameModeSheet({ onClose, onStarted }: { onClose: () => void; onStarted: (r: GameModeStart) => void }) {
  const pv = useCall<GameModePreview>("gamemode_preview", {});
  const { busy, run } = useAction();
  const [pick, setPick] = useState<Set<string> | null>(null);
  const [plan, setPlan] = useState(true);
  const p = pv.data;
  const sel = pick ?? (p ? initialPick(p.close) : new Set<string>());
  const toggle = (name: string) => {
    const n = new Set(sel);
    if (n.has(name)) n.delete(name);
    else n.add(name);
    setPick(n);
  };
  const usePlan = !!p?.power_plan && plan;
  const nothing = sel.size === 0 && !usePlan;
  const start = () =>
    void run("gm-start", async () => {
      const r = await call<GameModeStart>("gamemode_start", { close: [...sel], power_plan: usePlan, confirmed: true });
      onStarted(r);
    });

  return (
    <Modal
      title="Modalità gioco"
      onClose={onClose}
      footer={
        <>
          <Btn onClick={onClose}>Annulla</Btn>
          <Btn variant="primary" onClick={start} busy={busy === "gm-start"} disabled={!p || nothing}>
            {sel.size > 0 ? `Chiudi ${sel.size} e attiva` : "Attiva"}
          </Btn>
        </>
      }
    >
      {!p ? (
        pv.error ? <Notice kind="crit" title="Anteprima non disponibile">{pv.error}</Notice> : <Loading label="Guardo cosa è aperto…" />
      ) : (
        <div className="gm-sheet">
          {p.close.length > 0 ? (
            <>
              <p className="dim" style={{ margin: 0 }}>Ho spuntato solo quello che si chiude senza pensieri. Le altre voci scegli tu.</p>
              <ul className="gm-list">
                {p.close.map((x) => (
                  <li key={x.name} className={sel.has(x.name) ? "on" : ""}>
                    <label>
                      <input type="checkbox" checked={sel.has(x.name)} onChange={() => toggle(x.name)} />
                      <span className="gm-name">
                        <b>{x.name}{x.count > 1 ? ` ×${x.count}` : ""}</b>
                        <span className="dim sm">{PROC_CLASS[x.class] ?? x.class} · CPU {Math.round(x.cpu_pct)}% · {Math.round(x.mem_mb)} MB</span>
                        {x.warning && <span className="gm-warn sm">{x.warning}</span>}
                      </span>
                    </label>
                  </li>
                ))}
              </ul>
            </>
          ) : (
            <p className="dim" style={{ margin: 0 }}>Non vedo programmi da chiudere.</p>
          )}
          {p.power_plan ? (
            <label className="switch">
              <input type="checkbox" checked={plan} onChange={(e) => setPlan(e.target.checked)} />
              <span>
                Piano energetico: «{p.power_plan.current}» → «{p.power_plan.target}»
                <br />
                <span className="dim sm">Quando termini lo rimetto com'era, se nel frattempo non l'hai cambiato tu.</span>
              </span>
            </label>
          ) : (
            p.power_plan_note && <p className="dim sm" style={{ margin: 0 }}>{p.power_plan_note}</p>
          )}
          {sel.size > 0 && (
            <Notice kind="warn" title="La chiusura è forzata">
              Quello che non hai salvato in questi programmi si perde. Non si riaprono da soli quando termini.
            </Notice>
          )}
        </div>
      )}
    </Modal>
  );
}
