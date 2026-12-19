import type { ReactNode } from "react";

const I = (d: string): ReactNode => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d={d} />
  </svg>
);

export interface NavItem { id: string; label: string; icon: ReactNode; localOnly?: boolean }

export const NAV: NavItem[] = [
  { id: "dashboard", label: "Dashboard", icon: I("M4 13h6V4H4v9Zm0 7h6v-5H4v5Zm10 0h6v-9h-6v9Zm0-16v5h6V4h-6Z") },
  { id: "hardware", label: "Hardware", icon: I("M7 7h10v10H7V7Zm3 3v4h4v-4h-4ZM9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3") },
  { id: "monitor", label: "Monitoraggio", icon: I("M3 12h4l3-8 4 16 3-8h4"), localOnly: true },
  { id: "optimizer", label: "PC Optimizer", icon: I("M4 6h10M18 6h2M4 12h2m4 0h10M4 18h12m4 0h0M14 4v4M8 10v4M16 16v4"), localOnly: true },
  { id: "gaming", label: "Gaming Center", icon: I("M7 8h10a4 4 0 0 1 4 4v1a3 3 0 0 1-5.2 2L14 13h-4l-1.8 2A3 3 0 0 1 3 13v-1a4 4 0 0 1 4-4Zm1 2.5v3m-1.5-1.5h3m6.5-.5h.01m2 1h.01"), localOnly: true },
  { id: "lol", label: "League of Legends", icon: I("M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3Zm0 5v6m-3-3h6"), localOnly: true },
  { id: "drivers", label: "Driver & Windows", icon: I("M4 4h7v7H4V4Zm9 0h7v7h-7V4ZM4 13h7v7H4v-7Zm9 0h7v7h-7v-7Z"), localOnly: true },
  { id: "storage", label: "Archiviazione", icon: I("M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Zm0 0v10c0 1.7 3.6 3 8 3s8-1.3 8-3V7M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3") },
  { id: "report", label: "Report", icon: I("M7 3h8l4 4v14H7V3Zm8 0v4h4M10 12h6m-6 4h6m-6-8h2") },
  { id: "learn", label: "Learn Mode", icon: I("M3 8l9-4 9 4-9 4-9-4Zm4 3v5c0 1 2.2 2.5 5 2.5s5-1.5 5-2.5v-5") },
  { id: "settings", label: "Impostazioni", icon: I("M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Zm7.4-2a7.6 7.6 0 0 0 0-2l2-1.5-2-3.4-2.3.9a7.6 7.6 0 0 0-1.7-1L15 3.5h-4l-.4 2.5a7.6 7.6 0 0 0-1.7 1l-2.3-.9-2 3.4 2 1.5a7.6 7.6 0 0 0 0 2l-2 1.5 2 3.4 2.3-.9c.5.4 1.1.7 1.7 1l.4 2.5h4l.4-2.5c.6-.3 1.2-.6 1.7-1l2.3.9 2-3.4-2-1.5Z") },
];
