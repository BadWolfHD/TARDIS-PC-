import type { ReactNode } from "react";

const I = (d: string): ReactNode => (
  <svg viewBox="0 0 24 24" aria-hidden>
    <path d={d} />
  </svg>
);

export type TabId = "dashboard" | "diagnosis" | "games" | "nvidia" | "pc" | "more";
/** Colore di categoria: tinge l'icona del riquadro e della ricerca rapida, così ogni sezione si riconosce a colpo d'occhio. */
export type Tone = "blue" | "indigo" | "purple" | "pink" | "red" | "orange" | "gold" | "green" | "teal" | "cyan" | "gray";
export interface NavItem { id: string; label: string; icon: ReactNode; tab: TabId; blurb: string; tone: Tone; /** Parole che la ricerca rapida riconosce oltre al nome (sinonimi, termini comuni). */ keys?: string; localOnly?: boolean; /** Raggiungibile da un link ma senza riquadro nella pagina «Il mio PC». */ hidden?: boolean }

/** Le quattro voci della barra in alto. «Il mio PC» e «Altro» aprono una pagina a riquadri. Diagnosi sta nella Home, NVIDIA nei Giochi. */
export const TABS: { id: TabId; label: string; blurb: string }[] = [
  { id: "dashboard", label: "Home", blurb: "Cosa va e cosa no nel PC, e sistemalo da qui" },
  { id: "games", label: "Giochi", blurb: "Ottimizza e ripristina ogni gioco" },
  { id: "pc", label: "Il mio PC", blurb: "Hardware, dischi, aggiornamenti e manutenzione" },
  { id: "more", label: "Altro", blurb: "Report, spiegazioni e impostazioni" },
];

export const NAV: NavItem[] = [
  { id: "dashboard", label: "Home", tab: "dashboard", tone: "blue", keys: "salute punteggio stato controlla home inizio", blurb: "Cosa va e cosa no nel PC, e sistemalo da qui", icon: I("M4 11.5 12 4l8 7.5V20h-5.5v-5.5h-5V20H4v-8.5Z") },
  { id: "diagnosis", label: "Diagnosi", tab: "dashboard", tone: "pink", keys: "lag lento scatti rallenta perché fps", blurb: "Perché i giochi laggano: guasto, limite o rimedio", localOnly: true, icon: I("M12 4v3m0 10v3M4 12h3m10 0h3M7 7l2 2m6 6 2 2M17 7l-2 2M9 15l-2 2M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z") },
  { id: "games", label: "Giochi", tab: "games", tone: "purple", keys: "steam epic riot gioco videogiochi", blurb: "Ottimizza e ripristina ogni gioco", localOnly: true, icon: I("M7 8h10a4 4 0 0 1 4 4v1a3 3 0 0 1-5.2 2L14 13h-4l-1.8 2A3 3 0 0 1 3 13v-1a4 4 0 0 1 4-4Zm1 2.5v3m-1.5-1.5h3m6.5-.5h.01m2 1h.01") },
  { id: "nvidia", label: "NVIDIA", tab: "games", tone: "green", keys: "dlss reflex geforce scheda video gpu driver", blurb: "DLSS, Reflex e driver della scheda", localOnly: true, icon: I("M12 3 4 7v5c0 4.2 3.2 7.2 8 9 4.8-1.8 8-4.8 8-9V7l-8-4Zm-3 9 2 2 4-4") },
  { id: "gaming", label: "Prestazioni di gioco", tab: "diagnosis", tone: "pink", keys: "fps partita frame misura presentmon", blurb: "Misura una partita e trova cosa la rallenta", localOnly: true, icon: I("M4 19V9m5 10V5m5 14v-8m5 8V8") },
  { id: "lol", label: "League of Legends", tab: "games", tone: "gold", keys: "lol riot league legends client", blurb: "Controlla e ripara il gioco, un passo alla volta", localOnly: true, icon: I("M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3Zm0 5v6m-3-3h6") },
  { id: "hardware", label: "Hardware", tab: "pc", tone: "teal", keys: "cpu processore ram memoria scheda madre gpu componenti", blurb: "Cosa c'è dentro il tuo PC", icon: I("M7 7h10v10H7V7Zm3 3v4h4v-4h-4ZM9 3v3m6-3v3M9 18v3m6-3v3M3 9h3m-3 6h3m12-6h3m-3 6h3") },
  { id: "monitor", label: "Monitoraggio", tab: "pc", tone: "red", keys: "temperature uso cpu ram dal vivo grafici rete dischi processi", blurb: "Uso e temperature dal vivo", localOnly: true, icon: I("M3 12h4l3-8 4 16 3-8h4") },
  { id: "storage", label: "Archiviazione", tab: "pc", tone: "orange", keys: "dischi ssd hdd spazio pulizia smart", blurb: "Dischi e pulizia profonda di Windows", icon: I("M4 7c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3Zm0 0v10c0 1.7 3.6 3 8 3s8-1.3 8-3V7M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3") },
  { id: "optimizer", label: "Ottimizzazione", tab: "pc", tone: "cyan", keys: "avvio automatico servizi programmi velocizza", blurb: "Interventi sicuri, uno alla volta", localOnly: true, icon: I("M4 6h10M18 6h2M4 12h2m4 0h10M4 18h12m4 0h0M14 4v4M8 10v4M16 16v4") },
  { id: "updates", label: "Aggiornamenti", tab: "pc", tone: "blue", keys: "bios driver windows update aggiornare", blurb: "BIOS, driver, processore e Windows", localOnly: true, icon: I("M12 4v10m0 0-3.5-3.5M12 14l3.5-3.5M5 19h14") },
  { id: "trends", label: "Nel tempo", tab: "pc", tone: "purple", keys: "storico tempo andamento batteria usura", blurb: "Temperature, dischi e batteria: come cambiano", localOnly: true, icon: I("M4 17l5-6 4 3 7-9M4 20h16") },
  { id: "integrity", label: "Controlli di Windows", tab: "pc", tone: "green", keys: "sfc dism chkdsk file di sistema errori", blurb: "File di sistema e disco, in sola lettura", localOnly: true, icon: I("M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6l7-3Zm-3 9 2 2 4-4") },
  { id: "tidy", label: "Fai spazio", tab: "pc", tone: "gold", keys: "file grandi doppioni duplicati spazio libera", blurb: "File grandi, doppioni e programmi pesanti", localOnly: true, icon: I("M5 7h14M9 7V4h6v3m-8 0 1 13h8l1-13M10 11v5m4-5v5") },
  { id: "maintenance", label: "Manutenzione", tab: "pc", tone: "indigo", keys: "pulizia polvere pasta termica backup promemoria", blurb: "Pulizia, pasta termica, backup: segna e ricorda", localOnly: true, icon: I("M14.7 6.3a4 4 0 0 0-5 5L4 17l3 3 5.7-5.7a4 4 0 0 0 5-5l-2.4 2.4-2.3-.6-.6-2.3 2.3-2.5Z") },
  { id: "drivers", label: "Driver & Windows", tab: "pc", tone: "teal", keys: "driver windows update", hidden: true, blurb: "Elenco completo dei driver e Windows Update", localOnly: true, icon: I("M4 4h7v7H4V4Zm9 0h7v7h-7V4ZM4 13h7v7H4v-7Zm9 0h7v7h-7v-7Z") },
  { id: "report", label: "Report", tab: "more", tone: "blue", keys: "rapporto stampa pdf esporta", blurb: "Rapporto da stampare o salvare", icon: I("M7 3h8l4 4v14H7V3Zm8 0v4h4M10 12h6m-6 4h6m-6-8h2") },
  { id: "learn", label: "Spiegazioni", tab: "more", tone: "gold", keys: "spiegazioni glossario guida aiuto significato", blurb: "Spiegazioni semplici, senza gergo", icon: I("M3 8l9-4 9 4-9 4-9-4Zm4 3v5c0 1 2.2 2.5 5 2.5s5-1.5 5-2.5v-5") },
  { id: "settings", label: "Impostazioni", tab: "more", tone: "gray", keys: "tema scuro chiaro privacy sensori punteggio opzioni", blurb: "Aspetto, privacy e punteggio", icon: I("M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6Zm7.4-2a7.6 7.6 0 0 0 0-2l2-1.5-2-3.4-2.3.9a7.6 7.6 0 0 0-1.7-1L15 3.5h-4l-.4 2.5a7.6 7.6 0 0 0-1.7 1l-2.3-.9-2 3.4 2 1.5a7.6 7.6 0 0 0 0 2l-2 1.5 2 3.4 2.3-.9c.5.4 1.1.7 1.7 1l.4 2.5h4l.4-2.5c.6-.3 1.2-.6 1.7-1l2.3.9 2-3.4-2-1.5Z") },
];
