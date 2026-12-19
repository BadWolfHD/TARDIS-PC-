import { useMemo, useState } from "react";
import { Btn, Card, Empty, Notice, PageHeader } from "../components/ui";
import { LEARN, learnEntry, learnSearch } from "../learn/content";
import { useApp, useCall, useLive } from "../lib/store";
import type { InventoryResponse } from "../lib/types";

export default function Learn({ param }: { param: string }) {
  const { hints, setHints, deviceId, isLocal } = useApp();
  const { live } = useLive();
  const inv = useCall<InventoryResponse>("inventory_get", { device_id: deviceId });
  const [q, setQ] = useState("");
  const list = useMemo(() => learnSearch(q), [q]);
  const groups = useMemo(() => [...new Set(LEARN.map((e) => e.group))].map((g) => ({ g, items: list.filter((e) => e.group === g) })).filter((x) => x.items.length), [list]);
  const sel = learnEntry(param) ?? (q ? list[0] : undefined) ?? LEARN[0];
  const ctx = sel.ctx?.({ inv: inv.data?.inventory ?? null, live: isLocal ? live : null });
  return (
    <div className="page">
      <PageHeader title="Learn Mode" subtitle="Spiegazioni semplici di ogni valore dell'app: cos'è, perché conta, quali valori sono normali, quando preoccuparsi e cosa fare." actions={<label className="switch"><input type="checkbox" checked={hints} onChange={(e) => setHints(e.target.checked)} /><span>Mostra i suggerimenti «?» nell'app</span></label>} />
      <div className="learn-grid">
        <Card flush>
          <div className="card-body" style={{ paddingBottom: 6 }}><input type="search" placeholder="Cerca (es. temperatura, FPS, SMART)" value={q} onChange={(e) => setQ(e.target.value)} style={{ width: "100%" }} /></div>
          <div className="learn-list" style={{ padding: "0 8px 10px" }}>
            {groups.length === 0 && <p className="dim" style={{ padding: 10 }}>Nessun risultato.</p>}
            {groups.map(({ g, items }) => <div key={g}><h4>{g}</h4>{items.map((e) => <button key={e.id} className={e.id === sel.id ? "on" : ""} onClick={() => { window.location.hash = `#/learn/${e.id}`; }}>{e.title}</button>)}</div>)}
          </div>
        </Card>
        <Card>
          {!sel ? <Empty title="Nessuna voce" /> : (
            <article className="learn-art">
              <p className="faint sm">{sel.group}</p>
              <h2>{sel.title}</h2>
              <p className="dim">{sel.short}</p>
              {ctx && <Notice kind="info" title="Nel tuo caso">{ctx}</Notice>}
              <section><h4>Cos'è</h4><p>{sel.what}</p></section>
              <section><h4>Perché conta</h4><p>{sel.why}</p></section>
              <section><h4>Valori normali</h4><p>{sel.normal}</p></section>
              <section><h4>Quando preoccuparsi</h4><p>{sel.worry}</p></section>
              <section><h4>Cosa fare</h4><p>{sel.todo}</p></section>
              <p style={{ marginTop: 16 }}><Btn small onClick={() => { window.location.hash = "#/dashboard"; }}>Torna alla Dashboard</Btn></p>
            </article>
          )}
        </Card>
      </div>
    </div>
  );
}
