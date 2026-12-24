import { useState } from "react";
import { NvSourcesNote, NvTechList } from "../components/NvTech";
import { Badge, Btn, Card, Empty, ErrorBox, Loading } from "../components/ui";
import { call } from "../lib/api";
import { date } from "../lib/format";
import { useAction, useCall } from "../lib/store";
import type { NvGames, NvOverview } from "../lib/types";
import { PageVoice } from "../components/PageVoice";
import { nvidiaVoice } from "../lib/pageVoice";

const TECH: Record<string, string> = { dlss_sr: "DLSS", ray_reconstruction: "Ray Reconstruction", frame_generation: "Frame Generation", reflex: "Reflex" };

export default function Nvidia() {
  const ov = useCall<NvOverview>("nvidia_overview", {});
  const [games, setGames] = useState<NvGames | null>(null);
  const { busy, run } = useAction();
  const o = ov.data;
  const scan = () => run("ngames", async () => setGames(await call<NvGames>("nvidia_games", {})));

  return (
    <div className="page">
      <PageVoice title="NVIDIA" color="var(--t-green)" voice={o ? nvidiaVoice({ name: o.gpu.name, driver: o.gpu.driver_public ?? o.gpu.driver_version, caps: o.caps }) : { say: "Leggo la scheda video…", tone: "busy" }} />
      {!o ? (ov.error ? <ErrorBox error={ov.error} onRetry={ov.reload} /> : <Loading />) : !o.caps.is_nvidia ? (
        <Empty title="Nessuna scheda NVIDIA rilevata">Questa sezione serve per le schede GeForce. Scheda trovata: {o.gpu.name || "non rilevata"}.</Empty>
      ) : (
        <>
          <section className="game-hero">
            <div>
              <h1>{o.gpu.name}</h1>
              <div className="chips-info" style={{ marginTop: 10 }}>
                {o.caps.generation && <span>Architettura {o.caps.generation}</span>}
                {o.gpu.vram_gb ? <span>{Math.round(o.gpu.vram_gb)} GB di memoria video</span> : null}
                {o.gpu.driver_public ? <span>Driver {o.gpu.driver_public}</span> : o.gpu.driver_version ? <span>Driver {o.gpu.driver_version}</span> : null}
                {o.gpu.driver_date_ms ? <span>del {date(o.gpu.driver_date_ms)}</span> : null}
              </div>
            </div>
            <div className="row">
              <a className="btn" href="#/drivers">Controlla i driver</a>
              <a className="btn" href="#/games">Ottimizza un gioco</a>
            </div>
          </section>

          <h2 className="sec-title">Cosa supporta la tua scheda</h2>
          <NvTechList cards={o.cards} />

          <h2 className="sec-title">I tuoi giochi</h2>
          <Card title="Cerca nei tuoi giochi" subtitle="Librerie DLSS e Reflex nei giochi. Sola lettura." actions={<Btn variant="primary" busy={busy === "ngames"} onClick={scan}>{games ? "Cerca di nuovo" : "Cerca"}</Btn>}>
            {!games ? <p className="dim" style={{ margin: 0 }}>Può richiedere qualche secondo, a seconda di quanti giochi hai.</p> : games.games.length === 0 ? <p className="dim" style={{ margin: 0 }}>Nessun gioco trovato.</p> : (
              <div className="rows">
                {games.games.map((g) => (
                  <div key={g.id} style={{ display: "flex", alignItems: "center", gap: 12, padding: "12px 16px", flexWrap: "wrap" }}>
                    <a href={`#/games/${encodeURIComponent(g.id)}`} style={{ color: "inherit", fontWeight: 600, textDecoration: "none", flex: 1, minWidth: 160 }}>{g.name}</a>
                    {!g.scanned && <Badge kind="na">cartella non letta</Badge>}
                    {g.found.map((t) => <Badge key={t} kind="ok" title="Libreria trovata nei file del gioco">{TECH[t] ?? t}</Badge>)}
                    {g.listed.filter((t) => !g.found.includes(t)).map((t) => <Badge key={`l${t}`} kind="info" title="Indicato da una fonte ufficiale">{TECH[t] ?? t} · elenco ufficiale</Badge>)}
                    {g.scanned && g.found.length === 0 && g.listed.length === 0 && <span className="faint sm">nessuna libreria NVIDIA trovata</span>}
                    {g.truncated && <Badge kind="warn" title="Cartella molto grande: ricerca interrotta">parziale</Badge>}
                  </div>
                ))}
              </div>
            )}
          </Card>
          <NvSourcesNote s={o.sources} />
        </>
      )}
    </div>
  );
}
