import { useEffect, useRef, useState } from "react";
import { DiagnosticReportCard } from "../components/DiagnosticReport";
import { PawnIoHelp, PawnIoRow } from "../components/PawnIoHint";
import { Badge, Btn, Card, Empty, ErrorBox, Kv, Loading, Na, Notice, PageHeader, Tabs } from "../components/ui";
import { call } from "../lib/api";
import { ago, bytes, dateTime } from "../lib/format";
import { BackgroundSettings } from "../components/BackgroundSettings";
import { ACCENTS, useAction, useApp, useCall, type Accent, type ThemeMode } from "../lib/store";

const ACCENT_LABEL: Record<Accent, string> = { cobalto: "Cobalto", viola: "Viola", acqua: "Acqua", rosa: "Rosa" };
import type { HealthConfig, LogEntry, ScriptInfo, SensorsStatusResp, Thresholds, Weights } from "../lib/types";

type Tab = "general" | "background" | "score" | "devices" | "sensors" | "privacy";

export default function Settings({ param }: { param?: string }) {
  const [tab, setTab] = useState<Tab>(param === "background" ? "background" : "general");
  useEffect(() => {
    if (param === "background") setTab("background");
  }, [param]);
  return (
    <div className="page">
      <PageHeader title="Impostazioni" />
      <Tabs<Tab> value={tab} onChange={setTab} tabs={[{ id: "general", label: "Generale" }, { id: "background", label: "Icona e avvisi" }, { id: "score", label: "Punteggio" }, { id: "devices", label: "Dispositivi" }, { id: "sensors", label: "Sensori" }, { id: "privacy", label: "Privacy e trasparenza" }]} />
      {tab === "general" && <General />}
      {tab === "background" && <BackgroundSettings />}
      {tab === "score" && <Score />}
      {tab === "devices" && <Devices />}
      {tab === "sensors" && <Sensors />}
      {tab === "privacy" && <Privacy />}
    </div>
  );
}

function General() {
  const { themeMode, setTheme, accent, setAccent, anim, setAnim, hints, setHints, info, openTutorial } = useApp();
  return (
    <div className="grid g2">
      <Card title="Aspetto">
        <label className="field">Tema<select value={themeMode} onChange={(e) => setTheme(e.target.value as ThemeMode)}><option value="dark">Scuro (predefinito)</option><option value="light">Chiaro</option><option value="system">Segui Windows</option></select></label>
        <div className="field" style={{ marginTop: 14 }}>
          <span id="accent-lbl">Colore</span>
          <div className="swatches" role="radiogroup" aria-labelledby="accent-lbl">
            {ACCENTS.map((a) => (
              <button key={a} role="radio" aria-checked={accent === a} className={`swatch sw-${a}`} onClick={() => setAccent(a)} title={ACCENT_LABEL[a]}>
                <i aria-hidden />
                <span>{ACCENT_LABEL[a]}</span>
              </button>
            ))}
          </div>
        </div>
        <label className="field" style={{ marginTop: 14 }}>Animazioni<select value={anim} onChange={(e) => setAnim(e.target.value as "vivid" | "calm")}><option value="vivid">Vivaci (predefinite)</option><option value="calm">Sobrie</option></select><span className="dim sm">Se in Windows hai attivato «Riduci animazioni», qui restano comunque quasi ferme.</span></label>
        <label className="switch" style={{ marginTop: 14 }}><input type="checkbox" checked={hints} onChange={(e) => setHints(e.target.checked)} /><span>Mostra i suggerimenti «?» accanto ai valori<br /><span className="dim sm">Spiegano in italiano cosa significa ogni misura («Spiegazioni»).</span></span></label>
      </Card>
      <Card title="Tutorial e aiuto">
        <p className="dim" style={{ margin: "0 0 12px" }}>Il pulsante «?» in alto (o il tasto <kbd>?</kbd>) spiega la pagina in cui sei e cosa fa ogni pulsante. Con <kbd>Ctrl</kbd> <kbd>K</kbd> (o <kbd>/</kbd>) cerchi qualsiasi sezione o spiegazione. Si naviga anche con le frecce, Invio per aprire ed Esc per tornare indietro.</p>
        <div className="row">
          <Btn onClick={openTutorial}>Rivedi il tutorial</Btn>
          <a className="btn ghost" href="#/learn">Spiegazioni</a>
        </div>
      </Card>
      <Card title="Informazioni">
        <Kv k="Versione">{info?.version}</Kv>
        <Kv k="Sistema">{info?.is_windows ? "Windows" : "Non Windows (funzioni di sistema non disponibili)"}</Kv>
        <Kv k="Permessi">{info?.is_admin ? <Badge kind="ok">amministratore</Badge> : <Badge kind="info">standard</Badge>}</Kv>
        <Kv k="PowerShell">{info?.powershell ? <Badge kind="ok">disponibile</Badge> : <Badge kind="na">non disponibile</Badge>}</Kv>
        <Kv k="Cartella dei dati"><span className="mono">{info?.data_dir}</span></Kv>
        <p className="dim sm" style={{ marginTop: 8 }}>Per eliminare tutti i dati dell'app basta chiudere Cobalto e cancellare quella cartella.</p>
      </Card>
    </div>
  );
}

const W_LABELS: Record<keyof Weights, string> = { hardware: "Hardware", temperature: "Temperature", performance: "Prestazioni", storage: "Archiviazione", software: "Software e driver", security: "Sicurezza e manutenzione" };
const T_LABELS: Record<keyof Thresholds, [string, string]> = {
  disk_free_warn_pct: ["Spazio libero: avviso sotto (%)", "Sotto questo spazio libero un volume è in «attenzione»."],
  disk_free_crit_pct: ["Spazio libero: critico sotto (%)", "Sotto questo valore il volume è critico."],
  ram_warn_pct: ["RAM: avviso sopra (%)", "Uso medio della RAM che genera un avviso."],
  ram_crit_pct: ["RAM: critico sopra (%)", "Uso medio della RAM considerato critico."],
  cpu_avg_warn_pct: ["CPU: avviso sopra (%)", "Uso medio della CPU, negli ultimi minuti, considerato anomalo."],
  ssd_wear_warn_pct: ["Usura SSD: avviso sopra (%)", "Quota di vita consumata che genera un avviso."],
  ssd_wear_crit_pct: ["Usura SSD: critico sopra (%)", "Quota di vita consumata considerata critica."],
  gpu_driver_age_warn_days: ["Driver video: vecchio dopo (giorni)", "Oltre questa età l'app segnala che potrebbe esistere una versione più recente (anomalia possibile)."],
  update_age_warn_days: ["Windows Update: avviso dopo (giorni)", "Giorni senza aggiornamenti riusciti prima dell'avviso."],
  update_age_crit_days: ["Windows Update: critico dopo (giorni)", "Giorni senza aggiornamenti prima dello stato critico."],
  av_signature_warn_days: ["Firme antivirus: avviso dopo (giorni)", "Età massima accettabile delle definizioni."],
  uptime_info_days: ["Tempo acceso: suggerisci riavvio dopo (giorni)", "Solo informativo."],
  stability_warn_events: ["Eventi di stabilità: avviso da (n.)", "Numero di eventi nel periodo che genera un avviso."],
  stability_crit_events: ["Eventi di stabilità: critico da (n.)", "Numero di eventi che genera lo stato critico."],
};

function Score() {
  const cfg = useCall<HealthConfig>("health_config_get", {});
  const { busy, run } = useAction();
  const [draft, setDraft] = useState<HealthConfig | null>(null);
  const c = draft ?? cfg.data;
  if (cfg.error && !c) return <ErrorBox error={cfg.error} onRetry={cfg.reload} />;
  if (!c) return <Loading />;
  const setW = (k: keyof Weights, v: number) => setDraft({ ...c, weights: { ...c.weights, [k]: v } });
  const setT = (k: keyof Thresholds, v: number) => setDraft({ ...c, thresholds: { ...c.thresholds, [k]: v } });
  const total = Object.values(c.weights).reduce((a, b) => a + b, 0);
  return (
    <>
      <Notice kind="info" fold title="Il punteggio è trasparente e configurabile">Cambia pesi e soglie per adattarli al tuo uso. Le categorie senza dati misurabili non contano mai come zero.</Notice>
      <div className="grid g2">
        <Card title="Pesi delle categorie" subtitle={`Somma attuale: ${total} (i pesi sono normalizzati automaticamente)`}>
          <div style={{ display: "grid", gap: 10 }}>{(Object.keys(W_LABELS) as (keyof Weights)[]).map((k) => <label key={k} className="field">{W_LABELS[k]}<input type="number" min={0} max={100} step={1} value={c.weights[k]} onChange={(e) => setW(k, Number(e.target.value))} /></label>)}</div>
        </Card>
        <Card title="Penalità">
          <div style={{ display: "grid", gap: 10 }}>
            <label className="field">Punti tolti per un avviso<input type="number" min={0} max={100} value={c.penalty_warning} onChange={(e) => setDraft({ ...c, penalty_warning: Number(e.target.value) })} /></label>
            <label className="field">Punti tolti per un problema critico<input type="number" min={0} max={100} value={c.penalty_critical} onChange={(e) => setDraft({ ...c, penalty_critical: Number(e.target.value) })} /></label>
            <label className="field">Peso delle «anomalie possibili» (0–1)<input type="number" min={0} max={1} step={0.1} value={c.possible_factor} onChange={(e) => setDraft({ ...c, possible_factor: Number(e.target.value) })} /></label>
          </div>
        </Card>
      </div>
      <Card title="Soglie">
        <div className="grid g2">{(Object.keys(T_LABELS) as (keyof Thresholds)[]).map((k) => <label key={k} className="field">{T_LABELS[k][0]}<input type="number" min={0} value={c.thresholds[k]} onChange={(e) => setT(k, Number(e.target.value))} /><span className="faint sm">{T_LABELS[k][1]}</span></label>)}</div>
      </Card>
      <div className="row">
        <Btn variant="primary" disabled={!draft} busy={busy === "save"} onClick={() => run("save", async () => { await call("health_config_set", { config: draft }); setDraft(null); await cfg.reload(); }, "Configurazione salvata: il punteggio usa i nuovi valori.")}>Salva</Btn>
        <Btn disabled={!draft} onClick={() => setDraft(null)}>Annulla modifiche</Btn>
        <Btn busy={busy === "reset"} onClick={() => run("reset", async () => { await call("health_config_reset", {}); setDraft(null); await cfg.reload(); }, "Valori predefiniti ripristinati.")}>Ripristina i predefiniti</Btn>
      </div>
    </>
  );
}

function Devices() {
  const { devices, device, deviceId, setDeviceId, refreshDevices, info, toast } = useApp();
  const { busy, run } = useAction();
  const [name, setName] = useState("");
  const [notes, setNotes] = useState<string | null>(null);
  const file = useRef<HTMLInputElement>(null);
  const onFile = async (f: File | undefined) => {
    if (!f) return;
    if (f.size > 8 * 1024 * 1024) return toast("Il file è troppo grande per essere un pacchetto Cobalto.", "err");
    const text = await f.text();
    await run("import", async () => { const d = await call<{ id: string; name: string }>("device_import", { text }); await refreshDevices(); setDeviceId(d.id); }, "PC importato (sola lettura).");
    if (file.current) file.current.value = "";
  };
  return (
    <>
      <Card title="I tuoi PC" subtitle="Per vedere un altro PC: esporta e importa.">
        <table className="t"><thead><tr><th>Nome</th><th>Tipo</th><th>Ultima analisi</th><th className="num">Salute</th><th /></tr></thead>
          <tbody>{devices.map((d) => <tr key={d.id}><td><strong>{d.name}</strong><div className="faint sm mono" title="Identificativo univoco">{d.id.slice(0, 8)}…</div></td><td>{d.is_local ? <Badge kind="ok">questo PC</Badge> : <Badge kind="info">importato</Badge>}</td><td>{d.is_local ? ago(d.last_check_ms) : `importato ${ago(d.imported_ms)}`}</td><td className="num">{d.last_health ?? <Na />}</td>
            <td className="num"><div className="row" style={{ justifyContent: "flex-end" }}>{d.id !== deviceId && <Btn small onClick={() => setDeviceId(d.id)}>Seleziona</Btn>}<Btn small busy={busy === `exp${d.id}`} onClick={() => run(`exp${d.id}`, () => call<{ path: string }>("device_export", { id: d.id }), (r) => `Pacchetto salvato: ${r.path}`)}>Esporta</Btn>{!d.is_local && <Btn small variant="danger" onClick={() => run("del", async () => { await call("device_delete", { id: d.id }); await refreshDevices(); }, "PC rimosso dall'elenco.")}>Rimuovi</Btn>}</div></td></tr>)}</tbody></table>
        <div className="row" style={{ marginTop: 12 }}>
          <input ref={file} type="file" accept=".cobalto,application/json" hidden onChange={(e) => onFile(e.target.files?.[0])} />
          <Btn onClick={() => file.current?.click()} busy={busy === "import"}>Importa un pacchetto .cobalto…</Btn>
          <span className="dim sm">Il pacchetto contiene inventario, analisi e cronologia di quel PC. Condividilo solo con chi vuoi.</span>
        </div>
      </Card>
      {device && (
        <Card title={`Dettagli: ${device.name}`}>
          <div className="grid g2">
            <div style={{ display: "grid", gap: 10 }}>
              <label className="field">Nome del PC<input type="text" maxLength={60} value={name || device.name} onChange={(e) => setName(e.target.value)} /></label>
              <div><Btn variant="primary" disabled={!name.trim() || name === device.name} busy={busy === "name"} onClick={() => run("name", async () => { await call("device_rename", { id: deviceId, name: name.trim() }); setName(""); await refreshDevices(); }, "Nome aggiornato.")}>Rinomina</Btn></div>
            </div>
            <div style={{ display: "grid", gap: 10 }}>
              <label className="field">Note<textarea rows={3} maxLength={500} value={notes ?? device.notes} onChange={(e) => setNotes(e.target.value)} /></label>
              <div><Btn busy={busy === "notes"} disabled={notes == null || notes === device.notes} onClick={() => run("notes", async () => { await call("device_set_notes", { id: deviceId, notes: notes ?? "" }); setNotes(null); await refreshDevices(); }, "Note salvate.")}>Salva note</Btn></div>
            </div>
          </div>
          <p className="faint sm" style={{ marginTop: 8 }}>Nome host: {device.hostname || "—"} · registrato il {dateTime(device.created_ms)}{info && device.id === info.local_device_id ? "" : ""}</p>
        </Card>
      )}
    </>
  );
}

function Sensors() {
  const s = useCall<SensorsStatusResp>("sensors_status", {}, { every: 8000 });
  const { info, toast } = useApp();
  const { busy, run } = useAction();
  if (!s.data) return s.error ? <ErrorBox error={s.error} /> : <Loading />;
  const p = s.data.cpu_profile;
  return (
    <div className="grid g2">
      <Card title="Origine delle misure" subtitle="Più fonti, più misure affidabili.">
        <Kv k="Contatori di Windows">{s.data.status.probe_running ? <Badge kind="ok">attivi</Badge> : <Badge kind="na">non attivi</Badge>}</Kv>
        <Kv k="Driver NVIDIA">{s.data.status.nvidia_smi ? <Badge kind="ok">disponibile</Badge> : <Badge kind="na">non trovato</Badge>}</Kv>
        <Kv k="LibreHardwareMonitor">{s.data.status.lhm_wmi ? <Badge kind="ok">{s.data.status.lhm_wmi}</Badge> : <Badge kind="na">non in esecuzione</Badge>}</Kv>
        <Kv k="Sensori avanzati dell'app">{s.data.status.sidecar_connected ? <Badge kind="ok">collegati</Badge> : <Badge kind="na">non attivi</Badge>}</Kv>
        {s.data.status.sidecar_connected && <Kv k="Driver PawnIO (CPU e scheda madre)"><PawnIoRow pawnio={s.data.status.pawnio} /></Kv>}
        <Kv k="Zone termiche ACPI">{s.data.status.thermal_zone_available ? <Badge kind="info">disponibili</Badge> : <Badge kind="na">non disponibili</Badge>}</Kv>
        {s.data.status.pawnio === false && <div style={{ marginTop: 12 }}><PawnIoHelp /></div>}
        {info?.is_windows && !info.is_admin && <div style={{ marginTop: 12 }}><Btn busy={busy === "elev"} onClick={() => run("elev", () => call("restart_elevated", {}), "Conferma la richiesta di Windows, poi chiudi questa finestra.")}>Riavvia come amministratore</Btn><p className="dim sm">I sensori avanzati (temperatura CPU, consumi) leggono dati della scheda madre e richiedono il permesso di amministratore. L'app lo chiede solo qui, su tua richiesta.</p></div>}
      </Card>
      <Card title="Soglie termiche della tua CPU">
        {p ? <><Kv k="Massimo (Tjmax)">{p.tmax} °C</Kv><Kv k="Riscaldamento">da {p.bands.warm} °C</Kv><Kv k="Alta">da {p.bands.high} °C</Kv><Kv k="Critica">da {p.bands.critical} °C</Kv><Kv k="Affidabilità">{p.confidence === "high" ? "alta" : p.confidence === "medium" ? "media" : "bassa"}</Kv><Kv k="Origine">{p.source}</Kv><Btn small onClick={() => call("open_url", { url: p.verify_url }).catch((e) => toast(String(e), "err"))}>Verifica sul sito del produttore</Btn></> : <p className="dim">Modello non riconosciuto: l'app non applica soglie inventate e mostra solo i valori misurati.</p>}
      </Card>
    </div>
  );
}

function Privacy() {
  const { steamOptIn, setSteamOptIn, info } = useApp();
  const [kind, setKind] = useState<string>("");
  const log = useCall<LogEntry[]>("oplog_list", { limit: 300, kind: kind || undefined }, { every: 6000 });
  const scripts = useCall<ScriptInfo[]>("scripts_list", {});
  const [openScript, setOpenScript] = useState<string | null>(null);
  return (
    <>
      <Card title="Cosa fa Cobalto con i tuoi dati">
        <ul className="mini-list">
          <li>Tutto resta sul tuo computer, nella cartella dei dati. Non esiste un server Cobalto e non viene inviata alcuna telemetria.</li>
          <li>Le letture dell'hardware sono in sola lettura. Le modifiche partono solo dopo la tua conferma, con ripristino salvato prima.</li>
          <li>Ogni comando eseguito su Windows è nel registro qui sotto, con il testo completo degli script.</li>
          <li>L'unica funzione che contatta Internet per scelta tua è la ricerca di aggiornamenti (Microsoft) e, se abilitata, quella dei requisiti dei giochi (Steam).</li>
        </ul>
        <label className="switch" style={{ marginTop: 12 }}><input type="checkbox" checked={steamOptIn} onChange={(e) => setSteamOptIn(e.target.checked)} /><span>Consenti la ricerca dei requisiti di un gioco su Steam<br /><span className="dim sm">Invia a Steam soltanto il numero dell'app del gioco scelto, solo quando premi «Requisiti». Disattivato di default.</span></span></label>
      </Card>
      <DiagnosticReportCard />
      <Card title="Registro delle operazioni" subtitle="Tutto ciò che l'app ha eseguito, dal più recente." actions={<select value={kind} onChange={(e) => setKind(e.target.value)} aria-label="Filtro"><option value="">Tutto</option><option value="comando">Comandi di sistema</option><option value="azione">Modifiche</option><option value="sistema">Sistema</option></select>} flush>
        {!log.data ? <div className="card-body"><Loading /></div> : log.data.length === 0 ? <div className="card-body"><Empty title="Registro vuoto" /></div> : (
          <div className="scroll-x" style={{ maxHeight: 420, overflowY: "auto" }}><table className="t"><thead><tr><th>Quando</th><th>Tipo</th><th>Cosa</th></tr></thead>
            <tbody>{log.data.map((e) => <tr key={e.id}><td className="sm" style={{ whiteSpace: "nowrap" }}>{dateTime(e.ts)}</td><td><Badge kind={e.level === "error" ? "crit" : e.kind === "azione" ? "warn" : "na"}>{e.kind}</Badge></td><td className="sm">{e.message}{e.details && <div className="faint mono" style={{ wordBreak: "break-all" }}>{e.details.slice(0, 300)}</div>}</td></tr>)}</tbody></table></div>
        )}
      </Card>
      <Card title="Script eseguiti su Windows" subtitle={`Incorporati nell'app e scritti in ${info?.data_dir ?? "—"}/scripts prima dell'esecuzione. Quelli «di lettura» non modificano nulla.`} flush>
        {!scripts.data ? <div className="card-body"><Loading /></div> : scripts.data.map((sc) => (
          <div key={sc.name}>
            <button className="check" style={{ borderRadius: 0, border: 0, borderBottom: "1px solid var(--border)" }} onClick={() => setOpenScript(openScript === sc.name ? null : sc.name)}>
              <div className="top"><strong className="mono">{sc.name}</strong><span><Badge kind={sc.modifies_system ? "warn" : "ok"}>{sc.modifies_system ? "può modificare (solo con conferma)" : "sola lettura"}</Badge> <span className="faint">{bytes(sc.body.length, 0)}</span></span></div>
              <span className="dim sm">{sc.description}</span>
            </button>
            {openScript === sc.name && <div className="card-body"><pre className="code">{sc.body}</pre></div>}
          </div>
        ))}
      </Card>
    </>
  );
}
