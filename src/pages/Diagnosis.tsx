import { useState } from "react";
import { CrashModal } from "../components/CrashModal";
import { Hero, ShelfHead } from "../components/Shelf";
import { SolutionList } from "../components/Solutions";
import { Badge, ErrorBox, Loading, Notice } from "../components/ui";
import { call } from "../lib/api";
import { dateTime, duration } from "../lib/format";
import { useAction, useApp, useCall } from "../lib/store";
import { causeKind, CAUSE_STATUS_LABEL, VERDICT_COLOR } from "../lib/verdict";
import type { Verdict, VerdictCause, VerdictComponent, VerdictFinding } from "../lib/types";

const KIND_LABEL: Record<VerdictComponent["kind"], string> = { cpu: "Processore", gpu: "Scheda video", ram: "Memoria", disk: "Disco", board: "Scheda madre" };

function FindingRow({ f }: { f: VerdictFinding }) {
  const [crash, setCrash] = useState(false);
  const { info, isLocal } = useApp();
  const crashGuide = f.id === "hw_crashes" && !!info?.is_windows && isLocal;
  return (
    <li className="finding">
      <div className="finding-head">
        <strong>{f.title}</strong>
        <Badge kind={f.severity === "critical" ? "crit" : f.severity === "warning" ? "warn" : "info"}>{f.real ? (f.severity === "info" ? "Informazione" : "Misura reale") : "Indizio"}</Badge>
        {f.source === "partita" && <Badge kind="accent">Dalla partita</Badge>}
      </div>
      {f.summary && <p className="dim">{f.summary}</p>}
      {f.evidence.length > 0 && (
        <ul className="plain dim sm">
          {f.evidence.map((e, i) => <li key={i}>{e}</li>)}
        </ul>
      )}
      {f.todo.length > 0 && (
        <p className="sm"><b>Cosa fare:</b> {f.todo.join(" ")}</p>
      )}
      {crashGuide && <div><button className="btn primary sm" onClick={() => setCrash(true)}>Come risolvere, passo per passo</button></div>}
      {crash && <CrashModal onClose={() => setCrash(false)} />}
    </li>
  );
}

function CauseCard({ c }: { c: VerdictCause }) {
  const [open, setOpen] = useState(c.status === "supported" || c.status === "possible");
  const hasDetail = c.findings.length > 0 || c.ok.length > 0 || c.missing.length > 0;
  return (
    <section className={`cause ${c.status}`} aria-label={c.label}>
      <div className="cause-top">
        <span className="cause-q">{c.question}</span>
        <Badge kind={causeKind(c)}>{CAUSE_STATUS_LABEL[c.id][c.status]}</Badge>
      </div>
      <h3>{c.label}</h3>
      <p className="cause-sum">{c.summary}</p>
      {hasDetail && (
        <button className="chip" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? "Nascondi le prove" : "Vedi le prove"}
        </button>
      )}
      {open && hasDetail && (
        <div className="cause-body">
          {c.findings.length > 0 && <ul className="plain">{c.findings.map((f) => <FindingRow key={`${f.source}:${f.id}`} f={f} />)}</ul>}
          {c.ok.length > 0 && (
            <div className="cause-list">
              <b>Controllato e a posto</b>
              <p className="dim sm">{c.ok.join(" · ")}</p>
            </div>
          )}
          {c.missing.length > 0 && (
            <div className="cause-list">
              <b>Non si è potuto misurare</b>
              <ul className="plain dim sm">{c.missing.map((m, i) => <li key={i}>{m}</li>)}</ul>
            </div>
          )}
        </div>
      )}
    </section>
  );
}

function ComponentTile({ c }: { c: VerdictComponent }) {
  const old = (c.years_old ?? 0) >= 8;
  return (
    <div className="comp">
      <span className="comp-kind">{KIND_LABEL[c.kind]}</span>
      <strong>{c.name}</strong>
      {c.details.map((d, i) => <span key={i} className="dim sm">{d}</span>)}
      {c.age_label && c.year != null && (
        <span className={`comp-age ${old ? "old" : ""}`} title="Anno indicativo di presentazione, ricavato dal nome del modello">
          {c.age_label} · circa {c.year}{c.years_old != null ? ` (${c.years_old} ${c.years_old === 1 ? "anno" : "anni"})` : ""}
        </span>
      )}
    </div>
  );
}

export default function Diagnosis() {
  const v = useCall<Verdict>("verdict_get", {}, { every: 20000 });
  const { busy, run } = useAction();
  const d = v.data;

  if (v.error && !d) return <div className="page"><ErrorBox error={String(v.error)} onRetry={v.reload} /></div>;
  if (!d) return <div className="page"><Loading label="Sto controllando il PC…" /></div>;

  const s = d.session;
  const needStab = d.actions.includes("stability_scan");
  const needSession = d.actions.includes("record_session");
  return (
    <div className="page">
      <Hero
        color={VERDICT_COLOR[d.kind]}
        eyebrow="Perché il PC laggia?"
        title={d.headline}
        sub={d.detail}
        actions={
          <>
            {needSession ? <a className="pill-btn solid" href="#/gaming">Registra una partita</a> : <a className="pill-btn solid" href="#/gaming">Prestazioni di gioco</a>}
            {needStab && (
              <button className="pill-btn" disabled={busy === "stab"} onClick={() => run("stab", async () => { await call("stability_scan", { days: 30 }); await v.reload(); }, "Analisi di stabilità completata.")}>
                Analizza la stabilità di Windows
              </button>
            )}
            <button className="pill-btn" disabled={busy === "refresh"} onClick={() => run("refresh", async () => { await v.reload(); })}>Ricontrolla</button>
          </>
        }
      />

      {s && s.used && (
        <p className="dim sm diag-basis">
          Il giudizio sulla potenza si basa sulla partita di <b>{s.game}</b> del {dateTime(s.ended_ms)} ({duration(s.duration_s)}{s.avg_fps != null ? `, ${s.avg_fps.toFixed(0)} FPS medi` : ", FPS non misurati"}). <a href="#/gaming">Tutte le partite</a>
        </p>
      )}
      {s && !s.used && (
        <Notice kind="warn" title="L'ultima partita è troppo breve">
          {s.game} dura {duration(s.duration_s)}: ne servono almeno 2 minuti. <a href="#/gaming">Registrane una più lunga</a>
        </Notice>
      )}

      <section aria-label="Cosa fare">
        <ShelfHead title="Cosa fare" />
        {d.solutions.length > 0 ? <SolutionList items={d.solutions} limit={5} /> : <p className="dim">Nessuna azione necessaria adesso. Per la manutenzione periodica apri <a href="#/maintenance">Manutenzione</a>.</p>}
      </section>

      <section>
        <ShelfHead title="Le tre domande" />
        <div className="cause-grid">
          {d.causes.map((c) => <CauseCard key={`${c.id}:${c.status}`} c={c} />)}
        </div>
      </section>

      {d.components.length > 0 && (
        <section>
          <ShelfHead title="I tuoi componenti" />
          <div className="comp-grid">
            {d.components.map((c, i) => <ComponentTile key={`${c.kind}:${i}`} c={c} />)}
          </div>
        </section>
      )}

      <details className="diag-notes">
        <summary className="dim sm">Note e limiti</summary>
        {d.notes.map((n, i) => <p key={i} className="dim sm">{n}</p>)}
        <p className="dim sm">L'età di un componente è un indizio, non un guasto: un PC vecchio ma ben tenuto può andare bene. Cobalto non dichiara «a fine vita» nulla che non abbia misurato.</p>
      </details>
    </div>
  );
}
