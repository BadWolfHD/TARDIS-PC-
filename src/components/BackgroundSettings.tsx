// Impostazioni → «Icona e avvisi»: icona vicino all'orologio, avvisi di Windows, controllo settimanale, indicatore in gioco.
import { useEffect, useState, type ReactNode } from "react";
import { Btn, Card, Notice } from "./ui";
import { call } from "../lib/api";
import { autoCheckSummary, WEEKDAYS } from "../lib/background";
import { bytes, dateTime } from "../lib/format";
import { errText, useAction, useApp, useCall } from "../lib/store";
import type { AutoCheckInfo, OverlayStatus } from "../lib/types";

// Valori di base del nucleo quando la chiave non è mai stata salvata.
const BASE: Record<string, boolean> = { tray_enabled: true, close_to_tray: false, notify_enabled: true, overlay_hotkey: false };

function Switch({ checked, disabled, onChange, children, sub }: { checked: boolean; disabled?: boolean; onChange: (v: boolean) => void; children: ReactNode; sub?: ReactNode }) {
  return (
    <label className={`switch ${disabled ? "off" : ""}`}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>
        {children}
        {sub && (
          <>
            <br />
            <span className="dim sm">{sub}</span>
          </>
        )}
      </span>
    </label>
  );
}

export function BackgroundSettings() {
  const { info, toast } = useApp();
  const win = !!info?.is_windows;
  const s = useCall<Record<string, string>>("settings_get", {});
  const ov = useCall<OverlayStatus>("overlay_status", {});
  const ac = useCall<AutoCheckInfo>("auto_check_get", {});
  const { busy, run } = useAction();
  const [cfg, setCfg] = useState<AutoCheckInfo["config"] | null>(null);
  useEffect(() => {
    if (ac.data) setCfg(ac.data.config);
  }, [ac.data]);

  const flag = (k: string) => {
    const v = s.data?.[k];
    return v == null ? BASE[k] : v === "1";
  };
  // Si aggiorna subito l'interruttore; se il nucleo rifiuta si torna indietro e lo si dice.
  const save = async (key: string, value: string) => {
    const prev = s.data;
    if (prev) s.setData({ ...prev, [key]: value });
    try {
      await call("settings_set", { key, value });
      return true;
    } catch (e) {
      if (prev) s.setData(prev);
      toast(`Impostazione non salvata: ${errText(e)}`, "err");
      return false;
    }
  };
  const setFlag = (k: string, v: boolean) => void save(k, v ? "1" : "0");
  const setHotkey = async (v: boolean) => {
    if (await save("overlay_hotkey", v ? "1" : "0")) setTimeout(() => void ov.reload(), 400);
  };
  const setCorner = async (c: OverlayStatus["corner"]) => {
    if (ov.data) ov.setData({ ...ov.data, corner: c });
    if (!(await save("overlay_corner", c))) void ov.reload();
  };
  const setOverlay = async (v: boolean) => {
    if (ov.data) ov.setData({ ...ov.data, enabled: v });
    const r = await run("ov", () => call<OverlayStatus>("overlay_set", { enabled: v }));
    if (r) ov.setData(r);
    else void ov.reload();
  };
  const saveCheck = (next: AutoCheckInfo["config"]) => {
    setCfg(next);
    void run("ac", async () => ac.setData(await call<AutoCheckInfo>("auto_check_set", next)));
  };
  const tray = flag("tray_enabled");
  const ovAvailable = !ov.error && !!ov.data;
  const corner = ov.data?.corner ?? (s.data?.overlay_corner as OverlayStatus["corner"] | undefined) ?? "tr";

  return (
    <div className="grid g2">
      <Card title="Icona vicino all'orologio">
        <div className="stack-sw">
          <Switch checked={tray} onChange={(v) => setFlag("tray_enabled", v)} sub="Dal suo menu: Controlla il PC, Pulisci, Indicatore in gioco.">
            Mostra Cobalto vicino all'orologio
          </Switch>
          <Switch checked={tray && flag("close_to_tray")} disabled={!tray} onChange={(v) => setFlag("close_to_tray", v)} sub={tray ? "Così il controllo settimanale e gli avvisi continuano a funzionare." : "Prima accendi l'icona."}>
            Chiudendo la finestra, Cobalto resta lì
          </Switch>
          <Switch checked={flag("notify_enabled")} onChange={(v) => setFlag("notify_enabled", v)} sub="Disco quasi pieno e manutenzione: al massimo una volta a settimana, mai mentre giochi o durante i lavori lunghi.">
            Avvisi di Windows
          </Switch>
        </div>
        <div className="row" style={{ marginTop: 14 }}>
          <Btn small onClick={() => void run("nt", () => call("notify_test", {}), "Avviso mandato: guarda in basso a destra.")} busy={busy === "nt"} disabled={!win || !flag("notify_enabled")}>
            Prova un avviso
          </Btn>
          {!win && <span className="dim sm">Disponibile nell'app per Windows.</span>}
        </div>
      </Card>

      <Card title="Controllo settimanale">
        {ac.error && !ac.data ? (
          <p className="dim">{ac.error}</p>
        ) : (
          <>
            <Switch checked={!!cfg?.enabled} disabled={!cfg} onChange={(v) => cfg && saveCheck({ ...cfg, enabled: v })} sub="Lo stesso controllo della Home, fatto da me: poi ti dico cosa c'è da guardare.">
              Controlla il PC una volta a settimana
            </Switch>
            <div className="row ac-when">
              <label className="field">
                Giorno
                <select value={cfg?.weekday ?? 1} disabled={!cfg?.enabled} onChange={(e) => cfg && saveCheck({ ...cfg, weekday: Number(e.target.value) })}>
                  {WEEKDAYS.map((d) => <option key={d.value} value={d.value}>{d.label}</option>)}
                </select>
              </label>
              <label className="field">
                Ora
                <select value={cfg?.hour ?? 9} disabled={!cfg?.enabled} onChange={(e) => cfg && saveCheck({ ...cfg, hour: Number(e.target.value) })}>
                  {Array.from({ length: 24 }, (_, h) => <option key={h} value={h}>{`${h}:00`}</option>)}
                </select>
              </label>
            </div>
            <p className="dim sm" style={{ margin: "12px 0 0" }}>{autoCheckSummary(ac.data?.last ?? null, (n) => bytes(n), dateTime)}</p>
            <p className="faint sm" style={{ margin: "6px 0 0" }}>Funziona solo con Cobalto aperto, anche solo come icona vicino all'orologio.</p>
          </>
        )}
      </Card>

      <Card title="Indicatore in gioco" className="span2">
        <div className="ovl-set">
          <div className="stack-sw">
            <Switch checked={!!ov.data?.enabled} disabled={!ovAvailable} onChange={(v) => void setOverlay(v)} sub="Un piccolo riquadro sopra il gioco con FPS, CPU, scheda video e RAM. Il mouse ci passa attraverso.">
              Mostra l'indicatore
            </Switch>
            <Switch checked={flag("overlay_hotkey")} disabled={!ovAvailable} onChange={(v) => void setHotkey(v)} sub="Lo accende e lo spegne anche dentro il gioco. Finché è attiva, quei tasti non arrivano agli altri programmi.">
              Scorciatoia <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd>
            </Switch>
            {ov.data?.hotkey_error && <Notice kind="warn" title="Scorciatoia non disponibile">{ov.data.hotkey_error}</Notice>}
            <p className="dim sm" style={{ margin: 0 }}>Nei giochi a schermo intero «esclusivo» non si vede: nelle opzioni video del gioco scegli «finestra senza bordi» (borderless).</p>
            {!ovAvailable && <p className="faint sm" style={{ margin: 0 }}>Disponibile nell'app per Windows.</p>}
          </div>
          <div className="corner-pick" role="radiogroup" aria-label="Angolo dello schermo">
            <span className="corner-screen" aria-hidden>
              <i className={`corner-box c-${corner}`} />
            </span>
            {(["tl", "tr", "bl", "br"] as const).map((c) => (
              <button key={c} role="radio" aria-checked={corner === c} className={`corner-dot d-${c}`} onClick={() => void setCorner(c)} title={CORNER_LABEL[c]} aria-label={CORNER_LABEL[c]} />
            ))}
            <span className="corner-cap">{CORNER_LABEL[corner]}</span>
          </div>
        </div>
      </Card>
    </div>
  );
}

const CORNER_LABEL: Record<OverlayStatus["corner"], string> = { tl: "In alto a sinistra", tr: "In alto a destra", bl: "In basso a sinistra", br: "In basso a destra" };
