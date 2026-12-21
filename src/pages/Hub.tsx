import { PageHeader, Tile } from "../components/ui";
import { NAV, TABS } from "../nav";
import { useApp } from "../lib/store";
import { useNavBadges } from "../lib/navStatus";

/** Pagina a riquadri di «Il mio PC» e «Altro»: ogni riquadro apre una sezione. */
function Hub({ tab }: { tab: "pc" | "more" }) {
  const { isLocal } = useApp();
  const t = TABS.find((x) => x.id === tab)!;
  const badges = useNavBadges(isLocal && tab === "pc");
  const items = NAV.filter((n) => n.tab === tab && !n.hidden && (isLocal || !n.localOnly));
  return (
    <div className="page">
      <PageHeader title={t.label} subtitle={t.blurb} />
      <div className="tile-grid">
        {items.map((n) => (
          <Tile key={n.id} href={`#/${n.id}`} icon={n.icon} tone={n.tone} title={n.label} text={n.blurb} badge={badges[n.id]} />
        ))}
      </div>
    </div>
  );
}

export const PcHub = (_: { param: string }) => <Hub tab="pc" />;
export const MoreHub = (_: { param: string }) => <Hub tab="more" />;
export default PcHub;
